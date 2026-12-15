//! Explicitly started, cancellable WinRT preview and single-utterance recognition.
use crate::{MainWindow, ShelfState};
use slint::ComponentHandle;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
#[cfg(windows)]
use windows::{
    core::Result,
    Graphics::Imaging::{BitmapPixelFormat, BitmapSize, SoftwareBitmap},
    Media::{
        Capture::{
            Frames::{MediaFrameReaderStartStatus, MediaFrameSourceKind},
            MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference,
            StreamingCaptureMode,
        },
        SpeechRecognition::{SpeechRecognitionResultStatus, SpeechRecognizer},
    },
    Storage::Streams::{Buffer, DataReader},
};

pub(super) fn wire(
    panel: &MainWindow,
    transfer: super::transfer::Session,
) -> std::sync::Arc<dyn Fn() + Send + Sync> {
    let generation = Arc::new(AtomicUsize::new(0));
    let weak = panel.as_weak();
    let current = generation.clone();
    panel.global::<ShelfState>().on_start_device(move |mode| {
        let Some(p) = weak.upgrade() else { return };
        let id = current.fetch_add(1, Ordering::SeqCst) + 1;
        let state = p.global::<ShelfState>();
        state.set_frame(Default::default());
        state.set_device(mode);
        if mode == 0 {
            return;
        }
        transfer.stop();
        state.set_message("Meminta akses perangkat...".into());
        #[cfg(not(windows))]
        {
            let _ = id;
            state.set_device(0);
            state.set_message("Memerlukan Windows".into());
        }
        #[cfg(windows)]
        {
            let w = weak.clone();
            let token = current.clone();
            std::thread::spawn(move || {
                let _guard = crate::platform::ComGuard::init_mta();
                if token.load(Ordering::SeqCst) != id {
                    return;
                }
                let result = if mode == 1 {
                    mirror(&w, &token, id).map(|_| String::new())
                } else {
                    dictate(&token, id)
                };
                let _ = w.upgrade_in_event_loop(move |p| {
                    if token.load(Ordering::SeqCst) != id {
                        return;
                    }
                    let state = p.global::<ShelfState>();
                    state.set_frame(Default::default());
                    state.set_device(0);
                    match result {
                        Ok(text) => {
                            state.set_message("Selesai".into());
                            if mode == 2 {
                                state.set_transcript(text.into());
                            }
                        }
                        Err(_) => state.set_message(
                            "Perangkat tidak tersedia. Periksa izin Windows dan dukungan bahasa."
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    let weak = panel.as_weak();
    let cancel: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || {
        generation.fetch_add(1, Ordering::SeqCst);
        if let Some(p) = weak.upgrade() {
            let state = p.global::<ShelfState>();
            state.set_device(0);
            state.set_frame(Default::default());
            state.set_transcript(Default::default());
        }
    });
    cancel
}

#[cfg(windows)]
fn dictate(token: &AtomicUsize, id: usize) -> Result<String> {
    let recognizer = SpeechRecognizer::new()?;
    if recognizer.CompileConstraintsAsync()?.get()?.Status()?
        != SpeechRecognitionResultStatus::Success
        || token.load(Ordering::SeqCst) != id
    {
        return Err(windows::core::Error::empty());
    }
    let operation = recognizer.RecognizeAsync()?;
    while operation.Status()?.0 == 0 {
        if token.load(Ordering::SeqCst) != id {
            operation.Cancel()?;
            recognizer.Close()?;
            return Ok(String::new());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let result = operation.get()?;
    recognizer.Close()?;
    if result.Status()? != SpeechRecognitionResultStatus::Success {
        return Err(windows::core::Error::empty());
    }
    Ok(result.Text()?.to_string())
}

#[cfg(windows)]
fn mirror(w: &slint::Weak<MainWindow>, token: &Arc<AtomicUsize>, id: usize) -> Result<()> {
    use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
    let capture = MediaCapture::new()?;
    let opts = MediaCaptureInitializationSettings::new()?;
    opts.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
    opts.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    capture.InitializeWithSettingsAsync(&opts)?.get()?;
    let source = capture
        .FrameSources()?
        .into_iter()
        .filter_map(|p| p.Value().ok())
        .find(|s| s.Info().and_then(|i| i.SourceKind()).ok() == Some(MediaFrameSourceKind::Color))
        .ok_or_else(windows::core::Error::empty)?;
    let reader = capture
        .CreateFrameReaderWithSubtypeAndSizeAsync(
            &source,
            &"ARGB32".into(),
            BitmapSize {
                Width: 480,
                Height: 270,
            },
        )?
        .get()?;
    if token.load(Ordering::SeqCst) != id
        || reader.StartAsync()?.get()? != MediaFrameReaderStartStatus::Success
    {
        return Err(windows::core::Error::empty());
    }
    let mut last = std::time::Instant::now();
    let pending = Arc::new(std::sync::atomic::AtomicBool::new(false));
    while token.load(Ordering::SeqCst) == id {
        std::thread::sleep(std::time::Duration::from_millis(67));
        if token.load(Ordering::SeqCst) != id {
            break;
        }
        if pending.load(Ordering::Relaxed) {
            continue;
        }
        if last.elapsed().as_secs() > 5 {
            return Err(windows::core::Error::empty());
        }
        let Ok(frame) = reader.TryAcquireLatestFrame() else {
            continue;
        };
        let source = frame.VideoMediaFrame()?.SoftwareBitmap()?;
        let bitmap = SoftwareBitmap::Convert(&source, BitmapPixelFormat::Rgba8)?;
        let (x, y) = (bitmap.PixelWidth()? as u32, bitmap.PixelHeight()? as u32);
        let buffer = Buffer::Create(x * y * 4)?;
        bitmap.CopyToBuffer(&buffer)?;
        let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(x, y);
        DataReader::FromBuffer(&buffer)?.ReadBytes(pixels.make_mut_bytes())?;
        for row in pixels.make_mut_slice().chunks_exact_mut(x as usize) {
            row.reverse();
        }
        frame.Close()?;
        last = std::time::Instant::now();
        pending.store(true, Ordering::Relaxed);
        let ready = pending.clone();
        let current = token.clone();
        if w.upgrade_in_event_loop(move |p| {
            if current.load(Ordering::SeqCst) == id {
                let state = p.global::<ShelfState>();
                state.set_frame(Image::from_rgba8(pixels));
                if !state.get_message().is_empty() {
                    state.set_message(Default::default());
                }
            }
            ready.store(false, Ordering::Relaxed);
        })
        .is_err()
        {
            break;
        }
    }
    reader.StopAsync()?.get()?;
    reader.Close()?;
    capture.Close()
}

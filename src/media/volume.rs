//! Default Windows render endpoint volume, accessed only on the media worker.

use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Cached master volume state with a bounded Core Audio read rate.
pub struct VolumeController {
    last_read: Option<Instant>,
    state: Option<(f32, bool)>,
}

impl VolumeController {
    /// Creates an idle controller; COM is initialized by the worker before use.
    pub fn new() -> Self {
        Self {
            last_read: None,
            state: None,
        }
    }

    /// Reads the current default multimedia output at most once per second.
    pub fn poll(&mut self) -> Option<(f32, bool)> {
        if self
            .last_read
            .map_or(true, |at| at.elapsed() >= Duration::from_secs(1))
        {
            self.refresh();
        }
        self.state
    }

    /// Changes the master level and refreshes its actual value.
    pub fn set_volume(&mut self, value: f32) {
        if value.is_finite() {
            if let Ok(endpoint) = endpoint() {
                let _ = unsafe {
                    endpoint.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), std::ptr::null())
                };
            }
        }
        self.refresh();
    }

    /// Toggles the default output mute state.
    pub fn toggle_mute(&mut self) {
        if let Ok(endpoint) = endpoint() {
            if let Ok(muted) = unsafe { endpoint.GetMute() } {
                let _ = unsafe { endpoint.SetMute(!muted.as_bool(), std::ptr::null()) };
            }
        }
        self.refresh();
    }

    fn refresh(&mut self) {
        self.last_read = Some(Instant::now());
        self.state = endpoint().ok().and_then(|endpoint| {
            let level = unsafe { endpoint.GetMasterVolumeLevelScalar() }.ok()?;
            let mute = unsafe { endpoint.GetMute() }.ok()?;
            Some((level.clamp(0.0, 1.0), mute.as_bool()))
        });
    }
}

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
    unsafe { device.Activate(CLSCTX_ALL, None) }
}

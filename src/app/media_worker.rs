//! Media polling and the handoff from background lyrics to the Slint event loop.

use super::{
    lyrics_worker::{Request, Resolved, Worker},
    state::apply_snapshot,
    sync_equalizer,
};
use crate::{
    config::AppConfig,
    lyrics::{self, LyricContext, LyricsSource},
    media::{MediaCommand, MediaController, MediaSnapshot},
    platform::{self, COMPACT_LYRIC_MAX_WIDTH, COMPACT_LYRIC_MIN_WIDTH},
    LyricRow, MainWindow,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};

pub(super) fn start(
    window: slint::Weak<MainWindow>,
    config: &AppConfig,
    shared_context: Arc<Mutex<LyricContext>>,
    shutdown: Arc<AtomicBool>,
    commands: mpsc::Receiver<MediaCommand>,
    worker: Worker,
) {
    let mut lyrics = ActiveLyrics::new(config);
    thread::spawn(move || {
        let _com_guard = platform::ComGuard::init_mta();
        let mut controller = MediaController::new();
        let mut volume = crate::media::volume::VolumeController::new();
        #[cfg(windows)]
        let mut indicators = super::desktop::Indicators::default();
        let mut last_volume = None;
        let mut volume_panel_open = false;
        let mut is_playing = false;

        while !shutdown.load(Ordering::Relaxed) {
            #[cfg(windows)]
            indicators.refresh(&window);
            while let Ok(cmd) = commands.try_recv() {
                match cmd {
                    MediaCommand::TogglePlayback => controller.toggle_playback(),
                    MediaCommand::Next => controller.skip_next(),
                    MediaCommand::Previous => controller.skip_previous(),
                    MediaCommand::SeekFraction(value) => controller.seek_fraction(value),
                    MediaCommand::SeekSeconds(value) => controller.seek_seconds(value),
                    MediaCommand::SetLyricsEnabled(enabled) => {
                        if lyrics.enabled != enabled {
                            lyrics.enabled = enabled;
                            lyrics.invalidate();
                        }
                    }
                    MediaCommand::SetLyricsSource(source) => {
                        lyrics.source = source;
                        lyrics.invalidate();
                    }
                    MediaCommand::SelectSource(id) => {
                        if controller.select_source(id) {
                            lyrics.invalidate();
                        }
                    }
                    MediaCommand::SetVolume(value) => volume.set_volume(value),
                    MediaCommand::ToggleMute => volume.toggle_mute(),
                    MediaCommand::SetVolumePanelOpen(open) => volume_panel_open = open,
                }
            }

            if let Ok(mut snapshot) = controller.poll() {
                if volume_panel_open || super::control::open() || super::desktop::hud_enabled() {
                    snapshot.volume = volume.poll();
                    if let Some((level, muted)) = snapshot.volume {
                        let current = ((level.clamp(0.0, 1.0) * 100.0).round() as u8, muted);
                        if last_volume
                            .replace(current)
                            .is_some_and(|previous| previous != current)
                        {
                            let _ = window.upgrade_in_event_loop(move |w| {
                                super::desktop::indicate(
                                    &w,
                                    if muted {
                                        "Audio dibisukan".into()
                                    } else {
                                        format!("Volume  {}%", current.0)
                                    },
                                )
                            });
                        }
                    }
                } else {
                    last_volume = None;
                }
                is_playing = snapshot.is_playing;
                lyrics.update(&snapshot, &worker);
                publish(&window, snapshot, &mut lyrics, &shared_context);
            }

            thread::sleep(Duration::from_millis(if is_playing { 250 } else { 1000 }));
        }
    });
}

struct ActiveLyrics {
    enabled: bool,
    source: LyricsSource,
    track: Option<(i32, String, String)>,
    request_id: u64,
    result: Option<Resolved>,
    pending: bool,
    dirty: bool,
}

impl ActiveLyrics {
    fn new(config: &AppConfig) -> Self {
        Self {
            enabled: config.lyrics_enabled,
            source: config.lyrics_source,
            track: None,
            request_id: 0,
            result: None,
            pending: false,
            dirty: false,
        }
    }

    fn invalidate(&mut self) {
        self.track = None;
        self.request_id = self.request_id.wrapping_add(1);
        self.result = None;
        self.pending = false;
        self.dirty = true;
    }

    fn update(&mut self, snapshot: &MediaSnapshot, worker: &Worker) {
        let should_fetch = self.enabled && snapshot.title != "No Media Playing";
        if should_fetch {
            let same_track = self.track.as_ref().is_some_and(|(id, title, artist)| {
                *id == snapshot.source_id && *title == snapshot.title && *artist == snapshot.artist
            });
            if !same_track {
                self.invalidate();
                self.track = Some((
                    snapshot.source_id,
                    snapshot.title.clone(),
                    snapshot.artist.clone(),
                ));
                self.pending = worker
                    .requests
                    .send(Request {
                        id: self.request_id,
                        source: self.source,
                        title: snapshot.title.clone(),
                        artist: snapshot.artist.clone(),
                        duration: f64::from(snapshot.duration_seconds),
                    })
                    .is_ok();
            }
        } else if self.track.is_some() {
            self.invalidate();
        }

        while let Ok((id, result)) = worker.results.try_recv() {
            if id == self.request_id {
                self.result = result;
                self.pending = false;
                self.dirty = true;
            }
        }
    }
}

fn publish(
    window: &slint::Weak<MainWindow>,
    snapshot: MediaSnapshot,
    lyrics: &mut ActiveLyrics,
    shared_context: &Mutex<LyricContext>,
) {
    let ctx = lyrics
        .result
        .as_ref()
        .map_or_else(LyricContext::default, |entry| {
            entry
                .data
                .get_lyrics_context_detailed(f64::from(snapshot.elapsed_seconds))
        });
    let show_lyrics = lyrics.enabled && lyrics.result.is_some();
    platform::set_show_lyrics(show_lyrics);

    let display_text = if ctx.curr_text.is_empty() {
        &snapshot.title
    } else {
        &ctx.curr_text
    };
    let width = (display_text.chars().count() as f32 * 6.8 + 68.0)
        .clamp(COMPACT_LYRIC_MIN_WIDTH, COMPACT_LYRIC_MAX_WIDTH);
    platform::set_current_lyric_width(width.round() as i32);
    if let Ok(mut shared) = shared_context.lock() {
        *shared = ctx.clone();
    }

    let lines = std::mem::take(&mut lyrics.dirty).then(|| {
        lyrics.result.as_ref().map_or_else(Vec::new, |entry| {
            entry
                .data
                .lines
                .iter()
                .map(|line| {
                    let roman = lyrics::romanize_line(&line.text);
                    LyricRow {
                        jp: lyrics::is_japanese(&line.text),
                        text: line.text.as_str().into(),
                        has_roman: roman.is_some(),
                        roman: roman.unwrap_or_default().into(),
                    }
                })
                .collect()
        })
    });
    let resolved = lyrics
        .result
        .as_ref()
        .map_or(if lyrics.pending { -2 } else { -1 }, |entry| {
            entry.source.ui_index()
        });

    let _ = window.upgrade_in_event_loop(move |w| {
        sync_equalizer(snapshot.is_playing);
        if let Some(lines) = lines {
            w.set_lyric_lines(slint::ModelRc::new(slint::VecModel::from(lines)));
            w.set_resolved_lyrics_source(resolved);
        }
        w.set_lyric_index(ctx.curr_index as i32);
        apply_snapshot(&w, snapshot);
        w.set_show_lyrics(show_lyrics);
        w.set_current_lyric_line(ctx.curr_text.into());
        w.set_lyric_width(width);
        w.set_lyric_word_before(ctx.word_before.into());
        w.set_lyric_word_current(ctx.word_current.into());
        w.set_lyric_word_after(ctx.word_after.into());
        w.set_has_word_sync(ctx.has_word_sync);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_for_an_old_song_cannot_replace_the_current_lyrics() {
        let (requests, request_rx) = mpsc::channel();
        let (result_tx, results) = mpsc::channel();
        let worker = Worker { requests, results };
        let mut active = ActiveLyrics::new(&AppConfig {
            lyrics_enabled: true,
            ..Default::default()
        });
        let mut song = MediaSnapshot {
            title: "First".into(),
            ..Default::default()
        };
        active.update(&song, &worker);
        let previous = request_rx.try_recv().unwrap();
        result_tx
            .send((
                previous.id,
                Some(Resolved {
                    source: LyricsSource::Lrclib,
                    data: lyrics::LyricsData::default(),
                }),
            ))
            .unwrap();
        song.title = "Next".into();
        active.update(&song, &worker);
        let current = request_rx.try_recv().unwrap();
        assert!(active.result.is_none() && active.pending);
        result_tx
            .send((
                current.id,
                Some(Resolved {
                    source: LyricsSource::NetEase,
                    data: lyrics::LyricsData::default(),
                }),
            ))
            .unwrap();
        active.update(&song, &worker);
        assert_eq!(active.result.unwrap().source, LyricsSource::NetEase);
    }
}

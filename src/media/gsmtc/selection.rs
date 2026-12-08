//! Live GSMTC source enumeration and process-local manual selection.

use super::super::MediaSource;
use std::time::{Duration, Instant};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

struct Entry {
    id: i32,
    session: Session,
    app: String,
    title: String,
    is_playing: bool,
}

pub(super) struct Selection {
    pub session: Option<Session>,
    pub source_id: i32,
    pub selected_id: i32,
    pub label: String,
    pub sources_update: Option<Vec<MediaSource>>,
}

pub(super) struct SessionSelector {
    entries: Vec<Entry>,
    selected_id: i32,
    selected_label: String,
    next_id: i32,
    last_scan: Option<Instant>,
    last_view: Vec<MediaSource>,
    dirty: bool,
}

impl SessionSelector {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            selected_id: 0,
            selected_label: "Auto".into(),
            next_id: 1,
            last_scan: None,
            last_view: Vec::new(),
            dirty: true,
        }
    }

    pub fn select(&mut self, id: i32) -> bool {
        if id != 0 && !self.entries.iter().any(|entry| entry.id == id) {
            return false;
        }
        if self.selected_id == id {
            return false;
        }
        self.selected_id = id;
        for source in &mut self.last_view {
            source.is_selected = source.id == id;
        }
        self.selected_label = self
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.app.clone())
            .unwrap_or_else(|| "Auto".into());
        self.dirty = true;
        true
    }

    pub fn choose(&mut self, manager: &Manager) -> Selection {
        if self
            .last_scan
            .map_or(true, |at| at.elapsed() >= Duration::from_secs(2))
        {
            self.scan(manager);
        }
        let session = if self.selected_id == 0 {
            let current = manager.GetCurrentSession().ok();
            let current_playing = current.as_ref().is_some_and(is_playing);
            if current_playing {
                current
            } else {
                self.entries
                    .iter()
                    .find(|entry| entry.is_playing)
                    .map(|entry| entry.session.clone())
                    .or(current)
                    .or_else(|| self.entries.first().map(|entry| entry.session.clone()))
            }
        } else {
            self.entries
                .iter()
                .find(|entry| entry.id == self.selected_id)
                .map(|entry| entry.session.clone())
        };
        let source_id = if self.selected_id == 0 {
            session
                .as_ref()
                .and_then(|s| self.entries.iter().find(|entry| entry.session == *s))
                .map(|entry| entry.id)
                .unwrap_or(0)
        } else {
            self.selected_id
        };
        let label = if self.selected_id == 0 {
            "Auto".to_string()
        } else if session.is_some() {
            self.selected_label.clone()
        } else {
            format!("{} · tidak tersedia", self.selected_label)
        };
        let sources_update = if self.dirty {
            self.dirty = false;
            Some(self.last_view.clone())
        } else {
            None
        };
        Selection {
            session,
            source_id,
            selected_id: self.selected_id,
            label,
            sources_update,
        }
    }

    fn scan(&mut self, manager: &Manager) {
        self.last_scan = Some(Instant::now());
        let Ok(sessions) = manager.GetSessions() else {
            return;
        };
        let old = std::mem::take(&mut self.entries);
        let mut fresh = Vec::new();
        for session in sessions {
            let id = old
                .iter()
                .find(|entry| entry.session == session)
                .map(|entry| entry.id)
                .unwrap_or_else(|| {
                    let id = self.next_id;
                    self.next_id = self.next_id.saturating_add(1);
                    id
                });
            let app_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let app = app_name(&app_id);
            let title = session
                .TryGetMediaPropertiesAsync()
                .ok()
                .and_then(|op| op.get().ok())
                .and_then(|props| props.Title().ok())
                .map(|s| s.to_string())
                .unwrap_or_default();
            fresh.push(Entry {
                id,
                is_playing: is_playing(&session),
                session,
                app,
                title,
            });
        }
        self.entries = fresh;
        let view: Vec<MediaSource> = self
            .entries
            .iter()
            .map(|entry| MediaSource {
                id: entry.id,
                app: entry.app.clone(),
                title: entry.title.clone(),
                is_playing: entry.is_playing,
                is_selected: self.selected_id == entry.id,
            })
            .collect();
        if view != self.last_view {
            self.last_view = view;
            self.dirty = true;
        }
    }
}

fn is_playing(session: &Session) -> bool {
    session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        == Some(PlaybackStatus::Playing)
}

fn app_name(id: &str) -> String {
    let tail = id.rsplit(['\\', '/', '!']).next().unwrap_or(id);
    let label = tail.trim_end_matches(".exe").trim();
    let label = label.split('_').next().unwrap_or(label);
    let label = if let Some((name, suffix)) = label.split_once('.') {
        if suffix.len() > 12 && suffix.chars().any(|ch| ch.is_ascii_digit()) {
            name
        } else {
            label
        }
    } else {
        label
    };
    if label.is_empty() {
        "Media".into()
    } else {
        label.chars().take(32).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::app_name;

    #[test]
    fn source_label_uses_executable_tail_without_path() {
        assert_eq!(app_name("C:\\Apps\\Spotify.exe"), "Spotify");
        assert_eq!(app_name("Helium.PE7UZHVMWMMGIBFUERWH_123"), "Helium");
        assert_eq!(app_name(""), "Media");
    }
}

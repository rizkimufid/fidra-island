//! Operating-system media session integration and cover art color analysis.

use crate::lyrics::LyricsSource;

pub mod color;
#[cfg(target_os = "windows")]
mod gsmtc;
#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(target_os = "windows")]
pub mod volume;
#[cfg(not(target_os = "windows"))]
#[path = "volume_stub.rs"]
pub mod volume;

#[allow(unused_imports)]
pub use color::{extract_dominant_color, DEFAULT_AMBIENT_COLOR};
#[cfg(target_os = "windows")]
pub use gsmtc::MediaController;
#[cfg(not(target_os = "windows"))]
pub use stub::MediaController;

/// Incremental update state for album artwork bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ThumbnailUpdate {
    /// Album artwork has not changed since the previous poll.
    #[default]
    Unchanged,
    /// Album artwork was cleared (no active session or track has no thumbnail).
    Cleared,
    /// New encoded image bytes (PNG/JPEG) ready for decoding on the UI thread.
    Updated(Vec<u8>),
}

/// Point-in-time snapshot of the active system media session.
#[derive(Clone, Debug)]
pub struct MediaSnapshot {
    /// Current track title, or `"No Media Playing"` when idle.
    pub title: String,
    /// Current artist name.
    pub artist: String,
    /// Current album title (may be empty).
    pub album: String,
    /// Monotonically extrapolated playback position in seconds.
    pub elapsed_seconds: f32,
    /// Total track duration in seconds (`0.0` if unknown).
    pub duration_seconds: f32,
    /// Whether the active session is currently playing.
    pub is_playing: bool,
    /// Delta update for album artwork.
    pub thumbnail: ThumbnailUpdate,
    /// Dominant vibrant ambient RGB color extracted from artwork.
    pub ambient_color: (u8, u8, u8),
    /// Identity of the active session during this process.
    pub source_id: i32,
    /// User selection (`0` means automatic mode).
    pub selected_source_id: i32,
    /// Label shown by the media source picker.
    pub source_label: String,
    /// Whether the selected source currently has a live session.
    pub source_available: bool,
    /// Session list delta, emitted only when it changes.
    pub sources_update: Option<Vec<MediaSource>>,
    /// Default Windows output volume, or `None` when unavailable.
    pub volume: Option<(f32, bool)>,
}

/// One live GSMTC session exposed in the source picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaSource {
    /// Process-local stable ID while the WinRT session remains live.
    pub id: i32,
    /// Display label derived from the session's application identity.
    pub app: String,
    /// Current track title, if supplied by the media app.
    pub title: String,
    /// Whether this session is playing.
    pub is_playing: bool,
    /// Whether the user selected this session.
    pub is_selected: bool,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            title: "No Media Playing".into(),
            artist: "Fidra Island".into(),
            album: String::new(),
            elapsed_seconds: 0.0,
            duration_seconds: 0.0,
            is_playing: false,
            thumbnail: ThumbnailUpdate::Unchanged,
            ambient_color: DEFAULT_AMBIENT_COLOR,
            source_id: 0,
            selected_source_id: 0,
            source_label: "Auto".into(),
            source_available: false,
            sources_update: None,
            volume: None,
        }
    }
}

/// Commands dispatched from the Slint UI thread to the media worker thread.
#[derive(Debug)]
pub enum MediaCommand {
    /// Toggle play/pause on the active GSMTC session.
    TogglePlayback,
    /// Skip to the next track.
    Next,
    /// Skip to the previous track.
    Previous,
    /// Seek to a normalized fraction (`0.0..=1.0`) of track duration.
    SeekFraction(f32),
    /// Seek to an absolute playback timestamp in seconds.
    SeekSeconds(f64),
    /// Enable or disable live synced-lyrics lookup.
    SetLyricsEnabled(bool),
    /// Switch the active synced-lyrics provider and reload the current track.
    SetLyricsSource(LyricsSource),
    /// Choose automatic selection (`0`) or a live process-local session ID.
    SelectSource(i32),
    /// Set default output master volume to a normalized value.
    SetVolume(f32),
    /// Toggle mute on the default output endpoint.
    ToggleMute,
    /// Enable Core Audio polling only while its panel is visible.
    SetVolumePanelOpen(bool),
}

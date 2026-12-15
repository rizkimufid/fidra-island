//! Platform abstraction layer for windowing, hit-testing, system tray,
//! auto-start registration, COM initialization, and system telemetry.

mod contour;
pub use contour::{is_point_in_island_contour, HitTestState};

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// Fixed logical width of the transparent root bounding window (Slint logical px).
pub const WINDOW_WIDTH: i32 = 680;
/// Logical resting compact island width.
pub const COMPACT_WIDTH: i32 = 290;
/// Logical hovered compact island width.
pub const COMPACT_HOVER_WIDTH: i32 = 310;
/// Logical width of the transient notification pill.
pub const NOTIFICATION_WIDTH: i32 = 340;
/// Minimum logical compact island width when displaying a synced lyric line.
pub const COMPACT_LYRIC_MIN_WIDTH: f32 = 280.0;
/// Maximum logical compact island width when displaying a synced lyric line.
pub const COMPACT_LYRIC_MAX_WIDTH: f32 = 420.0;
/// Logical expanded island width (player-only).
pub const EXPANDED_WIDTH: i32 = 320;
/// Prayer schedule with two compact columns.
pub const PRAYER_WIDTH: i32 = 448;
/// Logical expanded island width (2-column player + lyrics).
pub const EXPANDED_LYRICS_WIDTH: i32 = 610;
/// Logical compact island height.
pub const COMPACT_HEIGHT: i32 = 38;
/// Logical expanded island height.
pub const EXPANDED_HEIGHT: i32 = 184;
/// Logical expanded island height while the page switcher is revealed.
pub const EXPANDED_PAGE_SWITCHER_HEIGHT: i32 = 202;
/// Horizontal width of each tangential top-edge ear flare.
pub const EAR_FLARE_WIDTH: i32 = 14;
/// Bottom corner radius in compact mode (logical px).
pub const COMPACT_CORNER_RADIUS: i32 = 19;
/// Bottom corner radius in expanded mode (logical px).
pub const EXPANDED_CORNER_RADIUS: i32 = 26;
/// Logical tucked meniscus center width when a maximized window covers the screen.
pub const TUCKED_WIDTH: i32 = 96;
/// Logical tucked meniscus height.
pub const TUCKED_HEIGHT: i32 = 8;
/// Bottom curve radius in tucked mode (logical px).
pub const TUCKED_CORNER_RADIUS: i32 = 8;
/// Horizontal width of each smooth S-curve wing in tucked mode (logical px).
pub const TUCKED_EAR_FLARE_WIDTH: i32 = 22;

/// Callback invoked when the primary display transitions between windowed and maximized/fullscreen.
pub type WorkspaceCallback = Box<dyn Fn(bool) + Send + Sync + 'static>;

/// Actions triggered by the native system tray icon and context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Open the desktop preferences window.
    Desktop,
    /// Show or hide the Dynamic Island overlay.
    ToggleVisibility,
    /// Toggle live synced lyrics on or off.
    ToggleLyrics,
    /// Enable or disable mirrored Windows notifications.
    ToggleNotifications,
    /// Show or hide notification message previews.
    ToggleNotificationPreview,
    /// Toggle Windows sign-in auto-start registration.
    ToggleStartup,
    /// Open the rotating logs directory in the OS file explorer.
    OpenLogs,
    /// Gracefully exit Fidra Island.
    Quit,
}

/// System clock and battery telemetry snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemStatus {
    /// Local wall-clock time formatted as `HH:mm`.
    pub time_str: String,
    /// Battery charge percentage (`0..=100`).
    pub battery_pct: u8,
    /// Whether AC power is connected.
    pub is_charging: bool,
}

/// Logical gap between the display edge and a detached island.
pub const FLOATING_GAP: i32 = 10;
/// Width of the clock-only status pill.
pub const CLOCK_WIDTH: i32 = 188;
static HUD: AtomicBool = AtomicBool::new(false);
/// Keep the compact status indicator accessible over maximized apps.
pub fn set_hud(active: bool) {
    HUD.store(active, Ordering::Relaxed);
    notify_hit_test_changed();
}
static FLOATING: AtomicBool = AtomicBool::new(false);
static DETAILED: AtomicBool = AtomicBool::new(false);

/// Synchronize detached and clock-only modes with native cursor routing.
pub fn set_layout(floating: bool, detailed: bool) {
    FLOATING.store(floating, Ordering::Relaxed);
    DETAILED.store(detailed, Ordering::Relaxed);
    notify_hit_test_changed();
}
static INTERACTION: AtomicBool = AtomicBool::new(false);
/// Allow keyboard activation while an inline editor is open.
pub fn set_interaction(active: bool) {
    INTERACTION.store(active, Ordering::Relaxed);
}
/// Whether the notch currently owns an interactive editor.
pub fn interaction_active() -> bool {
    INTERACTION.load(Ordering::Relaxed)
}
static IS_EXPANDED: AtomicBool = AtomicBool::new(false);
static IS_HOVERED: AtomicBool = AtomicBool::new(false);
static SHOW_LYRICS: AtomicBool = AtomicBool::new(false);
static LYRICS_ENABLED: AtomicBool = AtomicBool::new(false);
static NOTIFICATIONS_ENABLED: AtomicBool = AtomicBool::new(false);
static NOTIFICATION_PREVIEW: AtomicBool = AtomicBool::new(false);
static NOTIFICATION_ACTIVE: AtomicBool = AtomicBool::new(false);
static IS_WINDOW_MAXIMIZED: AtomicBool = AtomicBool::new(false);
static PRAYER_ALERT: AtomicBool = AtomicBool::new(false);
static IS_HIDDEN: AtomicBool = AtomicBool::new(false);
static LAUNCH_AT_STARTUP: AtomicBool = AtomicBool::new(false);
static CURRENT_LYRIC_WIDTH: AtomicI32 = AtomicI32::new(COMPACT_WIDTH);
static EXPANDED_PAGE: AtomicI32 = AtomicI32::new(0);
static MEDIA_SETTINGS_OPEN: AtomicBool = AtomicBool::new(false);
static CURRENT_ISLAND_WIDTH: AtomicI32 = AtomicI32::new(0);
static CURRENT_ISLAND_HEIGHT: AtomicI32 = AtomicI32::new(0);

/// Updates whether the island is currently expanded (used by hit-testing).
pub fn set_expanded(v: bool) {
    if IS_EXPANDED.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Synchronizes the full-width media settings view with Win32 hit-testing.
pub fn set_media_settings_open(v: bool) {
    if MEDIA_SETTINGS_OPEN.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Tracks the inner island's animated width for click-through hit-testing.
pub fn set_current_island_width(width: i32) {
    let width = width.clamp(1, WINDOW_WIDTH - EAR_FLARE_WIDTH * 2);
    if CURRENT_ISLAND_WIDTH.swap(width, Ordering::Relaxed) != width {
        notify_hit_test_changed();
    }
}

/// Tracks the animated bottom edge so the page switcher's new area receives pointer input.
pub fn set_current_island_height(height: i32) {
    let height = height.clamp(1, EXPANDED_PAGE_SWITCHER_HEIGHT);
    if CURRENT_ISLAND_HEIGHT.swap(height, Ordering::Relaxed) != height {
        notify_hit_test_changed();
    }
}

/// Updates whether the pointer is currently hovering the island.
pub fn set_hovered(v: bool) {
    if IS_HOVERED.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates whether compact mode is actively showing a synced lyric line.
pub fn set_show_lyrics(v: bool) {
    if SHOW_LYRICS.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates whether synced lyrics are enabled (used by hit-testing & tray menu checkmarks).
pub fn set_lyrics_enabled(v: bool) {
    if LYRICS_ENABLED.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates the tray's notification enabled checkmark.
pub fn set_notifications_enabled(v: bool) {
    NOTIFICATIONS_ENABLED.store(v, Ordering::Relaxed);
}

/// Updates the tray's message preview checkmark.
pub fn set_notification_preview(v: bool) {
    NOTIFICATION_PREVIEW.store(v, Ordering::Relaxed);
}

/// Updates transient notification geometry used by Win32 hit-testing.
pub fn set_notification_active(v: bool) {
    if NOTIFICATION_ACTIVE.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates whether a maximized or fullscreen window currently occupies the primary display.
pub fn set_window_maximized(v: bool) {
    if IS_WINDOW_MAXIMIZED.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates whether an imminent prayer alert is active (keeps compact poni visible).
pub fn set_prayer_alert(v: bool) {
    if PRAYER_ALERT.swap(v, Ordering::Relaxed) != v {
        notify_hit_test_changed();
    }
}

/// Updates whether the island overlay is currently hidden (used by tray menu labels).
pub fn set_hidden_state(v: bool) {
    IS_HIDDEN.store(v, Ordering::Relaxed);
}

/// Updates whether auto-start is enabled (used by tray menu checkmarks).
pub fn set_startup_state(v: bool) {
    LAUNCH_AT_STARTUP.store(v, Ordering::Relaxed);
}

/// Updates the dynamic compact lyric width in logical pixels.
pub fn set_current_lyric_width(w: i32) {
    if CURRENT_LYRIC_WIDTH.swap(w, Ordering::Relaxed) != w {
        notify_hit_test_changed();
    }
}

/// Updates the active expanded page (media, prayer, notifications, or Waktu).
pub fn set_expanded_page(page: i32) {
    if EXPANDED_PAGE.swap(page, Ordering::Relaxed) != page {
        notify_hit_test_changed();
    }
}

/// Returns the current hit-test state snapshot from shared atomics.
pub fn current_hit_test_state() -> HitTestState {
    HitTestState {
        floating: FLOATING.load(Ordering::Relaxed),
        detailed: DETAILED.load(Ordering::Relaxed),
        is_expanded: IS_EXPANDED.load(Ordering::Relaxed),
        is_hovered: IS_HOVERED.load(Ordering::Relaxed),
        show_lyrics: SHOW_LYRICS.load(Ordering::Relaxed),
        lyrics_enabled: LYRICS_ENABLED.load(Ordering::Relaxed),
        is_window_maximized: !HUD.load(Ordering::Relaxed)
            && IS_WINDOW_MAXIMIZED.load(Ordering::Relaxed),
        prayer_alert: PRAYER_ALERT.load(Ordering::Relaxed),
        notification_active: NOTIFICATION_ACTIVE.load(Ordering::Relaxed),
        current_lyric_width: CURRENT_LYRIC_WIDTH.load(Ordering::Relaxed),
        expanded_page: EXPANDED_PAGE.load(Ordering::Relaxed),
        media_settings_open: MEDIA_SETTINGS_OPEN.load(Ordering::Relaxed),
        current_island_width: CURRENT_ISLAND_WIDTH.load(Ordering::Relaxed),
        current_island_height: CURRENT_ISLAND_HEIGHT.load(Ordering::Relaxed),
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn tray_menu_flags() -> (bool, bool, bool, bool, bool) {
    (
        IS_HIDDEN.load(Ordering::Relaxed),
        LYRICS_ENABLED.load(Ordering::Relaxed),
        NOTIFICATIONS_ENABLED.load(Ordering::Relaxed),
        NOTIFICATION_PREVIEW.load(Ordering::Relaxed),
        LAUNCH_AT_STARTUP.load(Ordering::Relaxed),
    )
}

/// Builds an SVG arc path for the 16x16 circular battery progress ring (`pct` in `0.0..=1.0`).
pub fn get_battery_arc_path(pct: f32) -> String {
    let pct = pct.clamp(0.01, 1.0);
    if pct >= 0.999 {
        return "M 8 2 A 6 6 0 1 1 7.99 2 Z".to_string();
    }
    let angle = pct * 2.0 * std::f32::consts::PI;
    let x = 8.0 + 6.0 * angle.sin();
    let y = 8.0 - 6.0 * angle.cos();
    let large_arc = if pct > 0.5 { 1 } else { 0 };
    format!("M 8 2 A 6 6 0 {} 1 {:.2} {:.2}", large_arc, x, y)
}

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{
    indicators, notify_hit_test_changed, open_logs_dir, pick_file, pick_lrc_file,
    query_system_status, remove_tray_icon, set_launch_at_startup, set_overlay_visible,
    signal_timer_done, try_init_overlay, ui_animations_enabled, ComGuard,
};

#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(not(target_os = "windows"))]
pub use stub::{
    notify_hit_test_changed, open_logs_dir, pick_file, pick_lrc_file, query_system_status,
    remove_tray_icon, set_launch_at_startup, set_overlay_visible, signal_timer_done,
    try_init_overlay, ui_animations_enabled, ComGuard,
};

/// Convenience helper for opening the application's log directory.
pub fn open_log_folder(path: &Path) {
    open_logs_dir(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_arc_path_handles_full_and_partial_levels() {
        assert_eq!(get_battery_arc_path(1.0), "M 8 2 A 6 6 0 1 1 7.99 2 Z");
        assert_eq!(get_battery_arc_path(1.5), "M 8 2 A 6 6 0 1 1 7.99 2 Z");

        let half = get_battery_arc_path(0.5);
        assert!(half.starts_with("M 8 2 A 6 6 0 0 1 "));

        let three_quarter = get_battery_arc_path(0.75);
        assert!(three_quarter.starts_with("M 8 2 A 6 6 0 1 1 "));
    }
}

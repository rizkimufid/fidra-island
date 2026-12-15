//! Non-Windows platform stubs so Fidra Island remains compilable cross-platform.

use super::{SystemStatus, TrayAction};
use std::path::Path;
use std::sync::mpsc;

/// Reports that the local file picker is unavailable on this platform.
pub fn pick_file() -> std::io::Result<Option<std::path::PathBuf>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Pemilih berkas tersedia di Windows.",
    ))
}

/// Reports that the Windows LRC picker is unavailable on this platform.
pub fn pick_lrc_file() -> std::io::Result<Option<std::path::PathBuf>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Impor .lrc tersedia di Windows.",
    ))
}

/// No-op COM guard on non-Windows platforms.
pub struct ComGuard;

impl ComGuard {
    /// No-op initialization.
    pub fn init_mta() -> Self {
        Self
    }
}

/// Enables UI motion when no platform animation preference is available.
pub fn ui_animations_enabled() -> bool {
    true
}

/// No-op timer sound on non-Windows targets.
pub fn signal_timer_done() {}

/// Returns a static placeholder status on non-Windows targets.
pub fn query_system_status() -> SystemStatus {
    SystemStatus {
        time_str: "12:00".to_string(),
        battery_pct: 100,
        is_charging: false,
    }
}

/// Positions the window at `(0, 0)` on non-Windows targets.
fn position_overlay(window: &slint::Window) {
    window.set_position(slint::PhysicalPosition::new(0, 0));
}

/// No-op hit-test change notification on non-Windows targets.
pub fn notify_hit_test_changed() {}

/// No-op overlay visibility toggle on non-Windows targets.
pub fn set_overlay_visible(_visible: bool) {}

/// No-op startup registration on non-Windows targets.
pub fn set_launch_at_startup(_enabled: bool) -> Result<(), String> {
    Ok(())
}

/// No-op log folder opener on non-Windows targets.
pub fn open_logs_dir(_path: &Path) {}

/// Positions the window and completes no-op overlay initialization on non-Windows targets.
pub fn try_init_overlay(
    window: &slint::Window,
    _tray_tx: &mut Option<mpsc::Sender<TrayAction>>,
    _workspace_cb: &mut Option<super::WorkspaceCallback>,
) -> bool {
    position_overlay(window);
    true
}

/// No-op tray removal on non-Windows targets.
pub fn remove_tray_icon() {}

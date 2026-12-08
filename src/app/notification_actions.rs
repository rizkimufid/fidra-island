//! Tray actions for Windows notification preferences and permission requests.

use super::callbacks::persist_config;
use crate::{config::AppConfig, notifications, platform, MainWindow};
use slint::Weak;
use std::sync::{mpsc, Arc, Mutex};

pub(super) fn toggle_notifications(
    window: Weak<MainWindow>,
    cfg: Arc<Mutex<AppConfig>>,
    tx: mpsc::Sender<notifications::Command>,
) {
    let _ = window.upgrade_in_event_loop(move |_| {
        let enabled = cfg
            .lock()
            .map(|c| !c.notifications_enabled)
            .unwrap_or(false);
        persist_config(&cfg, |c| c.notifications_enabled = enabled);
        platform::set_notifications_enabled(enabled);
        if enabled {
            if !notifications::request_access(&tx) {
                persist_config(&cfg, |c| c.notifications_enabled = false);
                platform::set_notifications_enabled(false);
            }
        } else {
            let _ = tx.send(notifications::Command::Disable);
        }
    });
}

pub(super) fn toggle_preview(
    cfg: &Arc<Mutex<AppConfig>>,
    tx: &mpsc::Sender<notifications::Command>,
) {
    let enabled = cfg.lock().map(|c| !c.notification_preview).unwrap_or(false);
    persist_config(cfg, |c| c.notification_preview = enabled);
    platform::set_notification_preview(enabled);
    if !enabled {
        let _ = tx.send(notifications::Command::ClearHistory);
    }
}

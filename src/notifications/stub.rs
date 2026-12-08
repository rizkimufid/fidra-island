//! Portable no-op notification backend.

use crate::{config::AppConfig, MainWindow};
use slint::Weak;
use std::sync::{atomic::AtomicBool, mpsc, Arc, Mutex};

pub(crate) enum Command {
    Disable,
    ClearHistory,
}

pub(crate) fn start(
    _window: Weak<MainWindow>,
    _cfg: Arc<Mutex<AppConfig>>,
    _shutdown: Arc<AtomicBool>,
) -> mpsc::Sender<Command> {
    let (tx, _) = mpsc::channel();
    tx
}

pub(crate) fn request_access(_tx: &mpsc::Sender<Command>) -> bool {
    false
}

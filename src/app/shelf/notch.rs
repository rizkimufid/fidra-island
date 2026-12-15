//! Notch-accessible file references and opt-in clipboard history.
use crate::{config, logging, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

enum Action {
    Add(String),
    Pick,
    Remove(usize),
    Copy(String),
    Toggle,
    Clear,
    Stop,
}

fn publish(main: &slint::Weak<MainWindow>, files: &[String], clips: &[String]) {
    let files: Vec<slint::SharedString> = files.iter().map(|v| v.as_str().into()).collect();
    let clips: Vec<slint::SharedString> = clips.iter().map(|v| v.as_str().into()).collect();
    let _ = main.upgrade_in_event_loop(move |w| {
        let state = w.global::<crate::ShelfState>();
        state.set_files(ModelRc::new(VecModel::from(files)));
        state.set_clips(ModelRc::new(VecModel::from(clips)));
    });
}

fn message(main: &slint::Weak<MainWindow>, text: &'static str) {
    let _ = main
        .upgrade_in_event_loop(move |w| w.global::<crate::ShelfState>().set_message(text.into()));
}

fn complete(main: &slint::Weak<MainWindow>, added: bool, text: &'static str) {
    let _ = main.upgrade_in_event_loop(move |w| {
        let state = w.global::<crate::ShelfState>();
        state.set_busy(false);
        state.set_message(text.into());
        if added {
            state.set_add_saved(state.get_add_saved().wrapping_add(1));
        }
    });
}

fn unavailable(main: &slint::Weak<MainWindow>, error: impl std::fmt::Display) {
    logging::warn("shelf", format!("Cannot load file references: {error}"));
    let _ = main.upgrade_in_event_loop(|w| {
        let state = w.global::<crate::ShelfState>();
        state.set_ready(false);
        state.set_message("Gagal membaca rak. Periksa shelf.json lalu buka ulang Fidra.".into());
    });
}

fn wire(
    main: &MainWindow,
    tx: Sender<Action>,
    transfer: super::transfer::Session,
    stop_capture: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let state = main.global::<crate::ShelfState>();
    let weak = main.as_weak();
    let add = tx.clone();
    state.on_add_file(move |path| {
        let Some(main) = weak.upgrade() else {
            return false;
        };
        let state = main.global::<crate::ShelfState>();
        if state.get_busy() || !state.get_ready() {
            return false;
        }
        let value = path.trim().trim_matches('"');
        if value.is_empty() || value.len() > 4096 {
            return false;
        }
        if add.send(Action::Add(value.to_owned())).is_ok() {
            state.set_busy(true);
            true
        } else {
            false
        }
    });
    let weak = main.as_weak();
    let pick = tx.clone();
    state.on_pick_file(move || {
        let Some(main) = weak.upgrade() else { return };
        let state = main.global::<crate::ShelfState>();
        if !state.get_busy() && state.get_ready() && pick.send(Action::Pick).is_ok() {
            state.set_busy(true);
            state.set_message("Pilih berkas lokal…".into());
        }
    });
    let weak = main.as_weak();
    let remove = tx.clone();
    state.on_remove_file(move |index| {
        let Some(main) = weak.upgrade() else { return };
        let state = main.global::<crate::ShelfState>();
        if !state.get_busy() && remove.send(Action::Remove(index.max(0) as usize)).is_ok() {
            state.set_busy(true);
        }
    });
    let copy = tx.clone();
    state.on_copy_text(move |value| {
        let _ = copy.send(Action::Copy(value.to_string()));
    });
    let toggle = tx.clone();
    state.on_toggle_recording(move || {
        let _ = toggle.send(Action::Toggle);
    });
    state.on_clear_history(move || {
        let _ = tx.send(Action::Clear);
    });
    let weak = main.as_weak();
    let start_transfer = transfer.clone();
    state.on_toggle_transfer(move || start_transfer.toggle(weak.clone()));
    let decide = transfer.clone();
    state.on_answer_transfer(move |accept| decide.answer(accept));
    let stop_session = transfer.clone();
    let cancel_capture = stop_capture.clone();
    state.on_stop_tools(move || {
        stop_session.stop();
        cancel_capture();
    });
}

fn run(main: slint::Weak<MainWindow>, rx: Receiver<Action>, tx: Sender<Action>) {
    let path = config::config_path().with_file_name("shelf.json");
    let mut files: Vec<String> = match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(files) => files,
            Err(error) => {
                unavailable(&main, error);
                return;
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            unavailable(&main, error);
            return;
        }
    };
    let mut clips = Vec::new();
    let mut recording = false;
    let mut previous = super::sequence();
    let _ = main.upgrade_in_event_loop(|w| w.global::<crate::ShelfState>().set_ready(true));
    publish(&main, &files, &clips);

    loop {
        let command = if recording {
            rx.recv_timeout(Duration::from_millis(600))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let action = match command {
            Ok(action) => action,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let sequence = super::sequence();
                if sequence != previous {
                    previous = sequence;
                    if let Some(text) = super::clipboard(None)
                        .filter(|value| !value.trim().is_empty() && value.len() <= 32_768)
                    {
                        super::remember(&mut clips, text, 20);
                        publish(&main, &files, &clips);
                    }
                }
                continue;
            }
        };
        let status = match action {
            Action::Pick => match crate::platform::pick_file() {
                Ok(Some(path)) => {
                    if tx
                        .send(Action::Add(path.to_string_lossy().into_owned()))
                        .is_err()
                    {
                        complete(&main, false, "Layanan Rak berhenti.");
                    }
                    continue;
                }
                Ok(None) => {
                    complete(&main, false, "Pemilihan berkas dibatalkan.");
                    continue;
                }
                Err(error) => {
                    logging::warn("shelf", format!("File picker failed: {error}"));
                    complete(&main, false, "Pemilih berkas tidak tersedia.");
                    continue;
                }
            },
            Action::Add(value) => {
                let source = PathBuf::from(value);
                if !source.is_absolute()
                    || source.to_string_lossy().starts_with(r"\")
                    || !source.is_file()
                {
                    complete(&main, false, "Berkas lokal tidak ditemukan.");
                    continue;
                } else {
                    let mut updated = files.clone();
                    super::remember(&mut updated, source.to_string_lossy().into_owned(), 100);
                    match config::write_json(&path, &updated) {
                        Ok(()) => {
                            files = updated;
                            publish(&main, &files, &clips);
                            complete(&main, true, "Referensi berkas disimpan.");
                            continue;
                        }
                        Err(error) => {
                            logging::warn("shelf", format!("Cannot save file references: {error}"));
                            complete(&main, false, "Gagal menyimpan referensi berkas.");
                            continue;
                        }
                    }
                }
            }
            Action::Remove(index) => {
                if index >= files.len() {
                    complete(&main, false, "Referensi berkas sudah berubah.");
                    continue;
                }
                let mut updated = files.clone();
                updated.remove(index);
                match config::write_json(&path, &updated) {
                    Ok(()) => {
                        files = updated;
                        publish(&main, &files, &clips);
                        complete(&main, false, "Referensi berkas dilepas.");
                        continue;
                    }
                    Err(error) => {
                        logging::warn("shelf", format!("Cannot remove file reference: {error}"));
                        complete(&main, false, "Gagal memperbarui rak.");
                        continue;
                    }
                }
            }
            Action::Copy(text) => match super::clipboard(Some(text)) {
                Some(_) => "Disalin ke clipboard.",
                None => "Clipboard tidak tersedia.",
            },
            Action::Toggle => {
                recording = !recording;
                previous = super::sequence();
                let enabled = recording;
                let _ = main.upgrade_in_event_loop(move |w| {
                    w.global::<crate::ShelfState>().set_recording(enabled)
                });
                if recording {
                    "Riwayat clipboard aktif di memori."
                } else {
                    "Riwayat clipboard dimatikan."
                }
            }
            Action::Clear => {
                clips.clear();
                publish(&main, &files, &clips);
                "Riwayat clipboard dibersihkan."
            }
            Action::Stop => break,
        };
        message(&main, status);
    }
}

/// Owns a sleeping worker for notch shelf requests.
pub(in crate::app) struct NotchShelf {
    tx: Sender<Action>,
    worker: Option<thread::JoinHandle<()>>,
    _transfer: super::transfer::Session,
    stop_capture: std::sync::Arc<dyn Fn() + Send + Sync>,
}

impl NotchShelf {
    /// Adds a dropped file only while the notch is displaying its shelf page.
    pub(in crate::app) fn drop_file(&self, main: &MainWindow, path: PathBuf) {
        let state = main.global::<crate::ShelfState>();
        if main.get_expanded_page() != 7 || !state.get_ready() || state.get_busy() {
            return;
        }
        if self
            .tx
            .send(Action::Add(path.to_string_lossy().into_owned()))
            .is_ok()
        {
            state.set_busy(true);
            state.set_message("Menyimpan referensi berkas…".into());
        }
    }
}

impl Drop for NotchShelf {
    fn drop(&mut self) {
        self._transfer.stop();
        (self.stop_capture)();
        let _ = self.tx.send(Action::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn start(main: &MainWindow) -> NotchShelf {
    let (tx, rx) = mpsc::channel();
    let transfer = super::transfer::Session::default();
    let stop_capture = super::capture::wire(main, transfer.clone());
    wire(main, tx.clone(), transfer.clone(), stop_capture.clone());
    let weak = main.as_weak();
    let worker_tx = tx.clone();
    let worker = thread::spawn(move || run(weak, rx, worker_tx));
    NotchShelf {
        tx,
        worker: Some(worker),
        _transfer: transfer,
        stop_capture,
    }
}

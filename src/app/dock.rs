//! Optional Dock. Running-window discovery is demand driven and titles never reach disk.
#[cfg(target_os = "windows")]
mod native;

#[cfg(not(target_os = "windows"))]
mod native {
    use super::*;
    pub(super) fn position(_: &slint::Window, _: bool, _: bool) {}
    pub(super) fn activate(_: &Running) -> bool {
        false
    }
    pub(super) fn list() -> Vec<Running> {
        Vec::new()
    }
    pub(super) fn pick() -> Result<Option<PathBuf>, ()> {
        Err(())
    }
}

use crate::{config, logging, DockWindow, MainWindow};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    pins: Vec<PathBuf>,
    running: bool,
    zoom: bool,
    auto_hide: bool,
    large: bool,
    soft: bool,
    rounded: bool,
    tint: u8,
    top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            pins: vec![],
            running: true,
            zoom: true,
            auto_hide: false,
            large: false,
            soft: false,
            rounded: true,
            tint: 0,
            top: false,
        }
    }
}

#[derive(PartialEq)]
struct Running {
    title: String,
    handle: isize,
    pid: u32,
}

#[derive(Default)]
struct State {
    settings: Settings,
    running: Vec<Running>,
    scanning: bool,
    loaded: bool,
}

fn executable(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

impl State {
    fn render_settings(&self, window: &MainWindow, picking: bool, status: &str) {
        let ui = window.global::<crate::DockState>();
        let prefs = &self.settings;
        ui.set_pins(ModelRc::new(VecModel::from(
            prefs
                .pins
                .iter()
                .map(|p| {
                    SharedString::from(p.file_stem().unwrap_or_default().to_string_lossy().as_ref())
                })
                .collect::<Vec<_>>(),
        )));
        ui.set_enabled(prefs.enabled);
        ui.set_running(prefs.running);
        ui.set_zoom(prefs.zoom);
        ui.set_auto_hide(prefs.auto_hide);
        ui.set_large(prefs.large);
        ui.set_soft(prefs.soft);
        ui.set_rounded(prefs.rounded);
        ui.set_tint(i32::from(prefs.tint % 4));
        ui.set_top(prefs.top);
        ui.set_picking(picking);
        ui.set_status(status.into());
    }
    fn render(&self, window: &DockWindow) {
        let prefs = &self.settings;
        window.set_zoom(prefs.zoom);
        window.set_running(prefs.running);
        window.set_auto_hide(prefs.auto_hide && prefs.enabled);
        window.set_large(prefs.large);
        window.set_soft(prefs.soft);
        window.set_rounded(prefs.rounded);
        window.set_tint(i32::from(prefs.tint % 4));
        window.set_top(prefs.top);
        window.set_pinned(prefs.pins.len() as i32);
        let labels: Vec<SharedString> = prefs
            .pins
            .iter()
            .map(|p| {
                SharedString::from(p.file_stem().unwrap_or_default().to_string_lossy().as_ref())
            })
            .chain(self.running.iter().map(|item| item.title.as_str().into()))
            .collect();
        let initials: Vec<SharedString> = labels
            .iter()
            .map(|s| {
                s.chars()
                    .filter(|c| c.is_alphanumeric())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase()
                    .into()
            })
            .collect();
        window.set_initials(ModelRc::new(VecModel::from(initials)));
        window.set_titles(ModelRc::new(VecModel::from(labels)));
    }

    fn update(&mut self, action: &str, index: usize) -> bool {
        let prefs = &mut self.settings;
        let count = prefs.pins.len();
        match action {
            "enable" => prefs.enabled = true,
            "off" => {
                prefs.enabled = false;
                self.running.clear();
            }
            "running" => {
                prefs.running = !prefs.running;
                self.running.clear();
            }
            "zoom" => prefs.zoom = !prefs.zoom,
            "hide" => prefs.auto_hide = !prefs.auto_hide,
            "large" => prefs.large = !prefs.large,
            "soft" => prefs.soft = !prefs.soft,
            "rounded" => prefs.rounded = !prefs.rounded,
            "tint" => prefs.tint = (prefs.tint % 4 + 1) % 4,
            "top" => prefs.top = !prefs.top,
            "remove" if index < count => {
                prefs.pins.remove(index);
            }
            "left" if index > 0 && index < count => prefs.pins.swap(index, index - 1),
            "right" if index.saturating_add(1) < count => prefs.pins.swap(index, index + 1),
            _ => return false,
        }
        true
    }
}

fn path() -> PathBuf {
    config::config_path().with_file_name("dock.json")
}

type Shared = Arc<Mutex<State>>;

// The shared writer serializes snapshots and drains the queue at shutdown.
fn save(state: Shared) {
    let _ = config::enqueue(move || {
        let Ok(settings) = state.lock().map(|s| s.settings.clone()) else {
            return;
        };
        if let Err(e) = config::write_json(&path(), &settings) {
            logging::warn("dock", format!("Cannot save Dock preferences: {e}"));
        }
    });
}

fn refresh(window: &DockWindow, state: Shared) {
    {
        let Ok(mut s) = state.lock() else { return };
        if !s.settings.enabled || !s.settings.running || s.scanning {
            return;
        }
        s.scanning = true;
    }
    let weak = window.as_weak();
    thread::spawn(move || {
        let items = native::list();
        let _ = weak.upgrade_in_event_loop(move |w| {
            let Ok(mut s) = state.lock() else { return };
            s.scanning = false;
            if s.settings.enabled && s.settings.running && s.running != items {
                s.running = items;
                s.render(&w);
            }
        });
    });
}

fn add(window: &DockWindow, state: Shared, main: slint::Weak<MainWindow>) {
    if window.get_picking() {
        return;
    }
    window.set_picking(true);
    let weak = window.as_weak();
    thread::spawn(move || {
        let result = native::pick();
        let _ = weak.upgrade_in_event_loop(move |w| {
            w.set_picking(false);
            let Ok(mut s) = state.lock() else { return };
            if !s.loaded {
                w.set_status("Dock masih memuat pengaturan".into());
                if let Some(main) = main.upgrade() {
                    s.render_settings(&main, false, &w.get_status());
                }
                return;
            }
            match result {
                Ok(Some(file)) if executable(&file) && !s.settings.pins.contains(&file) => {
                    s.settings.pins.push(file);
                    s.render(&w);
                    save(state.clone());
                }
                Ok(Some(_)) => w.set_status("Pilih aplikasi .exe yang belum disematkan".into()),
                Err(_) => w.set_status("Pemilih berkas tidak tersedia".into()),
                Ok(None) => (),
            }
            if let Some(main) = main.upgrade() {
                s.render_settings(&main, w.get_picking(), &w.get_status());
            }
        });
    });
}

fn open(window: &DockWindow, state: Shared, index: usize) {
    let Ok(s) = state.lock() else { return };
    if let Some(path) = s.settings.pins.get(index).cloned() {
        let weak = window.as_weak();
        thread::spawn(move || {
            if !executable(&path) || std::process::Command::new(path).spawn().is_err() {
                let _ = weak
                    .upgrade_in_event_loop(|w| w.set_status("Aplikasi tidak dapat dibuka".into()));
            }
        });
    } else if let Some(item) = s.running.get(index - s.settings.pins.len()) {
        if !native::activate(item) {
            window.set_status("Jendela tidak tersedia".into());
        }
    }
}

pub(super) struct Dock {
    _owner: std::rc::Rc<DockWindow>,
}

pub(super) fn create(main: &MainWindow) -> Result<Dock, slint::PlatformError> {
    let window = DockWindow::new()?;
    let state = Shared::default();
    let weak = window.as_weak();
    window.on_reposition(move || {
        if let Some(w) = weak.upgrade() {
            native::position(w.window(), w.get_top(), w.get_folded());
        }
    });
    let weak = window.as_weak();
    let main_weak = main.as_weak();
    let state_for_page = state.clone();
    main.global::<crate::DockState>()
        .on_action(move |action, index| {
            let Some(w) = weak.upgrade() else { return };
            if action == "show" {
                let _ = w.show();
                w.set_folded(false);
                w.invoke_reposition();
                return;
            }
            w.invoke_action(action, index);
            if let (Some(main), Ok(s)) = (main_weak.upgrade(), state_for_page.lock()) {
                s.render_settings(&main, w.get_picking(), &w.get_status());
            }
        });
    let weak = window.as_weak();
    let main_weak = main.as_weak();
    let actions = state.clone();
    window.on_action(move |action, index| {
        let Some(w) = weak.upgrade() else { return };
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        if action != "refresh" {
            w.set_status("".into());
        }
        match action.as_str() {
            "refresh" => refresh(&w, actions.clone()),
            "open" => open(&w, actions.clone(), index),
            "add" => add(&w, actions.clone(), main_weak.clone()),
            cmd => {
                let Ok(mut s) = actions.lock() else { return };
                if !s.loaded {
                    s.settings.enabled = cmd == "enable";
                    return;
                }
                if !s.update(cmd, index) {
                    return;
                }
                s.render(&w);
                if let Some(main) = main_weak.upgrade() {
                    s.render_settings(&main, w.get_picking(), &w.get_status());
                }
                drop(s);
                save(actions.clone());
                if cmd == "off" {
                    let _ = w.hide();
                } else {
                    if cmd == "enable" {
                        let _ = w.show();
                    }
                    w.invoke_reposition();
                    if matches!(cmd, "enable" | "running") {
                        refresh(&w, actions.clone());
                    }
                }
            }
        }
    });
    let weak = window.as_weak();
    window.window().on_close_requested(move || {
        if let Some(w) = weak.upgrade() {
            w.invoke_action("off".into(), 0);
        }
        slint::CloseRequestResponse::HideWindow
    });
    let weak = window.as_weak();
    let main_weak = main.as_weak();
    thread::spawn(move || {
        let mut prefs = std::fs::read(path())
            .ok()
            .and_then(|data| serde_json::from_slice::<Settings>(&data).ok())
            .unwrap_or_default();
        prefs.pins.retain(|file| executable(file));
        let _ = weak.upgrade_in_event_loop(move |w| {
            let Ok(mut s) = state.lock() else { return };
            let requested = s.settings.enabled;
            prefs.enabled |= requested;
            s.settings = prefs;
            s.loaded = true;
            if let Some(main) = main_weak.upgrade() {
                s.render_settings(&main, w.get_picking(), &w.get_status());
            }
            if !s.settings.enabled {
                return;
            }
            s.render(&w);
            drop(s);
            if requested {
                save(state.clone());
            }
            if w.show().is_ok() {
                w.invoke_reposition();
                refresh(&w, state);
            }
        });
    });
    Ok(Dock {
        _owner: std::rc::Rc::new(window),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_order_and_disable_preserve_pins() {
        let mut state = State::default();
        assert!(!state.settings.enabled);
        state.settings.pins = vec!["a.exe".into(), "b.exe".into()];
        assert!(!state.update("left", 0));
        assert!(!state.update("right", 1));
        assert!(state.update("enable", 0));
        assert!(state.update("right", 0));
        assert!(state.update("remove", 1));
        assert!(state.update("off", 0));
        assert_eq!(state.settings.pins, vec![PathBuf::from("b.exe")]);
        assert!(!state.settings.enabled);
    }

    #[test]
    fn pins_require_absolute_executables() {
        assert!(!executable(Path::new("run.exe")));
        assert!(!executable(&std::env::temp_dir().join("run.cmd")));
        assert!(executable(&std::env::temp_dir().join("run.EXE")));
    }
}

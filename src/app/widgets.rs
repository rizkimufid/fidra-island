//! Optional, independently positioned widgets sharing existing Slint properties.
mod sources;

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
};

use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, PhysicalPosition, SharedString, Timer, VecModel, Weak};

use crate::{config, logging, DesktopWidget, MainWindow, WidgetState};

const NAMES: [&str; 11] = [
    "Jam", "Tanggal", "Baterai", "Musik", "Salat", "Timer", "Cuaca", "Galeri", "Catatan", "Tugas",
    "Minum",
];

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Options {
    enabled: bool,
    position: Option<(i32, i32)>,
    locked: bool,
    pinned: bool,
    large: bool,
    light: bool,
    fade: u8,
    source: String,
}

impl Options {
    fn opacity(&self) -> i32 {
        100 - i32::from(self.fade.min(3)) * 20
    }

    fn style(&self, view: &DesktopWidget) {
        view.set_strength(self.opacity());
        view.set_locked(self.locked);
        view.set_pinned(self.pinned);
        view.set_large(self.large);
        view.set_light(self.light);
    }
}

type Layout = [Options; NAMES.len()];

struct Widget {
    view: DesktopWidget,
    _refresh: Option<Timer>,
}

struct State {
    main: Weak<MainWindow>,
    layout: RefCell<Layout>,
    windows: RefCell<[Option<Widget>; NAMES.len()]>,
    pending: Arc<Mutex<Option<Layout>>>,
}

impl State {
    fn select(&self, main: &MainWindow, index: usize) {
        let layout = self.layout.borrow();
        let cfg = &layout[index];
        let ui = main.global::<WidgetState>();
        ui.set_active(ModelRc::new(VecModel::from(
            layout.iter().map(|c| c.enabled).collect::<Vec<_>>(),
        )));
        ui.set_selected(index as i32);
        ui.set_locked(cfg.locked);
        ui.set_pinned(cfg.pinned);
        ui.set_large(cfg.large);
        ui.set_light(cfg.light);
        ui.set_strength(cfg.opacity());
        ui.set_source(cfg.source.as_str().into());
        ui.set_status("".into());
    }

    // Coalesce layout updates while the serial writer drains previous changes.
    fn save(&self, main: &MainWindow) {
        let pending = self.pending.clone();
        let mut layout = self.layout.borrow().clone();
        if pending.lock().unwrap().replace(layout.clone()).is_some() {
            return;
        }
        let weak = main.as_weak();
        let _ = config::enqueue(move || loop {
            if let Err(e) = config::write_json(
                &config::config_path().with_file_name("widgets.json"),
                &layout,
            ) {
                logging::warn("widgets", e.to_string());
                let _ = weak.upgrade_in_event_loop(|w| {
                    w.global::<WidgetState>()
                        .set_status("Gagal menyimpan widget.".into())
                });
            }
            let mut slot = pending.lock().unwrap();
            match slot.as_ref() {
                Some(next) if next != &layout => layout = next.clone(),
                _ => {
                    *slot = None;
                    return;
                }
            }
        });
    }

    fn apply(self: &Rc<Self>, main: &MainWindow, i: usize) {
        if let Some(old) = self.windows.borrow_mut()[i].take() {
            let _ = old.view.hide();
        }
        let cfg = self.layout.borrow()[i].clone();
        if !cfg.enabled {
            return;
        }
        match self.open(i, &cfg) {
            Ok(widget) => self.windows.borrow_mut()[i] = Some(widget),
            Err(e) => {
                self.layout.borrow_mut()[i].enabled = false;
                self.select(main, i);
                main.global::<WidgetState>()
                    .set_status("Widget tidak dapat dibuka.".into());
                logging::warn("widgets", e.to_string());
            }
        }
    }

    fn open(self: &Rc<Self>, i: usize, cfg: &Options) -> Result<Widget, slint::PlatformError> {
        let view = DesktopWidget::new()?;
        view.set_heading(NAMES[i].into());
        cfg.style(&view);

        // Slint observes property reads within pure callbacks across windows. No
        // additional media, battery, clock, daily or countdown timers are needed.
        let main = self.main.clone();
        view.on_read_value(move || {
            let Some(main) = main.upgrade() else {
                return SharedString::default();
            };
            sources::value(i, &main)
        });

        let weak = view.as_weak();
        view.on_shift(move |dx, dy| {
            if let Some(w) = weak.upgrade() {
                let scale = w.window().scale_factor();
                let pos = w.window().position();
                w.window().set_position(PhysicalPosition::new(
                    pos.x.saturating_add((dx * scale).round() as i32),
                    pos.y.saturating_add((dy * scale).round() as i32),
                ));
            }
        });
        let weak = view.as_weak();
        let parent = self.main.clone();
        let state = Rc::downgrade(self);
        view.on_placed(move || {
            if let (Some(w), Some(main), Some(state)) =
                (weak.upgrade(), parent.upgrade(), state.upgrade())
            {
                let p = w.window().position();
                state.layout.borrow_mut()[i].position = Some((p.x, p.y));
                state.save(&main);
            }
        });
        let parent = self.main.clone();
        view.window().on_close_requested(move || {
            if let Some(main) = parent.upgrade() {
                main.global::<WidgetState>().invoke_toggle(i as i32);
            }
            slint::CloseRequestResponse::HideWindow
        });
        view.show()?;
        place(&view, i, cfg.position);
        let refresh = sources::start(&view, i, &cfg.source);
        Ok(Widget {
            view,
            _refresh: refresh,
        })
    }

    fn edit(self: &Rc<Self>, main: &MainWindow, action: &str) {
        let ui = main.global::<WidgetState>();
        let i = ui.get_selected().clamp(0, (NAMES.len() - 1) as i32) as usize;
        let mut layout = self.layout.borrow_mut();
        let cfg = &mut layout[i];
        match action {
            "lock" => cfg.locked = !cfg.locked,
            "pin" => cfg.pinned = !cfg.pinned,
            "size" => cfg.large = !cfg.large,
            "theme" => cfg.light = !cfg.light,
            "opacity" => cfg.fade = (cfg.fade.min(3) + 1) % 4,
            "reset" => cfg.position = None,
            "source" => {
                let source = ui.get_source();
                let input = source.trim().trim_matches('"');
                if i == 6 && !input.is_empty() && sources::coords(input).is_none() {
                    ui.set_status(
                        "Periksa lintang (-90 s.d. 90) dan bujur (-180 s.d. 180).".into(),
                    );
                    return;
                }
                cfg.source = input.to_string();
            }
            _ => return,
        }
        if let Some(widget) = self.windows.borrow()[i].as_ref() {
            cfg.style(&widget.view);
            if action == "reset" {
                place(&widget.view, i, None);
            }
        }
        drop(layout);
        self.select(main, i);
        if action == "source" {
            self.apply(main, i);
        }
        self.save(main);
    }
}

fn place(view: &DesktopWidget, i: usize, pos: Option<(i32, i32)>) {
    if let Some((x, y)) = pos {
        view.window().set_position(PhysicalPosition::new(x, y));
    } else {
        view.window().set_position(slint::LogicalPosition::new(
            24. + (i / 4) as f32 * 240.,
            64. + (i % 4) as f32 * 130.,
        ));
    }
}

/// Loads widget preferences off the UI thread and restores active desktop windows.
pub(super) fn create(main: &MainWindow) {
    let weak = main.as_weak();
    thread::spawn(move || {
        let layout: Layout = std::fs::read(config::config_path().with_file_name("widgets.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let _ = weak.upgrade_in_event_loop(move |main| {
            let state = Rc::new(State {
                main: main.as_weak(),
                layout: RefCell::new(layout),
                windows: RefCell::default(),
                pending: Arc::default(),
            });
            let ui = main.global::<WidgetState>();
            ui.set_names(ModelRc::new(VecModel::from(
                NAMES.map(SharedString::from).to_vec(),
            )));
            state.select(&main, 0);
            let weak = main.as_weak();
            let target = state.clone();
            ui.on_select(move |i| {
                if let Some(main) = weak.upgrade() {
                    target.select(&main, i.clamp(0, (NAMES.len() - 1) as i32) as usize);
                }
            });
            let weak = main.as_weak();
            let target = state.clone();
            ui.on_toggle(move |index| {
                if let (Some(main), Ok(i)) = (weak.upgrade(), usize::try_from(index)) {
                    if i >= NAMES.len() {
                        return;
                    }
                    let mut layout = target.layout.borrow_mut();
                    layout[i].enabled = !layout[i].enabled;
                    drop(layout);
                    target.select(&main, i);
                    target.apply(&main, i);
                    target.save(&main);
                }
            });
            let weak = main.as_weak();
            let target = state.clone();
            ui.on_edit(move |action| {
                if let Some(main) = weak.upgrade() {
                    target.edit(&main, action.as_str());
                }
            });
            for i in 0..NAMES.len() {
                state.apply(&main, i);
            }
            ui.set_ready(true);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_options_default_to_hidden_and_keep_negative_monitor_positions() {
        let mut layout = Layout::default();
        assert!(layout.iter().all(|cfg| !cfg.enabled));
        layout[1].position = Some((-800, 100));
        layout[1].enabled = true;
        layout[1].fade = 255;
        let restored: Layout =
            serde_json::from_str(&serde_json::to_string(&layout).unwrap()).unwrap();
        assert_eq!(restored[1].position, Some((-800, 100)));
        assert_eq!(restored[1].opacity(), 40);
        assert!(restored[1].enabled);
    }
}

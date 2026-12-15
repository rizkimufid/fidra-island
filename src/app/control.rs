//! Shared status bar and control center. Both observe the existing Slint model.
use crate::{config::AppConfig, ControlCenter, MainWindow, Preferences, StatusBar};
use slint::{ComponentHandle, SharedString};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
static OPEN: AtomicBool = AtomicBool::new(false);

pub(super) fn open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

fn read(main: slint::Weak<MainWindow>) -> impl Fn(i32) -> SharedString {
    move |i| {
        let Some(w) = main.upgrade() else {
            return SharedString::default();
        };
        match i {
            0 => w.get_current_time_str(),
            1 => w.get_track_title(),
            _ => format!("{:.0}%", w.get_battery_level().clamp(0., 1.) * 100.).into(),
        }
    }
}

pub(super) fn set_open(open: bool) {
    OPEN.store(open, Ordering::Relaxed);
}

pub(super) fn open_notch(main: &MainWindow) {
    main.set_expanded_page(8);
    main.set_menu_open(false);
    main.set_is_expanded(true);
    crate::platform::set_expanded_page(8);
    set_open(true);
}

fn place(bar: &StatusBar) -> Result<(), slint::PlatformError> {
    bar.show()?;
    bar.window()
        .set_position(slint::LogicalPosition::new(10., 6.));
    Ok(())
}

pub(super) fn create(
    main: &MainWindow,
    panel: &Preferences,
    cfg: Arc<Mutex<AppConfig>>,
    enabled: bool,
) -> Result<ControlCenter, slint::PlatformError> {
    let center = ControlCenter::new()?;
    let bar = StatusBar::new()?;
    bar.on_read(read(main.as_weak()));
    center.on_read(read(main.as_weak()));
    let weak = main.as_weak();
    bar.on_open(move || {
        if let Some(main) = weak.upgrade() {
            open_notch(&main);
        }
    });
    if enabled {
        place(&bar)?;
    }
    let active = slint::ModelRc::new(slint::VecModel::from(vec![enabled]));
    let flag = active.clone();
    use slint::Model;
    let w = main.as_weak();
    center.on_enabled(move |i| {
        w.upgrade().is_some_and(|m| match i {
            0 => m.get_is_playing(),
            1 => m.get_volume_muted(),
            2 => m.get_quiet_mode(),
            3 => m.get_floating(),
            _ => flag.row_data(0).unwrap_or(false),
        })
    });
    let w = main.as_weak();
    center.on_volume(move || w.upgrade().map_or(0., |w| w.get_volume_level()));
    let w = main.as_weak();
    center.on_change_volume(move |v| {
        if let Some(w) = w.upgrade() {
            w.invoke_set_volume(v.clamp(0., 1.));
        }
    });
    let w = main.as_weak();
    let p = panel.as_weak();
    center.on_action(move |id| {
        let (Some(w), Some(p)) = (w.upgrade(), p.upgrade()) else {
            return;
        };
        match id {
            0 => w.invoke_skip_previous(),
            1 => w.invoke_toggle_playback(),
            2 => w.invoke_skip_next(),
            3 => w.invoke_toggle_mute(),
            4 => p.invoke_toggle(1),
            5 => p.invoke_toggle(0),
            6 => {
                let next = !active.row_data(0).unwrap_or(false);
                let result = if next { place(&bar) } else { bar.hide() };
                if result.is_ok() {
                    active.set_row_data(0, next);
                    w.set_top_bar_enabled(next);
                    super::callbacks::persist_config(&cfg, |c| c.desktop.top_bar = next);
                }
            }
            _ => w.invoke_desktop(),
        }
    });
    center.window().on_close_requested(|| {
        OPEN.store(false, Ordering::Relaxed);
        slint::CloseRequestResponse::HideWindow
    });
    Ok(center)
}

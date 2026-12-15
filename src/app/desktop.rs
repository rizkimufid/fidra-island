//! Desktop preferences and opt-in system indicators.
use super::navigation::order;
use super::{callbacks::persist_config, state::apply_prayer_location_labels};
use crate::{
    config::{AppConfig, DesktopPrefs},
    platform, MainWindow, Preferences,
};
use slint::ComponentHandle;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

static HUD: AtomicBool = AtomicBool::new(false);
pub(super) fn hud_enabled() -> bool {
    HUD.load(Ordering::Relaxed)
}

pub(super) fn indicate(w: &MainWindow, text: String) {
    if !hud_enabled() || w.get_is_expanded() || w.get_notification_active() {
        return;
    }
    w.set_hud(text.clone().into());
    platform::set_hud(true);
    let weak = w.as_weak();
    slint::Timer::single_shot(Duration::from_millis(1800), move || {
        if let Some(w) = weak.upgrade() {
            if w.get_hud() == text.as_str() {
                w.set_hud(Default::default());
                platform::set_hud(false);
            }
        }
    });
}

fn apply(w: &MainWindow, p: &Preferences, c: &DesktopPrefs) {
    w.set_floating(c.floating);
    w.set_detailed(c.detailed);
    w.set_hide_ring(c.hide_ring);
    w.set_quiet_mode(c.quiet);
    w.set_carousel_motion_enabled(!c.reduce_motion && platform::ui_animations_enabled());
    platform::set_layout(c.floating, c.detailed);
    HUD.store(c.hud && !c.quiet, Ordering::Relaxed);
    if c.quiet {
        w.set_notification_active(false);
        platform::set_notification_active(false);
    }
    if !hud_enabled() {
        w.set_hud(Default::default());
        platform::set_hud(false);
    }
    p.set_options(slint::ModelRc::new(slint::VecModel::from(vec![
        c.floating,
        c.quiet,
        c.detailed,
        c.hide_ring,
        c.reduce_motion,
        c.hud,
    ])));
}

pub(super) fn create(
    w: &MainWindow,
    cfg: Arc<Mutex<AppConfig>>,
    initial: &AppConfig,
) -> Result<Preferences, slint::PlatformError> {
    let p = Preferences::new()?;
    apply(w, &p, &initial.desktop);
    pages(w, &p, &initial.desktop);
    if super::navigation::PageId::from_id(initial.desktop.last_page).is_some()
        && !initial
            .desktop
            .hidden_pages
            .contains(&initial.desktop.last_page)
    {
        w.set_expanded_page(initial.desktop.last_page);
        platform::set_expanded_page(initial.desktop.last_page);
    }
    let (weak, main, settings) = (p.as_weak(), w.as_weak(), cfg.clone());
    p.on_reorder(move |page, up| {
        if let (Some(p), Some(w)) = (weak.upgrade(), main.upgrade()) {
            persist_config(&settings, |cfg| {
                let c = &mut cfg.desktop;
                c.page_order = order(c);
                if up {
                    if let Some(i) = c.page_order.iter().position(|&id| id == page) {
                        c.page_order.swap(i, i.saturating_sub(1));
                    }
                } else if page != 0 {
                    if c.hidden_pages.contains(&page) {
                        c.hidden_pages.retain(|id| *id != page);
                    } else {
                        c.hidden_pages.push(page);
                    }
                }
                pages(&w, &p, c);
            });
        }
    });
    p.set_welcome(!initial.desktop.onboarded);
    p.set_times(initial.desktop.prayer_times.clone().into());
    p.set_sound(initial.desktop.adhan.clone().into());
    p.set_city(initial.location_name.clone().into());
    let city = p.as_weak();
    w.on_city_changed(move |label| {
        if let Some(p) = city.upgrade() {
            p.set_city(label);
        }
    });
    let (weak, main, settings) = (p.as_weak(), w.as_weak(), cfg.clone());
    p.on_toggle(move |index| {
        if let (Some(p), Some(w)) = (weak.upgrade(), main.upgrade()) {
            persist_config(&settings, |cfg| {
                let c = &mut cfg.desktop;
                let flag = match index {
                    0 => &mut c.floating,
                    1 => &mut c.quiet,
                    2 => &mut c.detailed,
                    3 => &mut c.hide_ring,
                    4 => &mut c.reduce_motion,
                    5 => &mut c.hud,
                    _ => return,
                };
                *flag = !*flag;
                apply(&w, &p, c);
            });
        }
    });
    let (weak, main, settings) = (p.as_weak(), w.as_weak(), cfg.clone());
    p.on_location(move |index| {
        let (name, lat, lon, zone) = match index {
            1 => ("Jakarta", -6.2088, 106.8456, 7.0),
            2 => ("Bandung", -6.9175, 107.6191, 7.0),
            3 => ("Padang", -0.9471, 100.4172, 7.0),
            4 => ("Surabaya", -7.2575, 112.7521, 7.0),
            5 => ("Makassar", -5.1477, 119.4327, 8.0),
            6 => ("Jayapura", -2.5337, 140.7181, 9.0),
            _ => return,
        };
        if let (Some(p), Some(w)) = (weak.upgrade(), main.upgrade()) {
            persist_config(&settings, |c| {
                c.location_name = name.into();
                c.latitude = lat;
                c.longitude = lon;
                c.timezone_offset = zone;
                c.desktop.manual_location = true;
                apply_prayer_location_labels(&w, c);
                p.set_city(name.into());
            });
        }
    });
    let (weak, settings) = (p.as_weak(), cfg.clone());
    p.on_schedule(move |times, sound| {
        let Some(p) = weak.upgrade() else { return };
        let times = times.trim();
        let sound = sound.trim();
        if !times.is_empty() && crate::prayer::parse_schedule(times).is_none() {
            p.set_feedback("Masukkan enam waktu HH:MM berurutan.".into());
            return;
        }
        if !sound.is_empty()
            && (!sound.to_ascii_lowercase().ends_with(".wav")
                || !std::path::Path::new(sound).is_absolute()
                || sound.starts_with(r"\\"))
        {
            p.set_feedback("Pilih jalur lokal lengkap ke audio WAV.".into());
            return;
        }
        persist_config(&settings, |c| {
            c.desktop.prayer_times = times.into();
            c.desktop.adhan = sound.into();
        });
        p.set_feedback("Perubahan tampil dalam 5 detik.".into());
    });
    let weak = p.as_weak();
    let finish = move || {
        if let Some(p) = weak.upgrade() {
            if p.get_welcome() {
                persist_config(&cfg, |c| c.desktop.onboarded = true);
                p.set_welcome(false);
            }
        }
    };
    let done = finish.clone();
    let weak = p.as_weak();
    p.on_finish(move || {
        done();
        if let Some(p) = weak.upgrade() {
            let _ = p.hide();
        }
    });
    p.window().on_close_requested(move || {
        finish();
        slint::CloseRequestResponse::HideWindow
    });
    Ok(p)
}

#[cfg(windows)]
#[derive(Default)]
pub(super) struct Indicators {
    last: Option<(bool, bool, u32, bool)>,
    sampled: Option<std::time::Instant>,
}
#[cfg(windows)]
impl Indicators {
    pub(super) fn refresh(&mut self, window: &slint::Weak<MainWindow>) {
        if !hud_enabled() {
            self.last = None;
            return;
        }
        if self
            .sampled
            .is_some_and(|t| t.elapsed() < Duration::from_millis(900))
        {
            return;
        }
        self.sampled = Some(std::time::Instant::now());
        let state = platform::indicators();
        let Some(old) = self.last.replace(state) else {
            return;
        };
        let label = if old.0 != state.0 {
            if state.0 {
                "Jaringan terhubung"
            } else {
                "Jaringan terputus"
            }
            .to_owned()
        } else if old.1 != state.1 {
            if state.1 {
                "Caps Lock aktif"
            } else {
                "Caps Lock nonaktif"
            }
            .to_owned()
        } else if old.2 != state.2 && state.2 <= 100 {
            format!("Kecerahan  {}%", state.2)
        } else if state.3 {
            "Perangkat berubah".into()
        } else {
            return;
        };
        let _ = window.upgrade_in_event_loop(move |w| indicate(&w, label));
    }
}

fn pages(w: &MainWindow, p: &Preferences, c: &DesktopPrefs) {
    let ids = order(c);
    let visible: Vec<i32> = ids
        .iter()
        .copied()
        .filter(|id| *id == 0 || !c.hidden_pages.contains(id))
        .collect();
    if !visible.contains(&w.get_expanded_page()) {
        w.set_expanded_page(0);
        platform::set_expanded_page(0);
    }
    let model = slint::ModelRc::new(slint::VecModel::from(visible));
    w.set_pages(model.clone());
    p.set_pages(model);
    p.set_order(slint::ModelRc::new(slint::VecModel::from(ids)));
}

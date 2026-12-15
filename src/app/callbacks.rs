//! UI callbacks and interaction wiring for Fidra Island.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{atomic::AtomicBool, mpsc, Arc, Mutex},
    time::Duration,
};

use slint::{ComponentHandle, Timer, TimerMode};

use crate::{
    app::state::spawn_location_lookup,
    config::{self, AppConfig},
    logging,
    lyrics::LyricContext,
    media::MediaCommand,
    platform, MainWindow,
};

/// Persists an updated configuration via atomic file write.
pub(crate) fn persist_config(
    shared_cfg: &Arc<Mutex<AppConfig>>,
    update: impl FnOnce(&mut AppConfig),
) {
    if let Ok(mut guard) = shared_cfg.lock() {
        update(&mut guard);
        if let Err(e) = config::save(&guard) {
            logging::warn("config", format!("Failed to save config: {e}"));
        }
    }
}

/// Connects Slint UI callbacks to media commands, configuration persistence, and platform states.
pub(crate) fn wire_ui_callbacks(
    window: &MainWindow,
    cmd_tx: mpsc::Sender<MediaCommand>,
    lyric_context_shared: Arc<Mutex<LyricContext>>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    locating_in_flight: Arc<AtomicBool>,
) {
    let tx_toggle = cmd_tx.clone();
    window.on_toggle_playback(move || {
        let _ = tx_toggle.send(MediaCommand::TogglePlayback);
    });

    let tx_next = cmd_tx.clone();
    window.on_skip_next(move || {
        let _ = tx_next.send(MediaCommand::Next);
    });

    let tx_prev = cmd_tx.clone();
    window.on_skip_previous(move || {
        let _ = tx_prev.send(MediaCommand::Previous);
    });

    let tx_source = cmd_tx.clone();
    window.on_select_media_source(move |id| {
        let _ = tx_source.send(MediaCommand::SelectSource(id));
    });

    let tx_volume = cmd_tx.clone();
    window.on_set_volume(move |value| {
        let _ = tx_volume.send(MediaCommand::SetVolume(value));
    });
    let tx_mute = cmd_tx.clone();
    window.on_toggle_mute(move || {
        let _ = tx_mute.send(MediaCommand::ToggleMute);
    });
    let tx_volume_panel = cmd_tx.clone();
    window.on_volume_panel_open(move |open| {
        platform::set_media_settings_open(open);
        let _ = tx_volume_panel.send(MediaCommand::SetVolumePanelOpen(open));
    });
    let control_window = window.as_weak();
    window.on_interaction_changed(move |active| {
        platform::set_interaction(active);
        let visible = control_window.upgrade().is_some_and(|w| {
            w.get_expanded_page() == 8 && w.get_is_expanded() && !w.get_menu_open() && !active
        });
        super::control::set_open(visible);
    });
    let control_window = window.as_weak();
    window.on_expansion_changed(move |expanded| {
        let visible = control_window
            .upgrade()
            .is_some_and(|w| expanded && w.get_expanded_page() == 8 && !w.get_menu_open());
        super::control::set_open(visible);
    });
    window.on_island_width_changed(platform::set_current_island_width);
    window.on_island_height_changed(platform::set_current_island_height);

    let tx_seek = cmd_tx.clone();
    window.on_seek(move |fraction| {
        let _ = tx_seek.send(MediaCommand::SeekFraction(fraction));
    });

    let tx_lyric_seek = cmd_tx.clone();
    window.on_seek_to_lyric(move |direction| {
        if let Ok(ctx) = lyric_context_shared.lock() {
            let target_time = match direction {
                -1 => ctx.prev_time,
                0 => ctx.curr_time,
                1 => ctx.next_time,
                _ => None,
            };
            if let Some(t) = target_time {
                let _ = tx_lyric_seek.send(MediaCommand::SeekSeconds(t));
            }
        }
    });

    let lyrics_window = window.as_weak();
    let tx_lyrics = cmd_tx;
    let lyrics_cfg = Arc::clone(&shared_cfg);
    window.on_toggle_lyrics(move || {
        if let Some(w) = lyrics_window.upgrade() {
            let enabled = !w.get_lyrics_enabled();
            w.set_lyrics_enabled(enabled);
            platform::set_lyrics_enabled(enabled);
            let _ = tx_lyrics.send(MediaCommand::SetLyricsEnabled(enabled));
            persist_config(&lyrics_cfg, |c| c.lyrics_enabled = enabled);
        }
    });

    let roman_window = window.as_weak();
    let roman_cfg = Arc::clone(&shared_cfg);
    window.on_toggle_romanize(move || {
        if let Some(w) = roman_window.upgrade() {
            let enabled = !w.get_romanize_enabled();
            w.set_romanize_enabled(enabled);
            persist_config(&roman_cfg, |c| c.romanize_enabled = enabled);
        }
    });

    let hover_window = window.as_weak();
    let collapse_timer = Rc::new(RefCell::new(None::<Timer>));

    let page_timer = Rc::clone(&collapse_timer);
    let page_cfg = shared_cfg.clone();
    let page_window = hover_window.clone();
    window.on_page_changed(move |page| {
        if super::navigation::PageId::from_id(page).is_none() {
            return;
        }
        persist_config(&page_cfg, |c| c.desktop.last_page = page);
        platform::set_expanded_page(page);
        let visible = page == 8
            && page_window
                .upgrade()
                .is_some_and(|window| window.get_is_expanded() && !window.get_menu_open());
        super::control::set_open(visible);
        // Active scroll interaction cancels any pending collapse timer.
        if let Some(timer) = page_timer.borrow_mut().take() {
            timer.stop();
        }
    });

    let pin_window = window.as_weak();
    let pin_cfg = Arc::clone(&shared_cfg);
    window.on_toggle_pinned(move || {
        if let Some(w) = pin_window.upgrade() {
            let is_pinned = !w.get_is_pinned();
            w.set_is_pinned(is_pinned);
            persist_config(&pin_cfg, |c| c.is_pinned = is_pinned);
        }
    });

    let reloc_window = window.as_weak();
    let reloc_cfg = shared_cfg;
    let reloc_flag = locating_in_flight;
    window.on_relocate_prayer(move || {
        spawn_location_lookup(
            reloc_window.clone(),
            Arc::clone(&reloc_cfg),
            Arc::clone(&reloc_flag),
            "manual relocate",
        );
    });

    let exp_window = window.as_weak();
    let exp_timer = Rc::clone(&collapse_timer);
    window.on_toggle_expanded(move || {
        if let Some(w) = exp_window.upgrade() {
            let next_state = !w.get_is_expanded();
            w.set_is_expanded(next_state);
            platform::set_expanded(next_state);

            if let Some(timer) = exp_timer.borrow_mut().take() {
                timer.stop();
            }
        }
    });

    let h_timer = Rc::clone(&collapse_timer);
    let h_window = hover_window;
    window.on_hover_changed(move |hovered| {
        platform::set_hovered(hovered);
        if let Some(w) = h_window.upgrade() {
            if hovered {
                if let Some(timer) = h_timer.borrow_mut().take() {
                    timer.stop();
                }
                if !w.get_is_expanded() {
                    w.set_is_expanded(true);
                    platform::set_expanded(true);
                }
            } else if w.get_is_expanded() && !w.get_is_pinned() {
                let timer_window = h_window.clone();
                let timer = Timer::default();
                timer.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(320),
                    move || {
                        if let Some(w) = timer_window.upgrade() {
                            if !w.get_is_pinned() {
                                w.set_is_expanded(false);
                                platform::set_expanded(false);
                            }
                        }
                    },
                );
                *h_timer.borrow_mut() = Some(timer);
            }
        }
    });
}

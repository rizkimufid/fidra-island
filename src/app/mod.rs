//! Main application wiring: Slint event loop, worker threads, persistent config,
//! zero-CPU idle timers, and system tray action handling.

mod callbacks;
mod control;
mod daily;
mod desktop;
mod dock;
mod lyrics_actions;
mod lyrics_worker;
mod media_worker;
mod navigation;
mod notification_actions;
mod shelf;
mod state;
mod timers;
mod widgets;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};

use slint::{
    winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor},
    ComponentHandle, Timer, TimerMode,
};

use crate::{
    app::{
        callbacks::{persist_config, wire_ui_callbacks},
        state::{
            apply_prayer_location_labels, spawn_location_lookup, update_system_status,
            SystemStatusCache,
        },
    },
    config, logging,
    lyrics::LyricContext,
    media::MediaCommand,
    notifications,
    platform::{self, TrayAction},
    MainWindow,
};

type EqSyncCallback = Rc<dyn Fn(bool)>;
thread_local! {
    static SYNC_EQ_CB: RefCell<Option<EqSyncCallback>> = const { RefCell::new(None) };
}

fn sync_equalizer(is_playing: bool) {
    SYNC_EQ_CB.with(|slot| {
        if let Some(callback) = slot.borrow().as_ref() {
            callback(is_playing);
        }
    });
}

/// Boots the Slint UI, spawns background workers, registers Win32 hit-test & tray,
/// and runs the main event loop until quit.
pub fn run() -> Result<(), slint::PlatformError> {
    logging::init();
    logging::info(
        "app",
        format!("Starting Fidra Island v{}", env!("CARGO_PKG_VERSION")),
    );

    let initial_cfg = config::load();
    let shared_cfg = Arc::new(Mutex::new(initial_cfg.clone()));

    let window = MainWindow::new()?;
    let page_catalog = window.global::<crate::PageCatalog>();
    page_catalog.on_index_of(|pages, id| {
        use slint::Model;
        pages.iter().position(|value| value == id).unwrap_or(0) as i32
    });
    page_catalog.on_contains(|pages, id| {
        use slint::Model;
        pages.iter().any(|value| value == id)
    });
    let _daily = daily::create(&window);
    widgets::create(&window);
    let _dock = dock::create(&window)?;
    let preferences = desktop::create(&window, shared_cfg.clone(), &initial_cfg)?;
    let center = control::create(
        &window,
        &preferences,
        shared_cfg.clone(),
        initial_cfg.desktop.top_bar,
    )?;
    window.set_top_bar_enabled(initial_cfg.desktop.top_bar);
    let control_actions = center.as_weak();
    window.on_control_action(move |id| {
        if let Some(center) = control_actions.upgrade() {
            center.invoke_action(id);
        }
    });
    let control_volume = center.as_weak();
    window.on_control_volume(move |value| {
        if let Some(center) = control_volume.upgrade() {
            center.invoke_change_volume(value.clamp(0.0, 1.0));
        }
    });
    let notch_shelf = shelf::start_notch(&window);
    let shelf_main = window.as_weak();
    window.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::DroppedFile(path) = event {
            if let Some(main) = shelf_main.upgrade() {
                notch_shelf.drop_file(&main, path.clone());
            }
        }
        EventResult::Propagate
    });
    let panel = preferences.as_weak();
    window.on_desktop(move || {
        if let Some(p) = panel.upgrade() {
            let _ = p.show();
        }
    });
    let shutdown = Arc::new(AtomicBool::new(false));

    // Apply persisted user preferences at startup.
    window.set_lyrics_enabled(initial_cfg.lyrics_enabled);
    window.set_lyrics_source(initial_cfg.lyrics_source.ui_index());
    window.set_is_pinned(initial_cfg.is_pinned);
    window.set_romanize_enabled(initial_cfg.romanize_enabled);
    window.set_prayer_enabled(initial_cfg.prayer_enabled);
    apply_prayer_location_labels(&window, &initial_cfg);
    platform::set_lyrics_enabled(initial_cfg.lyrics_enabled);
    platform::set_notifications_enabled(initial_cfg.notifications_enabled);
    platform::set_notification_preview(initial_cfg.notification_preview);
    platform::set_startup_state(initial_cfg.launch_at_startup);

    #[cfg(all(debug_assertions, feature = "ui-test-profile"))]
    {
        window.set_is_pinned(true);
        window.set_is_expanded(true);
        window.set_menu_open(true);
    }

    // Shared lyric context for instant interactive seek-to-lyric callbacks.
    let lyric_context_shared = Arc::new(Mutex::new(LyricContext::default()));

    let lyric_worker = lyrics_worker::start(Arc::clone(&shutdown));

    // Channel for dispatching commands from UI thread to background media worker.
    let (cmd_tx, cmd_rx) = mpsc::channel::<MediaCommand>();
    if initial_cfg.lyrics_enabled {
        let _ = cmd_tx.send(MediaCommand::SetLyricsEnabled(true));
    }

    // Live spectrum visualizer timer driving 4 animated bars (strictly stopped when paused).
    let eq_timer = Rc::new(Timer::default());
    let eq_running = Rc::new(Cell::new(false));
    let eq_tick = Rc::new(Cell::new(0.0f32));

    let worker_eq_timer_sync = window.as_weak();
    let eq_timer_for_ui = Rc::clone(&eq_timer);
    let eq_running_for_ui = Rc::clone(&eq_running);
    let eq_tick_for_ui = Rc::clone(&eq_tick);

    let sync_eq_state = Rc::new(move |is_playing: bool| {
        if is_playing && !eq_running_for_ui.get() {
            eq_running_for_ui.set(true);
            let eq_weak = worker_eq_timer_sync.clone();
            let tick = Rc::clone(&eq_tick_for_ui);
            eq_timer_for_ui.start(TimerMode::Repeated, Duration::from_millis(80), move || {
                if let Some(w) = eq_weak.upgrade() {
                    let t = tick.get() + 0.28;
                    tick.set(t);
                    let b1 =
                        3.2 + 5.0 * ((t * 1.6).sin().powi(2)) + 3.8 * ((t * 3.2).cos() * 0.5 + 0.5);
                    let b2 = 3.0
                        + 6.0 * ((t * 2.1 + 0.7).sin() * 0.5 + 0.5)
                        + 3.0 * ((t * 0.9).cos() * 0.5 + 0.5);
                    let b3 = 3.5
                        + 5.5 * ((t * 1.8 + 1.8).sin() * 0.5 + 0.5)
                        + 3.0 * ((t * 2.7).sin() * 0.5 + 0.5);
                    let b4 = 3.0
                        + 4.5 * ((t * 3.1 + 2.4).sin() * 0.5 + 0.5)
                        + 4.5 * ((t * 1.4).cos() * 0.5 + 0.5);

                    w.set_eq_bar1(b1.clamp(3.0, 12.0));
                    w.set_eq_bar2(b2.clamp(3.0, 12.0));
                    w.set_eq_bar3(b3.clamp(3.0, 12.0));
                    w.set_eq_bar4(b4.clamp(3.0, 12.0));
                }
            });
        } else if !is_playing && eq_running_for_ui.get() {
            eq_running_for_ui.set(false);
            eq_timer_for_ui.stop();
            if let Some(w) = worker_eq_timer_sync.upgrade() {
                w.set_eq_bar1(3.0);
                w.set_eq_bar2(3.0);
                w.set_eq_bar3(3.0);
                w.set_eq_bar4(3.0);
            }
        }
    });

    SYNC_EQ_CB.with(|slot| *slot.borrow_mut() = Some(sync_eq_state));

    media_worker::start(
        window.as_weak(),
        &initial_cfg,
        Arc::clone(&lyric_context_shared),
        Arc::clone(&shutdown),
        cmd_rx,
        lyric_worker,
    );

    lyrics_actions::wire(&window, cmd_tx.clone(), Arc::clone(&shared_cfg));
    timers::wire(&window);

    // Zero-CPU blocking tray action dispatcher thread.
    let (tray_tx, tray_rx) = mpsc::channel::<TrayAction>();
    let notification_tx = notifications::start(
        window.as_weak(),
        Arc::clone(&shared_cfg),
        Arc::clone(&shutdown),
    );
    let clear_notification_tx = notification_tx.clone();
    window.on_clear_notifications(move || {
        let _ = clear_notification_tx.send(notifications::Command::ClearHistory);
    });
    let tray_notification_tx = notification_tx.clone();
    let tray_window = window.as_weak();
    let tray_cmd_tx = cmd_tx.clone();
    let tray_cfg = Arc::clone(&shared_cfg);
    let tray_shutdown = Arc::clone(&shutdown);
    thread::spawn(move || {
        let mut is_hidden = false;
        while let Ok(action) = tray_rx.recv() {
            match action {
                TrayAction::Desktop => {
                    let _ = tray_window.upgrade_in_event_loop(|w| w.invoke_desktop());
                }
                TrayAction::ToggleVisibility => {
                    is_hidden = !is_hidden;
                    platform::set_hidden_state(is_hidden);
                    platform::set_overlay_visible(!is_hidden);
                }
                TrayAction::ToggleLyrics => {
                    let tx = tray_cmd_tx.clone();
                    let cfg_ref = Arc::clone(&tray_cfg);
                    let _ = tray_window.upgrade_in_event_loop(move |w| {
                        let enabled = !w.get_lyrics_enabled();
                        w.set_lyrics_enabled(enabled);
                        platform::set_lyrics_enabled(enabled);
                        let _ = tx.send(MediaCommand::SetLyricsEnabled(enabled));
                        persist_config(&cfg_ref, |c| c.lyrics_enabled = enabled);
                    });
                }
                TrayAction::ToggleNotifications => {
                    notification_actions::toggle_notifications(
                        tray_window.clone(),
                        Arc::clone(&tray_cfg),
                        tray_notification_tx.clone(),
                    );
                }
                TrayAction::ToggleNotificationPreview => {
                    notification_actions::toggle_preview(&tray_cfg, &tray_notification_tx);
                }
                TrayAction::ToggleStartup => {
                    let next_enabled = tray_cfg
                        .lock()
                        .map(|c| !c.launch_at_startup)
                        .unwrap_or(false);
                    match platform::set_launch_at_startup(next_enabled) {
                        Ok(()) => {
                            platform::set_startup_state(next_enabled);
                            persist_config(&tray_cfg, |c| c.launch_at_startup = next_enabled);
                            logging::info(
                                "app::startup",
                                format!("Launch at startup set to {next_enabled}"),
                            );
                        }
                        Err(e) => {
                            logging::error(
                                "app::startup",
                                format!("Failed to update startup registry: {e}"),
                            );
                        }
                    }
                }
                TrayAction::OpenLogs => {
                    platform::open_log_folder(&logging::log_dir());
                }
                TrayAction::Quit => {
                    logging::info("app", "Quit requested from system tray");
                    tray_shutdown.store(true, Ordering::Relaxed);
                    let _ = slint::quit_event_loop();
                    break;
                }
            }
        }
    });

    let locating_in_flight = Arc::new(AtomicBool::new(false));
    wire_ui_callbacks(
        &window,
        cmd_tx,
        lyric_context_shared,
        Arc::clone(&shared_cfg),
        Arc::clone(&locating_in_flight),
    );

    // One-shot startup geolocation fetch (non-blocking; no realtime polling).
    if initial_cfg.prayer_enabled && !initial_cfg.desktop.manual_location {
        spawn_location_lookup(
            window.as_weak(),
            Arc::clone(&shared_cfg),
            Arc::clone(&locating_in_flight),
            "startup",
        );
    }

    // Initial system status update & deduplicated 5-second refresh (minute clock + battery + offline prayer math).
    let sys_cache = Rc::new(RefCell::new(SystemStatusCache::default()));
    update_system_status(&window, &shared_cfg, &mut sys_cache.borrow_mut());
    let sys_window = window.as_weak();
    let sys_cache_timer = Rc::clone(&sys_cache);
    let sys_cfg = Arc::clone(&shared_cfg);
    let sys_timer = Timer::default();
    sys_timer.start(TimerMode::Repeated, Duration::from_secs(5), move || {
        if let Some(w) = sys_window.upgrade() {
            update_system_status(&w, &sys_cfg, &mut sys_cache_timer.borrow_mut());
        }
    });

    window.show()?;
    if !initial_cfg.desktop.onboarded {
        preferences.show()?;
    }
    if shared_cfg
        .lock()
        .map(|c| c.notifications_enabled)
        .unwrap_or(false)
        && !notifications::request_access(&notification_tx)
    {
        persist_config(&shared_cfg, |c| c.notifications_enabled = false);
        platform::set_notifications_enabled(false);
    }

    // Defer HWND subclassing, DPI centering, workspace hooks, and tray registration until
    // Slint's winit backend has materialized the real MainWindow HWND inside the event loop.
    let init_timer = Rc::new(Timer::default());
    let init_timer_stop = Rc::clone(&init_timer);
    let init_window = window.as_weak();
    let mut tray_tx_slot = Some(tray_tx);
    let ws_window = window.as_weak();
    let mut ws_cb_slot: Option<platform::WorkspaceCallback> = Some(Box::new(move |maximized| {
        platform::set_window_maximized(maximized);
        let _ = ws_window.upgrade_in_event_loop(move |w| {
            w.set_is_window_maximized(maximized);
        });
    }));
    init_timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if let Some(w) = init_window.upgrade() {
            if platform::try_init_overlay(w.window(), &mut tray_tx_slot, &mut ws_cb_slot) {
                init_timer_stop.stop();
            }
        } else {
            init_timer_stop.stop();
        }
    });

    let result = slint::run_event_loop();
    shutdown.store(true, Ordering::Relaxed);
    let _ = notification_tx.send(notifications::Command::Disable);
    platform::remove_tray_icon();
    config::flush();
    logging::info("app", "Fidra Island exited cleanly");
    result
}

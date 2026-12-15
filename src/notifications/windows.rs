//! WinRT UserNotificationListener bridge. All notification contents stay in memory.

use crate::{
    config::{self, AppConfig},
    logging, platform, MainWindow, NotificationRow,
};
use slint::Weak;
use std::{
    collections::{HashSet, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::TypedEventHandler,
    UI::Notifications::{
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds, UserNotification, UserNotificationChangedEventArgs,
        UserNotificationChangedKind,
    },
};

const DISPLAY_TIME: Duration = Duration::from_secs(4);
const MAX_QUEUE: usize = 5;
const MAX_HISTORY: usize = 30;
const POLL_INTERVAL: Duration = Duration::from_millis(1500);

/// Commands sent to the listener worker. The access operation is created on the UI thread.
pub(crate) enum Command {
    Activate(
        UserNotificationListener,
        Box<dyn FnOnce() -> windows::core::Result<UserNotificationListenerAccessStatus> + Send>,
    ),
    Disable,
    ClearHistory,
    Added(u32),
}

/// Requests listener access from the Slint UI thread, as required by Windows.
pub(crate) fn request_access(tx: &mpsc::Sender<Command>) -> bool {
    match UserNotificationListener::Current().and_then(|listener| {
        let status = listener.GetAccessStatus()?;
        let resolve: Box<
            dyn FnOnce() -> windows::core::Result<UserNotificationListenerAccessStatus> + Send,
        > = if status == UserNotificationListenerAccessStatus::Unspecified {
            let operation = listener.RequestAccessAsync()?;
            Box::new(move || operation.get())
        } else {
            Box::new(move || Ok(status))
        };
        Ok((listener, resolve))
    }) {
        Ok((listener, resolve)) => tx.send(Command::Activate(listener, resolve)).is_ok(),
        Err(err) => {
            logging::warn("notifications", format!("Listener unavailable: {err}"));
            false
        }
    }
}

/// Starts the blocking listener worker and its bounded, transient display queue.
pub(crate) fn start(
    window: Weak<MainWindow>,
    cfg: Arc<Mutex<AppConfig>>,
    shutdown: Arc<AtomicBool>,
) -> mpsc::Sender<Command> {
    let (tx, rx) = mpsc::channel();
    let worker_tx = tx.clone();
    thread::spawn(move || {
        let _com = platform::ComGuard::init_mta();
        let mut listener: Option<(UserNotificationListener, Option<i64>)> = None;
        let mut seen = HashSet::new();
        let mut baseline_ready = false;
        let mut next_poll: Option<Instant> = None;
        let mut queue = VecDeque::new();
        let mut history = VecDeque::new();
        let mut expiry: Option<Instant> = None;
        while !shutdown.load(Ordering::Relaxed) {
            let next_due = expiry.into_iter().chain(next_poll).min();
            let next = if let Some(until) = next_due {
                rx.recv_timeout(until.saturating_duration_since(Instant::now()))
            } else {
                rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            };
            match next {
                Ok(Command::Activate(candidate, operation)) => {
                    if let Some((old, Some(token))) = listener.take() {
                        let _ = old.RemoveNotificationChanged(token);
                    }
                    seen.clear();
                    baseline_ready = false;
                    next_poll = None;
                    match operation() {
                        Ok(UserNotificationListenerAccessStatus::Allowed) => {
                            let sender = worker_tx.clone();
                            let handler = TypedEventHandler::<
                                UserNotificationListener,
                                UserNotificationChangedEventArgs,
                            >::new(move |_, args| {
                                if let Some(args) = args.as_ref() {
                                    if args.ChangeKind()? == UserNotificationChangedKind::Added {
                                        let _ =
                                            sender.send(Command::Added(args.UserNotificationId()?));
                                    }
                                }
                                Ok(())
                            });
                            match candidate.NotificationChanged(&handler) {
                                Ok(token) => {
                                    listener = Some((candidate, Some(token)));
                                    logging::info("notifications", "Windows listener enabled");
                                }
                                Err(err) => {
                                    logging::warn("notifications", format!("Event subscription unavailable; using snapshot polling: {err}"));
                                    listener = Some((candidate, None));
                                    next_poll = Some(Instant::now());
                                }
                            }
                        }
                        Ok(_) => {
                            logging::warn("notifications", "Windows notification access denied");
                            platform::set_notifications_enabled(false);
                            if let Ok(mut c) = cfg.lock() {
                                c.notifications_enabled = false;
                                let _ = config::save(&c);
                            }
                        }
                        Err(err) => {
                            logging::warn("notifications", format!("Access request failed: {err}"))
                        }
                    }
                }
                Ok(Command::Disable) => {
                    if let Some((old, Some(token))) = listener.take() {
                        let _ = old.RemoveNotificationChanged(token);
                    }
                    queue.clear();
                    history.clear();
                    expiry = None;
                    seen.clear();
                    baseline_ready = false;
                    next_poll = None;
                    let _ = window.upgrade_in_event_loop(|w| {
                        w.set_notification_active(false);
                        w.set_notification_count(0);
                        w.set_notification_rows(slint::ModelRc::new(slint::VecModel::from(Vec::<
                            NotificationRow,
                        >::new(
                        ))));
                        platform::set_notification_active(false);
                    });
                }
                Ok(Command::ClearHistory) => {
                    history.clear();
                    queue.clear();
                    expiry = None;
                    let _ = window.upgrade_in_event_loop(|w| {
                        w.set_notification_active(false);
                        w.set_notification_count(0);
                        w.set_notification_rows(slint::ModelRc::new(slint::VecModel::from(Vec::<
                            NotificationRow,
                        >::new(
                        ))));
                        platform::set_notification_active(false);
                    });
                }
                Ok(Command::Added(id)) => {
                    if let Some((source, _)) = &listener {
                        if let Ok(note) = source.GetNotification(id) {
                            if let Some(item) = enqueue(&note, &mut seen, &mut queue, &cfg) {
                                add_history(item, &mut history, &window);
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if next_poll.is_some_and(|until| Instant::now() >= until) {
                next_poll = Some(Instant::now() + POLL_INTERVAL);
                if let Some((source, None)) = &listener {
                    match source
                        .GetNotificationsAsync(NotificationKinds::Toast)
                        .and_then(|op| op.get())
                    {
                        Ok(items) => {
                            let mut current = HashSet::new();
                            if let Ok(count) = items.Size() {
                                for index in 0..count {
                                    if let Ok(note) = items.GetAt(index) {
                                        if let Ok(id) = note.Id() {
                                            current.insert(id);
                                            if baseline_ready && !seen.contains(&id) {
                                                if let Some(item) =
                                                    enqueue(&note, &mut seen, &mut queue, &cfg)
                                                {
                                                    add_history(item, &mut history, &window);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            seen = current;
                            baseline_ready = true;
                        }
                        Err(err) => {
                            logging::warn("notifications", format!("Snapshot read failed: {err}"))
                        }
                    }
                }
            }
            if expiry.is_some_and(|until| Instant::now() >= until) {
                expiry = None;
                let _ = window.upgrade_in_event_loop(|w| {
                    w.set_notification_active(false);
                    platform::set_notification_active(false);
                });
            }
            if expiry.is_none() {
                if let Some((app, message)) = queue.pop_front() {
                    expiry = Some(Instant::now() + DISPLAY_TIME);
                    let _ = window.upgrade_in_event_loop(move |w| {
                        if w.get_quiet_mode() {
                            return;
                        }
                        w.set_notification_app(app.into());
                        w.set_notification_message(message.into());
                        w.set_notification_active(true);
                        platform::set_notification_active(true);
                    });
                }
            }
        }
        if let Some((old, Some(token))) = listener {
            let _ = old.RemoveNotificationChanged(token);
        }
    });
    tx
}

fn enqueue(
    note: &UserNotification,
    seen: &mut HashSet<u32>,
    queue: &mut VecDeque<(String, String)>,
    cfg: &Arc<Mutex<AppConfig>>,
) -> Option<(String, String)> {
    let Ok(id) = note.Id() else { return None };
    if !seen.insert(id) {
        return None;
    }
    if seen.len() > 1024 {
        seen.clear();
        seen.insert(id);
    }
    let Ok(settings) = cfg.lock() else {
        return None;
    };
    if !settings.notifications_enabled {
        return None;
    }
    let preview = settings.notification_preview;
    drop(settings);
    if queue.len() >= MAX_QUEUE {
        queue.pop_front();
    }
    let item = extract(note, preview);
    queue.push_back(item.clone());
    Some(item)
}

fn add_history(
    item: (String, String),
    history: &mut VecDeque<(String, String)>,
    window: &Weak<MainWindow>,
) {
    history.push_front(item);
    if history.len() > MAX_HISTORY {
        history.pop_back();
    }
    let rows: Vec<NotificationRow> = history
        .iter()
        .map(|(app, message)| NotificationRow {
            app: app.clone().into(),
            message: message.clone().into(),
        })
        .collect();
    let count = rows.len() as i32;
    let _ = window.upgrade_in_event_loop(move |w| {
        w.set_notification_count(count);
        w.set_notification_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
    });
}

fn extract(note: &windows::UI::Notifications::UserNotification, preview: bool) -> (String, String) {
    let app = note
        .AppInfo()
        .ok()
        .and_then(|a| a.DisplayInfo().ok())
        .and_then(|d| d.DisplayName().ok())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Aplikasi Windows".to_owned());
    if !preview {
        return (app, "Notifikasi baru".to_owned());
    }
    let text = note
        .Notification()
        .ok()
        .and_then(|n| n.Visual().ok())
        .and_then(|v| v.Bindings().ok())
        .and_then(|b| b.GetAt(0).ok())
        .and_then(|b| b.GetTextElements().ok())
        .and_then(|lines| {
            lines
                .GetAt(if lines.Size().ok().unwrap_or(0) > 1 {
                    1
                } else {
                    0
                })
                .ok()
        })
        .and_then(|line| line.Text().ok())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Notifikasi baru".to_owned());
    (app, text.chars().take(100).collect())
}

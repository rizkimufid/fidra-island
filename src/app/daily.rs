//! Daily agenda, notes and hydration. One worker owns the file and processes
//! commands in order, sleeping between edits, reminders and date changes.

use crate::{config, logging, platform, MainWindow};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

mod agenda;

const HOUR: Duration = Duration::from_secs(3600);

#[derive(Clone, Default, Serialize, Deserialize)]
struct Task {
    id: i32,
    title: String,
    date: String,
    done: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Journal {
    last_id: i32,
    tasks: Vec<Task>,
    notes: String,
    drinks: BTreeMap<String, Vec<i32>>,
    goal: i32,
    remind: bool,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            last_id: 0,
            tasks: Vec::new(),
            notes: String::new(),
            drinks: BTreeMap::new(),
            goal: 2000,
            remind: false,
        }
    }
}

enum Action {
    AgendaAdd(String, String),
    AgendaTask(i32, bool),
    Note(String),
    Drink(i32),
    Goal(i32),
    Reminder,
    Stop,
}

pub(super) fn total(drinks: &[i32]) -> i32 {
    drinks.iter().copied().fold(0, i32::saturating_add)
}

impl Journal {
    fn amount(&self, date: &str) -> i32 {
        self.drinks.get(date).map_or(0, |v| total(v))
    }

    fn apply(&mut self, action: Action, today: &str) {
        match action {
            Action::AgendaAdd(title, date) => {
                self.last_id = self.last_id.wrapping_add(1);
                self.tasks.push(Task {
                    id: self.last_id,
                    title,
                    date: if date.is_empty() {
                        today.to_owned()
                    } else {
                        date
                    },
                    done: false,
                });
            }
            Action::AgendaTask(id, true) => self.tasks.retain(|t| t.id != id),
            Action::AgendaTask(id, false) => {
                if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
                    task.done = !task.done;
                }
            }
            Action::Note(text) => self.notes = text,
            Action::Drink(ml) => {
                let entries = self.drinks.entry(today.to_owned()).or_default();
                if ml == 0 {
                    entries.pop();
                } else {
                    entries.push(ml);
                }
                if entries.is_empty() {
                    self.drinks.remove(today);
                }
            }
            Action::Goal(ml) => self.goal = ml.clamp(250, 10_000),
            Action::Reminder => self.remind = !self.remind,
            Action::Stop => {}
        }
        self.tasks
            .sort_by(|a, b| (a.done, &a.date).cmp(&(b.done, &b.date)));
    }
}

#[cfg(target_os = "windows")]
fn local_day() -> (String, Duration) {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let elapsed = u64::from(t.wHour) * 3600 + u64::from(t.wMinute) * 60 + u64::from(t.wSecond);
    (
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
        Duration::from_secs(86400 - elapsed),
    )
}

#[cfg(not(target_os = "windows"))]
fn local_day() -> (String, Duration) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    (
        format!("UTC day {}", now / 86400),
        Duration::from_secs(86400 - now % 86400),
    )
}

fn run(main: slint::Weak<MainWindow>, rx: mpsc::Receiver<Action>) {
    let path = config::config_path().with_file_name("daily.json");
    let journal = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<Journal>(&bytes).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Journal::default()),
        Err(_) => None,
    };
    let Some(mut data) = journal else {
        let _ = main.upgrade_in_event_loop(|w| {
            w.set_agenda_ready(false);
            w.set_agenda_status(
                "Gagal membaca agenda. Periksa daily.json lalu buka ulang Fidra.".into(),
            );
        });
        return;
    };
    let mut next = Instant::now() + HOUR;
    let mut status = "";
    loop {
        let (day, midnight) = local_day();
        let remind = data.remind && data.amount(&day) < data.goal;
        let wait = if remind {
            midnight.min(next.saturating_duration_since(Instant::now()))
        } else {
            midnight
        };
        agenda::publish(&main, &data, &day, status);
        match rx.recv_timeout(wait) {
            Ok(Action::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(action) => {
                let mut updated = data.clone();
                let reset = matches!(
                    action,
                    Action::Drink(_) | Action::Reminder | Action::Goal(_)
                );
                let added = matches!(action, Action::AgendaAdd(_, _));
                let agenda_action = added || matches!(action, Action::AgendaTask(_, _));
                let daily_action = matches!(
                    action,
                    Action::Note(_) | Action::Drink(_) | Action::Goal(_) | Action::Reminder
                );
                updated.apply(action, &local_day().0);
                match config::write_json(&path, &updated) {
                    Ok(()) => {
                        data = updated;
                        status = "Tersimpan";
                        if agenda_action || daily_action {
                            agenda::complete(&main, added, true);
                        }
                        if reset {
                            next = Instant::now() + HOUR;
                        }
                    }
                    Err(error) => {
                        logging::warn("daily", format!("Failed to save journal: {error}"));
                        status = "Perubahan gagal disimpan. Coba lagi.";
                        if agenda_action || daily_action {
                            agenda::complete(&main, added, false);
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if day != local_day().0 {
                    status = "";
                    next = Instant::now() + HOUR;
                } else if remind && Instant::now() >= next {
                    next = Instant::now() + HOUR;
                    status = "Saatnya minum air";
                    let _ = main.upgrade_in_event_loop(|w| {
                        if !w.get_quiet_mode() {
                            platform::signal_timer_done();
                        }
                    });
                }
            }
        }
    }
}

/// Owns the single local journal worker and drains pending edits on exit.
pub(super) struct Daily {
    tx: Sender<Action>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Daily {
    fn drop(&mut self) {
        let _ = self.tx.send(Action::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Starts the daily worker that supplies notch pages and desktop widgets.
pub(super) fn create(main: &MainWindow) -> Daily {
    let (tx, rx) = mpsc::channel();
    let parent = main.as_weak();
    let worker = thread::spawn(move || run(parent, rx));
    agenda::wire(main, tx.clone());
    Daily {
        tx,
        worker: Some(worker),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agenda_is_sorted_and_actions_target_stable_rows() {
        let mut data = Journal::default();
        data.apply(Action::AgendaAdd("B".into(), "2027-01-01".into()), "");
        data.apply(Action::AgendaAdd("A".into(), "2026-12-31".into()), "");
        assert_eq!(data.tasks[0].title, "A");
        data.apply(Action::AgendaTask(2, false), "");
        assert_eq!(data.tasks[0].title, "B");
        data.apply(Action::AgendaTask(1, true), "");
        assert_eq!(data.tasks.len(), 1);
        assert!(data.tasks[0].done);
    }

    #[test]
    fn hydration_undo_keeps_previous_days_and_survives_restart() {
        let mut data = Journal::default();
        data.apply(Action::Drink(250), "2026-12-31");
        data.apply(Action::Drink(150), "2027-01-01");
        data.apply(Action::Drink(0), "2027-01-01");
        data.apply(Action::Goal(0), "");
        data.apply(Action::Note("Plan".into()), "");
        data.apply(Action::Reminder, "");
        let restored: Journal =
            serde_json::from_str(&serde_json::to_string(&data).unwrap()).unwrap();
        assert_eq!(restored.amount("2026-12-31"), 250);
        assert_eq!(restored.amount("2027-01-01"), 0);
        assert_eq!(restored.goal, 250);
        assert_eq!(restored.notes, "Plan");
        assert!(restored.remind);
    }
}

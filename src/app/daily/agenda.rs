//! Notch agenda commands and snapshots, independent of the legacy daily window.
use super::{Action, Journal};
use crate::{DailyDrink, DailyTask, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::mpsc::Sender;

pub(super) fn publish(main: &slint::Weak<MainWindow>, journal: &Journal, day: &str, status: &str) {
    let tasks: Vec<_> = journal
        .tasks
        .iter()
        .map(|t| DailyTask {
            id: t.id,
            title: t.title.clone().into(),
            date: t.date.clone().into(),
            done: t.done,
        })
        .collect();
    let history: Vec<_> = journal
        .drinks
        .iter()
        .rev()
        .map(|(date, amounts)| DailyDrink {
            date: date.clone().into(),
            total: super::total(amounts),
        })
        .collect();
    let (notes, water_total, water_goal, reminder) = (
        journal.notes.clone(),
        journal.amount(day),
        journal.goal,
        journal.remind,
    );
    let task_summary = journal
        .tasks
        .iter()
        .filter(|task| !task.done)
        .take(3)
        .map(|task| task.title.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let (day, status) = (day.to_owned(), status.to_owned());
    let _ = main.upgrade_in_event_loop(move |w| {
        w.set_agenda_tasks(ModelRc::new(VecModel::from(tasks)));
        w.set_agenda_today(day.into());
        w.set_agenda_status(status.into());
        w.set_agenda_ready(true);
        w.set_daily_notes(notes.into());
        w.set_daily_task_summary(task_summary.into());
        w.set_daily_water_total(water_total);
        w.set_daily_water_goal(water_goal);
        w.set_daily_reminder(reminder);
        w.set_daily_water_history(ModelRc::new(VecModel::from(history)));
    });
}

pub(super) fn complete(main: &slint::Weak<MainWindow>, added: bool, success: bool) {
    let _ = main.upgrade_in_event_loop(move |w| {
        w.set_agenda_busy(false);
        if added && success {
            w.set_agenda_saved(w.get_agenda_saved().wrapping_add(1));
        }
    });
}

pub(super) fn wire(main: &MainWindow, tx: Sender<Action>) {
    let weak = main.as_weak();
    let add = tx.clone();
    main.on_agenda_add(move |title, date| {
        let Some(w) = weak.upgrade() else {
            return false;
        };
        if !w.get_agenda_ready() || w.get_agenda_busy() {
            return false;
        }
        let (title, date) = (title.trim(), date.trim());
        if title.is_empty() || title.chars().count() > 240 {
            w.set_agenda_status("Isi judul tugas hingga 240 karakter.".into());
            return false;
        }
        if !date.is_empty() && !valid_date(date) {
            w.set_agenda_status("Tanggal harus valid dalam format YYYY-MM-DD.".into());
            return false;
        }
        if add
            .send(Action::AgendaAdd(title.to_owned(), date.to_owned()))
            .is_err()
        {
            w.set_agenda_ready(false);
            w.set_agenda_status("Layanan agenda berhenti. Buka ulang Fidra.".into());
            return false;
        }
        w.set_agenda_busy(true);
        w.set_agenda_status("Menyimpan...".into());
        true
    });
    let weak = main.as_weak();
    let task = tx.clone();
    main.on_agenda_change(move |id, remove| {
        let Some(w) = weak.upgrade() else { return };
        if !w.get_agenda_ready() || w.get_agenda_busy() {
            return;
        }
        if task.send(Action::AgendaTask(id, remove)).is_ok() {
            w.set_agenda_busy(true);
            w.set_agenda_status("Menyimpan...".into());
        } else {
            w.set_agenda_ready(false);
            w.set_agenda_status("Layanan agenda berhenti. Buka ulang Fidra.".into());
        }
    });

    let weak = main.as_weak();
    let notes = tx.clone();
    main.on_daily_save_note(move |text| {
        let text = text.to_string();
        if text.chars().count() > 20_000 {
            if let Some(w) = weak.upgrade() {
                w.set_agenda_status("Catatan maksimal 20.000 karakter.".into());
            }
            return false;
        }
        enqueue(&weak, &notes, Action::Note(text))
    });
    let weak = main.as_weak();
    let water = tx.clone();
    main.on_daily_drink(move |amount| enqueue(&weak, &water, Action::Drink(amount)));
    let weak = main.as_weak();
    let goal = tx.clone();
    main.on_daily_set_goal(move |amount| enqueue(&weak, &goal, Action::Goal(amount)));
    let weak = main.as_weak();
    main.on_daily_toggle_reminder(move || enqueue(&weak, &tx, Action::Reminder));
}

fn enqueue(main: &slint::Weak<MainWindow>, tx: &Sender<Action>, action: Action) -> bool {
    let Some(w) = main.upgrade() else {
        return false;
    };
    if !w.get_agenda_ready() || w.get_agenda_busy() {
        return false;
    }
    if tx.send(action).is_err() {
        w.set_agenda_ready(false);
        w.set_agenda_status("Layanan agenda berhenti. Buka ulang Fidra.".into());
        return false;
    }
    w.set_agenda_busy(true);
    w.set_agenda_status("Menyimpan...".into());
    true
}

fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes
            .iter()
            .enumerate()
            .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
    {
        return false;
    }
    let year = value[..4].parse::<u32>().unwrap_or(0);
    let month = value[5..7].parse::<usize>().unwrap_or(0);
    let day = value[8..].parse::<u32>().unwrap_or(0);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    year > 0 && (1..=12).contains(&month) && day > 0 && day <= days[month - 1]
}

#[test]
fn dates_reject_impossible_days_and_accept_leap_years() {
    for value in ["2028-02-29", "2000-02-29", "2026-12-31"] {
        assert!(valid_date(value));
    }
    for value in [
        "1900-02-29",
        "2026-02-29",
        "2026-04-31",
        "0000-01-01",
        "2026-13-01",
        "2026-01-00",
        "ééééé",
        "2026-1-01",
    ] {
        assert!(!valid_date(value));
    }
}

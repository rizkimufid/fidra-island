//! Local focus, countdown and stopwatch state with wall-clock recovery.

use crate::{config, logging, platform, MainWindow, TimerAction, TimerView};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MINUTE: u64 = 60_000;
const MAX_MINUTES: u32 = 120;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum Mode {
    #[default]
    Focus,
    Break,
    Custom,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Timers {
    mode: Mode,
    minutes: u32,
    remaining: u64,
    deadline: Option<u64>,
    stopwatch_elapsed: u64,
    stopwatch_start: Option<u64>,
}

impl Default for Timers {
    fn default() -> Self {
        Self {
            mode: Mode::Focus,
            minutes: 10,
            remaining: 25 * MINUTE,
            deadline: None,
            stopwatch_elapsed: 0,
            stopwatch_start: None,
        }
    }
}

impl Timers {
    fn length(&self) -> u64 {
        let minutes = match self.mode {
            Mode::Focus => 25,
            Mode::Break => 5,
            Mode::Custom => self.minutes,
        };
        u64::from(minutes) * MINUTE
    }

    fn reset_countdown(&mut self) {
        self.deadline = None;
        self.remaining = self.length();
    }

    fn change_mode(&mut self, mode: Mode) {
        if self.deadline.is_none() && self.mode != mode {
            self.mode = mode;
            self.reset_countdown();
        }
    }

    fn adjust_minutes(&mut self, adjustment: i32) {
        if self.deadline.is_none() && self.mode == Mode::Custom {
            self.minutes = self
                .minutes
                .saturating_add_signed(adjustment)
                .clamp(1, MAX_MINUTES);
            self.reset_countdown();
        }
    }

    fn apply(&mut self, action: TimerAction, now: u64) {
        match action {
            TimerAction::Focus => self.change_mode(Mode::Focus),
            TimerAction::ShortBreak => self.change_mode(Mode::Break),
            TimerAction::Custom => self.change_mode(Mode::Custom),
            TimerAction::Less => self.adjust_minutes(-1),
            TimerAction::More => self.adjust_minutes(1),
            TimerAction::ToggleCountdown => {
                if let Some(deadline) = self.deadline.take() {
                    self.remaining = deadline.saturating_sub(now);
                } else {
                    if self.remaining == 0 {
                        self.remaining = self.length();
                    }
                    self.deadline = Some(now.saturating_add(self.remaining));
                }
            }
            TimerAction::ResetCountdown => self.reset_countdown(),
            TimerAction::ToggleStopwatch => {
                if let Some(start) = self.stopwatch_start.take() {
                    self.stopwatch_elapsed = self
                        .stopwatch_elapsed
                        .saturating_add(now.saturating_sub(start));
                } else {
                    self.stopwatch_start = Some(now);
                }
            }
            TimerAction::ResetStopwatch => {
                self.stopwatch_elapsed = 0;
                self.stopwatch_start = None;
            }
        }
    }

    fn finish_if_due(&mut self, now: u64) -> bool {
        if self.deadline.is_some_and(|deadline| deadline <= now) {
            self.deadline = None;
            self.remaining = 0;
            return true;
        }
        false
    }

    fn view(&self, now: u64) -> TimerView {
        let remaining = self
            .deadline
            .map_or(self.remaining, |end| end.saturating_sub(now));
        let stopwatch = self.stopwatch_elapsed.saturating_add(
            self.stopwatch_start
                .map_or(0, |start| now.saturating_sub(start)),
        );
        let countdown_seconds = remaining.div_ceil(1000);
        let progress = 1.0 - countdown_seconds as f32 / (self.length() / 1000) as f32;
        TimerView {
            mode: match self.mode {
                Mode::Focus => 0,
                Mode::Break => 1,
                Mode::Custom => 2,
            },
            minutes: self.minutes as i32,
            countdown: clock(countdown_seconds).into(),
            countdown_running: self.deadline.is_some(),
            countdown_finished: remaining == 0,
            countdown_progress: progress.clamp(0.0, 1.0),
            stopwatch: clock(stopwatch / 1000).into(),
            stopwatch_running: self.stopwatch_start.is_some(),
        }
    }

    fn active(&self) -> bool {
        self.deadline.is_some() || self.stopwatch_start.is_some()
    }
}

fn clock(seconds: u64) -> String {
    if seconds < 3600 {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    } else {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn timers_path() -> PathBuf {
    config::config_path().with_file_name("timers.json")
}

fn save(state: &Timers) {
    let state = state.clone();
    let _ = config::enqueue(move || {
        if let Err(error) = config::write_json(&timers_path(), &state) {
            logging::warn("timers", format!("Failed to save timers: {error}"));
        }
    });
}

pub(super) fn wire(window: &MainWindow) {
    let saved = std::fs::read(timers_path()).ok();
    let mut state: Timers = saved
        .as_deref()
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or_default();
    state.minutes = state.minutes.clamp(1, MAX_MINUTES);
    if state.finish_if_due(now_ms()) {
        save(&state);
    }
    let state = Rc::new(RefCell::new(state));
    let timer = Rc::new(Timer::default());
    let weak = window.as_weak();
    let refresh = {
        let timer = Rc::downgrade(&timer);
        let state = Rc::clone(&state);
        move || {
            let now = now_ms();
            let mut state = state.borrow_mut();
            if state.finish_if_due(now) {
                save(&state);
                if weak.upgrade().is_some_and(|w| !w.get_quiet_mode()) {
                    platform::signal_timer_done();
                }
            }
            if let Some(window) = weak.upgrade() {
                let view = state.view(now);
                if window.get_timer_view() != view {
                    window.set_timer_view(view);
                }
            }
            if !state.active() {
                if let Some(timer) = timer.upgrade() {
                    timer.stop();
                }
            }
        }
    };
    refresh();
    let interval = Duration::from_millis(250);
    if state.borrow().active() {
        timer.start(TimerMode::Repeated, interval, refresh.clone());
    }
    window.on_timer_action(move |action| {
        refresh();
        {
            let mut state = state.borrow_mut();
            state.apply(action, now_ms());
            save(&state);
        }
        refresh();
        if state.borrow().active() && !timer.running() {
            timer.start(TimerMode::Repeated, interval, refresh.clone());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_and_stopwatch_restore_independently_after_sleep() {
        let mut state = Timers::default();
        state.apply(TimerAction::ShortBreak, 0);
        state.apply(TimerAction::ToggleCountdown, 3000);
        state.apply(TimerAction::ToggleStopwatch, 9000);
        let saved = serde_json::to_string(&state).unwrap();
        let mut restored: Timers = serde_json::from_str(&saved).unwrap();

        assert_eq!(restored.view(13_100).countdown, "04:50");
        assert_eq!(restored.view(13_100).stopwatch, "00:04");
        assert!(restored.finish_if_due(303_500));
        assert!(!restored.finish_if_due(303_500));
        assert!(restored.view(303_500).countdown_finished);
        assert_eq!(restored.view(303_500).stopwatch, "04:54");
        restored.apply(TimerAction::ToggleStopwatch, 304_500);
        assert_eq!(restored.view(900_000).stopwatch, "04:55");
        assert!(!restored.active());
    }
}

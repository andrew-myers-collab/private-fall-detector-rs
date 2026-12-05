//! Alert state machine (PRE001, CAN001, ALM001, ALM002) and the RAM event log (PRV003).

use crate::config;
use crate::rules::Event;

const EPS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Monitor,
    Prealarm,
    Alarm,
}

/// A state change that `Alert::step` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Can001,
    Alm001,
    Alm002,
}

impl Change {
    pub fn id(self) -> &'static str {
        match self {
            Change::Can001 => "CAN001",
            Change::Alm001 => "ALM001",
            Change::Alm002 => "ALM002",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Alert {
    prealarm_s: f64,
    hold_s: f64,
    pub state: State,
    start: f64,
    alarm_t: f64,
    hold_start: Option<f64>,
}

impl Default for Alert {
    fn default() -> Alert {
        Alert::new()
    }
}

impl Alert {
    pub fn new() -> Alert {
        Alert {
            prealarm_s: config::PREALARM_S,
            hold_s: config::ALARM_HOLD_S,
            state: State::Monitor,
            start: 0.0,
            alarm_t: 0.0,
            hold_start: None,
        }
    }

    /// PRE001: start the pre-alarm. Returns false when an alert is already active.
    pub fn trigger(&mut self, t: f64) -> bool {
        if self.state != State::Monitor {
            return false;
        }
        self.state = State::Prealarm;
        self.start = t;
        true
    }

    /// Call once per sample with the button state.
    pub fn step(&mut self, t: f64, pressed: bool) -> Option<Change> {
        match self.state {
            State::Prealarm => {
                if t - self.start >= self.prealarm_s - EPS {
                    self.state = State::Alarm;
                    self.alarm_t = t;
                    self.hold_start = None;
                    return Some(Change::Alm001);
                }
                if pressed {
                    self.state = State::Monitor;
                    return Some(Change::Can001);
                }
                None
            }
            State::Alarm => {
                if !pressed {
                    self.hold_start = None;
                    return None;
                }
                let held_from = match self.hold_start {
                    Some(h) => h,
                    None => t,
                };
                self.hold_start = Some(held_from);
                if t - held_from >= self.hold_s - EPS {
                    self.state = State::Monitor;
                    return Some(Change::Alm002);
                }
                None
            }
            State::Monitor => None,
        }
    }

    /// Returns (buzzer on, loud, light on) for time t.
    pub fn outputs(&self, t: f64) -> (bool, bool, bool) {
        match self.state {
            // soft beep 0.2 s every 2 s, steady light
            State::Prealarm => ((t - self.start).rem_euclid(2.0) < 0.2, false, true),
            State::Alarm => {
                // 0.5 s on, 0.5 s off; light 1 flash/s
                let on = (t - self.alarm_t).rem_euclid(1.0) < 0.5;
                (on, true, on)
            }
            State::Monitor => (false, false, false),
        }
    }
}

/// PRV003: one log entry keeps four fields only.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub t_s: f64,
    pub id: String,
    pub peak_g: f64,
    pub angle_deg: f64,
}

/// PRV003: RAM only, at most `cap` events.
#[derive(Debug, Clone)]
pub struct EventLog {
    cap: usize,
    pub items: Vec<LogEntry>,
}

impl Default for EventLog {
    fn default() -> EventLog {
        EventLog::new()
    }
}

impl EventLog {
    pub fn new() -> EventLog {
        EventLog {
            cap: config::LOG_MAX,
            items: Vec::new(),
        }
    }

    pub fn add(&mut self, event: &Event) {
        self.items.push(LogEntry {
            t_s: event.t_s,
            id: event.id.clone(),
            peak_g: event.peak_g,
            angle_deg: event.angle_deg,
        });
        if self.items.len() > self.cap {
            self.items.remove(0);
        }
    }
}

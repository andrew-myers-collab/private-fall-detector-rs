//! Run the detector and the alert state machine over a file; outcomes and the confusion counts.

use crate::alert::{Alert, Change};
use crate::input::Row;
use crate::rules::{CalibrationError, Detector, Event};

/// Outcome of one file, from lowest to highest rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    NoFall,
    Fall,
    Cancelled,
    Alarm,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::NoFall => "none",
            Outcome::Fall => "fall",
            Outcome::Cancelled => "cancelled",
            Outcome::Alarm => "alarm",
        }
    }
}

/// Events of one file, a note per event (cancel or alarm time) and the outcome.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub events: Vec<Event>,
    pub notes: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnalyzeError {
    Calibration(CalibrationError),
    TooShort,
}

/// Run the rules over the rows of one file.
pub fn analyze_rows(rows: &[Row]) -> Result<Analysis, AnalyzeError> {
    let mut det = Detector::new();
    let mut alert = Alert::new();
    let mut events: Vec<Event> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut outcome = Outcome::NoFall;
    let mut current: Option<usize> = None;
    for row in rows {
        let new_events = match det.update(row.t, row.ax, row.ay, row.az) {
            Ok(list) => list,
            Err(e) => return Err(AnalyzeError::Calibration(e)),
        };
        for ev in new_events {
            events.push(ev);
            notes.push(String::new());
            outcome = outcome.max(Outcome::Fall);
            if alert.trigger(row.t) {
                current = Some(events.len() - 1);
            }
        }
        match alert.step(row.t, row.button >= 0.5) {
            Some(Change::Can001) => {
                if let Some(c) = current {
                    notes[c] = format!(" -> CANCELLED at {:.2} s", row.t);
                }
                outcome = outcome.max(Outcome::Cancelled);
            }
            Some(Change::Alm001) => {
                if let Some(c) = current {
                    notes[c] = format!(" -> ALARM at {:.2} s", row.t);
                }
                outcome = Outcome::Alarm;
            }
            _ => {}
        }
    }
    if !det.calibrated() {
        return Err(AnalyzeError::TooShort);
    }
    Ok(Analysis {
        events,
        notes,
        outcome,
    })
}

/// Text report lines of one file.
pub fn text_lines(name: &str, res: &Analysis) -> Vec<String> {
    if res.events.is_empty() {
        return vec![format!("{}: no fall", name)];
    }
    let mut lines: Vec<String> = Vec::new();
    for (ev, note) in res.events.iter().zip(res.notes.iter()) {
        let kind = if ev.id == "FALL" { "FALL" } else { "LONG LIE" };
        lines.push(format!(
            "{}: {} at {:.2} s (impact {:.1} g, angle {:.0} deg, still){}",
            name, kind, ev.t_s, ev.peak_g, ev.angle_deg, note
        ));
    }
    lines
}

/// Expected outcome of each synthetic file and whether it shows a real fall.
pub fn expected(name: &str) -> Option<(&'static str, bool)> {
    match name {
        "walk.csv" => Some(("none", false)),
        "sit_down.csv" => Some(("none", false)),
        "lie_in_bed.csv" => Some(("none", false)),
        "jump.csv" => Some(("none", false)),
        "stumble.csv" => Some(("none", false)),
        "run_stairs.csv" => Some(("none", false)),
        "fall_forward.csv" => Some(("alarm", true)),
        "fall_backward.csv" => Some(("alarm", true)),
        "fall_lateral.csv" => Some(("alarm", true)),
        "fall_no_freefall.csv" => Some(("alarm", true)),
        "fall_cancelled.csv" => Some(("cancelled", true)),
        "drop_device.csv" => Some(("alarm", false)),    // planted false alert
        "fall_then_move.csv" => Some(("none", true)),   // planted miss: motion after the fall
        "slow_slide.csv" => Some(("none", true)),       // planted miss: no impact
        _ => None,
    }
}

/// Confusion counts. A "positive" is any FALL, cancelled or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Confusion {
    pub tp: usize,
    pub fp: usize,
    pub tn: usize,
    pub fneg: usize,
}

/// File name without the folder part.
pub fn basename(path: &str) -> &str {
    let cut = if cfg!(windows) {
        path.rfind(|c: char| c == '/' || c == '\\')
    } else {
        path.rfind('/')
    };
    match cut {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

/// Count each (name, outcome); names not in `expected` and errors (None) are skipped.
pub fn confusion(outcomes: &[(String, Option<Outcome>)]) -> Confusion {
    let mut c = Confusion::default();
    for (name, out) in outcomes.iter() {
        let truth = match expected(basename(name)) {
            Some(t) => t,
            None => continue,
        };
        let outcome = match out {
            Some(o) => *o,
            None => continue,
        };
        let positive = outcome != Outcome::NoFall;
        match (positive == truth.1, positive) {
            (true, true) => c.tp += 1,
            (true, false) => c.tn += 1,
            (false, true) => c.fp += 1,
            (false, false) => c.fneg += 1,
        }
    }
    c
}

/// Result of one file in the JSON report.
#[derive(Debug, Clone)]
pub struct FileResult {
    pub file: String,
    pub events: Vec<Event>,
    pub outcome: Outcome,
}

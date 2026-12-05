//! Tests for PRE001, CAN001, ALM001, ALM002, LIE001 and PRV003.

use private_fall_detector_rs::alert::{Alert, Change, EventLog, State};
use private_fall_detector_rs::rules::{Detector, Event};

const UP: [f64; 3] = [0.0, 0.0, 1.0];

fn tilt(deg: f64) -> [f64; 3] {
    let r = deg.to_radians();
    [0.0, -r.sin(), r.cos()]
}

/// Trigger at t = 0 and step at 50 Hz. Returns the alert and the first time of each change.
fn run_alert(press_times: &[f64], until: f64, hold: Option<f64>) -> (Alert, Vec<(Change, f64)>) {
    let mut a = Alert::new();
    a.trigger(0.0);
    let mut seen: Vec<(Change, f64)> = Vec::new();
    let steps = (until * 50.0) as usize;
    for k in 0..=steps {
        let t = k as f64 * 0.02;
        let held = match hold {
            Some(h) => t >= h,
            None => false,
        };
        let pressed = press_times.iter().any(|p| (t - p).abs() < 0.005) || held;
        if let Some(change) = a.step(t, pressed) {
            if !seen.iter().any(|s| s.0 == change) {
                seen.push((change, (t * 100.0).round() / 100.0));
            }
        }
    }
    (a, seen)
}

fn lie_down() -> Vec<[f64; 3]> {
    let mut seq: Vec<[f64; 3]> = vec![UP; 250 + 50];
    for k in 0..150 {
        seq.push(tilt(90.0 * k as f64 / 150.0));
    }
    seq.extend(vec![tilt(90.0); 1500]);
    seq
}

fn lie_events(det: Detector) -> Vec<Event> {
    let mut det = det;
    let mut events: Vec<Event> = Vec::new();
    for (k, v) in lie_down().iter().enumerate() {
        events.extend(det.update(k as f64 * 0.02, v[0], v[1], v[2]).unwrap());
    }
    events
}

#[test]
fn pre001_prealarm_length_and_beep() {
    let mut a = Alert::new();
    a.trigger(0.0);
    a.step(29.98, false);
    assert_eq!(a.state, State::Prealarm);
    assert_eq!(a.outputs(0.1), (true, false, true)); // soft beep
    assert_eq!(a.outputs(0.3), (false, false, true)); // pause, light on
}

#[test]
fn pre001_second_trigger_is_refused() {
    let mut a = Alert::new();
    assert!(a.trigger(0.0));
    assert!(!a.trigger(1.0));
}

#[test]
fn can001_cancel_at_29_9() {
    let (a, seen) = run_alert(&[29.9], 40.0, None);
    assert_eq!(seen, vec![(Change::Can001, 29.9)]);
    assert_eq!(a.state, State::Monitor);
}

#[test]
fn alm001_no_cancel_gives_alarm_at_30() {
    let (a, seen) = run_alert(&[], 40.0, None);
    assert_eq!(seen, vec![(Change::Alm001, 30.0)]);
    assert_eq!(a.state, State::Alarm);
    assert_eq!(Change::Alm001.id(), "ALM001");
}

#[test]
fn alm002_three_second_hold() {
    let (_, seen) = run_alert(&[], 32.98, Some(30.02));
    assert!(!seen.iter().any(|s| s.0 == Change::Alm002)); // held 2.96 s
    let (a, seen) = run_alert(&[], 33.1, Some(30.02));
    assert!(seen.contains(&(Change::Alm002, 33.02)));
    assert_eq!(a.state, State::Monitor);
}

#[test]
fn alm001_flash_rate() {
    let (a, _) = run_alert(&[], 40.0, None);
    let lit: Vec<bool> = (0..100).map(|k| a.outputs(30.0 + k as f64 * 0.01).2).collect();
    let mut flashes = if lit[0] { 1 } else { 0 };
    for i in 1..100 {
        if lit[i] && !lit[i - 1] {
            flashes += 1;
        }
    }
    assert!(flashes <= 3); // WCAG 2.2 SC 2.3.1
    assert_eq!(a.outputs(30.1), (true, true, true));
}

#[test]
fn lie001_off_by_default() {
    assert!(lie_events(Detector::new()).is_empty());
}

#[test]
fn lie001_fires_when_enabled() {
    let events = lie_events(Detector::with_settings(50.0, 5.0, 10.0));
    let ids: Vec<String> = events.into_iter().map(|e| e.id).collect();
    assert_eq!(ids, vec!["LIE001"]);
}

#[test]
fn prv003_log_cap_and_fields() {
    let mut log = EventLog::new();
    for k in 0..60 {
        log.add(&Event {
            t_s: k as f64,
            id: "FALL".to_string(),
            peak_g: 4.0,
            angle_deg: 85.0,
            sd_g: 0.02,
        });
    }
    assert_eq!(log.items.len(), 50);
    assert_eq!(log.items[0].t_s, 10.0);
}

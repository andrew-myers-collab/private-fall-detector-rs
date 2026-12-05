//! Rule tests for CAL001, CAL002, FAL001 to FAL004 and FALL.

use private_fall_detector_rs::rules::{Detector, Event};

pub const UP: [f64; 3] = [0.0, 0.0, 1.0];
pub const CAL_N: usize = 250;

fn tilt(deg: f64, mag: f64) -> [f64; 3] {
    let r = deg.to_radians();
    [0.0, -r.sin() * mag, r.cos() * mag]
}

/// Feed vectors at 50 Hz. Returns the detector and the events with their sample index.
fn feed(vectors: &[[f64; 3]], mut det: Detector) -> (Detector, Vec<(usize, Event)>) {
    let mut events: Vec<(usize, Event)> = Vec::new();
    for (k, v) in vectors.iter().enumerate() {
        let new_events = det.update(k as f64 * 0.02, v[0], v[1], v[2]).expect("calibration");
        for e in new_events {
            events.push((k, e));
        }
    }
    (det, events)
}

fn ids(vectors: &[[f64; 3]]) -> Vec<String> {
    feed(vectors, Detector::new()).1.into_iter().map(|(_, e)| e.id).collect()
}

/// Calibrate, stand 2 s, free fall ff_n samples, gap_n upright samples, impact, then lie at an angle.
/// Returns the vectors and the impact index. Post magnitudes alternate 1 +/- sd.
fn fall_seq(ff_n: usize, gap_n: usize, peak: f64, angle: f64, sd: f64) -> (Vec<[f64; 3]>, usize) {
    let mut seq: Vec<[f64; 3]> = vec![UP; CAL_N + 100];
    seq.extend(vec![[0.0, 0.0, 0.3]; ff_n]);
    seq.extend(vec![UP; gap_n]);
    let k_i = seq.len();
    seq.push([0.0, 0.0, peak]);
    for k in 0..350 {
        let mag = if k % 2 == 1 { 1.0 + sd } else { 1.0 - sd };
        seq.push(tilt(angle, mag));
    }
    (seq, k_i)
}

#[test]
fn cal001_reference() {
    let (det, _) = feed(&vec![[0.0, 0.6, 0.8]; CAL_N], Detector::new());
    let u = det.reference().expect("calibrated");
    let want: [f64; 3] = [0.0, 0.6, 0.8];
    for (a, b) in u.iter().zip(want.iter()) {
        assert!((a - b).abs() < 1e-6);
    }
}

#[test]
fn cal001_not_done_before_five_seconds() {
    let (det, _) = feed(&vec![UP; CAL_N - 1], Detector::new());
    assert!(!det.calibrated());
}

#[test]
fn cal002_refusal() {
    let mut det = Detector::new();
    let mut refused = false;
    for k in 0..CAL_N {
        let z = if k % 2 == 1 { 1.06 } else { 0.94 };
        if let Err(e) = det.update(k as f64 * 0.02, 0.0, 0.0, z) {
            assert!(e.message().starts_with("CAL002: SD of m 0.060 g > 0.05 g"));
            refused = true;
        }
    }
    assert!(refused);
}

#[test]
fn missing_pre_window_uses_u() {
    // Calibrate upright for 1 s, lie down, impact at 1.5 s: [-0.5, 0.5) is not in the data.
    let mut seq: Vec<[f64; 3]> = vec![UP; 50];
    seq.extend(vec![tilt(85.0, 1.0); 25]);
    seq.push([0.0, 0.0, 4.0]);
    seq.extend(vec![tilt(85.0, 1.0); 250]);
    let (_, events) = feed(&seq, Detector::with_settings(50.0, 1.0, 0.0));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1.id, "FALL");
    assert!(events[0].1.angle_deg > 80.0);
}

#[test]
fn fal001_three_samples_do_not_fire() {
    let (seq, _) = fall_seq(3, 0, 2.8, 90.0, 0.0);
    let (det, events) = feed(&seq, Detector::new());
    assert!(det.ff_end().is_none());
    assert!(events.is_empty());
}

#[test]
fn fal001_four_samples_fire() {
    let (seq, _) = fall_seq(4, 0, 2.8, 90.0, 0.0);
    let (det, events) = feed(&seq, Detector::new());
    assert!(det.ff_end().is_some());
    assert_eq!(events.len(), 1);
}

#[test]
fn fal002_inside_window() {
    // ff_end is the first upright sample; the impact is 1.00 s after it
    assert_eq!(ids(&fall_seq(4, 50, 2.8, 90.0, 0.0).0), vec!["FALL"]);
}

#[test]
fn fal002_outside_window() {
    assert!(ids(&fall_seq(4, 51, 2.8, 90.0, 0.0).0).is_empty());
}

#[test]
fn fal002_impact_alone_below_limit() {
    assert!(ids(&fall_seq(0, 0, 2.9, 90.0, 0.0).0).is_empty());
}

#[test]
fn fal002_impact_alone_at_limit() {
    assert_eq!(ids(&fall_seq(0, 0, 3.0, 90.0, 0.0).0), vec!["FALL"]);
}

#[test]
fn fal002_peak_search() {
    let (mut seq, k_i) = fall_seq(0, 0, 3.1, 90.0, 0.0);
    seq[k_i + 1] = [0.0, -3.6, 0.0];
    seq[k_i + 2] = [0.0, -3.3, 0.0];
    let (_, events) = feed(&seq, Detector::new());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1.peak_g, 3.6);
    assert!((events[0].1.t_s - ((k_i + 1) as f64 * 0.02 + 4.0)).abs() < 1e-6);
}

#[test]
fn fal002_impact_merge() {
    let (mut seq, k_i) = fall_seq(0, 0, 4.5, 90.0, 0.0);
    seq[k_i + 75] = [0.0, -3.5, 0.0]; // 1.5 s later, lower: merged into the first
    let (_, events) = feed(&seq, Detector::new());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1.peak_g, 4.5);
    assert!((events[0].1.t_s - (k_i as f64 * 0.02 + 4.0)).abs() < 1e-6);
}

#[test]
fn fal003_49_deg_does_not_fire() {
    assert!(ids(&fall_seq(0, 0, 4.0, 49.0, 0.0).0).is_empty());
}

#[test]
fn fal003_51_deg_fires() {
    assert_eq!(ids(&fall_seq(0, 0, 4.0, 51.0, 0.0).0), vec!["FALL"]);
}

#[test]
fn fal004_above_sd_limit_does_not_fire() {
    assert!(ids(&fall_seq(0, 0, 4.0, 90.0, 0.0801).0).is_empty());
}

#[test]
fn fal004_below_sd_limit_fires() {
    let (_, events) = feed(&fall_seq(0, 0, 4.0, 90.0, 0.0799).0, Detector::new());
    assert_eq!(events.len(), 1);
    assert!((events[0].1.sd_g - 0.08).abs() < 0.0005);
}

#[test]
fn fall_decision_time() {
    let (seq, k_i) = fall_seq(0, 0, 4.0, 90.0, 0.0);
    let (_, events) = feed(&seq, Detector::new());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, k_i + 200); // first sample at t_i + 4.0 s
    assert!((events[0].1.t_s - (k_i as f64 * 0.02 + 4.0)).abs() < 1e-6);
}

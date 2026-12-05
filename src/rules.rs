//! Streaming fall rules: CAL001, CAL002, FAL001 to FAL004, FALL and LIE001.

use crate::config;
use crate::signal::{angle_deg, magnitude, normalize, round_to, sd_from_sums, LowPass};

const EPS: f64 = 1e-6;
/// Ring buffer of about 2.5 s at 50 Hz.
const BUF_N: usize = 128;

/// One detector event (FALL or LIE001).
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub t_s: f64,
    pub id: String,
    pub peak_g: f64,
    pub angle_deg: f64,
    pub sd_g: f64,
}

/// CAL002: the device moved during calibration.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationError {
    pub sd: f64,
}

impl CalibrationError {
    pub fn message(&self) -> String {
        format!(
            "CAL002: SD of m {:.3} g > {:.2} g; stand still",
            self.sd,
            config::CAL_SD_G
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    t: f64,
    m: f64,
    g: [f64; 3],
}

/// A pending impact: peak, pre-window and the sums of the post windows.
#[derive(Debug, Clone)]
struct Impact {
    t_i: f64,
    peak: f64,
    end: f64,
    pre: Option<[f64; 3]>,
    post: [f64; 3],
    pn: usize,
    sn: usize,
    s: f64,
    ss: f64,
}

impl Impact {
    fn start(t: f64) -> Impact {
        Impact {
            t_i: t,
            peak: 0.0,
            end: t + config::PEAK_SEARCH_S,
            pre: None,
            post: [0.0; 3],
            pn: 0,
            sn: 0,
            s: 0.0,
            ss: 0.0,
        }
    }
}

/// Feed one sample at a time with `update`; it returns the new events.
#[derive(Debug, Clone)]
pub struct Detector {
    fs: f64,
    lp: LowPass,
    cal_n: usize,
    ff_min_n: usize,
    long_lie_s: f64,
    u: Option<[f64; 3]>,
    cal_count: usize,
    cal_g: [f64; 3],
    cal_sum: f64,
    cal_sum_sq: f64,
    ff_run: usize,
    ff_end: Option<f64>,
    imp: Option<Impact>,
    lie_start: Option<f64>,
    lie_fired: bool,
    buf: Vec<Option<Slot>>,
    bi: usize,
}

impl Default for Detector {
    fn default() -> Detector {
        Detector::new()
    }
}

impl Detector {
    /// Detector with the values of `config`.
    pub fn new() -> Detector {
        Detector::with_settings(config::FS, config::CAL_S, config::LONG_LIE_S)
    }

    /// Detector with another sample rate, calibration time or long-lie time (0 = off).
    pub fn with_settings(fs: f64, cal_s: f64, long_lie_s: f64) -> Detector {
        Detector {
            fs,
            lp: LowPass::new(fs),
            cal_n: (cal_s * fs).round() as usize,
            ff_min_n: (config::FREEFALL_MIN_S * fs).round() as usize,
            long_lie_s,
            u: None,
            cal_count: 0,
            cal_g: [0.0; 3],
            cal_sum: 0.0,
            cal_sum_sq: 0.0,
            ff_run: 0,
            ff_end: None,
            imp: None,
            lie_start: None,
            lie_fired: false,
            buf: vec![None; BUF_N],
            bi: 0,
        }
    }

    pub fn calibrated(&self) -> bool {
        self.u.is_some()
    }

    /// CAL001: the upright reference u, after calibration.
    pub fn reference(&self) -> Option<[f64; 3]> {
        self.u
    }

    /// FAL001: time of the end of the last free fall run.
    pub fn ff_end(&self) -> Option<f64> {
        self.ff_end
    }

    /// Add one sample (time in s, acceleration in g). Returns the new events.
    pub fn update(&mut self, t: f64, ax: f64, ay: f64, az: f64) -> Result<Vec<Event>, CalibrationError> {
        let v = [ax, ay, az];
        let m = magnitude(v);
        let g = self.lp.update(v);
        let i = self.bi % BUF_N;
        self.buf[i] = Some(Slot { t, m, g });
        self.bi += 1;
        let mut events: Vec<Event> = Vec::new();
        if self.u.is_none() {
            self.calibrate(m, g)?;
            return Ok(events);
        }
        self.freefall(t, m);
        self.impact(t, m, g, &mut events);
        if self.long_lie_s > 0.0 {
            self.long_lie(t, g, &mut events);
        }
        Ok(events)
    }

    fn calibrate(&mut self, m: f64, g: [f64; 3]) -> Result<(), CalibrationError> {
        self.cal_count += 1;
        for k in 0..3 {
            self.cal_g[k] += g[k];
        }
        self.cal_sum += m;
        self.cal_sum_sq += m * m;
        if self.cal_count < self.cal_n {
            return Ok(());
        }
        let sd = sd_from_sums(self.cal_count, self.cal_sum, self.cal_sum_sq);
        if sd > config::CAL_SD_G {
            return Err(CalibrationError { sd });
        }
        let n = self.cal_count as f64;
        // CAL001: mean gravity vector over the calibration time
        self.u = Some(normalize([self.cal_g[0] / n, self.cal_g[1] / n, self.cal_g[2] / n]));
        Ok(())
    }

    fn freefall(&mut self, t: f64, m: f64) {
        // FAL001: a run of at least 4 samples below FREEFALL_G; it ends at the first sample above
        if m < config::FREEFALL_G {
            self.ff_run += 1;
            return;
        }
        if self.ff_run >= self.ff_min_n {
            self.ff_end = Some(t);
        }
        self.ff_run = 0;
    }

    /// Mean gravity vector over [t_i - 2, t_i - 1). None when the buffer does not hold the window.
    fn pre_window(&self, t_i: f64) -> Option<[f64; 3]> {
        let mut s = [0.0_f64; 3];
        let mut n: usize = 0;
        for slot in self.buf.iter().flatten() {
            if t_i - 2.0 - EPS <= slot.t && slot.t < t_i - 1.0 - EPS {
                for j in 0..3 {
                    s[j] += slot.g[j];
                }
                n += 1;
            }
        }
        if n < (0.9 * self.fs) as usize {
            return None;
        }
        let count = n as f64;
        Some([s[0] / count, s[1] / count, s[2] / count])
    }

    fn impact(&mut self, t: f64, m: f64, g: [f64; 3], events: &mut Vec<Event>) {
        // FAL002: impact alone, or impact soon after a free fall
        let after_ff = match self.ff_end {
            Some(fe) => t - fe <= config::IMPACT_WINDOW_S + EPS,
            None => false,
        };
        let candidate = m >= config::IMPACT_ALONE_G || (m >= config::IMPACT_G && after_ff);
        if candidate {
            let separate = match &self.imp {
                None => true,
                Some(old) => t - old.t_i > config::MERGE_S + EPS,
            };
            if separate {
                // A later separate impact replaces a pending one; it breaks that one's stillness anyway.
                self.imp = Some(Impact::start(t));
            } else if let Some(old) = self.imp.as_mut() {
                // Merge: extend the peak search and keep the higher peak.
                old.end = old.end.max(t + config::PEAK_SEARCH_S);
            }
        }
        let mut imp = match self.imp.take() {
            Some(x) => x,
            None => return,
        };
        if t <= imp.end + EPS && m > imp.peak {
            imp.t_i = t;
            imp.peak = m;
            imp.pre = self.pre_window(t);
            imp.post = [0.0; 3];
            imp.pn = 0;
            imp.sn = 0;
            imp.s = 0.0;
            imp.ss = 0.0;
            self.imp = Some(imp);
            return;
        }
        let dt = t - imp.t_i;
        if dt < 2.0 - EPS {
            self.imp = Some(imp);
            return;
        }
        if dt < 3.0 - EPS {
            for j in 0..3 {
                imp.post[j] += g[j];
            }
            imp.pn += 1;
        }
        if dt < 4.0 - EPS {
            imp.sn += 1;
            imp.s += m;
            imp.ss += m * m;
            self.imp = Some(imp);
            return;
        }
        // Decision at t_i + 4 s; the impact is closed (self.imp stays None).
        let u = self.u.unwrap_or([0.0, 0.0, 1.0]);
        let pre = imp.pre.unwrap_or(u); // FAL003: no pre-window, use u
        let post = if imp.pn > 0 {
            let n = imp.pn as f64;
            [imp.post[0] / n, imp.post[1] / n, imp.post[2] / n]
        } else {
            pre
        };
        let angle = angle_deg(pre, post);
        let sd = sd_from_sums(imp.sn, imp.s, imp.ss);
        // FALL = FAL002 and FAL003 and FAL004
        if angle >= config::ANGLE_DEG && sd < config::STILL_SD_G {
            events.push(Event {
                t_s: round_to(imp.t_i + 4.0, 2),
                id: "FALL".to_string(),
                peak_g: round_to(imp.peak, 2),
                angle_deg: round_to(angle, 1),
                sd_g: round_to(sd, 3),
            });
        }
    }

    fn long_lie(&mut self, t: f64, g: [f64; 3], events: &mut Vec<Event>) {
        // LIE001: tilted and still for long_lie_s
        let window = self.fs as usize;
        let mut n: usize = 0;
        let mut s: f64 = 0.0;
        let mut ss: f64 = 0.0;
        for k in 0..window {
            let idx = (self.bi + BUF_N - 1 - (k % BUF_N)) % BUF_N;
            let m = match self.buf[idx] {
                Some(slot) => slot.m,
                None => 0.0,
            };
            n += 1;
            s += m;
            ss += m * m;
        }
        let sd = sd_from_sums(n, s, ss);
        let u = self.u.unwrap_or([0.0, 0.0, 1.0]);
        let angle = angle_deg(u, g);
        if angle > config::LIE_ANGLE_DEG && sd < config::STILL_SD_G {
            let start = match self.lie_start {
                Some(x) => x,
                None => t,
            };
            self.lie_start = Some(start);
            if !self.lie_fired && t - start >= self.long_lie_s - EPS {
                self.lie_fired = true;
                events.push(Event {
                    t_s: round_to(t, 2),
                    id: "LIE001".to_string(),
                    peak_g: 0.0,
                    angle_deg: round_to(angle, 1),
                    sd_g: round_to(sd, 3),
                });
            }
        } else {
            self.lie_start = None;
            self.lie_fired = false;
        }
    }
}

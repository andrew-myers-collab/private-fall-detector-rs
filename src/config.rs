//! Project starting values in the style of Bourke et al. (2007). These are not validated thresholds.

/// Sample rate, Hz.
pub const FS: f64 = 50.0;
/// FAL001: m below this is free fall.
pub const FREEFALL_G: f64 = 0.6;
/// FAL001: minimum free fall time (4 samples).
pub const FREEFALL_MIN_S: f64 = 0.08;
/// FAL002: impact after free fall.
pub const IMPACT_G: f64 = 2.5;
/// FAL002: impact without free fall.
pub const IMPACT_ALONE_G: f64 = 3.0;
/// FAL002: time from free fall end to impact.
pub const IMPACT_WINDOW_S: f64 = 1.0;
/// FAL002: peak search after the first impact sample.
pub const PEAK_SEARCH_S: f64 = 0.2;
/// FAL002: merge impacts closer than this.
pub const MERGE_S: f64 = 2.0;
/// FAL003: posture change, degrees.
pub const ANGLE_DEG: f64 = 50.0;
/// FAL004: stillness limit.
pub const STILL_SD_G: f64 = 0.08;
/// PRE001: time to cancel.
pub const PREALARM_S: f64 = 30.0;
/// ALM002: hold time to stop the alarm.
pub const ALARM_HOLD_S: f64 = 3.0;
/// CAL001: calibration time.
pub const CAL_S: f64 = 5.0;
/// CAL002: refuse calibration above this SD.
pub const CAL_SD_G: f64 = 0.05;
/// LIE001: 0 = off (lying in bed trips it).
pub const LONG_LIE_S: f64 = 0.0;
/// LIE001: angle from upright.
pub const LIE_ANGLE_DEG: f64 = 60.0;
/// PRV003: RAM log size.
pub const LOG_MAX: usize = 50;

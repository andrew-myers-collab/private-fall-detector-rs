> **WARNING:** This is a hobby reference design, not a medical device and not a medical alert system. It
can miss a fall and it can alarm when no fall happened. It calls no one; it only sounds a local alarm. Do
not rely on it in place of a listed personal emergency response system or medical advice.

# falldetect (Rust port)

[![ci](https://github.com/andrew-myers-collab/private-fall-detector-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/private-fall-detector-rs/actions/workflows/ci.yml)

A Rust port of the Python project `private-fall-detector`. It has the same rules, rule IDs, rounding, report
fields and exit codes, and it gives the same output on the same synthetic data.

## Problem
Many people who live alone fear a fall that they cannot report. Most fall alert products send motion data to a
cloud service. `falldetect` is a local-only fall detector for a waist-worn 3-axis accelerometer. It uses
threshold rules, a 30 s pre-alarm with a cancel button, and a loud local alarm. It has no radio or network code.
This port runs the rules on CSV recordings, so that a reader can compare the Rust and Python versions.

## Quick start
Rust stable (edition 2021). No crates.

```
cargo run --quiet -- demo                                        # score the committed synthetic set
cargo run --quiet -- analyze samples/fall_forward.csv            # one file, text output
cargo run --quiet -- analyze samples/fall_forward.csv --format json -o report.json
cargo run --quiet -- evaluate samples/set                         # a folder of CSV files
cargo test                                                        # unit, rule, input and golden tests
```
Exit codes: `analyze` 0 = no event, 1 = at least one FALL, 2 = usage or CSV error.
`evaluate` and `demo` 0 = every file matches its expected outcome, 1 = otherwise.

Input: a CSV file with the header `t_s,ax,ay,az` or `t_s,ax,ay,az,button`, 50 Hz samples in g, with gravity,
device on the waist, +z up when you stand.

## Sample output
This text is from the golden files in `golden/` (made with the original). The tests of the port compare its
output with these files.

`cargo run --quiet -- demo` (`golden/evaluate_set/stdout.txt`):
```
drop_device.csv  alarm  expected alarm  OK
fall_backward.csv  alarm  expected alarm  OK
fall_cancelled.csv  cancelled  expected cancelled  OK
fall_forward.csv  alarm  expected alarm  OK
fall_lateral.csv  alarm  expected alarm  OK
fall_no_freefall.csv  alarm  expected alarm  OK
fall_then_move.csv  none  expected none  OK
jump.csv  none  expected none  OK
lie_in_bed.csv  none  expected none  OK
run_stairs.csv  none  expected none  OK
sit_down.csv  none  expected none  OK
slow_slide.csv  none  expected none  OK
stumble.csv  none  expected none  OK
walk.csv  none  expected none  OK
confusion: tp 5  fp 1  tn 6  fn 2
14 file(s): 14 OK
Synthetic data only; not real-world accuracy.
```

`analyze samples/set/fall_forward.csv --format json` (`golden/fall_forward_json/stdout.txt`):
```
{
 "files": [
  {
   "file": "samples/set/fall_forward.csv",
   "events": [
    {
     "t_s": 14.0,
     "id": "FALL",
     "peak_g": 4.19,
     "angle_deg": 85.1,
     "sd_g": 0.022
    }
   ],
   "outcome": "alarm"
  }
 ],
 "confusion": {
  "tp": 1,
  "fp": 0,
  "tn": 0,
  "fn": 0
 }
}
```

Text report: `samples/set/fall_forward.csv: FALL at 14.00 s (impact 4.2 g, angle 85 deg, still) -> ALARM at 44.00 s`

## Rules
m = sqrt(ax² + ay² + az²). The gravity estimate gvec is a 0.5 Hz first-order low-pass on each axis.

| Rule | Condition |
|---|---|
| CAL001 | Mean gvec over the first 5 s gives the upright reference u. |
| CAL002 | Refuse calibration when the SD of m in those 5 s is more than 0.05 g. |
| FAL001 | Free fall: m < 0.6 g for 4 samples (0.08 s) or more. |
| FAL002 | Impact: m ≥ 2.5 g within 1.0 s after a free fall, or m ≥ 3.0 g alone. Peak in the next 0.2 s; impacts within 2 s merge. |
| FAL003 | Posture: angle between mean gvec at [t_i-2, t_i-1] s and [t_i+2, t_i+3] s is 50° or more. No pre-window: use u. |
| FAL004 | Stillness: SD of m over [t_i+2, t_i+4] s is less than 0.08 g. |
| FALL | FAL002 and FAL003 and FAL004, decided at t_i + 4 s. |
| PRE001 | Pre-alarm for 30 s: soft beep 0.2 s every 2 s, light on. |
| CAN001 | A button press in the pre-alarm cancels. |
| ALM001 | No press: loud alarm 0.5 s on / 0.5 s off, light at 1 flash/s (WCAG 2.2 SC 2.3.1 allows 3 maximum). |
| ALM002 | Hold the button 3 s to stop the alarm. |
| LIE001 | Long lie: off by default (`LONG_LIE_S = 0`), because lying in bed trips it. |
| PRV003 | The event log keeps 50 entries maximum and the fields `t_s`, `id`, `peak_g`, `angle_deg` only. |
| PRV004 | `analyze` writes no file unless you give `-o`. |

All thresholds are in `src/config.rs`. They are project starting values in the style of Bourke et al. (2007).
They are not validated thresholds.

## Design notes
- `src/rules.rs`: `Detector` takes one sample at a time and returns `Result<Vec<Event>, CalibrationError>`.
  A 128-slot ring buffer (`Vec<Option<Slot>>`) holds about 2.5 s for the pre-window of FAL003. A pending
  impact is an `Option<Impact>` struct.
- `src/alert.rs`: the alert state machine is an enum `State` with `step` returning `Option<Change>`.
  `EventLog` is the RAM log of PRV003.
- `src/analysis.rs`: runs the detector and the alert over a file; the outcome is an ordered enum
  (`none < fall < cancelled < alarm`) and the confusion counts use the expected table of the synthetic set.
- `src/report.rs`: a small hand-written JSON writer that gives the same text as the original
  (indent 1, ASCII escapes, floats such as `14.0`).
- `src/cli.rs`: `run(&[String]) -> Output` returns stdout, stderr and the exit code, so that tests run the
  commands in the same process. `src/main.rs` only prints and exits.
- Rounding: a value is formatted with the correctly rounded `{:.N}` and read back, like `round()` of the original.
- No crates and no `unsafe`, so the build has no supply chain beyond the Rust toolchain.

## Differences from the original
- `generate` (the synthetic data generator) is not ported. It depends on the Python random number generator
  (string seeds, Gaussian noise), so a port could not give the same bytes. The port includes the generated
  set of the original in `samples/set/` (seed 5). `falldetect generate` gives exit code 2 with a message.
- `demo` does not write `demo-out/`. It evaluates the committed `samples/set/` and prints the same lines.
- The CircuitPython firmware (`firmware/code.py`, `firmware/accel.py`), the wiring and the battery check are
  not ported. They are hardware code outside the scope of the port.
- PRV002 (the firmware never writes files) is not ported, because the port has no firmware.
  PRV001 is changed: a test checks that `src/` has no `std::net` socket code and that the crate has no
  dependencies, in place of the Python import scan.
- The CSV reader splits on commas and does not read quoted fields.
- Usage errors use the same exit code (2) but shorter help text than Python `argparse`. Option
  abbreviations work for `--format` and `--help` only.
- An error when `-o` cannot be written gives exit code 2 and one error line (the original stops with a
  Python traceback).

## Known false alerts and misses
The synthetic set includes these cases on purpose, so that the limits are visible:
- `drop_device.csv` (false alert): a dropped device has free fall, a 6 g impact, lands flat and stays still.
  The rules cannot tell this from a fall.
- `fall_then_move.csv` (miss): a person falls and then moves an arm (SD 0.15 g). FAL004 fails, so no alarm.
- `slow_slide.csv` (miss): a slow slide from a chair to the floor has a 1.5 g peak only. FAL002 fails.
- Long lie (LIE001) can find the slow slide, but it is off because it also alarms when a person lies in bed.

## What listed systems meet
UL 1637, Home Health Care Signaling Equipment (5th edition, 2017), is the standard that listed home health care
signaling systems meet. This project claims none of it. IEC 60601-1-11:2015+A1:2020 describes the home healthcare
environment that real home medical devices must survive; this project was not tested against it.

## Limits
- No accuracy figure applies to real use. The confusion table shows only how the rules act on synthetic data.
- The thresholds are starting values, not validated values.
- The port reads recorded CSV files only. It does not run on a device and does not sound an alarm.
- No gyroscope, no machine learning, no health measures.

## References
1. UL 1637, Home Health Care Signaling Equipment, 5th edition (2017).
2. IEC 60601-1-11:2015+A1:2020, home healthcare environment. Not verified.
3. Bourke, O'Brien, Lyons, "Evaluation of a threshold-based tri-axial accelerometer fall detection algorithm",
   Gait & Posture 26(2), 2007. Not verified.
4. W3C WCAG 2.2 (Recommendation, October 2023), SC 2.3.1 Three Flashes or Below Threshold.

All data is synthetic. No file in this repository comes from a real person or a real device.

## License
MIT. See `LICENSE`.

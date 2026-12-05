# Golden cases

Each folder is one case. The original Python project `private-fall-detector` made every file in it:
`python -m falldetect <cmd.txt>`, run from the root of this repository. The folder holds:

- `cmd.txt`: the command line after the program name.
- `stdout.txt`, `stderr.txt`: the output of the original, as is.
- `exit.txt`: the exit code of the original.

`tests/golden.rs` runs the same command line through the port and compares the three outputs exactly
(CRLF is changed to LF before the compare).

| Case | Kind | Input | Exit |
|---|---|---|---|
| `clean_walk_json` | clean | `samples/set/walk.csv` | 0 |
| `fall_forward_json` | fall | `samples/set/fall_forward.csv` | 1 |
| `planted_defects_json` | planted defects | drop (false alert), fall then move (miss), slow slide (miss) | 1 |
| `all_files_json` | full set | all 14 files of `samples/set/` | 1 |
| `text_mixed` | text report | cancelled, alarm, no fall | 1 |
| `evaluate_set` | evaluate | `samples/set/` (the demo output) | 0 |
| `evaluate_inputs` | evaluate | `golden/inputs/` (no expected outcomes, errors) | 1 |
| `edge_cut_13s_json` | edge | fall file cut at 13.5 s, before the decision time | 0 |
| `edge_cut_30s_json` | edge | fall file cut at 30 s, before the alarm | 1 |
| `edge_cut_30s_text` | edge | same, text report | 1 |
| `edge_short_file` | edge | 4 s file, shorter than calibration | 2 |
| `edge_cal002` | edge | device moves during calibration (CAL002) | 2 |
| `edge_bad_step` | edge | 0.03 s time step | 2 |
| `edge_missing_file` | edge | file that does not exist | 2 |

`samples/set/` is the synthetic set of the original (`generate`, seed 5). `golden/inputs/` holds files cut from
that set (`fall_cut_13s.csv`, `fall_cut_30s.csv`, `short_4s.csv`) and two small invented files
(`moving_cal.csv`, `bad_step.csv`).

All data is synthetic.

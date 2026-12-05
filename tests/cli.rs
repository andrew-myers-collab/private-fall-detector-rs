//! Input and option tests through the built program: each case gives the documented exit code.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_falldetect");

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("falldetect-rs-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_in(dir: &PathBuf, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(BIN).args(args).current_dir(dir).output().expect("run falldetect");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn sample(name: &str) -> String {
    format!("{}/samples/{}", env!("CARGO_MANIFEST_DIR"), name)
}

#[test]
fn analyze_fall_exits_1() {
    let dir = temp_dir("fall");
    let (code, stdout, _) = run_in(&dir, &["analyze", sample("fall_forward.csv").as_str()]);
    assert_eq!(code, 1);
    assert!(stdout.ends_with(": FALL at 14.00 s (impact 4.2 g, angle 85 deg, still) -> ALARM at 44.00 s\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn analyze_no_event_exits_0() {
    let dir = temp_dir("walk");
    let (code, stdout, _) = run_in(&dir, &["analyze", sample("set/walk.csv").as_str()]);
    assert_eq!(code, 0);
    assert!(stdout.ends_with("walk.csv: no fall\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_exits_2() {
    let dir = temp_dir("missing");
    let (code, stdout, stderr) = run_in(&dir, &["analyze", "no_such_file.csv"]);
    assert_eq!(code, 2);
    assert_eq!(stdout, "");
    assert_eq!(stderr.trim_end(), "error: no_such_file.csv: No such file or directory");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_file_exits_2() {
    let dir = temp_dir("empty");
    fs::write(dir.join("empty.csv"), "").unwrap();
    let (code, _, stderr) = run_in(&dir, &["analyze", "empty.csv"]);
    assert_eq!(code, 2);
    assert_eq!(stderr.trim_end(), "error: empty.csv: header must be t_s,ax,ay,az[,button]");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn header_only_exits_2() {
    let dir = temp_dir("header");
    fs::write(dir.join("h.csv"), "t_s,ax,ay,az,button\n").unwrap();
    let (code, _, stderr) = run_in(&dir, &["analyze", "h.csv"]);
    assert_eq!(code, 2);
    assert_eq!(stderr.trim_end(), "error: h.csv: no data rows");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bad_value_exits_2() {
    let dir = temp_dir("badvalue");
    fs::write(dir.join("b.csv"), "t_s,ax,ay,az\n0.00,0,0,1\n0.02,0,abc,1\n").unwrap();
    let (code, _, stderr) = run_in(&dir, &["analyze", "b.csv"]);
    assert_eq!(code, 2);
    assert_eq!(stderr.trim_end(), "error: b.csv:3: not a number");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wrong_column_count_exits_2() {
    let dir = temp_dir("columns");
    fs::write(dir.join("c.csv"), "t_s,ax,ay,az\n0.00,0,0\n").unwrap();
    let (code, _, stderr) = run_in(&dir, &["analyze", "c.csv"]);
    assert_eq!(code, 2);
    assert_eq!(stderr.trim_end(), "error: c.csv:2: expected 4 columns");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wrong_option_exits_2() {
    let dir = temp_dir("option");
    let (code, _, stderr) = run_in(&dir, &["analyze", "--bogus", sample("fall_forward.csv").as_str()]);
    assert_eq!(code, 2);
    assert!(stderr.contains("unrecognized arguments: --bogus"));
    let (code, _, _) = run_in(&dir, &["analyze", "--format", "xml", sample("fall_forward.csv").as_str()]);
    assert_eq!(code, 2);
    let (code, _, _) = run_in(&dir, &["analyze"]);
    assert_eq!(code, 2);
    let (code, _, _) = run_in(&dir, &["bogus"]);
    assert_eq!(code, 2);
    let (code, _, _) = run_in(&dir, &[]);
    assert_eq!(code, 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn evaluate_missing_directory_exits_1() {
    let dir = temp_dir("evalmissing");
    let (code, _, stderr) = run_in(&dir, &["evaluate", "no_such_dir"]);
    assert_eq!(code, 1);
    assert_eq!(stderr.trim_end(), "error: no directory no_such_dir");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn evaluate_empty_directory_exits_1() {
    let dir = temp_dir("evalempty");
    fs::create_dir_all(dir.join("set")).unwrap();
    let (code, stdout, _) = run_in(&dir, &["evaluate", "set"]);
    assert_eq!(code, 1);
    assert!(stdout.contains("0 file(s): 0 OK\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn prv004_no_file_without_o() {
    let dir = temp_dir("prv004");
    let csv = sample("fall_forward.csv");
    let (code, stdout, _) = run_in(&dir, &["analyze", csv.as_str(), "--format", "json"]);
    assert_eq!(code, 1);
    assert!(stdout.starts_with("{\n \"files\": [\n"));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let (code, stdout, _) = run_in(&dir, &["analyze", csv.as_str(), "-o", "report.txt"]);
    assert_eq!(code, 1);
    assert_eq!(stdout, "");
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["report.txt"]);
    let text = fs::read_to_string(dir.join("report.txt")).unwrap();
    assert!(text.ends_with("-> ALARM at 44.00 s\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_option_forms() {
    let dir = temp_dir("forms");
    let csv = sample("fall_forward.csv");
    let (_, a, _) = run_in(&dir, &["analyze", "--format=json", csv.as_str()]);
    let (_, b, _) = run_in(&dir, &["analyze", csv.as_str(), "--format", "json"]);
    assert_eq!(a, b);
    assert!(a.contains("\"peak_g\": 4.19"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn demo_exits_0() {
    let dir = temp_dir("demo");
    let (code, stdout, _) = run_in(&dir, &["demo"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("confusion: tp 5  fp 1  tn 6  fn 2\n14 file(s): 14 OK\n"));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let _ = fs::remove_dir_all(&dir);
}

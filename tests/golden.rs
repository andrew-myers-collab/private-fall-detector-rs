//! Golden tests: the port output equals the output of the original on the same input.
//! Each case folder in golden/ has cmd.txt, stdout.txt, stderr.txt and exit.txt.

use std::fs;

use private_fall_detector_rs::cli;

fn read_text(path: &str) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path, e));
    text.replace("\r\n", "\n")
}

fn check(case: &str) {
    let dir = format!("golden/{}", case);
    let cmd = read_text(&format!("{}/cmd.txt", dir));
    let args: Vec<String> = cmd.split_whitespace().map(|s| s.to_string()).collect();
    let out = cli::run(&args);
    let want_code: i32 = read_text(&format!("{}/exit.txt", dir)).trim().parse().unwrap();
    assert_eq!(out.stdout, read_text(&format!("{}/stdout.txt", dir)), "{}: stdout", case);
    assert_eq!(out.stderr, read_text(&format!("{}/stderr.txt", dir)), "{}: stderr", case);
    assert_eq!(out.code, want_code, "{}: exit code", case);
}

#[test]
fn golden_clean_walk_json() {
    check("clean_walk_json");
}

#[test]
fn golden_fall_forward_json() {
    check("fall_forward_json");
}

#[test]
fn golden_planted_defects_json() {
    check("planted_defects_json");
}

#[test]
fn golden_all_files_json() {
    check("all_files_json");
}

#[test]
fn golden_text_mixed() {
    check("text_mixed");
}

#[test]
fn golden_evaluate_set() {
    check("evaluate_set");
}

#[test]
fn golden_evaluate_inputs() {
    check("evaluate_inputs");
}

#[test]
fn golden_edge_cut_13s_json() {
    check("edge_cut_13s_json");
}

#[test]
fn golden_edge_cut_30s_json() {
    check("edge_cut_30s_json");
}

#[test]
fn golden_edge_cut_30s_text() {
    check("edge_cut_30s_text");
}

#[test]
fn golden_edge_short_file() {
    check("edge_short_file");
}

#[test]
fn golden_edge_cal002() {
    check("edge_cal002");
}

#[test]
fn golden_edge_bad_step() {
    check("edge_bad_step");
}

#[test]
fn golden_edge_missing_file() {
    check("edge_missing_file");
}

#[test]
fn every_golden_case_has_a_test() {
    let mut cases: Vec<String> = Vec::new();
    for entry in fs::read_dir("golden").unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().join("cmd.txt").is_file() {
            cases.push(name);
        }
    }
    cases.sort();
    assert_eq!(cases.len(), 14, "{:?}", cases);
}

#[test]
fn demo_prints_the_golden_summary() {
    let out = cli::run(&["demo".to_string()]);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, read_text("golden/evaluate_set/stdout.txt"));
}

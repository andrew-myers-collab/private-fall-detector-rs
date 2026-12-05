//! Command line: analyze, evaluate, demo. PRV004: it writes a file only to -o.

use std::fs;
use std::path::Path;

use crate::analysis::{analyze_rows, confusion, expected, text_lines, AnalyzeError, FileResult, Outcome};
use crate::input::read_csv;
use crate::report::json_report;

/// Text for stdout and stderr, and the exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    fn new() -> Output {
        Output {
            code: 0,
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    fn text(code: i32, stdout: String) -> Output {
        Output {
            code,
            stdout,
            stderr: String::new(),
        }
    }

    fn error(code: i32, stderr: String) -> Output {
        Output {
            code,
            stdout: String::new(),
            stderr,
        }
    }
}

const MAIN_USAGE: &str = "usage: falldetect [-h] {analyze,evaluate,demo} ...\n";
const ANALYZE_USAGE: &str = "usage: falldetect analyze [-h] [--format {text,json}] [-o OUT] csv [csv ...]\n";
const EVALUATE_USAGE: &str = "usage: falldetect evaluate [-h] dir\n";
const DEMO_USAGE: &str = "usage: falldetect demo [-h]\n";

const MAIN_HELP: &str = "\nLocal-only fall detector. Not a medical device.\n\n\
commands:\n  \
analyze   run the rules on each CSV\n  \
evaluate  analyze DIR and print the confusion table\n  \
demo      evaluate the committed synthetic set\n";

/// Folder of the committed synthetic set that the demo evaluates.
pub const DEMO_SET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/set");

fn usage_error(usage: &str, msg: &str) -> Output {
    Output::error(2, format!("{}falldetect: error: {}\n", usage, msg))
}

fn help(usage: &str, body: &str) -> Output {
    Output::text(0, format!("{}{}", usage, body))
}

/// Run one command line (without the program name).
pub fn run(args: &[String]) -> Output {
    let first = match args.first() {
        Some(a) => a.as_str(),
        None => return usage_error(MAIN_USAGE, "the following arguments are required: cmd"),
    };
    let rest = &args[1..];
    match first {
        "-h" | "--help" => help(MAIN_USAGE, MAIN_HELP),
        "analyze" => analyze_command(rest),
        "evaluate" => evaluate_command(rest),
        "demo" => demo_command(rest),
        "generate" => Output::error(
            2,
            "falldetect: error: generate is not in this port; use the original private-fall-detector\n"
                .to_string(),
        ),
        _ => usage_error(
            MAIN_USAGE,
            &format!(
                "argument cmd: invalid choice: '{}' (choose from analyze, evaluate, demo)",
                first
            ),
        ),
    }
}

fn analyze_command(rest: &[String]) -> Output {
    let mut files: Vec<String> = Vec::new();
    let mut json = false;
    let mut out_path: Option<String> = None;
    let mut only_files = false;
    let mut i = 0;
    while i < rest.len() {
        let a = rest[i].as_str();
        i += 1;
        if only_files || a == "-" || !a.starts_with('-') {
            files.push(a.to_string());
            continue;
        }
        if a == "--" {
            only_files = true;
            continue;
        }
        if a == "-h" || (a.len() > 2 && "--help".starts_with(a)) {
            return help(ANALYZE_USAGE, "");
        }
        if let Some(inline) = a.strip_prefix("-o") {
            if inline.is_empty() {
                match rest.get(i) {
                    Some(v) => out_path = Some(v.clone()),
                    None => return usage_error(ANALYZE_USAGE, "argument -o: expected one argument"),
                }
                i += 1;
            } else {
                out_path = Some(inline.to_string());
            }
            continue;
        }
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (a, None),
        };
        if name.len() > 2 && "--format".starts_with(name) {
            let value = match inline {
                Some(v) => v,
                None => {
                    let v = match rest.get(i) {
                        Some(v) => v.clone(),
                        None => {
                            return usage_error(ANALYZE_USAGE, "argument --format: expected one argument")
                        }
                    };
                    i += 1;
                    v
                }
            };
            match value.as_str() {
                "text" => json = false,
                "json" => json = true,
                _ => {
                    return usage_error(
                        ANALYZE_USAGE,
                        &format!("argument --format: invalid choice: '{}' (choose from text, json)", value),
                    )
                }
            }
            continue;
        }
        return usage_error(MAIN_USAGE, &format!("unrecognized arguments: {}", a));
    }
    if files.is_empty() {
        return usage_error(ANALYZE_USAGE, "the following arguments are required: csv");
    }
    analyze_files(&files, json, out_path.as_deref())
}

fn evaluate_command(rest: &[String]) -> Output {
    let mut dirs: Vec<&str> = Vec::new();
    for a in rest.iter() {
        if a == "-h" || a == "--help" {
            return help(EVALUATE_USAGE, "");
        }
        dirs.push(a.as_str());
    }
    match dirs.len() {
        0 => usage_error(EVALUATE_USAGE, "the following arguments are required: dir"),
        1 => evaluate_dir(dirs[0]),
        _ => usage_error(MAIN_USAGE, &format!("unrecognized arguments: {}", dirs[1..].join(" "))),
    }
}

fn demo_command(rest: &[String]) -> Output {
    match rest.first() {
        None => evaluate_dir(DEMO_SET),
        Some(a) if a == "-h" || a == "--help" => help(DEMO_USAGE, ""),
        Some(_) => usage_error(MAIN_USAGE, &format!("unrecognized arguments: {}", rest.join(" "))),
    }
}

/// Read and analyze one file. The error text is the line for stderr without "error: ".
pub fn analyze_file(path: &str) -> Result<crate::analysis::Analysis, String> {
    let rows = read_csv(path)?;
    match analyze_rows(&rows) {
        Ok(res) => Ok(res),
        Err(AnalyzeError::Calibration(e)) => Err(format!("{}: {}", path, e.message())),
        Err(AnalyzeError::TooShort) => Err("file shorter than the calibration time".to_string()),
    }
}

/// The analyze command. Exit 0 = no event, 1 = at least one FALL, 2 = CSV or calibration error.
pub fn analyze_files(paths: &[String], json: bool, out_path: Option<&str>) -> Output {
    let mut results: Vec<FileResult> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for path in paths {
        let res = match analyze_file(path) {
            Ok(r) => r,
            Err(msg) => return Output::error(2, format!("error: {}\n", msg)),
        };
        lines.extend(text_lines(path, &res));
        results.push(FileResult {
            file: path.clone(),
            events: res.events,
            outcome: res.outcome,
        });
    }
    let code = if results.iter().any(|r| !r.events.is_empty()) { 1 } else { 0 };
    let text = if json {
        // One confusion entry per distinct path, in first-seen order.
        let mut outcomes: Vec<(String, Option<Outcome>)> = Vec::new();
        for r in results.iter() {
            if !outcomes.iter().any(|entry| entry.0 == r.file) {
                outcomes.push((r.file.clone(), Some(r.outcome)));
            }
        }
        json_report(&results, &confusion(&outcomes))
    } else {
        lines.join("\n")
    };
    match out_path {
        Some(p) => match fs::write(p, format!("{}\n", text)) {
            Ok(()) => Output::text(code, String::new()),
            Err(e) => Output::error(2, format!("error: {}: {}\n", p, e)),
        },
        None => Output::text(code, format!("{}\n", text)),
    }
}

/// The evaluate command. Exit 0 = each file matches its expected outcome, 1 = otherwise.
pub fn evaluate_dir(dir: &str) -> Output {
    let folder = Path::new(dir);
    if !folder.is_dir() {
        return Output::error(1, format!("error: no directory {}\n", dir));
    }
    let mut names: Vec<String> = Vec::new();
    match fs::read_dir(folder) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.ends_with(".csv") {
                    names.push(name);
                }
            }
        }
        Err(e) => return Output::error(1, format!("error: {}: {}\n", dir, e)),
    }
    names.sort();
    let mut out = Output::new();
    let mut outcomes: Vec<(String, Option<Outcome>)> = Vec::new();
    let mut ok: usize = 0;
    for name in names.iter() {
        let full = folder.join(name).to_string_lossy().into_owned();
        let got: Option<Outcome> = match analyze_file(&full) {
            Ok(res) => Some(res.outcome),
            Err(_) => None,
        };
        let got_text = match got {
            Some(o) => o.as_str(),
            None => "error",
        };
        let exp_text = match expected(name) {
            Some(t) => t.0,
            None => "?",
        };
        let matched = got_text == exp_text;
        if matched {
            ok += 1;
        }
        outcomes.push((name.clone(), got));
        out.stdout.push_str(&format!(
            "{}  {}  expected {}  {}\n",
            name,
            got_text,
            exp_text,
            if matched { "OK" } else { "MISMATCH" }
        ));
    }
    let c = confusion(&outcomes);
    out.stdout.push_str(&format!(
        "confusion: tp {}  fp {}  tn {}  fn {}\n",
        c.tp, c.fp, c.tn, c.fneg
    ));
    let bad = names.len() - ok;
    let tail = if bad > 0 { format!(", {} mismatch", bad) } else { String::new() };
    out.stdout.push_str(&format!("{} file(s): {} OK{}\n", names.len(), ok, tail));
    out.stdout.push_str("Synthetic data only; not real-world accuracy.\n");
    out.code = if !names.is_empty() && bad == 0 { 0 } else { 1 };
    out
}

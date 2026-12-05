//! CSV input: t_s,ax,ay,az[,button] at 50 Hz.

use std::fs;
use std::io;
use std::path::Path;

/// One sample: time in s, acceleration in g, button (0 or 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub t: f64,
    pub ax: f64,
    pub ay: f64,
    pub az: f64,
    pub button: f64,
}

/// Read a CSV file. The error text has the path and, where it applies, the line number.
pub fn read_csv(path: &str) -> Result<Vec<Row>, String> {
    let p = Path::new(path);
    if p.is_dir() {
        let reason = if cfg!(windows) { "Permission denied" } else { "Is a directory" };
        return Err(format!("{}: {}", path, reason));
    }
    let bytes = match fs::read(p) {
        Ok(b) => b,
        Err(e) => return Err(format!("{}: {}", path, os_message(&e))),
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    parse_csv(path, &text)
}

fn os_message(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "No such file or directory".to_string(),
        io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => e.to_string(),
    }
}

fn parse_float(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// Parse CSV text. `path` is used in the error text only.
pub fn parse_csv(path: &str, text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    let header: Vec<String> = match lines.next() {
        Some(line) if !line.is_empty() => line.split(',').map(|h| h.trim().to_string()).collect(),
        _ => Vec::new(),
    };
    let names: Vec<&str> = header.iter().map(|h| h.as_str()).collect();
    let header_ok = names == ["t_s", "ax", "ay", "az"] || names == ["t_s", "ax", "ay", "az", "button"];
    if !header_ok {
        return Err(format!("{}: header must be t_s,ax,ay,az[,button]", path));
    }
    let ncols = names.len();
    let mut rows: Vec<Row> = Vec::new();
    for (idx, line) in lines.enumerate() {
        let n = idx + 2; // line number in the file
        if line.is_empty() {
            continue;
        }
        let rec: Vec<&str> = line.split(',').collect();
        if rec.len() != ncols {
            return Err(format!("{}:{}: expected {} columns", path, n, ncols));
        }
        let mut vals: Vec<f64> = Vec::with_capacity(5);
        for field in rec.iter() {
            match parse_float(field) {
                Some(v) => vals.push(v),
                None => return Err(format!("{}:{}: not a number", path, n)),
            }
        }
        if vals.len() == 4 {
            vals.push(0.0);
        }
        if let Some(last) = rows.last() {
            if (vals[0] - last.t - 0.02).abs() > 0.001 + 1e-9 {
                return Err(format!(
                    "{}:{}: time step must be 0.02 s +/- 0.001 (50 Hz)",
                    path, n
                ));
            }
        }
        rows.push(Row {
            t: vals[0],
            ax: vals[1],
            ay: vals[2],
            az: vals[3],
            button: vals[4],
        });
    }
    if rows.is_empty() {
        return Err(format!("{}: no data rows", path));
    }
    Ok(rows)
}

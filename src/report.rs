//! JSON report writer. It gives the same text as the original (indent 1, ASCII only).

use crate::analysis::{Confusion, FileResult};
use crate::rules::Event;

/// Float text in the shortest form that reads back to the same value, with ".0" on whole numbers.
pub fn py_float(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() };
    }
    let a = x.abs();
    if a != 0.0 && !(1e-4..1e16).contains(&a) {
        // exponent form, for example 1e-05 or 1.5e+16
        let text = format!("{:e}", x);
        let (mantissa, exp) = match text.split_once('e') {
            Some(parts) => parts,
            None => return text,
        };
        let (sign, digits) = match exp.strip_prefix('-') {
            Some(d) => ("-", d),
            None => ("+", exp),
        };
        let pad = if digits.len() < 2 { "0" } else { "" };
        return format!("{}e{}{}{}", mantissa, sign, pad, digits);
    }
    let text = format!("{}", x);
    if text.contains('.') {
        text
    } else {
        format!("{}.0", text)
    }
}

/// JSON string with the escapes of an ASCII-only writer.
pub fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units).iter() {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
        }
    }
    out.push('"');
    out
}

fn event_json(e: &Event) -> String {
    let mut s = String::new();
    s.push_str("    {\n");
    s.push_str(&format!("     \"t_s\": {},\n", py_float(e.t_s)));
    s.push_str(&format!("     \"id\": {},\n", json_str(&e.id)));
    s.push_str(&format!("     \"peak_g\": {},\n", py_float(e.peak_g)));
    s.push_str(&format!("     \"angle_deg\": {},\n", py_float(e.angle_deg)));
    s.push_str(&format!("     \"sd_g\": {}\n", py_float(e.sd_g)));
    s.push_str("    }");
    s
}

fn file_json(f: &FileResult) -> String {
    let mut s = String::new();
    s.push_str("  {\n");
    s.push_str(&format!("   \"file\": {},\n", json_str(&f.file)));
    if f.events.is_empty() {
        s.push_str("   \"events\": [],\n");
    } else {
        let items: Vec<String> = f.events.iter().map(event_json).collect();
        s.push_str("   \"events\": [\n");
        s.push_str(&items.join(",\n"));
        s.push_str("\n   ],\n");
    }
    s.push_str(&format!("   \"outcome\": {}\n", json_str(f.outcome.as_str())));
    s.push_str("  }");
    s
}

/// The `analyze --format json` report, without the final newline.
pub fn json_report(files: &[FileResult], c: &Confusion) -> String {
    let mut s = String::from("{\n");
    if files.is_empty() {
        s.push_str(" \"files\": [],\n");
    } else {
        let items: Vec<String> = files.iter().map(file_json).collect();
        s.push_str(" \"files\": [\n");
        s.push_str(&items.join(",\n"));
        s.push_str("\n ],\n");
    }
    s.push_str(" \"confusion\": {\n");
    s.push_str(&format!("  \"tp\": {},\n", c.tp));
    s.push_str(&format!("  \"fp\": {},\n", c.fp));
    s.push_str(&format!("  \"tn\": {},\n", c.tn));
    s.push_str(&format!("  \"fn\": {}\n", c.fneg));
    s.push_str(" }\n}");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_text_like_the_original() {
        assert_eq!(py_float(14.0), "14.0");
        assert_eq!(py_float(4.19), "4.19");
        assert_eq!(py_float(0.022), "0.022");
        assert_eq!(py_float(-0.0), "-0.0");
        assert_eq!(py_float(1e-5), "1e-05");
        assert_eq!(py_float(1.5e16), "1.5e+16");
        assert_eq!(py_float(f64::INFINITY), "Infinity");
    }

    #[test]
    fn string_escapes_are_ascii() {
        assert_eq!(json_str("a\u{8}\"c"), "\"a\\b\\\"c\"");
        assert_eq!(json_str("caf\u{e9}"), "\"caf\\u00e9\"");
    }
}

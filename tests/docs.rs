//! README and privacy checks of the port.

use std::fs;

const WARNING: &str = "> **WARNING:** This is a hobby reference design, not a medical device and not a medical \
alert system. It can miss a fall and it can alarm when no fall happened. It calls no one; it only sounds a \
local alarm. Do not rely on it in place of a listed personal emergency response system or medical advice.";

const CLAIMS: [&str; 11] = [
    "ul listed", "is listed", "is certified", "certified to", "complies with", "compliant", "meets ul",
    "approved", "guaranteed", "clinically", "fda cleared",
];

fn readme() -> String {
    fs::read_to_string("README.md").unwrap().replace("\r\n", "\n")
}

#[test]
fn readme_starts_with_warning() {
    let text = readme();
    let first = text.split("\n\n").next().unwrap();
    let joined: Vec<&str> = first.split_whitespace().collect();
    assert_eq!(joined.join(" "), WARNING);
}

#[test]
fn readme_has_required_sections() {
    let text = readme();
    assert!(text.contains("\n# "));
    assert!(text.contains("## Differences from the original"));
    assert!(text.contains("All data is synthetic."));
}

#[test]
fn no_claim_phrases_in_markdown() {
    for path in ["README.md", "golden/README.md"].iter() {
        let text = fs::read_to_string(path).unwrap().to_lowercase();
        for line in text.lines().filter(|l| !l.contains("warning")) {
            for phrase in CLAIMS.iter() {
                assert!(!line.contains(phrase), "{}: {}", path, phrase);
            }
        }
    }
}

#[test]
fn prv001_no_network_code_or_dependencies() {
    let forbidden = ["std::net", "TcpStream", "UdpSocket", "TcpListener"];
    for entry in fs::read_dir("src").unwrap().flatten() {
        let text = fs::read_to_string(entry.path()).unwrap();
        for word in forbidden.iter() {
            assert!(!text.contains(word), "{:?}: {}", entry.path(), word);
        }
    }
    let manifest = fs::read_to_string("Cargo.toml").unwrap().replace("\r\n", "\n");
    let deps = manifest.split("[dependencies]").nth(1).unwrap_or("");
    assert!(deps.trim().is_empty(), "the crate must have no dependencies");
}

//! The Sender's own log in the report (#280, spec #264, ADR 0054). The Sender writes a small capped log
//! (`sender.log` and `sender.previous.log`) into the same folder as the app's, in the app log's shape with the
//! module `sender`. This reads it, finds the Resolve and OFX host versions the Sender recorded on load, and the
//! Report seam puts its last lines in the report.
use std::path::Path;

/// The Sender's log files, oldest page first.
const PAGES: [&str; 2] = ["sender.previous.log", "sender.log"];

/// What a Sender line's module reads as: the third word of a line, after the time and the level.
const MODULE: &str = "sender:";

/// The Sender's log text in `dir`, oldest first. Empty when there is none (no Resolve has run the Sender).
pub fn read(dir: &Path) -> String {
    PAGES
        .iter()
        .filter_map(|name| std::fs::read(dir.join(name)).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

/// Whether `line` is one the Sender wrote.
pub fn is_sender_line(line: &str) -> bool {
    line.split_whitespace().nth(2) == Some(MODULE)
}

/// The Resolve row's label. The number comes from the OFX host's version fields (21.2.0.6 in Stage 0) and is not
/// yet confirmed to equal what Resolve's About box shows (#120's check), so the label says where it is from.
const RESOLVE_ROW: &str = "Resolve version (from OFX host)";

/// The Diagnostics rows for the Sender's log: the Resolve version and the OFX host version, from the latest
/// `host` line, each "unknown" when the Sender never recorded one (or the host did not say).
pub fn rows(text: &str) -> Vec<(String, String)> {
    let host = text
        .lines()
        .rev()
        .filter(|l| is_sender_line(l))
        .find_map(|l| l.split_once("sender: host ").map(|(_, rest)| rest));
    let value = |key: &str| {
        host.and_then(|h| {
            h.split_whitespace()
                .find_map(|word| word.strip_prefix(key)?.strip_prefix('='))
        })
        .filter(|v| !v.is_empty())
        .map_or_else(|| "unknown".to_string(), |v| v.replace('_', " "))
    };
    vec![
        (RESOLVE_ROW.to_string(), value("resolve")),
        ("OFX host version".to_string(), value("ofx_api")),
    ]
}

//! The Report seam (#275, spec #264, ADR 0054): everything "Report a problem" says, built from plain values, with
//! no GPU, no Window and no file or network access. It takes the build, a description of the machine, the log's
//! text and the user's sentence, and returns the report text (the **Diagnostics** and what the user said), the
//! GitHub issue link and, when the text is too long for a link, the whole text for the clipboard.
//!
//! Redaction happens once, here, over the finished report: whatever a later ticket adds to the table or the log,
//! a home folder, a user name or a path cannot get out (colourists work under NDA and the issue is public).
//!
//! A row is one more entry in [`Machine::extra`], and a section is one more call in `build_text`. The OS row is
//! named `OS` and sits in a two-column table so a workflow can read it.
use crate::build_info::Build;
use crate::links;
use crate::sender_log;

/// The longest issue link the app opens. Windows' link opener and some browsers refuse about 2,000 characters,
/// and GitHub allows more, so the least of them is the limit.
pub const MAX_URL_LEN: usize = 2000;

/// How many of the Sender log's last lines the report carries (#280).
const SENDER_LOG_LINES: usize = 15;

/// How many lines the report keeps from the start of the Sender's latest session (its load: version, host, GPUs),
/// which the last lines alone would push out.
const SENDER_LOG_HEAD_LINES: usize = 12;

/// What the Machine is, as text, and who it belongs to (so the report can leave the owner out).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// The operating system's family: `Linux`, `macOS` or `Windows`. The OS row, which a workflow reads.
    pub os: String,
    pub os_version: String,
    pub cpu: String,
    pub gpu: String,
    pub driver: String,
    /// The graphics backend wgpu uses (Vulkan, Metal, Dx12).
    pub backend: String,
    /// Whether the Sender is driving the Feed.
    pub sender: String,
    /// More rows for the Diagnostics table, in order: `(item, value)`.
    pub extra: Vec<(String, String)>,
    /// The user's home folder, never printed: it is what is replaced with `~`.
    pub home: String,
    /// The user's name, never printed: it is what is replaced with `<user>`.
    pub user: String,
}

/// What a report is made from.
pub struct Input<'a> {
    pub build: &'a Build,
    pub machine: &'a Machine,
    /// The log's text, in the format `log.rs` writes: a timestamp, the level, the module and the message.
    pub log: &'a str,
    /// What the user said happened, or empty.
    pub sentence: &'a str,
}

/// What Report a problem shows and does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The issue title: `[Report][<OS>]` and a short line (#276). Redacted like the text.
    pub title: String,
    /// The whole report, redacted: what the preview shows.
    pub text: String,
    /// The GitHub link that fills in the issue. Never longer than [`MAX_URL_LEN`].
    pub url: String,
    /// The whole text for the clipboard when it did not fit in the link, else None.
    pub clipboard: Option<String>,
    pub too_long: bool,
}

/// The heading of the backtrace section; the Crash report's reader finds the backtrace by it.
pub const BACKTRACE_HEADING: &str = "## Backtrace";

/// The line the link carries when the text did not fit in it.
const PASTE_LINE: &str = "The details were too long for a link and are on your clipboard: paste them here (Ctrl+V, or Cmd+V on a Mac).";

/// The report for `input`.
pub fn report(input: &Input) -> Report {
    finish(input, build_text(input, None))
}

/// The report for a crash (#278): the same, with the backtrace as its own section, redacted with the rest.
pub fn report_with_backtrace(input: &Input, backtrace: &str) -> Report {
    finish(input, build_text(input, Some(backtrace)))
}

fn finish(input: &Input, text: String) -> Report {
    let text = redact(&text, input.machine);
    let title = redact(&title(input), input.machine);
    let url = links::new_issue(&title, &text);
    if url.len() <= MAX_URL_LEN {
        return Report {
            title,
            text,
            url,
            clipboard: None,
            too_long: false,
        };
    }
    Report {
        url: links::new_issue(&title, PASTE_LINE),
        title,
        clipboard: Some(text.clone()),
        text,
        too_long: true,
    }
}

/// The longest summary the title carries after the prefix, in characters.
const TITLE_SUMMARY_MAX: usize = 60;

/// `[Report][<OS>] ` and the first line of what the user said (cut short), or `Problem report`. The OS in the
/// title keeps an issue identifiable when the OS-label workflow does not run or the table is edited (#276).
fn title(input: &Input) -> String {
    let first = input
        .sentence
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty());
    let summary: String = first
        .unwrap_or("Problem report")
        .chars()
        .take(TITLE_SUMMARY_MAX)
        .collect();
    format!(
        "[Report][{}] {}",
        cell(&input.machine.os),
        summary.trim_end()
    )
}

/// The lines of `log` marked as warnings or errors (a panic is logged as an error), oldest first.
pub fn problems(log: &str) -> Vec<&str> {
    log.lines()
        .filter(|l| {
            l.split_whitespace()
                .nth(1)
                .is_some_and(|level| level == "WARN" || level == "ERROR")
        })
        .collect()
}

fn build_text(input: &Input, backtrace: Option<&str>) -> String {
    let m = input.machine;
    let mut out = String::from("## Diagnostics\n\n| Item | Value |\n|---|---|\n");
    let mut row =
        |item: &str, value: &str| out.push_str(&format!("| {item} | {} |\n", cell(value)));
    row("App version", &input.build.version);
    row("Feed protocol", &input.build.protocol);
    row("OS", &m.os);
    row("OS version", &m.os_version);
    row("CPU", &m.cpu);
    row("GPU", &m.gpu);
    row("Driver", &m.driver);
    row("Graphics backend", &m.backend);
    row("Sender", &m.sender);
    for (item, value) in &m.extra {
        row(item, value);
    }
    out.push_str("\n## What happened\n\n");
    let said = input.sentence.trim();
    out.push_str(if said.is_empty() {
        "(Nothing added.)"
    } else {
        said
    });
    out.push_str("\n\n## Errors and warnings\n\n");
    let lines = problems(input.log);
    if lines.is_empty() {
        out.push_str("None in the log.\n");
    } else {
        out.push_str("```\n");
        for line in condense(&lines) {
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("```\n");
    }
    if let Some(trace) = backtrace {
        out.push_str(&format!("\n{BACKTRACE_HEADING}\n\n```\n"));
        out.push_str(trace.trim_end());
        out.push_str("\n```\n");
    }
    out.push_str("\n## Sender log\n\n");
    let sender: Vec<&str> = input
        .log
        .lines()
        .filter(|l| sender_log::is_sender_line(l))
        .collect();
    if sender.is_empty() {
        out.push_str("The Sender has not logged anything on this machine.\n");
    } else {
        out.push_str("```\n");
        for line in sender_excerpt(&sender) {
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("```\n");
    }
    out
}

/// The Sender lines a report carries: the start of its latest session (the load, with the versions and GPUs) and
/// its last lines, with a note where lines were left out.
fn sender_excerpt(lines: &[&str]) -> Vec<String> {
    let tail_from = lines.len().saturating_sub(SENDER_LOG_LINES);
    let session = lines
        .iter()
        .rposition(|l| l.contains("sender: loaded Sender"))
        .unwrap_or(tail_from);
    let head_to = (session + SENDER_LOG_HEAD_LINES).min(lines.len());
    if session >= tail_from || head_to >= tail_from {
        let from = session.min(tail_from);
        return lines[from..].iter().map(|l| l.to_string()).collect();
    }
    let mut out: Vec<String> = lines[session..head_to]
        .iter()
        .map(|l| l.to_string())
        .collect();
    out.push(format!("... {} lines left out ...", tail_from - head_to));
    out.extend(lines[tail_from..].iter().map(|l| l.to_string()));
    out
}

/// `lines` with a message that repeats (the same words, whatever its numbers) cut to its first and last
/// occurrence and a count between them: one "frames lost" warning a second would otherwise fill the report.
fn condense(lines: &[&str]) -> Vec<String> {
    // The message is what follows the time, the level and the module; its digits are dropped so a counter does not make it new.
    let key = |l: &str| -> String {
        l.split_whitespace()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_ascii_digit())
            .collect()
    };
    let mut seen: Vec<(String, usize, usize)> = Vec::new(); // key, first index, last index
    let mut counts: Vec<usize> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let k = key(l);
        match seen.iter().position(|(sk, _, _)| *sk == k) {
            Some(p) => {
                seen[p].2 = i;
                counts[p] += 1;
            }
            None => {
                seen.push((k, i, i));
                counts.push(1);
            }
        }
    }
    let mut out = Vec::new();
    for ((_, first, last), n) in seen.iter().zip(counts) {
        out.push(lines[*first].to_string());
        if n > 2 {
            out.push(format!("   ... {} similar lines left out ...", n - 2));
        }
        if n > 1 {
            out.push(lines[*last].to_string());
        }
    }
    out
}

/// A table cell: one line, with a pipe escaped, so a value cannot break the table.
fn cell(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

/// The shortest user name replaced as a word.
const MIN_USER_NAME: usize = 3;

/// `text` with the home folder, the user name and every path taken out.
fn redact(text: &str, machine: &Machine) -> String {
    let mut text = text.to_string();
    let home = machine.home.trim_end_matches(['/', '\\']);
    if !home.is_empty() {
        for form in [
            home.to_string(),
            home.replace('\\', "/"),
            home.replace('/', "\\"),
        ] {
            text = text.replace(&form, "~");
        }
    }
    // A name of one or two letters would mangle ordinary words; the home folder and the paths cover it.
    if machine.user.trim().chars().count() >= MIN_USER_NAME {
        text = replace_word(&text, &machine.user, "<user>");
    }
    text.split_inclusive('\n').map(drop_paths).collect()
}

/// Every whole-word, case-insensitive occurrence of `word` in `text` replaced with `with`.
fn replace_word(text: &str, word: &str, with: &str) -> String {
    let word = word.trim();
    if word.is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let needle = word.to_lowercase();
    // Lowercasing can change a text's byte lengths (rare letters); then the positions do not line up and the
    // safe answer is a plain replace of the exact text.
    if lower.len() != text.len() {
        return text.replace(word, with);
    }
    let word_char = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut last = 0;
    for (i, _) in lower.match_indices(&needle) {
        let end = i + needle.len();
        let before = text[..i].chars().next_back();
        let after = text[end..].chars().next();
        if i >= last && !before.is_some_and(word_char) && !after.is_some_and(word_char) {
            out.push_str(&text[last..i]);
            out.push_str(with);
            last = end;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// How many more words a rooted path with no clear end (no extension, no colon) takes after its first word.
const UNENDED_PATH_WORDS: usize = 2;
/// How far ahead (in words) a rooted path looks for its end across spaces.
const PATH_LOOKAHEAD: usize = 8;

/// One line with each path replaced by `<path>`. A rooted path (`/home/..`, `~/..`, `C:\..`) may hold spaces (a
/// project's folder), so it runs to the word that ends it: one ending in a file extension, or in a colon (the
/// "path: message" form), if that comes within [`PATH_LOOKAHEAD`] words. With no such end it takes only
/// [`UNENDED_PATH_WORDS`] more words (and stops at a word ending a clause), so it cannot swallow the rest of the
/// line. A relative word with a separator (`Projects/ClientX/grade`) is one path on its own.
fn drop_paths(line: &str) -> String {
    let mut pieces: Vec<&str> = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        let blank = rest.starts_with(char::is_whitespace);
        let len = rest
            .find(|c: char| c.is_whitespace() != blank)
            .unwrap_or(rest.len());
        let (piece, tail) = rest.split_at(len);
        pieces.push(piece);
        rest = tail;
    }
    let mut out = String::new();
    let mut i = 0;
    while i < pieces.len() {
        let piece = pieces[i];
        let blank = piece.starts_with(char::is_whitespace);
        if blank || piece == "|" || !(starts_path(piece) || is_relative_path(piece)) {
            out.push_str(piece);
            i += 1;
            continue;
        }
        let mut last = i;
        if starts_path(piece) && !ends_path(piece) {
            last = path_end(&pieces, i);
        }
        out.push_str("<path>");
        out.push_str(path_tail(pieces[last]));
        i = last + 1;
    }
    out
}

/// The index of the last word of the rooted path that starts at `pieces[start]` (words are the even indexes,
/// the gaps between them the odd ones).
fn path_end(pieces: &[&str], start: usize) -> usize {
    let continues =
        |j: usize| j < pieces.len() && !pieces[j - 1].contains('\n') && pieces[j] != "|";
    let mut j = start + 2;
    while continues(j) && (j - start) / 2 <= PATH_LOOKAHEAD {
        if ends_path(pieces[j]) {
            return j;
        }
        j += 2;
    }
    // No end found: a few more words at most, not past a word that closes a clause.
    let closes = |w: &str| w.ends_with([',', ';', '.', ')', ']']);
    let mut last = start;
    let mut j = start + 2;
    while continues(j) && (last - start) / 2 < UNENDED_PATH_WORDS && !closes(pieces[last]) {
        last = j;
        j += 2;
    }
    last
}

/// A word with a folder separator but no root, like `Projects/ClientX/grade` or `src/main.rs:12:5`. Short words
/// and plain numbers (`N/A`, `24/1`) are not paths.
fn is_relative_path(word: &str) -> bool {
    let w = word.trim_matches(|c: char| "\"'()[]<>,;:".contains(c));
    if !(w.contains('/') || w.contains('\\')) || w.starts_with(['/', '\\']) {
        return false;
    }
    if w.chars().all(|c| c.is_ascii_digit() || "/\\.".contains(c)) {
        return false;
    }
    w.chars().count() >= 4 || has_extension(w)
}

/// Whether a word begins an absolute or home path, or a Windows drive or share path.
fn starts_path(word: &str) -> bool {
    let w = word.trim_start_matches(['"', '\'', '(', '[', '<', '=']);
    let mut chars = w.chars();
    let first = chars.next();
    let second = chars.next();
    let third = chars.next();
    w.starts_with('/') && w.len() > 1
        || w.starts_with("~/")
        || w.starts_with("~\\")
        || w.starts_with("\\\\")
        || w.starts_with("./")
        || w.starts_with("../")
        || (first.is_some_and(|c| c.is_ascii_alphabetic())
            && second == Some(':')
            && matches!(third, Some('\\') | Some('/')))
}

/// Whether `word` ends with `.ext` (letters and digits), optionally followed by `:line` and `:column`.
fn has_extension(word: &str) -> bool {
    let mut w = word.trim_end_matches(|c: char| "\"'()[]<>,;:".contains(c));
    while let Some((head, last)) = w.rsplit_once(':') {
        if !last.is_empty() && last.chars().all(|c| c.is_ascii_digit()) {
            w = head;
        } else {
            break;
        }
    }
    match w.rsplit_once('.') {
        Some((head, ext)) => {
            !head.is_empty()
                && !head.ends_with(['/', '\\'])
                && (1..=5).contains(&ext.len())
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
        }
        None => false,
    }
}

/// Whether this word ends the path that is being dropped.
fn ends_path(word: &str) -> bool {
    word.ends_with(':') || has_extension(word)
}

/// The punctuation a path word ends with, which stays when the path goes (a colon, a comma, a bracket).
fn path_tail(word: &str) -> &str {
    let body = word.trim_end_matches(|c: char| ":,;)]\"'>".contains(c));
    &word[body.len()..]
}

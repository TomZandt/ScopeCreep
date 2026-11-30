//! The Report seam (#275, spec #264, ADR 0054): a build, a machine description, the log text and the user's
//! sentence in; the report text, the issue link and the clipboard fallback out. Pure: no GPU, no Window.
use scopecreep::build_info::Build;
use scopecreep::report::{self, Input, MAX_URL_LEN, Machine};

fn machine() -> Machine {
    Machine {
        os: "Linux".into(),
        os_version: "Arch Linux".into(),
        cpu: "AMD Ryzen 9 7950X".into(),
        gpu: "NVIDIA GeForce RTX 4090".into(),
        driver: "NVIDIA 570.133".into(),
        backend: "Vulkan".into(),
        sender: "connected".into(),
        extra: Vec::new(),
        home: "/home/jane".into(),
        user: "jane".into(),
    }
}

const LOG: &str = "\
2026-11-27T10:00:00.000000Z  INFO scopecreep: started
2026-11-27T10:00:01.000000Z  WARN scopecreep: cannot remember the pages: disk full
2026-11-27T10:00:02.000000Z  INFO scopecreep: still fine
2026-11-27T10:00:03.000000Z ERROR scopecreep: graphics error: device lost
2026-11-27T10:00:04.000000Z ERROR scopecreep: panic: index out of bounds
";

fn run(log: &str, sentence: &str) -> report::Report {
    report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &machine(),
        log,
        sentence,
    })
}

#[test]
fn the_report_has_a_stable_diagnostics_table_with_a_named_os_row() {
    let r = run(LOG, "");
    assert!(
        r.text
            .contains("## Diagnostics\n\n| Item | Value |\n|---|---|\n")
    );
    for row in [
        "| App version | 1.2.3 |",
        "| Feed protocol | 1.2 |",
        "| OS | Linux |",
        "| CPU | AMD Ryzen 9 7950X |",
        "| GPU | NVIDIA GeForce RTX 4090 |",
        "| Driver | NVIDIA 570.133 |",
        "| Graphics backend | Vulkan |",
        "| Sender | connected |",
    ] {
        assert!(
            r.text.contains(&format!("{row}\n")),
            "missing {row}\n{}",
            r.text
        );
    }
}

#[test]
fn a_later_row_is_added_to_the_table_by_the_machine_description() {
    let mut m = machine();
    m.extra.push(("Resolve".into(), "21.1".into()));
    let r = report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &m,
        log: "",
        sentence: "",
    });
    assert!(r.text.contains("| Resolve | 21.1 |\n"));
}

#[test]
fn the_errors_and_warnings_are_pulled_from_the_log_and_nothing_else() {
    let r = run(LOG, "");
    assert!(r.text.contains("## Errors and warnings"));
    for line in [
        "WARN scopecreep: cannot remember the pages: disk full",
        "ERROR scopecreep: graphics error: device lost",
        "ERROR scopecreep: panic: index out of bounds",
    ] {
        assert!(r.text.contains(line), "missing {line}");
    }
    assert!(!r.text.contains("still fine"));
    assert!(!r.text.contains("started"));
}

#[test]
fn a_log_with_no_errors_says_so() {
    let r = run(
        "2026-11-27T10:00:00.000000Z  INFO scopecreep: started\n",
        "",
    );
    assert!(r.text.contains("None in the log."));
}

#[test]
fn the_users_sentence_goes_under_what_happened() {
    let r = run(LOG, "The waveform froze after I changed timeline");
    assert!(
        r.text
            .contains("## What happened\n\nThe waveform froze after I changed timeline\n")
    );
    let none = run(LOG, "  ");
    assert!(none.text.contains("## What happened\n\n(Nothing added.)\n"));
}

#[test]
fn a_short_report_goes_in_the_link_and_needs_no_clipboard() {
    let r = run(LOG, "froze");
    assert!(!r.too_long);
    assert_eq!(r.clipboard, None);
    assert!(
        r.url
            .starts_with("https://github.com/TomZandt/ScopeCreep/issues/new?")
    );
    assert!(r.url.contains("body="));
    assert!(r.url.contains("App%20version"));
    assert!(r.url.len() <= MAX_URL_LEN);
    assert!(
        r.url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.~%?=&:/".contains(&b))
    );
}

#[test]
fn a_report_too_long_for_a_link_goes_whole_on_the_clipboard_with_a_line_to_paste_it() {
    let long: String = (0..400)
        // Different words each time: a message that repeats is cut down in the report, and this one must be long.
        .map(|i| {
            let word: String = (0..4)
                .map(|d| (b'a' + ((i / 26usize.pow(d)) % 26) as u8) as char)
                .collect();
            format!("2026-11-27T10:00:00.000000Z ERROR scopecreep: failure {word}\n")
        })
        .collect();
    let r = run(&long, "");
    assert!(r.too_long);
    assert_eq!(r.clipboard.as_deref(), Some(r.text.as_str()));
    assert!(
        r.url.len() <= MAX_URL_LEN,
        "the link stays short: {}",
        r.url.len()
    );
    assert!(r.url.contains("paste"), "the link tells the user to paste");
    assert!(
        r.text.contains(
            long.lines()
                .last()
                .unwrap()
                .split("scopecreep: ")
                .nth(1)
                .unwrap()
        ),
        "the text itself is whole"
    );
}

#[test]
fn a_home_folder_user_name_or_path_never_appears_in_a_report() {
    let log = "\
2026-11-27T10:00:00.000000Z  WARN scopecreep: cannot read /home/jane/Grades/Client Secret Film/clip_001.mov: gone
2026-11-27T10:00:01.000000Z ERROR scopecreep: cannot remember the pages: /home/jane/.config/scopecreep/pages: denied
2026-11-27T10:00:02.000000Z ERROR scopecreep: Jane opened C:\\Users\\jane\\Videos\\Reel.mxf and /Volumes/Client Name/Drive/rushes.mov
2026-11-27T10:00:03.000000Z ERROR scopecreep: panicked at src/main.rs:1204:9: oops
";
    let r = run(
        log,
        "It broke when jane opened /Volumes/NDA Job/rushes.mov again",
    );
    let t = &r.text;
    for secret in [
        "/home/jane",
        "jane",
        "Jane",
        "Client Secret Film",
        "clip_001",
        "Client Name",
        "Drive/",
        "rushes",
        "C:\\Users",
        "Videos",
        "Reel",
        "NDA Job",
        ".config/scopecreep",
        "src/main.rs",
    ] {
        assert!(!t.contains(secret), "{secret:?} leaked:\n{t}");
        assert!(
            !r.url
                .to_lowercase()
                .contains(&secret.to_lowercase().replace(' ', "%20")),
            "{secret:?} leaked into the link"
        );
    }
    assert!(t.contains("cannot read"), "the words around a path stay");
    assert!(t.contains("panicked at"), "the words around a path stay");
    assert!(t.contains("oops"), "text after a path in a panic stays");
    // The table keeps its shape.
    assert!(t.contains("| Sender | connected |\n"));
}

#[test]
fn the_user_name_is_redacted_only_as_a_whole_word() {
    let mut m = machine();
    m.user = "tom".into();
    let r = report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &m,
        log: "2026-11-27T10:00:00.000000Z ERROR scopecreep: tomorrow is automatic, Tom\n",
        sentence: "",
    });
    assert!(r.text.contains("tomorrow is automatic"));
    assert!(!r.text.contains(", Tom"));
}

#[test]
fn a_pipe_in_a_value_does_not_break_the_table() {
    let mut m = machine();
    m.gpu = "Some | GPU\nsecond line".into();
    let r = report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &m,
        log: "",
        sentence: "",
    });
    assert!(r.text.contains("| GPU | Some \\| GPU second line |\n"));
}

#[test]
fn the_title_starts_with_the_report_prefix_and_the_os_and_the_link_carries_it() {
    let r = run(LOG, "Feed stalled on Resolve 21.1\nsecond line");
    assert_eq!(r.title, "[Report][Linux] Feed stalled on Resolve 21.1");
    assert!(
        r.url
            .contains("title=%5BReport%5D%5BLinux%5D%20Feed%20stalled")
    );
    assert_eq!(run(LOG, "").title, "[Report][Linux] Problem report");
    let mut m = machine();
    m.os = "Windows".into();
    let w = report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &m,
        log: "",
        sentence: "",
    });
    assert!(w.title.starts_with("[Report][Windows] "));
    let long = run(LOG, &"x".repeat(500));
    assert!(long.title.chars().count() <= 80, "{}", long.title);
}

#[test]
fn the_link_opens_the_issue_template_whose_labels_github_applies() {
    let r = run(LOG, "");
    assert!(r.url.contains("?template=problem-report.md&"));
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.github/ISSUE_TEMPLATE/problem-report.md"
    );
    let template = std::fs::read_to_string(path).expect("the issue template exists");
    assert!(
        template.contains("labels: user-report, needs-triage"),
        "{template}"
    );
    // A too-long report still opens the template, with the title.
    let long: String = (0..400)
        .map(|i| format!("2026-11-27T10:00:00.000000Z ERROR scopecreep: failure number {i}\n"))
        .collect();
    let t = run(&long, "");
    assert!(t.url.contains("template=problem-report.md"));
    assert!(t.url.contains("title=%5BReport%5D"));
}

#[test]
fn a_user_name_in_the_sentence_never_reaches_the_title() {
    let r = run(LOG, "jane could not open /home/jane/x.mov");
    assert!(!r.title.to_lowercase().contains("jane"), "{}", r.title);
    assert!(!r.title.contains("/home"), "{}", r.title);
}

#[test]
fn a_relative_path_with_no_extension_or_root_is_dropped() {
    let r = run(
        "2026-11-27T10:00:00.000000Z ERROR scopecreep: cannot open Projects/ClientX/grade now\n",
        "",
    );
    assert!(!r.text.contains("ClientX"), "leaked:\n{}", r.text);
    assert!(r.text.contains("cannot open <path> now"), "{}", r.text);
}

#[test]
fn short_ratios_and_plain_numbers_are_not_taken_for_paths() {
    let r = run(
        "2026-11-27T10:00:00.000000Z  WARN scopecreep: rate 24/1 gamma N/A\n",
        "",
    );
    assert!(r.text.contains("rate 24/1 gamma N/A"), "{}", r.text);
}

#[test]
fn a_path_with_spaces_and_no_end_does_not_swallow_the_line() {
    let r = run(
        "2026-11-27T10:00:00.000000Z ERROR scopecreep: cannot open /home/jane/Grades/Secret Film Final and then the device was lost badly\n",
        "",
    );
    let t = &r.text;
    for secret in ["Grades", "Secret", "Film"] {
        assert!(!t.contains(secret), "{secret:?} leaked:\n{t}");
    }
    assert!(
        t.contains("the device was lost badly"),
        "over-redacted:\n{t}"
    );
}

#[test]
fn a_one_or_two_letter_user_name_does_not_mangle_ordinary_words() {
    let mut m = machine();
    m.user = "al".into();
    m.home = "/home/al".into();
    let r = report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine: &m,
        log: "2026-11-27T10:00:00.000000Z ERROR scopecreep: al is a name, all is well, cannot read /home/al/x\n",
        sentence: "",
    });
    assert!(r.text.contains("all is well"), "{}", r.text);
    assert!(!r.text.contains("/home/al"), "{}", r.text);
}

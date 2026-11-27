//! The app's log (#275, spec #264, ADR 0054): a rolling file of about 3 MB, always on, with errors, warnings and
//! panics marked so the Report seam can pull them out. Tested through `tracing` into a folder, as the app uses it.
use scopecreep::log::{self, CappedFile};
use scopecreep::report;
use std::io::Write;

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scopecreep-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn errors_and_warnings_land_in_the_file_marked_and_the_report_pulls_them_out() {
    let dir = folder("marked");
    let file = CappedFile::open(&dir, log::CAP_BYTES).unwrap();
    tracing::subscriber::with_default(log::subscriber(file, false), || {
        tracing::info!("started");
        tracing::warn!("cannot remember the pages: disk full");
        tracing::error!("graphics error: device lost");
    });
    let text = log::read(&dir);
    let problems = report::problems(&text);
    assert_eq!(problems.len(), 2, "only the warning and the error: {text}");
    assert!(problems[0].contains("WARN") && problems[0].contains("disk full"));
    assert!(problems[1].contains("ERROR") && problems[1].contains("device lost"));
    assert!(text.contains("started"), "information is kept too");
    assert!(
        !text.contains("\u{1b}["),
        "no colour codes in a file: {text:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_log_never_grows_past_its_cap_and_keeps_the_newest_lines() {
    let dir = folder("cap");
    let cap = 10_000;
    let mut file = CappedFile::open(&dir, cap).unwrap();
    for i in 0..2_000 {
        writeln!(file, "line {i:05} {}", "x".repeat(40)).unwrap();
    }
    file.flush().unwrap();
    let total: u64 = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    assert!(total <= cap, "{total} bytes on disk against a cap of {cap}");
    let text = log::read(&dir);
    assert!(text.contains("line 01999"), "the newest line is kept");
    assert!(!text.contains("line 00000"), "the oldest is gone");
    assert!(text.find("line 01990").unwrap() < text.find("line 01999").unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_second_launch_adds_to_the_log_rather_than_replacing_it() {
    let dir = folder("append");
    writeln!(CappedFile::open(&dir, log::CAP_BYTES).unwrap(), "first run").unwrap();
    writeln!(
        CappedFile::open(&dir, log::CAP_BYTES).unwrap(),
        "second run"
    )
    .unwrap();
    let text = log::read(&dir);
    assert!(text.contains("first run") && text.contains("second run"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_panic_is_logged_as_an_error() {
    let dir = folder("panic");
    let file = CappedFile::open(&dir, log::CAP_BYTES).unwrap();
    log::install_panic_hook();
    tracing::subscriber::with_default(log::subscriber(file, false), || {
        let _ = std::panic::catch_unwind(|| panic!("the waveform fell over"));
    });
    let text = log::read(&dir);
    let problems = report::problems(&text);
    assert_eq!(problems.len(), 1, "{text}");
    assert!(problems[0].contains("ERROR") && problems[0].contains("panic"));
    assert!(problems[0].contains("the waveform fell over"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reading_a_folder_with_no_log_gives_an_empty_text() {
    assert_eq!(log::read(&folder("none")), "");
}

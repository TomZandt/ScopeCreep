//! The panic hook's Crash report (#278, spec #264, ADR 0054): a forced panic leaves a Crash report with the
//! backtrace and no path, user name or project name. Its own test binary, as the hook is process-wide.
use scopecreep::crash;

#[test]
fn a_forced_panic_leaves_a_crash_report_with_a_backtrace_and_no_path() {
    let root = std::env::temp_dir().join(format!("scopecreep-crash-hook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    crash::install_hook(root.clone(), root.join("logs"));
    let _ = std::panic::catch_unwind(|| panic!("the grade is gone"));
    let file = std::fs::read_dir(root.join("crashes"))
        .expect("the crashes folder exists")
        .filter_map(|e| e.ok())
        .find(|e| e.path().extension().is_some_and(|x| x == "md"))
        .expect("a Crash report was written");
    let text = std::fs::read_to_string(file.path()).unwrap();
    assert!(
        text.contains("## Diagnostics") && text.contains("## Backtrace"),
        "{text}"
    );
    let home = std::env::var("HOME").unwrap_or_default();
    if !home.is_empty() {
        assert!(!text.contains(&home), "the home folder leaked: {text}");
    }
    assert!(!text.contains(".rs:"), "no source path: {text}");
    assert!(crash::take_unseen(&root).is_some());
}

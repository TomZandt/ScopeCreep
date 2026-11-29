//! The Sender's log in the report (#280, spec #264, ADR 0054): the app reads the log the Sender wrote into the log
//! folder, shows the Resolve and OFX host versions (or "unknown"), and puts the log's last lines in the report.
//! Pure but for the one folder read: no GPU, no Window.
use scopecreep::build_info::Build;
use scopecreep::report::{self, Input, Machine};
use scopecreep::sender_log;

const SENDER_LOG: &str = "\
2026-11-27T10:00:00Z INFO sender: loaded Sender 0.4.0 gpu=CUDA
2026-11-27T10:00:00Z INFO sender: host name=DaVinciResolve resolve=21.2.0.6 ofx_api=1.4
2026-11-27T10:00:01Z INFO sender: created the Feed at /dev/shm/scopecreep-feed
2026-11-27T10:00:09Z ERROR sender: Not enough GPU memory
";

fn machine() -> Machine {
    Machine {
        os: "Linux".into(),
        os_version: "Arch Linux".into(),
        cpu: "cpu".into(),
        gpu: "gpu".into(),
        driver: "driver".into(),
        backend: "Vulkan".into(),
        sender: "connected".into(),
        extra: sender_log::rows(SENDER_LOG),
        home: "/home/jane".into(),
        user: "jane".into(),
    }
}

fn run(log: &str, machine: &Machine) -> report::Report {
    report::report(&Input {
        build: &Build::new("1.2.3", "1.2"),
        machine,
        log,
        sentence: "",
    })
}

#[test]
fn the_report_shows_the_resolve_and_ofx_host_versions_from_the_sender_log() {
    let r = run(SENDER_LOG, &machine());
    assert!(
        r.text
            .contains("| Resolve version (from OFX host) | 21.2.0.6 |\n")
    );
    assert!(r.text.contains("| OFX host version | 1.4 |\n"));
}

#[test]
fn the_versions_say_unknown_when_the_sender_never_logged_them() {
    for text in [
        "",
        "2026-11-27T10:00:00Z INFO sender: loaded Sender 0.4.0 gpu=CUDA\n",
        "2026-11-27T10:00:00Z INFO sender: host name=Other resolve=unknown ofx_api=unknown\n",
    ] {
        assert_eq!(
            sender_log::rows(text),
            vec![
                (
                    "Resolve version (from OFX host)".to_string(),
                    "unknown".to_string()
                ),
                ("OFX host version".to_string(), "unknown".to_string())
            ],
            "for {text:?}"
        );
    }
}

#[test]
fn the_latest_host_line_wins() {
    let text = "\
2026-11-26T10:00:00Z INFO sender: host name=DaVinciResolve resolve=20.0.0.1 ofx_api=1.4
2026-11-27T10:00:00Z INFO sender: host name=DaVinciResolve resolve=21.2.0.6 ofx_api=1.4
";
    assert_eq!(sender_log::rows(text)[0].1, "21.2.0.6");
}

#[test]
fn the_reports_last_lines_of_the_sender_log_are_its_own_section() {
    let app_log = "2026-11-27T10:00:00.000000Z  INFO scopecreep: started\n";
    let r = run(&format!("{app_log}{SENDER_LOG}"), &machine());
    let section = r
        .text
        .split("## Sender log")
        .nth(1)
        .expect("a Sender log section");
    assert!(section.contains("sender: loaded Sender 0.4.0 gpu=CUDA"));
    assert!(section.contains("sender: Not enough GPU memory"));
    assert!(!section.contains("scopecreep: started"));
    // The Sender's errors are in the errors and warnings too, like the app's.
    assert!(
        r.text
            .split("## Errors and warnings")
            .nth(1)
            .unwrap()
            .contains("ERROR sender: Not enough GPU memory")
    );
}

#[test]
fn only_the_last_lines_are_kept_and_a_path_in_them_is_redacted() {
    let many: String = (0..100)
        .map(|i| format!("2026-11-27T10:00:00Z INFO sender: line {i}\n"))
        .collect();
    let log = format!(
        "{many}2026-11-27T10:00:01Z INFO sender: cannot open /home/jane/Project X/clip.mov\n"
    );
    let r = run(&log, &machine());
    assert!(r.text.contains("sender: line 99"));
    assert!(!r.text.contains("sender: line 0\n"));
    assert!(!r.text.contains("/home/jane"));
    assert!(!r.text.contains("clip.mov"));
}

#[test]
fn no_sender_log_says_so() {
    let r = run(
        "2026-11-27T10:00:00.000000Z  INFO scopecreep: started\n",
        &machine(),
    );
    assert!(r.text.contains("## Sender log"));
    assert!(r.text.contains("The Sender has not logged anything"));
}

#[test]
fn the_folder_read_joins_the_previous_page_then_the_current_one() {
    let dir =
        std::env::temp_dir().join(format!("scopecreep-sender-log-seam-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(sender_log::read(&dir), "", "no folder, no log");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sender.previous.log"), "old\n").unwrap();
    std::fs::write(dir.join("sender.log"), "new\n").unwrap();
    assert_eq!(sender_log::read(&dir), "old\nnew\n");
    let _ = std::fs::remove_dir_all(&dir);
}

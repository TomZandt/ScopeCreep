//! The Update check at the pure seam (#245, spec #234): which Release the chooser offers, the Help entry that
//! shows it, the start-up setting, and what the check does on its own thread. No network: the fetch is a closure.
use scopecreep::commands::{Command, Hotkeys};
use scopecreep::components::*;
use scopecreep::links;
use scopecreep::menu_bar::{self, MenuAction};
use scopecreep::updates::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// One entry of GitHub's Releases list: a tag, whether it is a draft, and the names of its assets.
struct Rel {
    tag: String,
    draft: bool,
    assets: Vec<String>,
}

/// A Release of `version` with the Linux Installer and the checksums.
fn linux(version: &str) -> Rel {
    Rel {
        tag: format!("v{version}"),
        draft: false,
        assets: vec![
            format!("scopecreep-{version}-linux-x86_64.tar.gz"),
            "SHA256SUMS".to_string(),
        ],
    }
}

fn windows(version: &str) -> Rel {
    Rel {
        tag: format!("v{version}"),
        draft: false,
        assets: vec![
            format!("scopecreep-{version}-windows-x86_64-setup.exe"),
            "SHA256SUMS".to_string(),
        ],
    }
}

fn json(releases: &[Rel]) -> String {
    let items: Vec<String> = releases
        .iter()
        .map(|r| {
            let assets: Vec<String> = r
                .assets
                .iter()
                .map(|a| {
                    format!(
                        r#"{{"name":"{a}","browser_download_url":"https://dl.example/{}/{a}"}}"#,
                        r.tag
                    )
                })
                .collect();
            format!(
                r#"{{"tag_name":"{}","draft":{},"html_url":"https://rel.example/{}","assets":[{}]}}"#,
                r.tag,
                r.draft,
                r.tag,
                assets.join(",")
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn offer(
    running: &str,
    platform: Platform,
    releases: &[Rel],
    skipped: Option<&str>,
) -> Option<Offer> {
    choose(running, platform, &parse_releases(&json(releases)), skipped)
}

#[test]
fn a_newer_release_with_the_platforms_installer_is_offered() {
    let got = offer("0.3.1", Platform::Linux, &[linux("0.4.0")], None).unwrap();
    assert_eq!(got.version, "0.4.0");
    assert_eq!(got.release_url, "https://rel.example/v0.4.0");
    assert_eq!(
        got.installer_url,
        "https://dl.example/v0.4.0/scopecreep-0.4.0-linux-x86_64.tar.gz"
    );
    assert_eq!(got.sums_url, "https://dl.example/v0.4.0/SHA256SUMS");
}

#[test]
fn the_newest_version_wins_whatever_the_order_of_the_list() {
    let all = [linux("0.4.0"), linux("0.5.0"), linux("0.4.1")];
    let got = offer("0.3.1", Platform::Linux, &all, None).unwrap();
    assert_eq!(got.version, "0.5.0");
}

#[test]
fn versions_compare_as_numbers_so_0_10_0_is_above_0_9_0() {
    let got = offer(
        "0.9.0",
        Platform::Linux,
        &[linux("0.9.0"), linux("0.10.0")],
        None,
    );
    assert_eq!(got.unwrap().version, "0.10.0");
    assert!(offer("0.10.0", Platform::Linux, &[linux("0.9.0")], None).is_none());
}

#[test]
fn equal_and_older_releases_offer_nothing() {
    let all = [linux("0.3.1"), linux("0.2.0")];
    assert!(offer("0.3.1", Platform::Linux, &all, None).is_none());
    assert!(offer("0.4.0", Platform::Linux, &all, None).is_none());
}

#[test]
fn a_release_without_this_platforms_installer_is_ignored() {
    let all = [linux("0.5.0"), linux("0.4.0")];
    assert!(offer("0.3.1", Platform::Windows, &all, None).is_none());
    assert!(offer("0.3.1", Platform::MacOs, &all, None).is_none());
    // A newer Release with only another platform: the newest that has this one.
    let got = offer(
        "0.3.1",
        Platform::Linux,
        &[windows("0.5.0"), linux("0.4.0")],
        None,
    );
    assert_eq!(got.unwrap().version, "0.4.0");
}

#[test]
fn each_platform_looks_for_its_own_installer_name() {
    assert_eq!(
        installer_name(Platform::Linux, "1.2.3"),
        "scopecreep-1.2.3-linux-x86_64.tar.gz"
    );
    assert_eq!(
        installer_name(Platform::Windows, "1.2.3"),
        "scopecreep-1.2.3-windows-x86_64-setup.exe"
    );
    let got = offer("0.4.0", Platform::Windows, &[windows("0.5.0")], None).unwrap();
    assert!(got.installer_url.ends_with("windows-x86_64-setup.exe"));
}

#[test]
fn a_release_with_no_checksums_is_ignored() {
    let mut bare = linux("0.5.0");
    bare.assets.pop();
    assert!(offer("0.4.0", Platform::Linux, &[bare], None).is_none());
}

#[test]
fn drafts_and_test_versions_are_ignored() {
    let mut draft = linux("0.5.0");
    draft.draft = true;
    assert!(offer("0.4.0", Platform::Linux, &[draft], None).is_none());
    assert!(offer("0.4.0", Platform::Linux, &[linux("0.5.0-rc.1")], None).is_none());
}

#[test]
fn a_skipped_version_is_ignored_unless_a_newer_one_exists() {
    assert!(offer("0.4.0", Platform::Linux, &[linux("0.5.0")], Some("0.5.0")).is_none());
    let two = [linux("0.5.0"), linux("0.6.0")];
    let got = offer("0.4.0", Platform::Linux, &two, Some("0.5.0")).unwrap();
    assert_eq!(got.version, "0.6.0");
    // Skipping a version also skips the older ones.
    assert!(offer("0.4.0", Platform::Linux, &[linux("0.5.0")], Some("0.6.0")).is_none());
}

#[test]
fn a_malformed_or_empty_list_offers_nothing() {
    for text in [
        "",
        "not json",
        "{}",
        "[]",
        "null",
        r#"[{"tag_name":5}]"#,
        "[1,2]",
    ] {
        let got = choose("0.1.0", Platform::Linux, &parse_releases(text), None);
        assert!(got.is_none(), "{text}");
    }
    // An unreadable running version offers nothing, and a bad entry does not spoil the good ones.
    let good = json(&[linux("0.5.0")]);
    assert!(choose("beta", Platform::Linux, &parse_releases(&good), None).is_none());
    let mixed = format!(r#"[{{"tag_name":"x"}},42,{}"#, &good[1..]);
    let got = choose("0.1.0", Platform::Linux, &parse_releases(&mixed), None);
    assert_eq!(got.map(|o| o.version), Some("0.5.0".to_string()));
}

#[test]
fn the_user_agent_is_generic_and_the_addresses_are_in_links() {
    assert_eq!(user_agent("0.4.0"), "ScopeCreep/0.4.0");
    assert_eq!(ACCEPT, "application/vnd.github+json");
    assert_eq!(
        links::releases_api(),
        "https://api.github.com/repos/TomZandt/ScopeCreep/releases?per_page=100"
    );
    assert_eq!(
        links::releases_page(),
        "https://github.com/TomZandt/ScopeCreep/releases"
    );
}

// The preferences.

#[test]
fn checking_at_start_up_is_on_by_default_and_the_preferences_round_trip() {
    let prefs = UpdatePrefs::default();
    assert!(prefs.check_at_startup);
    assert_eq!(prefs.skipped, None);
    let changed = UpdatePrefs {
        check_at_startup: false,
        skipped: Some("0.5.0".to_string()),
    };
    assert_eq!(UpdatePrefs::from_text(&changed.to_text()), changed);
    assert_eq!(UpdatePrefs::from_text(&prefs.to_text()), prefs);
    assert_eq!(UpdatePrefs::from_text("garbage\n\n=\nskipped=\n"), prefs);
    assert_eq!(UpdatePrefs::from_text("check_at_startup=maybe"), prefs);
}

#[test]
fn the_preferences_persist_in_a_file() {
    let dir = std::env::temp_dir().join(format!("scopecreep-updates-{}", std::process::id()));
    let path = dir.join("updates");
    assert_eq!(UpdatePrefs::load(&path), UpdatePrefs::default());
    let off = UpdatePrefs {
        check_at_startup: false,
        skipped: None,
    };
    off.save(&path).unwrap();
    assert_eq!(UpdatePrefs::load(&path), off);
    let _ = std::fs::remove_dir_all(dir);
}

// The check on its thread.

fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < end, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A fetch that answers `text` and counts how often it was asked.
fn counting(
    text: Option<String>,
) -> (
    Arc<AtomicUsize>,
    impl Fn() -> Option<String> + Send + 'static,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    (calls, move || {
        seen.fetch_add(1, Ordering::SeqCst);
        text.clone()
    })
}

fn newer() -> String {
    json(&[linux("0.5.0")])
}

fn off() -> UpdatePrefs {
    UpdatePrefs {
        check_at_startup: false,
        skipped: None,
    }
}

#[test]
fn with_the_setting_off_no_check_starts_at_start_up() {
    let (calls, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(off(), "0.4.0", Platform::Linux);
    updates.start_up(fetch, || {});
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(updates.poll(), None);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn the_start_up_check_makes_the_help_entry_offer_the_update_without_opening_anything() {
    let (calls, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
    assert_eq!(updates.help_label(), "Check for updates");
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the Window is woken");
    assert_eq!(updates.poll(), None, "start-up opens no page");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(updates.help_label(), "Update to 0.5.0\u{2026}");
    assert_eq!(updates.offer().map(|o| o.version.as_str()), Some("0.5.0"));
    // The Help entry opens the Update dialog, without another check.
    let (more, fetch) = counting(None);
    assert_eq!(updates.help_click(fetch, || {}), None);
    assert_eq!(more.load(Ordering::SeqCst), 0);
    assert_eq!(
        updates.take_dialog().map(|o| o.release_url),
        Some("https://rel.example/v0.5.0".to_string())
    );
}

// The Update dialog's state (#246).

#[test]
fn the_start_up_check_shows_the_dialog_once_per_start() {
    let (_, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
    assert!(updates.take_dialog().is_none(), "nothing before the check");
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    updates.poll();
    assert_eq!(
        updates.take_dialog().map(|o| o.version),
        Some("0.5.0".to_string())
    );
    assert!(updates.take_dialog().is_none(), "once per start");
    // Later changes nothing: the entry still offers the update for the Help menu.
    assert_eq!(updates.help_label(), "Update to 0.5.0\u{2026}");
}

#[test]
fn no_dialog_when_up_to_date_failed_or_the_check_is_off() {
    for text in [None, Some("[]".to_string()), Some(json(&[linux("0.4.0")]))] {
        let (_, fetch) = counting(text);
        let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
        let (tx, rx) = mpsc::channel();
        updates.start_up(fetch, move || tx.send(()).unwrap());
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        updates.poll();
        assert!(updates.take_dialog().is_none());
    }
    let (_, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(off(), "0.4.0", Platform::Linux);
    updates.start_up(fetch, || {});
    std::thread::sleep(Duration::from_millis(50));
    updates.poll();
    assert!(updates.take_dialog().is_none());
}

#[test]
fn skipping_remembers_the_version_and_the_chooser_honours_it() {
    let (_, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    updates.poll();
    updates.skip();
    assert_eq!(updates.prefs().skipped.as_deref(), Some("0.5.0"));
    assert!(updates.offer().is_none());
    assert_eq!(updates.help_label(), "Check for updates");
    // It persists with the other preferences, and a restart does not offer it again...
    let again = UpdatePrefs::from_text(&updates.prefs().to_text());
    assert_eq!(again.skipped.as_deref(), Some("0.5.0"));
    let (_, fetch) = counting(Some(newer()));
    let mut restarted = Updates::new(again.clone(), "0.4.0", Platform::Linux);
    let (tx, rx) = mpsc::channel();
    restarted.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    restarted.poll();
    assert!(restarted.take_dialog().is_none());
    // ...but a newer one is.
    let (_, fetch) = counting(Some(json(&[linux("0.5.0"), linux("0.6.0")])));
    let mut newer_one = Updates::new(again, "0.4.0", Platform::Linux);
    let (tx, rx) = mpsc::channel();
    newer_one.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    newer_one.poll();
    assert_eq!(
        newer_one.take_dialog().map(|o| o.version),
        Some("0.6.0".to_string())
    );
}

#[test]
fn a_failed_or_offline_check_says_nothing() {
    let (_, fetch) = counting(None);
    let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(updates.poll(), None);
    assert_eq!(updates.help_label(), "Check for updates");
    assert!(updates.offer().is_none());
}

/// Run one more check on `updates` (a start-up one) with `text` as the answer and take it in.
fn recheck(updates: &mut Updates, text: Option<String>) {
    let (_, fetch) = counting(text);
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    updates.poll();
}

#[test]
fn a_failed_or_empty_recheck_keeps_the_known_offer_and_opens_no_dialog() {
    for text in [None, Some("[]".to_string())] {
        let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
        recheck(&mut updates, Some(newer()));
        assert!(updates.take_dialog().is_some());
        recheck(&mut updates, text);
        assert_eq!(updates.offer().map(|o| o.version.as_str()), Some("0.5.0"));
        assert_eq!(updates.help_label(), "Update to 0.5.0\u{2026}");
        assert!(updates.take_dialog().is_none(), "nothing new to show");
    }
}

#[test]
fn a_recheck_finding_the_same_offer_does_not_show_the_dialog_again_but_a_newer_one_does() {
    let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
    recheck(&mut updates, Some(newer()));
    assert!(updates.take_dialog().is_some());
    recheck(&mut updates, Some(newer()));
    assert!(updates.take_dialog().is_none());
    recheck(&mut updates, Some(json(&[linux("0.6.0")])));
    assert_eq!(
        updates.take_dialog().map(|o| o.version),
        Some("0.6.0".to_string())
    );
}

#[test]
fn a_skipped_version_is_not_offered_at_start_up() {
    let (_, fetch) = counting(Some(newer()));
    let prefs = UpdatePrefs {
        check_at_startup: true,
        skipped: Some("0.5.0".to_string()),
    };
    let mut updates = Updates::new(prefs, "0.4.0", Platform::Linux);
    let (tx, rx) = mpsc::channel();
    updates.start_up(fetch, move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    updates.poll();
    assert!(updates.offer().is_none());
}

#[test]
fn the_help_entry_checks_on_demand_then_shows_the_dialog_or_opens_the_releases_page() {
    // Something newer: the dialog.
    let (calls, fetch) = counting(Some(newer()));
    let mut updates = Updates::new(off(), "0.4.0", Platform::Linux);
    assert_eq!(
        updates.help_click(fetch, || {}),
        None,
        "the answer comes later"
    );
    let shown = wait(|| {
        assert_eq!(updates.poll(), None, "an offer opens no page");
        updates.take_dialog()
    });
    assert_eq!(shown.release_url, "https://rel.example/v0.5.0");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(updates.help_label(), "Update to 0.5.0\u{2026}");
    // Nothing newer, or the check failed: the Releases page.
    for text in [None, Some("[]".to_string())] {
        let (_, fetch) = counting(text);
        let mut updates = Updates::new(UpdatePrefs::default(), "0.4.0", Platform::Linux);
        assert_eq!(updates.help_click(fetch, || {}), None);
        assert_eq!(wait(|| updates.poll()), links::releases_page());
    }
}

#[test]
fn the_help_entry_is_one_entry_that_runs_check_for_updates() {
    for (label, want) in [
        (None, "Check for updates"),
        (Some("Update to 0.5.0\u{2026}"), "Update to 0.5.0\u{2026}"),
    ] {
        let menu = menu_bar::help_menu_with(&Hotkeys::default(), label);
        let labels: Vec<String> = menu
            .drop
            .entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(i) => Some(i.label.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), Command::HELP.len());
        let at = labels.iter().position(|l| l == want).expect("the entry");
        assert_eq!(
            menu.action(at),
            Some(MenuAction::Run(Command::CheckForUpdates))
        );
    }
}

#[test]
fn the_settings_menu_has_the_start_up_check_marked_when_on() {
    for on in [true, false] {
        let menu = menu_bar::settings_menu_with(on);
        let entry = menu
            .drop
            .entries
            .iter()
            .enumerate()
            .find_map(|(i, e)| match e {
                MenuEntry::Item(item) if item.label == "Check for updates at start-up" => {
                    Some((i, item.clone()))
                }
                _ => None,
            })
            .expect("the entry");
        assert_eq!(entry.1.on, on);
        assert_eq!(menu.action(entry.0), Some(MenuAction::ToggleUpdateCheck));
    }
}

// Update in place (#259): download, verify against SHA256SUMS, launch. The download, the disk and the launch are
// closures, so nothing here touches the network or runs a file.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// SHA-256 of the three bytes "abc", from FIPS 180-2's worked example.
const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn windows_offer() -> Offer {
    offer("0.3.1", Platform::Windows, &[windows("0.4.0")], None).unwrap()
}

/// What an in-place update did, with the downloads it was served from `files` (address, bytes).
fn run_install(
    files: &[(&str, &[u8])],
    platform: Platform,
) -> (Result<(), InstallError>, Vec<String>, Vec<PathBuf>) {
    let saved = RefCell::new(Vec::new());
    let launched = RefCell::new(Vec::new());
    let result = install(
        &windows_offer(),
        platform,
        |url| {
            files
                .iter()
                .find(|(u, _)| *u == url)
                .map(|(_, bytes)| bytes.to_vec())
        },
        |name, _bytes| {
            saved.borrow_mut().push(name.to_string());
            Ok(PathBuf::from("tmp").join(name))
        },
        |path: &Path| {
            launched.borrow_mut().push(path.to_path_buf());
            Ok(())
        },
    );
    (result, saved.into_inner(), launched.into_inner())
}

const SETUP: &str = "https://dl.example/v0.4.0/scopecreep-0.4.0-windows-x86_64-setup.exe";
const SUMS: &str = "https://dl.example/v0.4.0/SHA256SUMS";

#[test]
fn a_verified_installer_is_saved_then_launched() {
    let sums = format!(
        "{} *scopecreep-0.4.0-linux-x86_64.tar.gz\n{ABC_SHA256} *scopecreep-0.4.0-windows-x86_64-setup.exe\n",
        "0".repeat(64)
    );
    let (result, saved, launched) = run_install(
        &[(SETUP, b"abc"), (SUMS, sums.as_bytes())],
        Platform::Windows,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(saved, ["scopecreep-0.4.0-windows-x86_64-setup.exe"]);
    assert_eq!(
        launched,
        [PathBuf::from("tmp").join("scopecreep-0.4.0-windows-x86_64-setup.exe")]
    );
}

#[test]
fn text_mode_sums_lines_and_upper_case_hex_also_verify() {
    let sums = format!(
        "{}  scopecreep-0.4.0-windows-x86_64-setup.exe\r\n",
        ABC_SHA256.to_uppercase()
    );
    let (result, _, launched) = run_install(
        &[(SETUP, b"abc"), (SUMS, sums.as_bytes())],
        Platform::Windows,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(launched.len(), 1);
}

#[test]
fn a_checksum_mismatch_never_saves_or_opens_the_file() {
    let sums = format!("{ABC_SHA256} *scopecreep-0.4.0-windows-x86_64-setup.exe\n");
    let (result, saved, launched) = run_install(
        &[(SETUP, b"abd"), (SUMS, sums.as_bytes())],
        Platform::Windows,
    );
    assert_eq!(result, Err(InstallError::ChecksumMismatch));
    assert!(saved.is_empty() && launched.is_empty());
}

#[test]
fn no_checksum_line_for_the_installer_is_a_failure() {
    let sums = format!("{ABC_SHA256} *scopecreep-0.4.0-linux-x86_64.tar.gz\n");
    for text in [
        sums.as_str(),
        "",
        "garbage\n",
        "abc *scopecreep-0.4.0-windows-x86_64-setup.exe\n",
    ] {
        let (result, saved, launched) = run_install(
            &[(SETUP, b"abc"), (SUMS, text.as_bytes())],
            Platform::Windows,
        );
        assert_eq!(result, Err(InstallError::NoChecksum), "{text:?}");
        assert!(saved.is_empty() && launched.is_empty());
    }
}

#[test]
fn a_failed_download_of_either_file_is_a_failure_and_nothing_opens() {
    let sums = format!("{ABC_SHA256} *scopecreep-0.4.0-windows-x86_64-setup.exe\n");
    let (result, _, launched) = run_install(&[(SUMS, sums.as_bytes())], Platform::Windows);
    assert_eq!(result, Err(InstallError::Download));
    let (result, _, launched2) = run_install(&[(SETUP, b"abc")], Platform::Windows);
    assert_eq!(result, Err(InstallError::Download));
    assert!(launched.is_empty() && launched2.is_empty());
}

#[test]
fn a_failed_save_or_launch_is_a_failure() {
    let sums = format!("{ABC_SHA256} *scopecreep-0.4.0-windows-x86_64-setup.exe\n");
    let fetch = |url: &str| match url {
        SETUP => Some(b"abc".to_vec()),
        SUMS => Some(sums.clone().into_bytes()),
        _ => None,
    };
    let broken = || std::io::Error::other("no");
    let result = install(
        &windows_offer(),
        Platform::Windows,
        fetch,
        |_, _| Err(broken()),
        |_: &Path| panic!("launched an unsaved file"),
    );
    assert_eq!(result, Err(InstallError::Save));
    let result = install(
        &windows_offer(),
        Platform::Windows,
        fetch,
        |n, _| Ok(PathBuf::from(n)),
        |_: &Path| Err(broken()),
    );
    assert_eq!(result, Err(InstallError::Launch));
}

#[test]
fn only_windows_installs_in_place_for_now() {
    assert!(Platform::Windows.installs_in_place());
    // Linux opens the Release page; macOS waits for its platform module and Installer (#236).
    assert!(!Platform::Linux.installs_in_place());
    assert!(!Platform::MacOs.installs_in_place());
    let (result, saved, launched) = run_install(&[], Platform::Linux);
    assert_eq!(result, Err(InstallError::Unsupported));
    assert!(saved.is_empty() && launched.is_empty());
}

#[test]
fn the_download_is_to_a_fresh_folder_and_the_name_is_never_a_path() {
    let folder = scopecreep::updates::fresh_download_folder().unwrap();
    let again = scopecreep::updates::fresh_download_folder().unwrap();
    assert_ne!(folder, again);
    let path = scopecreep::updates::save_download(&folder, "setup.exe", b"abc").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    assert!(path.starts_with(&folder));
    assert!(scopecreep::updates::save_download(&folder, r"..\evil.exe", b"x").is_err());
    assert!(scopecreep::updates::save_download(&folder, "a/b.exe", b"x").is_err());
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&again);
}

// --- Which URLs the app will trust to choose an Installer it runs elevated

#[test]
fn the_releases_override_accepts_github_over_https_and_this_machine() {
    for url in [
        "https://api.github.com/repos/TomZandt/ScopeCreep/releases",
        "https://github.com/x",
        "http://localhost:8000/releases.json",
        "http://127.0.0.1:8123/releases.json",
        "https://127.0.0.1/r",
        "http://[::1]:9000/r",
    ] {
        assert!(releases_url_allowed(url), "{url}");
    }
}

#[test]
fn the_releases_override_refuses_every_other_server() {
    for url in [
        "http://api.github.com/repos/x/releases",
        "https://evil.example/releases.json",
        "https://github.com.evil.example/releases",
        "https://github.com@evil.example/releases",
        "http://192.168.1.5/releases.json",
        "ftp://evil.example/x",
        "api.github.com/repos",
        "",
    ] {
        assert!(!releases_url_allowed(url), "{url}");
    }
}

#[test]
fn installer_and_checksums_come_from_github_over_https() {
    let list = "https://api.github.com/repos/TomZandt/ScopeCreep/releases";
    assert!(asset_url_allowed(
        list,
        "https://github.com/TomZandt/ScopeCreep/releases/download/v1.0.0/SHA256SUMS"
    ));
    assert!(asset_url_allowed(
        list,
        "https://objects.githubusercontent.com/x"
    ));
    assert!(!asset_url_allowed(list, "http://github.com/x"));
    assert!(!asset_url_allowed(list, "https://evil.example/setup.exe"));
    assert!(!asset_url_allowed(list, "http://localhost:8000/setup.exe"));
}

#[test]
fn a_local_list_may_point_at_local_assets_as_well_as_github() {
    let list = "http://localhost:8000/releases.json";
    assert!(asset_url_allowed(list, "http://localhost:8000/setup.exe"));
    assert!(asset_url_allowed(list, "http://127.0.0.1:8000/setup.exe"));
    assert!(!asset_url_allowed(list, "http://evil.example/setup.exe"));
}

// --- The temporary download folders

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scopecreep-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_sweep_chooses_old_update_folders_and_nothing_else() {
    let temp = scratch("sweep-choice");
    for dir in [
        "scopecreep-update-111-aa-0",
        "scopecreep-update-222-bb-0",
        "scopecreep-update-2222-bb-0",
        "scopecreep-other",
        "unrelated",
    ] {
        std::fs::create_dir(temp.join(dir)).unwrap();
    }
    std::fs::write(temp.join("scopecreep-update-333-file"), b"x").unwrap();
    let mut chosen: Vec<String> = stale_download_folders(&temp, 222)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    chosen.sort();
    // not this process's (222-), though 2222 is another process's; not a file; not another name
    assert_eq!(
        chosen,
        ["scopecreep-update-111-aa-0", "scopecreep-update-2222-bb-0"]
    );
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn the_sweep_removes_what_it_chose() {
    let temp = scratch("sweep-remove");
    let old = temp.join("scopecreep-update-111-aa-0");
    let mine = temp.join(format!("scopecreep-update-{}-aa-0", std::process::id()));
    for dir in [&old, &mine] {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join("setup.exe"), b"x").unwrap();
    }
    sweep_stale_downloads(&temp, std::process::id());
    assert!(!old.exists());
    assert!(mine.exists());
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn a_failed_install_removes_its_folder_and_a_launched_one_keeps_it() {
    let offer = Offer {
        version: "1.2.3".into(),
        release_url: String::new(),
        installer_url: "installer".into(),
        sums_url: "sums".into(),
    };
    let temp = scratch("install-into");
    let failed = temp.join("failed");
    std::fs::create_dir(&failed).unwrap();
    let result = install_into(&failed, &offer, Platform::Windows, |_| None, |_| Ok(()));
    assert_eq!(result, Err(InstallError::Download));
    assert!(!failed.exists());

    let digest = {
        use sha2::{Digest, Sha256};
        Sha256::digest(b"abc")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let sums = format!("{digest}  scopecreep-1.2.3-windows-x86_64-setup.exe\n");
    let kept = temp.join("kept");
    std::fs::create_dir(&kept).unwrap();
    let result = install_into(
        &kept,
        &offer,
        Platform::Windows,
        |url| {
            Some(if url == "sums" {
                sums.clone().into_bytes()
            } else {
                b"abc".to_vec()
            })
        },
        |_| Ok(()),
    );
    assert_eq!(result, Ok(()));
    assert!(
        kept.join("scopecreep-1.2.3-windows-x86_64-setup.exe")
            .exists()
    );
    let _ = std::fs::remove_dir_all(&temp);
}

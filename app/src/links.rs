//! The web addresses the Help menu opens (#231, spec #230), in one place: changing the website or the Buy Me a
//! Coffee page is a one-line change here (and in LICENSE.md and LICENSING.md). The app goes online only for the
//! Update check (#245), which reads the Releases list; otherwise it hands an address to the system's browser.
use crate::commands::Command;

const REPO_PATH: &str = "TomZandt/ScopeCreep";
const REPO: &str = "https://github.com/TomZandt/ScopeCreep";
const WEBSITE: &str = "https://www.tomzandtvalentine.co.uk/";
const BUY_ME_A_COFFEE: &str = "https://www.buymeacoffee.com/tomzandtvalentine";

/// The address a link Command opens, or `None` for a Command that is not a link. Report a problem is not one: it opens
/// the preview first (#275).
pub fn address(command: Command) -> Option<String> {
    Some(match command {
        Command::Licence => format!("{REPO}/blob/main/LICENSING.md"),
        Command::Changelog => format!("{REPO}/blob/main/CHANGELOG.md"),
        Command::Website => WEBSITE.to_string(),
        Command::CheckForUpdates => releases_page(),
        Command::BuyMeACoffee => BUY_ME_A_COFFEE.to_string(),
        _ => return None,
    })
}

/// The issue template Report a problem opens (`.github/ISSUE_TEMPLATE/`). GitHub applies its labels
/// (`user-report`, `needs-triage`) to anyone, which a `labels=` link parameter would not (#276).
const REPORT_TEMPLATE: &str = "problem-report.md";

/// The link that opens a new GitHub issue from the report template with `title` and `body` filled in (#275,
/// #276). The Report seam builds both.
pub fn new_issue(title: &str, body: &str) -> String {
    format!(
        "{REPO}/issues/new?template={REPORT_TEMPLATE}&title={}&body={}",
        encode(title),
        encode(body)
    )
}

/// The Releases page, which the Help menu's update entry opens when nothing newer is known.
pub fn releases_page() -> String {
    format!("{REPO}/releases")
}

/// GitHub's list of Releases for the Update check (#245), read-only and unauthenticated: the newest 100, so a
/// long list of Releases cannot push the newest off the first page.
pub fn releases_api() -> String {
    format!("https://api.github.com/repos/{REPO_PATH}/releases?per_page=100")
}

/// Percent-encode `text` for a query value: everything but letters, digits and `-_.~`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Hand `url` to the system's opener. Never waits and never fails the app: a failure only logs.
pub fn open_in_browser(url: &str) {
    match crate::platform::open_url(url) {
        // Reap it in the background so it does not linger as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => tracing::warn!("cannot open the link: {e}"),
    }
}

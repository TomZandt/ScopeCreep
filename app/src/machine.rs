//! The machine the app is running on, described for a report (#275, spec #264): the part of Report a problem that
//! asks the operating system and the GPU. Everything it finds goes into the pure [`Machine`] the Report seam takes.
use crate::monitor::FeedState;
use crate::platform;
use crate::report::Machine;

/// What the Sender is doing, in a word or a short phrase: the Report's Sender row.
pub fn sender_state(state: &FeedState) -> String {
    match state {
        FeedState::NoSender => "not connected".to_string(),
        FeedState::Connected => "connected".to_string(),
        FeedState::VersionMismatch { found, supported } => format!(
            "Feed protocol mismatch (Sender {}.{}, app {}.{})",
            found.0, found.1, supported.0, supported.1
        ),
        FeedState::Busy { .. } => "another app is attached to the Feed".to_string(),
        FeedState::AccessDenied => {
            "Resolve is running as administrator and the app is not".to_string()
        }
        FeedState::NotAFeed => "the Feed name is not a Feed".to_string(),
        FeedState::Unreadable(_) => "the Feed could not be read".to_string(),
    }
}

/// The user's home folder and name, as the environment gives them: what a report leaves out.
pub fn owner() -> (String, String) {
    let env = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default()
    };
    (
        env(&["HOME", "USERPROFILE"]),
        env(&["USER", "USERNAME", "LOGNAME"]),
    )
}

/// The machine described, with the GPU wgpu chose and the Sender's state as the Feed loop last saw it.
pub fn describe(gpu: &wgpu::AdapterInfo, sender: &str) -> Machine {
    let (home, user) = owner();
    let driver = [gpu.driver.as_str(), gpu.driver_info.as_str()]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    Machine {
        os: platform::OS_NAME.to_string(),
        os_version: platform::os_version(),
        cpu: platform::cpu_name(),
        gpu: gpu.name.clone(),
        driver: if driver.is_empty() {
            "unknown".to_string()
        } else {
            driver
        },
        backend: format!("{:?}", gpu.backend),
        sender: sender.to_string(),
        extra: Vec::new(),
        home,
        user,
    }
}

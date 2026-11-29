//! Everything the app asks of the OS, behind one module: the settings folder, where Resolve's Python is and how
//! the Resolve helper's process is set up, the system's link opener, the window's platform attributes, the
//! graphics backend, the name of the primary shortcut modifier and the system menu bar's app menu. The Feed's own platform calls (its location, mapping, clock and the Sender-alive check) are
//! in the Feed crate.
//!
//! Each platform is one file here with the same items. Adding a platform is adding its file and its two lines
//! below; no call site changes.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// The window's title-bar icon: `app/build.rs` makes it from packaging/icon/scopecreep.png. Linux (X11) and
/// Windows take one; macOS shows the bundle's icon instead and winit ignores a window icon there.
#[cfg(any(target_os = "linux", windows))]
fn window_icon() -> Option<winit::window::Icon> {
    window_icon_from(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/window-icon.rgba"
    )))
}

/// The icon in `rgba` (square, 4 bytes a pixel); None for anything else, such as the empty file `build.rs`
/// writes when it had no Python to make the icon with.
#[cfg(any(target_os = "linux", windows, test))]
fn window_icon_from(rgba: &[u8]) -> Option<winit::window::Icon> {
    let pixels = rgba.len() / 4;
    let side = (pixels as f64).sqrt() as u32;
    if pixels == 0 || !rgba.len().is_multiple_of(4) || (side * side) as usize != pixels {
        return None;
    }
    winit::window::Icon::from_rgba(rgba.to_vec(), side, side).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
compile_error!("the app has no platform module for this OS yet (app/src/platform)");

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The folder the app's log is kept in, inside the settings folder (#275). None where there is no settings folder.
pub fn log_folder() -> Option<PathBuf> {
    settings_folder().map(|folder| folder.join("logs"))
}

/// The folder Save a frame writes its stills into, inside the settings folder (#279).
pub fn frames_folder() -> Option<PathBuf> {
    settings_folder().map(|folder| folder.join("frames"))
}

/// Open `folder` in the system's file manager. Whether it could be started.
pub fn reveal(folder: &std::path::Path) -> bool {
    let _ = std::fs::create_dir_all(folder);
    match open_url(&folder.to_string_lossy()) {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(e) => {
            tracing::warn!("cannot open the folder: {e}");
            false
        }
    }
}

/// Run `command` with `text` on its standard input, and wait for it. How each platform's clipboard tool is fed.
fn feed_text(mut command: Command, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes())?;
    }
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "the clipboard tool said {status}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::window_icon_from;

    #[test]
    fn a_square_rgba_image_makes_a_window_icon() {
        assert!(window_icon_from(&[255; 64 * 64 * 4]).is_some());
    }

    #[test]
    fn nothing_or_a_wrong_length_makes_no_icon() {
        assert!(window_icon_from(&[]).is_none());
        assert!(window_icon_from(&[0; 64 * 64 * 4 - 1]).is_none());
        assert!(window_icon_from(&[0; 64 * 63 * 4]).is_none());
    }
}

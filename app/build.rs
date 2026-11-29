//! The app's icon, made from the one source image (packaging/icon/scopecreep.png) by packaging/icon/make_icons.py.
//!
//! Always: the window's title-bar icon as raw RGBA in `OUT_DIR/window-icon.rgba` (`platform::window_icon`).
//! On Windows also: the `.ico` embedded in `scopecreep.exe` (taskbar, Start menu, Add or Remove Programs).
//! The generator needs a Python 3 (`SCOPECREEP_PYTHON`, else `python3`, `python`, `py`). Without one the build
//! still works: it warns, and the app has no icon of its own.
use std::path::{Path, PathBuf};
use std::process::Command;

/// The edge of the window icon, in pixels (`platform::WINDOW_ICON_SIZE` is the same).
const WINDOW_ICON_SIZE: &str = "64";

fn main() {
    let icon_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/icon");
    println!("cargo:rerun-if-changed={}", icon_dir.display());
    println!("cargo:rerun-if-env-changed=SCOPECREEP_PYTHON");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));

    let rgba = out.join("window-icon.rgba");
    if !generate(&icon_dir, &["rgba", WINDOW_ICON_SIZE], &rgba) {
        // An empty file: the app sees the wrong length and sets no window icon.
        std::fs::write(&rgba, []).expect("write the empty window icon");
    }

    #[cfg(windows)]
    {
        let ico = out.join("scopecreep.ico");
        if generate(&icon_dir, &["ico"], &ico) {
            let mut resource = winresource::WindowsResource::new();
            resource.set_icon(ico.to_str().expect("OUT_DIR is UTF-8"));
            if let Err(e) = resource.compile() {
                println!("cargo:warning=the exe has no icon: {e}");
            }
        }
    }
}

/// Run the generator with `args`, writing `output`. False, with a warning, when it cannot.
fn generate(icon_dir: &Path, args: &[&str], output: &Path) -> bool {
    let script = icon_dir.join("make_icons.py");
    let pythons = match std::env::var("SCOPECREEP_PYTHON") {
        Ok(p) if !p.is_empty() => vec![p],
        _ => ["python3", "python", "py"].map(String::from).to_vec(),
    };
    let mut failure: Option<String> = None;
    for python in &pythons {
        let result = Command::new(python)
            .arg("-I")
            .arg(&script)
            .args(args)
            .arg(output)
            .output();
        match result {
            Ok(o) if o.status.success() => return true,
            // Windows' Store stand-in for python3 fails here, so only the last failure is worth saying.
            Ok(o) => failure = Some(String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(_) => continue,
        }
    }
    if let Some(why) = failure {
        println!("cargo:warning=make_icons.py failed: {why}");
    }
    println!(
        "cargo:warning=no Python 3 made the icon (set SCOPECREEP_PYTHON); the app has no icon of its own"
    );
    false
}

# One app icon on every OS, generated from one source image

Date: 2026-11-29 (#282). Decided by the product owner: "unify it, for every OS; we can always change it later".

ScopeCreep had no icon on Linux or Windows (a generic one in the taskbar, the Start menu, Add or Remove Programs, the title bar and the setup `.exe`), and the macOS port had made its own placeholder `.icns` by hand.

## Decision

- **One committed source:** `packaging/icon/scopecreep.png` (square, at least 512 px). Today it is the macOS port's placeholder mark (a dark square with a lime bar in the accent colour). Replacing the logo means replacing this one file.
- **Every platform's icon is generated from it, never committed:** `packaging/icon/make_icons.py` (standard library only, so it runs on every OS and in CI; `scripts/make-icons.sh` wraps it) makes the Windows `.ico`, the macOS `.icns` and the Linux PNG sizes, and never upscales.
  - Windows: `app/build.rs` embeds the `.ico` in `scopecreep.exe` (taskbar, Start menu, uninstall entry), and `scripts/package-windows.sh` gives it to the Installer (`SetupIconFile`).
  - Window title bar: set at start-up from the same image where the OS takes one (Windows, Linux X11), behind `app/src/platform/`.
  - Linux: the Linux Installer installs the hicolor sizes and a `.desktop` entry.
  - macOS: the app bundle takes the generated `.icns` once #236 is merged (the change is noted on #236).

## Considered and rejected

- **Committing each platform's icon file:** generated data in git, and four files to keep in step with the logo.
- **A third-party image library to resize:** a dependency for a few sizes of one image.

## Consequences

- Building the app wants a Python 3. Without one the build still succeeds, warns, and the app has no icon of its own, so a build never fails over the icon.
- With a 512 px source the `.icns` has no 1024 px entry; it appears once the source is 1024 px or larger.

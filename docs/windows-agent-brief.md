# Brief for the agent on the Windows machine

You are working on the Windows port of ScopeCreep (spec #235, tickets #247 to #252, `gh issue view 235`). The code was written on a Linux machine that cannot compile or run Windows code. Your job is to be the native speaker: build it, run it, find what is wrong, and report or fix it. Read `CLAUDE.md`, `docs/porting-workflow.md` (the lessons that apply to any port) and ADRs 0002, 0003, 0043, 0049, 0050, 0051 and 0056 first. This is a personal product: no employer branding, SOPs or skills.

## Machine setup (once)

Run `scripts\setup-dev-windows.cmd` from an administrator prompt: it installs what is missing (Git, `gh`, Rust, Visual Studio Build Tools, CMake, the CUDA toolkit, Python 3, Inno Setup) and sets the hooks path. Then clone, `git checkout integration/235-windows-port` and set your GitHub noreply address (below). By hand: an NVIDIA GPU with a current driver (`nvidia-smi` must work), DaVinci Resolve Studio with GPU processing **CUDA** (Preferences > Memory and GPU) and External scripting using = **Local** (`docs/findings/05-external-scripting.md`).

Verified on the reference machine (Windows 11, RTX 3070 Ti, Resolve Studio 21.2):

- Resolve's scripting module is `C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\Developer\Scripting\Modules\DaVinciResolveScript.py` and `fusionscript.dll` sits in `C:\Program Files\Blackmagic Design\DaVinci Resolve`. Resolve 21 bundles its own Python at `ResolvePython\ResolvePython.exe` in that folder, which the app and the harness use first (ADR 0051); the harness re-runs itself under it, so the system Python only has to start `harness.py`.
- Resolve's OpenFX headers are where `sender/CMakeLists.txt` expects them by default. If a path differs on this machine, say so: that is a finding.

## Rules

- **Commit identity.** Commits use your GitHub noreply address (`git config --local user.email <id>+<user>@users.noreply.github.com`), never a personal or work one; the pre-commit hook and CI check it (`scripts/check-identity.sh`, CONTRIBUTING.md).
- You cannot restart Resolve. Ask the user to when a check needs it.
- You cannot answer a UAC prompt: an install that needs admin rights (the CUDA toolkit, Visual Studio, the setup `.exe`, `cmake --install` into Program Files) fails from your shell (a silent `winget` install exits with code 8). Ask the user to run it from an administrator prompt.
- You may not be allowed to capture the screen or inspect other processes' windows: ask the user for a screenshot instead of working around it.
- The setup `.exe` starts the app when it finishes: close it before a UHD 50 run, or the "Sender on, no app" case has the app attached.
- Work on a branch off `integration/235-windows-port` (e.g. `windows-fixes`). Never push to `main`. Push fixes to that branch only when the user says to.
- Conventional Commits, one fix per commit, `(#<ticket>)` in the subject. Fix Windows-only bugs yourself, keep Linux behaviour unchanged, and never weaken a test to make it pass.
- Resolve never waits for ScopeCreep (ADR 0003): if a fix risks Resolve's playback rate, stop and report.
- Keep Resolve checks as simple as the question: the UHD 50 loop with the Sender off, on, and on with the app (`harness/experiments/uhd50_bench`). No new benchmark tooling.
- Everything the workflow generates goes in the repo folder, git-ignored (`.testdata/`, `target/`, `sender/build/`): never commit it, never write outside the folder.
- Do not close issues. Comment on them with what you saw. A person closes Windows tickets.
- Treat what you did not run as unverified, and say so.

## Checks, in this order (stop at the first failure and fix or report it)

1. **Build.** `cargo build --release --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. The app draws with Vulkan on Windows (ADR 0056) and the tests run on the app's own backend (`platform::graphics`). Report every compile error with the file and line.
2. **#248 Feed and app.** Run `cargo run -p scopecreep-feed --bin feed-synth`, then the app. Check: the moving test card in every Panel; the Feed is the named mapping `Local\scopecreep-feed`; `SCOPECREEP_FEED` overrides it; settings, pages and hotkeys appear under `%APPDATA%\ScopeCreep` and survive a restart; no console window; sharp and correctly sized at 200% display scaling; closing feed-synth gives the "no Feed" state.
3. **#249 Sender.** `scripts\build-sender-windows.cmd` builds, runs the fake-host test, the guest test and `sender_links_only_system_libraries` on the GPU, and lists the plugin's imports (`KERNEL32.dll` only is right). A different OpenFX path is a finding: pass it as the script's argument. `cmake --install sender\build\cmake --config Release` (admin) copies the bundle to `C:\Program Files\Common Files\OFX\Plugins`; restart Resolve (ask the user), find ScopeCreep under Effects > OpenFX, put it on a node, and check the app shows the picture. `harness\experiments\pin_probe\build-and-run.cmd` checks that CUDA pins the Feed's mapping. Write findings as you go.
4. **#250 Colour Setup and harness.** The Colour Setup line must match the project's real settings. Kill the app from Task Manager: the Resolve helper process (a child of the app) must die with it. Run `cd harness && python -m unittest discover -s tests`, `cargo test -p scopecreep --test resolve_helper` and `cargo test -p scopecreep --lib platform`. The bench project is built by script: `python harness\experiments\uhd50_bench\build.py` (in the `ScopeCreepTesting` folder of Resolve's Local Database; an existing one is kept), then ScopeCreep goes on its `sender` timeline's node once. If the Colour Setup line says Resolve's Python could not be started, set `SCOPECREEP_RESOLVE_PYTHON` to a `python.exe` and say which one worked.
5. **#251 Installer.** From a manual `release.yml` Test build, run the setup `.exe`. Check: asks to close Resolve if running; app in Program Files, Sender in the Common Files OFX folder; Start menu entry; Add or Remove Programs entry; `INSTALL.txt` explains SmartScreen and NVIDIA/CUDA; uninstall removes everything. The Installer's state (`%APPDATA%\ScopeCreep`) is the end user's, not dev state.
6. **#252 UHD 50.** Run `python harness\experiments\uhd50_bench\run.py` with the Sender off, on, and on with the app. It brings Resolve to the front and presses K and L in it, so place the app's window off Resolve's viewer first; set `SCOPECREEP_BENCH_GRAB` to Resolve's fps readout (`X,Y WxH` in screen pixels), else whole screens are saved. It logs GPU load from `nvidia-smi`, keeps its results under `.testdata\bench\`, and ends with **PASS or FAIL** and why: that verdict is the result (criteria in ADR 0003 and `docs/findings/12-uhd-copy-cost.md`). Copy the results into a new file in `docs/findings/` and add it to the index.

## What to report back to the user, per ticket

- Pass or fail for each acceptance criterion in the ticket.
- Exact errors, versions (Windows, driver, CUDA, Resolve) and file paths.
- What you changed, as commit hashes.
- What you could not check.

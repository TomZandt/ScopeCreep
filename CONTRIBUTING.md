# Contributing

Contributions are welcome. Sending one (a pull request, patch or design) means you agree to section 5 of the [ScopeCreep Licence](LICENSE.md): you have the right to send it, and it may be built into ScopeCreep and licensed with it, including under commercial licences. [LICENSING.md](LICENSING.md) explains the licence in plain English.

## Developing

| Part | Where | What |
|---|---|---|
| Feed protocol | `feed/PROTOCOL.md`, `feed/include/scopecreep_feed.h`, `feed/` crate | The shared-memory ring between Sender and app: spec, C header (Sender), Rust reader and synthetic writer (app, tests) |
| Sender | `sender/` | C++ OFX plugin: Resolve's CUDA render path with an async pinned copy (Linux, Windows), or its Metal path with a blit into the Feed (macOS, Apple Silicon) |
| App | `app/` | Rust + wgpu: one window of Pages, each a layout of Panels, by default 7 (Scopes and Picture Views: the Channel Viewer as the hero, one Vectorscope Panel showing 100 % and 200 % side by side; every display and its former name is in the [Displays table](GLOSSARY.md#displays)), all showing the latest Feed frame (GPU, every pixel, full resolution). Gamut Warning, Neutrals and Chromaticity are offered by Add panel but not in the default layout (#222); the Black and white Panel, the Colour Waveform and the Channel view are built and tested but not in the Window (#118, #145, #162) |

```sh
cargo test                       # Feed protocol (Rust and C against each other) and the app, driven at the Feed seam (waveform tests need a GPU)
cargo run -p scopecreep          # the app (reads /dev/shm/scopecreep-feed, or $SCOPECREEP_FEED); right-click a Panel for its settings: lists of choices (the luma waveform's luma weights, for one) and sliders (trace brightness, soft spread, graticule brightness, tolerances, thresholds, the heatmap scale); --no-scripting to never read the project by Resolve scripting
cargo run -p scopecreep-feed --bin feed-synth   # a moving test card into the Feed, no Resolve needed

make -C sender                   # build the Sender (needs /opt/cuda and Resolve's OpenFX headers)
make -C sender test              # drive the built Sender with a fake CUDA host (needs the GPU, not Resolve)
make -C sender install           # developer install into /usr/OFX/Plugins, then restart Resolve
```

On Windows the Sender builds with CMake and MSVC instead (commands at the top of `sender/CMakeLists.txt`). On a Mac (Apple Silicon) the same `make -C sender` builds the Metal Sender with clang into `sender/build/scopecreep_sender.ofx.bundle` (`Contents/MacOS`), needs only the Xcode command line tools and Resolve's OpenFX headers, and `make -C sender test` runs the fake-host test on the Mac's GPU; `make -C sender install` copies it to `/Library/OFX/Plugins` (asks for sudo).

**Setting a machine up.** One script per OS sets a machine up (it installs what is missing) and one builds the Sender: `scripts/setup-dev-windows.cmd` and `scripts/build-sender-windows.cmd`, `scripts/setup-dev-linux.sh` and `scripts/build-sender-linux.sh`, and `scripts/setup-dev-macos.sh` and `scripts/build-sender-macos.sh`. Everything the workflow generates (test media, renders, dumps, bench results, builds) lives in the repo folder, git-ignored (`.testdata/`, `target/`, `sender/build/`), so deleting the folder cleans up. Three things stay outside it: the system toolchains, the `ScopeCreepTesting` projects in Resolve (which `python3 harness/harness.py clean` removes), and render staging, `~/Videos/scopecreep-test-render-tmp` (override: `SCOPECREEP_RENDER_STAGING`), because Resolve renders only into its Media Storage locations; the render step empties it. The Installer's own state (the app's settings folder: `~/.config/scopecreep` on Linux, `%APPDATA%\ScopeCreep` on Windows, `~/Library/Application Support/ScopeCreep` on macOS) is the end user's.

**Adding a dependency.** A new crate's licence must be one `deny.toml` allows: `cargo deny check licenses` runs in CI (ADR 0062), and the crate's notice then goes into every Installer by itself. Anything else compiled in or bundled (a library in the Sender, a font, an asset) needs an entry with its licence text in [`THIRD-PARTY.md`](THIRD-PARTY.md). `scripts/third-party-notices.sh OUT` writes an Installer's notices file locally; the setup scripts install both tools at CI's versions (`scripts/install-licence-tools.sh`).

In Resolve, put **ScopeCreep** (Effects > OpenFX > ScopeCreep, the Sender) on its own last timeline node, with no grade on that node. GPU processing must be CUDA (Metal on a Mac).

### Running the app from the app launcher

The launcher entry (`~/.local/share/applications/scopecreep.desktop`) runs a copy of the app installed outside the repo, so cleaning build outputs (`cargo clean`) never breaks it:

```sh
cargo build --release -p scopecreep && mkdir -p ~/.local/bin && install -m755 target/release/scopecreep ~/.local/bin/scopecreep
```

The installed copy doesn't update itself: run the line above again after changing the app. The app shows a picture only while a Sender is playing in Resolve.

### Test projects

The `scopecreep-test-*` projects (in Resolve's `ScopeCreepTesting` project folder, the same on every machine; a machine with the older `scopecreep` folder is asked to rename it) were built with the Stage 0 probe on their timeline node, and that plugin is no longer loaded, so each one needs ScopeCreep put there once (a script cannot add or swap an OpenFX plugin on a node). Install the Sender with `make -C sender install`, restart Resolve, then in each project open the Color page, select the timeline node labelled `sender`, remove the probe from its OpenFX tab and add ScopeCreep from Effects > OpenFX. `python3 harness/harness.py clone-sender --verify-only` then checks every project has the Sender on that node. The UHD 50 bench project is built by script on any OS: `harness/experiments/uhd50_bench/build.py`, then put ScopeCreep on its `sender` timeline's node once. `SCOPECREEP_PROJECT_FOLDER` names another folder than `ScopeCreepTesting`, and the harness touches only Resolve's built-in `Local Database` (`SCOPECREEP_RESOLVE_DATABASE` names another), never a database kept for real work.

### End-user text written once

What a user needs before and after installing (requirements, setting Resolve up) is written once in `packaging/shared/*.md` and copied into README.md (between `<!-- name:start -->` and `<!-- name:end -->`) and into each `packaging/<os>/INSTALL.txt` (an `@name@` line, filled in by the packaging scripts). Edit the fragment, then run `scripts/doc-fragments.sh sync`; `scripts/check-done.sh` fails while README.md differs from it.

## Commits: Conventional Commits

Every commit is made with your GitHub noreply address (`<id>+<user>@users.noreply.github.com`, GitHub > Settings > Emails), never a personal or work email: set it per clone with `git config --local user.email ...`, since a machine's global git email may be kept for other work. The `pre-commit` hook and CI refuse any other (`scripts/check-identity.sh`).

Every commit message follows [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```
<type>(<scope>): <summary in the imperative, lower case, no full stop>

<optional body: what and why>

<optional footers, e.g. Closes #14, BREAKING CHANGE: ...>
```

**Types**

| Type | Use for | Appears in the changelog |
|---|---|---|
| `feat` | Something a user can see or use | Added |
| `fix` | A bug fix | Fixed |
| `perf` | Faster or lighter, same behaviour | Changed |
| `refactor` | Code change with no behaviour change | no |
| `test` | Tests only | no |
| `docs` | Documentation, findings, ADRs, glossary | only if user-facing |
| `build` | Build system, dependencies, packaging | if it affects users |
| `ci` | CI configuration | no |
| `chore` | Anything else (tooling, housekeeping) | no |
| `revert` | Undoing an earlier commit | as the reverted change |

**Scopes** name the part of the repo, as in the history so far: `app`, `sender`, `feed`, `harness`, `colour`, `waveform`, `accuracy`, `packaging`, `findings`, `adr`, `readme`, and `release` for `chore(release)`. Nothing checks the scope. Omit it when a change spans many.

**Breaking changes** add `!` after the type or scope (`feat(feed)!: ...`) and a `BREAKING CHANGE:` footer saying what breaks and how to move on.

Reference the ticket in a footer (`Refs #15`, or `Closes #15` on the change that finishes it). Merge commits use the same format, e.g. `feat(app): luma waveform (#15)`.

## Versions: Semantic Versioning

The product follows [Semantic Versioning 2.0.0](https://semver.org/). There is one version for the whole product (the app and the Sender ship together). It lives in the root `Cargo.toml` workspace version and in `accuracy/Cargo.toml`, and every release is tagged `vX.Y.Z` on `main`.

While the version is `0.y.z` (before the first public release):

- a breaking change bumps `y` (0.1.4 → 0.2.0);
- `feat`, `fix` and `perf` bump `z` (0.1.4 → 0.1.5);
- `1.0.0` is the first release sold to customers.

From `1.0.0` on: breaking → major, `feat` → minor, `fix`/`perf` → patch.

The **Feed protocol** has its own version (`feed/PROTOCOL.md`), separate from the product version. A breaking protocol change is also a breaking product change.

## Changelog

[`CHANGELOG.md`](CHANGELOG.md) follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).

- Every user-visible change adds a line under `## [Unreleased]` in the same change, under Added, Changed, Deprecated, Removed, Fixed or Security.
- To release: move the Unreleased lines under a new `## [X.Y.Z] - YYYY-MM-DD` heading, bump the version in the files above, commit as `chore(release): vX.Y.Z`, and tag `vX.Y.Z` on `main`.

## Findings

Anything learned by testing (how Resolve behaves, what a measurement showed) is copied into [`docs/findings/`](docs/findings/) when its ticket closes. Decisions that meet the ADR criteria go in [`docs/adr/`](docs/adr/). See [`docs/findings/README.md`](docs/findings/README.md).

## Keeping the repo clean

- **Work to do lives in GitHub issues, never in repo files.** No to-do lists, "open checks" or TODO sections in docs. Leftover work follows "Loose ends" below. Code comments may say `TODO(#n)` only with an issue number.
- **The repo holds records:** findings (`docs/findings/`), research from public sources (`docs/research/`), decisions (`docs/adr/`), vocabulary (`GLOSSARY.md`), the changelog. Records state what is true; they don't track work.
- **Known limitations** a user would care about go in the changelog's release section, which becomes the Release notes. The README points there and does not repeat them.
- **One commit per ticket on the integration branch:** ticket branches are squash-merged with a Conventional Commit message (`feat(app): luma waveform (#15)`).
- **Merged branches and worktrees are deleted** once their work is on the integration branch or `main`.
- **Build outputs are swept automatically:** Cargo never deletes old build outputs, so `target/` (and each worktree's) grows by tens of GB. `scripts/clean-dev.sh` prunes branches GitHub deleted (`git fetch --prune`; the setup scripts also set `fetch.prune`), removes worktrees in `.claude/worktrees/` whose branch is finished (a PR from it was merged and nothing was committed since; squash merges never make a branch an ancestor of `main`) and clean, deletes other finished local branches, then runs `cargo sweep` to drop build outputs unused for 7 days (`SCOPECREEP_SWEEP_DAYS`), keeping the warm cache; `--dry-run` shows what would go. The `post-commit` hook runs it in the background at most once a day, and the setup scripts install `cargo-sweep`. It runs on Linux, macOS and Windows (Git Bash). Keeps any branch that is not finished (no merged PR from it, or commits since) and any worktree with changes.
- **A `prototype/*` branch may be kept unmerged** while an open issue cites it; once none does, delete it.
- **No generated data in git:** test media, renders, dumps, bench results and logs live in `.testdata/` inside the repo folder, git-ignored, so deleting the folder cleans up (CI fails on a tracked file that `.gitignore` covers). Build outputs are git-ignored too.
- **Enforced:** run `git config core.hooksPath .githooks` once per clone; the `commit-msg` hook and the `conventions` CI workflow both run `scripts/check-commits.sh`.
- **`main` is always releasable:** it only receives finished, reviewed work, with the changelog up to date.


## Loose ends

Anything a ticket leaves unverified or undone goes to exactly one home. Search first: `scripts/file-loose-end.sh` lists open issues that match, and refuses to create a duplicate.

| Leftover | Home |
|---|---|
| A bug, or work an agent can do | Its own issue (`bug` or `ready-for-agent`), only if the search finds no match. If it matches, add a comment there. |
| A check (at the app or in Resolve) | A sub-issue of the spec whose work it checks: "standard app check (`docs/checks/app-check.md`), plus <the specifics>" for the app. The agent runs it during that spec's run. With no spec yet, a sub-issue of Parked (#365), saying what it waits for. |
| A minor note nobody needs to act on | A line in the ticket's findings file. |

There are no standing queues (ADR 0067; #120 and #219 were retired). The pinned roadmap #361 gives the order of the specs and each spec's next step. Update it when a spec closes or the order changes.

## Definition of done

Finish every item, unprompted. Work is not done while any item is open.

### A ticket

1. **Tests green:** `cargo test --workspace` (plain `cargo test` skips the accuracy crate), `make -C sender test` (Windows: `scripts\build-sender-windows.cmd`), and `cd harness && python3 -m unittest discover -s tests`.
2. **Records written** where the ticket produces them (a ticket with no visible change and no test findings needs no findings file, ADR or changelog line; the close comment names the records skipped). ADR list, findings index and changelog are checked by `scripts/check-done.sh`. What testing showed in `docs/findings/<ticket>-*.md` with a row in its README; every decision that is hard to reverse, surprising or a real trade-off as an ADR in `docs/adr/`, listed in `docs/adr/README.md`; new terms in `GLOSSARY.md`; a line under `## [Unreleased]` in `CHANGELOG.md` for anything a user can see.
3. **Docs checked against the change:** `scripts/check-docs-drift.sh` on the branch before it is merged (Claude Code on your own machine, no API key); fix what it lists that is really stale, or say in the close comment why not.
4. **Loose ends filed:** every leftover has one home, chosen as in "Loose ends" below, and the findings link to it.
5. **Merged and closed:** squash-merged with one Conventional Commit, pushed, the issue closed with a comment pointing at the commit and findings.
6. **Clean:** the ticket's branches (local and on GitHub) and worktrees deleted; Resolve left on the project that was open, with no scratch projects.

### A spec

1. **Every ticket done**, as above, including the spec's check sub-issues. The agent runs each check itself (scripts, screenshots, keystrokes, ydotool clicks in Resolve, the UHD 50 bench) and records what it saw in the findings.
2. **Sign-off checklist in the PR:** the spec's PR to `main` lists only what a person's eyes must judge (look, feel, a real monitor at 1.5x and 2x, a real mouse), each line pointing at its check. Merging the PR is the product owner's sign-off, and it closes the spec and everything under it (ADR 0067).
3. **Roadmap updated:** the spec marked done on #361, and the next spec's step stated.

### A Test build

Actions, "release", "Run workflow" on any branch builds the Installer for every platform in `packaging/platforms.txt`, including those Releases do not include yet (marked `no`), and keeps it as a workflow artifact for 30 days (the Installer and `SHA256SUMS`). It never publishes. The Sender builds without Resolve or a GPU: the CUDA runtime from apt on Linux and from NVIDIA's network installer on Windows (`nvcc` and `cudart` only), the official OpenFX headers at the tag pinned in `.github/workflows/release.yml`, and `sender/ci/ofxImageEffectExt.h` standing in for Resolve's extension header. To bump OpenFX, change `OFX_REF` and check the Sender still builds. The Windows Installer is compiled by Inno Setup (pinned in the workflow) from `packaging/windows/scopecreep.iss` by `scripts/package-windows.sh`, which takes the same arguments as `scripts/package-linux.sh`. The macOS Installer is built on a hosted Apple Silicon runner (`macos-latest`, as in rust.yml): the Sender with `make -C sender` (Metal, the same OpenFX pin and stand-in header, no CUDA), then `scripts/package-macos.sh` makes the unsigned `.pkg` with `pkgbuild` and `productbuild` from `packaging/macos/`.

### A release

1. **Performance check passes, per platform:** `harness/experiments/uhd50_bench` (ADR 0003) on the build being released, on each platform marked `yes` in `packaging/platforms.txt`, before its tag. A platform is set to `yes` there only once its check has passed on that build (GLOSSARY, Release). The one exception is macOS, which ships on a 1080p 50 pass until UHD 50 is checked on a capable Mac (ADR 0059). A Test build gives the Installer to try on a platform's machine first.
2. **Versioned:** the Unreleased lines moved under `## [X.Y.Z] - date` (known limitations in their own section), the version bumped, `chore(release): vX.Y.Z` merged to `main`.
3. **Tagged:** `git tag vX.Y.Z` on that commit and push the tag. CI does the rest: the `release` workflow builds the Installer for every platform marked `yes` in `packaging/platforms.txt`, and its `publish` job fails, publishing nothing, if the tag does not match the workspace version or `CHANGELOG.md` has no section for it (`scripts/check-release-tag.sh`). Otherwise it publishes a GitHub pre-release (while `0.y.z`) named by the version, with the changelog section as notes, a Full changelog link, the platforms included, each Installer and `SHA256SUMS`. A platform not in the list is never attached. Check the Release page afterwards.
4. **Docs current:** README (what a user needs, platforms), ADR list, findings index; the spec issue closed or its remaining tickets said.
5. **Issues triaged:** finished or obsolete tickets closed with a reason, labels right, links to deleted branches repointed at `main`.
6. **Clean everywhere:** only `main` locally and on GitHub; no worktrees or stashes; no ignored files left in the repo (`git status --ignored`); temporary runs removed from `.testdata/` (keep data the tests and findings use); in Resolve, the user's own projects at the top level and only the `scopecreep-test-*` projects in the `ScopeCreepTesting` folder.
7. **Launcher works:** the app reinstalled to `~/.local/bin/scopecreep` ("Running the app from the app launcher" above), and the Sender installed (`make -C sender install`; restart Resolve, and the test projects need ScopeCreep on their `sender` node, "Test projects" above).

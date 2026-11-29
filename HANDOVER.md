# Handover: Windows checks done, release from Linux

Written 2026-11-29 on the Windows test machine, for the agent on Tom's Linux machine. Tom will say "check the repo for the handover and release everything". **Delete this file in the release commit**: work to do belongs in GitHub issues, not in the repo.

Development continues on Linux only; the Windows PC and the Mac are no longer used for development (Windows stays the place to re-run Windows checks if ever needed).

## Where things are

| Branch (on GitHub) | State |
|---|---|
| `integration/235-windows-port` | Spec #235 (Windows port) plus #259 (spec #234), #262, #282, the code review fixes. Same commit as `windows-fixes`. **Not on `main` yet.** |
| `windows-fixes` | Identical to the integration branch; delete after the merge to `main`. |
| `main` | v0.4.0 plus #234's update check and `84c040a` (ADR 0054, docs only), which the integration branch does not have yet. |
| `integration/264-problem-reports` | **Not on GitHub.** #264 (problem reports: logging, Diagnostics, prefilled issue) and its tickets are closed and say they were merged there (d547e41), but neither the branch nor the commit exists on GitHub and the code is in neither branch above. It should be on the Linux machine: find it (`git branch -a`, `git log --all --oneline | grep -i report`) before anything else. |
| `integration/236-macos-port` | Spec #236 (macOS). Not merged with the Windows work; see "macOS" below. |

## What was verified on Windows

Every acceptance criterion of #247 to #252 and #262 passed on the Windows machine (RTX 3070 Ti, Resolve Studio 21.2), #259 passed by hand, and the UHD 50 check passed from an installed CI Test build. The records: `docs/findings/235-windows-port-checks.md`, `docs/findings/252-windows-uhd50.md`, and the pass/fail comments on each issue. CI (rust, conventions, release Test build for Windows) was green on the last push.

## Decisions made on Windows (each is recorded where named)

- **The Windows app draws with Vulkan, not DirectX 12** (ADR 0056): DirectX 12 needed 28.5 ms of GPU per UHD frame against 4.6 ms on Vulkan, because of how wgpu writes atomics for DirectX. DXC is no longer built in.
- **Tests and GPU examples use the app's own backend** (`platform::graphics`), after the tests passed on Vulkan while the app failed on DirectX.
- **Resolve's bundled Python** (`...\DaVinci Resolve\ResolvePython\ResolvePython.exe`) runs the Colour Setup helper on Windows (ADR 0051 updated).
- **Update in place on Windows** (#259, ADR 0055): download, check against `SHA256SUMS`, open the Installer with the admin prompt, quit. `SCOPECREEP_RELEASES_URL` is honoured only for GitHub over https or localhost.
- **Windows joins Releases** (`packaging/platforms.txt` says `yes`, README badge "released"), having passed UHD 50.
- **One app icon on every OS** from `packaging/icon/scopecreep.png`, a placeholder mark until there is a logo (#282).
- **Commits only with the GitHub noreply identity**, enforced by the pre-commit hook and CI (`scripts/check-identity.sh`, CONTRIBUTING). 15 commits that went out with a work email were rewritten.
- **Dev is self-contained per OS**: `scripts/setup-dev-{linux,macos,windows}`, `scripts/build-sender-{linux,windows}`; generated data in the git-ignored `.testdata/`; test projects only in Resolve's `Local Database`, in the `ScopeCreepTesting` folder (a machine with the old `scopecreep` folder is asked to rename it). README "Developing" and `docs/porting-workflow.md` say what lives outside the repo folder.
- **The UHD 50 bench ends with PASS or FAIL** from the Sender's rate and the app's missed frames (CLAUDE.md's Resolve-checks rule updated).
- **An elevated Resolve is named**: if Resolve runs as administrator the app says so instead of failing silently.
- Repo page: badges, description "For Linux, macOS and Windows" and 20 topics for colourists were set on GitHub.

## Not verified (do these on Linux before releasing)

- `scripts/setup-dev-linux.sh` and `scripts/build-sender-linux.sh` have never run (written on Windows).
- The Linux-only harness tests (`test_release_scripts.py`, `test_package_windows.py`) skip on Windows: run them.
- The Linux icon (window and launcher) from `scripts/package-linux.sh` plus `packaging/linux/install.sh`.
- `harness.py render` still renders into `~/Videos/scopecreep-test-render-tmp`.
- The macOS dev script and everything Mac.

## Decisions Tom still has to make

1. **macOS in this release?** Recommended: no. The Mac run (findings `255-metal-sender-on-the-mac.md` on the macOS branch) showed Resolve falling from 50 to 18 fps at UHD with the Sender on, against ADR 0003 (#258 open), plus a Metal accuracy issue (#263); in-place update is not wired for macOS; the branch needs the merge follow-ups posted on #236. Releasing Linux and Windows and keeping macOS "in development" is accurate. If Tom wants the Mac anyway, it is a preview that slows Resolve at UHD and must say so.
2. **Problem reports (#264) in this release?** Recommended: yes, once the branch is found and merged, so testers in the wild can report from the start.

## Release, in order

1. Confirm `git config user.email` is the GitHub noreply address (`bash scripts/check-identity.sh --current`).
2. Find and push `integration/264-problem-reports` (above).
3. Bring it together on one branch from `main`: merge `main` into `integration/235-windows-port` (picks up ADR 0054), then merge the #264 branch. Expect conflicts in `CHANGELOG.md`, `README.md` (ADR list: 0054 sits between 0051 and 0055), `app/src/main.rs`, `app/src/commands.rs` and `app/src/menu_bar.rs`. The next free ADR number is 0057.
4. Run everything on Linux: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cd harness && python3 -m unittest discover -s tests`, `scripts/check-done.sh`, and the "Not verified" list above.
5. Docs, single source of truth: make README, CHANGELOG (Unreleased), GLOSSARY and CONTRIBUTING agree with the merged state, including problem reports and the macOS decision; point, don't repeat.
6. Open a PR to `main`, let CI pass, merge.
7. Run a `release.yml` Test build on `main` and check both Installers (CONTRIBUTING, "Release": the Linux packaging step has not run in CI since the executable-bit fix, `5e8b9b1`).
8. Release as CONTRIBUTING's "Release" section says: version **0.5.0** (new features since 0.4.0: Windows, update in place, problem reports), `chore(release): v0.5.0`, tag `v0.5.0` on `main`. CI publishes the pre-release with the Linux and Windows Installers and `SHA256SUMS`. Check the Release page. Ask Tom before pushing the tag: it publishes to everyone.
9. After publishing: on Windows, a v0.4.0 install has no Windows Installer to update from, so the first Windows install is by hand; from v0.5.0 on, Update installs in place (Windows) or opens the Release page (Linux).

## Issues to update when merged to `main`

- Close: #235 and #247, #248, #249, #250, #251, #252, #262 (all criteria passed; comments on each); #259 and #234 (macOS in-place update is a #236 follow-up, noted there); #282 once the icon has been seen on Linux and on screen on Windows.
- #264 and its tickets are closed already, but their code is not on GitHub: add a comment linking the merge commit once it is.
- Keep #236 and its tickets open; follow-ups for its merge are in the comment on #236 of 2026-11-29.
- Candidate follow-up issue: the Stage 0 experiments (`harness/experiments/copy_cost`, `hidden_branch`) hard-code `/tmp` and one machine's paths.

## On the Windows machine, if it is ever used again

The bench project `scopecreep-test-bench50` points at media that moved: relink its clips to `.testdata\media\uhd` in the repo. The installed ScopeCreep there is a local test build labelled 0.4.1 (from the update test); install the real v0.5.0 over it.

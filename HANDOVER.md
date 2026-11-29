# Handover: finish the merge and release from the Linux machine

Written 2026-11-29 after the Windows checks, for whoever picks up next (Tom will say "check the repo for the handover and release everything"). It holds only what is transient: where the branches stand and the steps for this release. Everything durable is already in the repo, listed under "Read first". **Delete this file in the release commit**; anything still open by then goes in a GitHub issue.

## Read first

- PR **#283** (`integration/235-windows-port` → `main`, draft): what is verified, the decisions, what is not verified, and the issues it closes.
- Decisions: ADRs 0051 (updated: Resolve's bundled Python on Windows), 0055 (update in place), 0056 (Vulkan on Windows), 0057 (development is self-contained in the repo folder), 0058 (one icon from one source).
- What testing showed: `docs/findings/235-windows-port-checks.md`, `docs/findings/252-windows-uhd50.md`, and the pass/fail comment on each issue.
- How to develop and port: README "Developing", `docs/porting-workflow.md`, `docs/windows-agent-brief.md`, CONTRIBUTING (release steps, commit identity, generated data).

## Where the branches stand

- `integration/235-windows-port` = `windows-fixes`, on GitHub, CI green. PR #283 targets `main`. `windows-fixes` can be deleted once #283 is merged.
- `main` has one commit the PR branch lacks (`84c040a`, ADR 0054, docs only): merge `main` into the PR branch first; expect a conflict only in the README's ADR list (0054 sits between 0051 and 0055).
- **`integration/264-problem-reports` is not on GitHub.** #264 and its tickets are closed and say they were merged there (`d547e41`), but neither the branch nor the commit exists on GitHub and the code is in neither branch. It should be on the Linux machine (`git branch -a`, `git log --all --oneline | grep -i report`). Push it and open it as its own PR, so it goes through CI.
- `integration/236-macos-port` (spec #236) is not merged with the Windows work; the changes it needs for that are in the comment on #236 of 2026-11-29.
- The next free ADR number is 0059 (the macOS branch uses 0052 and 0053, `main` 0054).

## Two decisions for Tom before releasing

1. **macOS in this release?** Recommended: no. On the Mac (findings `255-metal-sender-on-the-mac.md` on the macOS branch) Resolve fell from 50 to 18 fps at UHD with the Sender on, against ADR 0003 (#258 open); Metal's `pow` is off on a dark PQ value (#263); update in place is not wired for macOS. The repo description says "For Linux, macOS and Windows" and the README badge says macOS "in development": keep the badge accurate.
2. **Problem reports (#264) in this release?** Recommended: yes, once found and merged, so testers can report from the start.

## Release steps

1. `bash scripts/check-identity.sh --current` (commits use the GitHub noreply address).
2. Find and push the #264 branch; open its PR.
3. On Linux, run what Windows could not (listed in PR #283 under "Not verified"): `scripts/setup-dev-linux.sh`, `scripts/build-sender-linux.sh`, the Linux-only harness tests, the Linux icon, `harness.py render`. Plus the full checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cd harness && python3 -m unittest discover -s tests`, `scripts/check-done.sh`.
4. Merge `main` into the #283 branch, mark it ready, merge with a merge commit (not a squash: the issue comments quote its commits). Then the #264 PR.
5. Make the docs agree with the merged state (problem reports, the macOS decision), pointing rather than repeating.
6. Run a `release.yml` Test build on `main` and check both Installers: its Linux packaging job has not run since the executable-bit fix (`5e8b9b1`).
7. Release as CONTRIBUTING "Release" says: **v0.5.0** (Windows, update in place, problem reports), `chore(release): v0.5.0` with this file deleted, tag `v0.5.0` on `main`. **Ask Tom before pushing the tag**: it publishes to everyone. Check the Release page has the Linux and Windows Installers and `SHA256SUMS`.

## Issues

- PR #283 closes #235, #247 to #252, #262, #259 and #234 on merge. #282 stays open until the icon is seen on Linux and on screen on Windows.
- #264 and its tickets are closed, but their code is not on GitHub yet: comment with the merge commit once it is.
- To file (not yet issues): the Saturation Panel's title runs into its Fit chip when the Panel is narrow (seen on Windows, likely every OS); the Stage 0 experiments (`harness/experiments/copy_cost`, `hidden_branch`) hard-code `/tmp` and one machine's paths; the update dialog closes with no progress shown beyond the status line.

## The Windows machine, if it is used again

Its Resolve bench project `scopecreep-test-bench50` points at media that moved: relink the clips to `.testdata\media\uhd` in the repo. Its installed ScopeCreep is a local test build labelled 0.4.1 (from the update test): install the real v0.5.0 over it.

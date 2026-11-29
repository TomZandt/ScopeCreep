# Development is self-contained in the repo folder, on every OS

Date: 2026-11-29 (spec #235). Decided by the product owner while the Windows port was checked on a second machine.

Until the Windows checks, developing ScopeCreep assumed one Linux machine: test data in `~/scopecreep-testdata`, the bench project imported from a `.drp` exported there, the Windows toolchain installed by hand, and a few settings set per machine. Setting up the Windows machine showed what that costs: steps that lived only in someone's head, files spread outside the repo, and a test-project setup no other machine could repeat.

## Decision

- **Scripts, per OS, with one interface:** `scripts/setup-dev-<os>` installs whatever of the toolchain is missing and skips what is there; `scripts/build-sender-<os>` builds and tests the Sender. A new machine is one command from building. Nothing in the repo names a person or a machine (no user names, drive letters, personal paths or emails).
- **Everything the workflow generates lives inside the repo folder, git-ignored:** test media, bench results, dumps, screenshots and probe builds in `.testdata/` (`harness/scopecreep_harness/paths.py`; `SCOPECREEP_TESTDATA` overrides it), builds in `target/` and `sender/build/`. CI fails if a git-ignored file is tracked. Deleting the repo folder cleans up.
- **What lives outside it, by necessity:** the system toolchains (installed once per machine), render staging (Resolve renders only into its Media Storage locations: `~/Videos/scopecreep-test-render-tmp`, emptied by the render step, `SCOPECREEP_RENDER_STAGING` overrides it), and the test projects inside Resolve.
- **Test projects in Resolve:** only in Resolve's built-in `Local Database` (`SCOPECREEP_RESOLVE_DATABASE` names another), in a `ScopeCreepTesting` folder, the same on every machine. A machine with the older `scopecreep` folder is asked to rename it, since Resolve's scripting cannot rename a folder. The harness's `clean` command removes them.
- **Projects are built by script on every OS:** the UHD 50 bench project comes from `harness/experiments/uhd50_bench/build.py` (Colour Setup from `setups.py`, the clip generated if missing), and an existing one is kept, since it holds the Sender added by hand.
- The installed app is the end user's way in; its state (for example `%APPDATA%\ScopeCreep`) is not dev state.

## Considered and rejected

- **Test data in the home folder** (`~/scopecreep-testdata`): survives deleting the repo and differs per machine.
- **Settings per machine** (environment variables set once on the Windows machine): invisible to the next developer; the defaults now do what they did.
- **Keeping the `.drp` import:** one machine's export, not in git.

## Consequences

- Building the app and packaging want a Python 3 (the icon generator, ADR 0058, and the harness).
- `docs/porting-workflow.md` and CONTRIBUTING "Developing" describe the setup; CONTRIBUTING holds the rules (generated data, commit identity).

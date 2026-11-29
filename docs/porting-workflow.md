# Porting to a platform we can't build on the dev machine

How the Windows (#235) and macOS (#236) ports were run, both shipped in v0.5.0, and how a future port should run. The dev machine is Linux: it can write the platform code but not compile or run it. Like writing a translation without hearing the language spoken, it needs a native speaker to read it aloud before it counts.

## Roles

| Where | Does |
|---|---|
| Linux dev machine | All platform code, per-platform modules, the build scripts, the Installer script, the workflow job. Linux behaviour never changes. |
| Hosted CI runner (no GPU) | Feed tests, clippy and a build of the app, Sender and Installer. Standard runners are free on this public repo. |
| The target machine (GPU, Resolve Studio) | Builds the branch, runs `feed-synth`, the fake-host test, Resolve and `uhd50_bench`. The only place a ticket's acceptance criteria are proved. |

## Order

1. **Prefactor first** (#247 for Windows): every platform-specific call goes behind one per-platform module, so a port adds a file instead of editing call sites. It lands on the port's integration branch (`integration/<spec>-<platform>`, merged to `main` and deleted when the port ships) before any port code.
2. **Write all the port code on Linux, then push once.** One batch of compile errors on the target machine beats one per ticket, and the tickets depend on each other anyway (the Sender needs the Feed, the Installer needs the Sender). Nothing is pushed until the Installer ticket is written. No per-ticket pushes, no draft PR in the meantime: `rust.yml` and `conventions.yml` run on every push.
3. **Build on the target machine** from a checkout of the port's integration branch. Compile errors go back to the dev machine and are fixed in one pass.
4. **Test one ticket per session, in ticket order**: Feed and app with `feed-synth`, then the Sender and its fake-host test, then Colour Setup and the bench harness in Resolve.
5. **The Installer is the last check, not the feedback loop.** Run a manual `release.yml` Test build, install the setup file on the target machine and check install, the Start menu or Applications entry, and uninstall.
6. **The UHD 50 bench is run from that installed Test build** (Sender off, on, on with the app). Findings go in `docs/findings/`. Only a pass adds the platform to the included platforms.

## Closing tickets

A ticket whose criteria need the target machine stays open until a person has confirmed them there. Until then it gets a progress comment saying what is written and what is untested. Do not close a ticket on CI alone.

## Setting up a target machine (once)

Run the platform's script, which installs what is missing and skips what is there: `scripts/setup-dev-windows.cmd`, `scripts/setup-dev-linux.sh` or `scripts/setup-dev-macos.sh` (the shared toolchain). Then build the Sender with `scripts/build-sender-windows.cmd`, `scripts/build-sender-linux.sh` or `scripts/build-sender-macos.sh`. By hand: the GPU driver, Resolve Studio with external scripting set to Local (see `docs/findings/05-external-scripting.md`) and your GitHub noreply address as the commit identity.

Everything the workflow generates (builds, test data, bench results) lives inside the repo folder, git-ignored, so deleting the folder cleans up. The system toolchains, the `ScopeCreepTesting` projects in Resolve (the harness's `clean` command) and render staging (`~/Videos/scopecreep-test-render-tmp`, because Resolve renders only into its Media Storage locations; the render step empties it) are the three things outside it.

## Lessons that apply to any port

- **Tests run on the app's own GPU backend.** Tests and examples take their instance from `platform::graphics`, the call the app uses. A helper that allowed every backend let the Windows tests pass on Vulkan while the app ran DirectX 12, and hid two bugs.
- **Scripts made on Windows lose the executable bit.** A new `.sh` is stored 644 and CI cannot run it: `git update-index --chmod=+x <file>`. CI checks every `.sh`.
- **Line endings are set in `.gitattributes`:** `*.sh` stay LF and `*.cmd` stay CRLF on every checkout, whatever a machine's `core.autocrlf` says.
- **Commit identity:** a GitHub noreply address on every machine, checked by the pre-commit hook and CI (`scripts/check-identity.sh`).
- **The bench verdict is the result.** `uhd50_bench` ends with PASS or FAIL and why; a platform joins the included platforms only on a pass, with the numbers in `docs/findings/`. A first run can fail in the app rather than in Resolve or the Sender (Windows on DirectX 12, ADR 0056): measure before deciding what to change, and judge a graphics backend on speed as well as correctness.

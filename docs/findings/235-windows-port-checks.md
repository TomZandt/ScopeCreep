# #235 Windows port: what the checks on the Windows machine verified (#247 to #251, #262)

Checked on 2026-11-29 on Windows 11 Pro 10.0.26200, RTX 3070 Ti (driver 610.88, WDDM), CUDA 13.3.73, MSVC 19.44 (Visual Studio 2022 17.14), Rust 1.90 (MSVC), DaVinci Resolve Studio 21.2.0.6. The code was written on Linux; this is what running it on Windows showed. The UHD 50 check is `252-windows-uhd50.md`.

## Build and tests (#247)

The workspace built, passed clippy with `-D warnings` and passed its tests on the first try. But the tests chose their GPU backend from the environment, so on Windows they ran on Vulkan while the app ran on DirectX 12, and two DirectX-only faults went unseen. The tests and GPU examples now take the app's own backend (`platform::graphics`).

## App and Feed (#248)

- The Feed is the named mapping `Local\scopecreep-feed`, read from a second process; `SCOPECREEP_FEED` moves it (two `feed-synth`s ran side by side on two names); closing the writer removes the mapping and the app shows "no Feed".
- Settings (`pages`, `panel-settings`) live in `%APPDATA%\ScopeCreep` and survive a close and restart. No console window; sharp and correctly sized at 200% display scaling.
- On DirectX 12 the waveform's fragment shader failed to compile: FXC rejected the HLSL naga made from a function ending on `discard` (`X3507: Not all control paths return a value`). Fixed with an unreachable return. FXC also froze the window for up to a minute at every start and drifted in the ACES 2 output transforms (worst 1.16e-2). DXC fixed both, but DirectX 12 was then too slow for UHD 50 (`252-windows-uhd50.md`) and the app moved to Vulkan (ADR 0056), where none of this applies.

## Sender (#249)

- Resolve's OpenFX headers are at the CMake default (`C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\Developer\OpenFX\OpenFX-1.4\include`). The Sender builds with no warnings against them and against CI's (official OpenFX 1.5.1 plus `sender/ci/ofxImageEffectExt.h`). The fake-host, guest and links-only-system-libraries tests pass; the `.ofx` imports `KERNEL32.dll` only.
- CUDA pins a view of a paging-file-backed named mapping (`CreateFileMapping(INVALID_HANDLE_VALUE, ...)`, as the Feed uses): `cudaHostRegister` succeeded at 4 MB and at a 3-slot UHD float ring (398 MB), and an async device-to-host copy into the pinned view ran at 26.0 GB/s (a UHD float frame in about 5 ms). `harness/experiments/pin_probe` repeats the check.
- Installed to `C:\Program Files\Common Files\OFX\Plugins`, ScopeCreep is under Effects > OpenFX and the app shows Resolve's picture.

## Colour Setup and harness (#250)

- Resolve 21.2 ships its own Python 3.14 at `C:\Program Files\Blackmagic Design\DaVinci Resolve\ResolvePython\ResolvePython.exe`, a subfolder ADR 0051 had not expected; it imports `DaVinciResolveScript` by itself. The app and harness now look there first. `fusionscript.dll` and the scripting module are where Resolve's README says.
- The helper ran under that Python as a child of the app, and died at once when the app was killed (job object).
- The Colour Setup line matched the project (ACEScct, Rec.709 BT.1886 output transform, video levels; the ACES version is not exposed by scripting in 21.2, so "assumes ACES 2.0", as designed).
- `os.symlink` needs a privilege on Windows (WinError 1314), so the test-media writer now falls back to hard links. The bench project is built by script on every OS (no Linux `.drp`), in the `ScopeCreepTesting` folder of Resolve's built-in `Local Database` only.
- One scripting connection hung for over 150 s once and did not repeat; not explained.

## Installer (#251)

From the `release.yml` Test build, installed and uninstalled by hand: asks to close Resolve when it runs; the app goes to `C:\Program Files\ScopeCreep`, the Sender to the Common Files OFX folder; a Start menu entry; an Add or Remove Programs entry (ScopeCreep 0.4.0, with the uninstaller); `INSTALL.txt` explains SmartScreen and NVIDIA/CUDA; uninstall removes the app, the Sender, the shortcut and the entry and keeps `%APPDATA%\ScopeCreep`.

## The C and Rust locator agree (#262)

`feed/tests/c_interop.rs` runs on Windows: a Rust writer read by the C header and the reverse, including a replaced Feed either way. No disagreement.

## Pitfalls of developing on Windows, now guarded

- Scripts added on Windows lose the executable bit in git (CI failed with exit 126); CI now checks every `.sh` is 755.
- A clone with no identity of its own takes the machine's global git email; commits must use the GitHub noreply address, checked by the pre-commit hook and CI.
- Batch files keep CRLF and shell scripts LF on every checkout (`.gitattributes`).

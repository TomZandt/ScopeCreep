# macOS joins the Releases on a 1080p 50 check, before UHD 50 is re-checked on a capable Mac

Date: 2026-11-29 (spec #236, #258). An exception to the release rule in `CONTRIBUTING.md` and the GLOSSARY's Release, which add a platform only once its UHD 50 check (ADR 0003) has passed.

The first Mac run (`docs/findings/255-metal-sender-on-the-mac.md`) was on a base Mac mini (M4) used as a server. At 1080p 50 the bench passed: the Sender passed 50.00 frames a second with and without the app. At UHD the bench could not run (no test project or EXR frames on that Mac), and by eye Resolve played 50 fps with the Sender disabled and about 18 fps with it enabled. A UHD 50 grade is not what a base M4 is bought for, so that run says little about the Macs colourists grade UHD on. Holding macOS back until a capable Mac is to hand would keep a working Installer from every Mac user, like refusing to sell a car because it was only road-tested on a narrow lane.

## Decision

- The owner decided macOS ships: `packaging/platforms.txt` marks it `yes`, and from v0.5.0 Releases include the macOS Installer.
- UHD 50 on macOS is not claimed. It is a Known limitation in the changelog until the bench passes on a capable Apple Silicon Mac; #258 stays open for that run, and its numbers go into `docs/findings/` when it closes.
- Every other platform keeps the rule: added only on a UHD 50 pass.

## Consequences

- A Mac user may see Resolve slow down at UHD 50 with the Sender on, which ADR 0003 forbids. The changelog says so.
- If the capable-Mac run fails, macOS goes back to `no` until the Metal path is fixed, and the Known limitation stays.

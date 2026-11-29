# On Linux the user chooses: Update in place with a password prompt, or the manual download

Date: 2026-11-29 (#295). Amends ADR 0055, under which Linux only opened the Release page.

On Linux, Update only opens the Release page (spec #234 left installing in place out of scope). The user downloads the tarball, unpacks it and runs `./install.sh`, which asks for a password through sudo because the Sender goes in `/usr/OFX/Plugins`, a folder root owns, where Resolve looks for plugins. That works, but it is more steps than Windows and macOS, where Update installs in place. Linux users differ, though. Some want the one-click path. Others distrust any app that asks for root to update itself, and would rather manage installs themselves. And some desktops (minimal window managers, remote sessions) have no graphical password prompt at all.

Think of a parcel at the door: you can sign for it and have the courier carry it in, or you can collect it from the depot yourself. Both get you the same parcel; which one is up to you, every time.

## Decision

- **The user always has the choice.** On Linux the Update dialog offers **Install** and **Open Release page** side by side, with Skip this version and Later as before. Neither runs on its own: nothing is downloaded with privileges until the user clicks Install.
- **Install** downloads the Linux tarball and `SHA256SUMS` in the background into a fresh temporary folder, checks the checksum before unpacking (as ADR 0055), unpacks it and runs its `install.sh` through `pkexec`. The desktop's own password prompt then says what is asking. The user can cancel it. On success the app quits and says to restart Resolve, as on Windows and macOS.
- **Open Release page** is the manual path, as today: download, check, `./install.sh`.
- **Install writes to the same places** as the install it replaces: the app where the running binary is (`~/.local/bin` or `/usr/local/bin`) and the Sender in `/usr/OFX/Plugins`.
- **Install is offered only where it can work.** Without `pkexec`, without a polkit authentication agent, or when the running app is not in a place `install.sh` installs to (a custom or hand-built install), the dialog offers only Open Release page.
- **Any failure** (download, checksum, unpack, a cancelled or refused prompt, `install.sh` failing) runs nothing further and opens the Release page, as on the other platforms.
- The choice is made each time an update is offered. The app does not remember "always install", so it never elevates without the user's click and password.

## Considered options

- **Keep only the Release page.** Rejected: it leaves Linux users a step behind the other platforms for no reason when the system can ask for the password itself.
- **Install in place by default, like Windows and macOS.** Rejected: it takes root without asking the users who don't want that, and fails on desktops with no password prompt.
- **Open a terminal running `sudo ./install.sh`.** Rejected: there is no standard way to open a terminal across Linux desktops, and it shows a raw sudo prompt in a window the user didn't open.
- **Install the Sender for the user only, without root.** Rejected: Resolve looks for plugins in `/usr/OFX/Plugins`.

## Consequences

- The Linux Update dialog has one more button than on Windows and macOS. That is deliberate, and it appears only where Install can work.
- The app gains a check for `pkexec` and a running polkit agent, and of where it was installed from. Tests drive these at the platform seam, without a real `pkexec`.
- The README's "Updates" section and ADR 0055 say both paths once #295 is built.

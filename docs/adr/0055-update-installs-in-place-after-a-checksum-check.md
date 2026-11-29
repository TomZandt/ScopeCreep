# Update installs in place, only after the Installer matches the Release's checksums

Date: 2026-11-29 (spec #234, ticket #259). Follows ADR 0048, which left "installing the update in place" open.

> **Amended by [ADR 0061](0061-on-linux-the-user-chooses-in-place-update-or-the-manual-download.md) (#295):** on Linux the user chooses between Install (in place, with a password prompt) and Open Release page.

On Windows the Update button used to open the Release page and leave the download to the user. It now fetches the Installer itself. Think of a courier who checks the parcel against the packing slip at the door and only then carries it in: a parcel that does not match goes back, and the user is sent to the shop (the Release page) instead.

## Decision

- Update downloads the Installer and the Release's `SHA256SUMS` on a thread of its own (the Window and the Feed never wait), into a fresh, empty folder in the temp folder.
- The Installer's SHA-256 must equal the line for its name in `SHA256SUMS` (`<hex> *<name>`, as the packaging scripts write it). The file is written to disk only after it matches, and is never opened otherwise.
- Any failure (download, missing or wrong checksum, write, launch) opens the Release page instead, so the user is never left with nothing.
- Windows opens the Installer with ShellExecute's "open" verb (`platform::open_installer`), so Windows shows its administrator prompt for the per-machine Installer. A plain process start of an exe that requires elevation fails. Once the request is accepted the app quits as on a normal close; the Installer closes any copy still running.
- Linux keeps opening the Release page. macOS installs in place too since its Installer joined (#236): `open_installer` hands the `.pkg` to `open`, which starts Apple's Installer (it asks for the administrator password to write to `/Applications`), and the app quits as on Windows.
- The downloads send the same generic User-Agent as the check. `SCOPECREEP_RELEASES_URL` (unset in normal use) points the check at another list of Releases, so an update can be tried by hand against a local server. Whoever sets it chooses the Installer the app runs elevated, so it is honoured only for an https GitHub address or a server on this machine (localhost, 127.0.0.1, ::1), and the Installer and SHA256SUMS addresses must be GitHub's over https (or on this machine when the list is); anything else is ignored. A failed update removes its temporary folder, and start-up removes the ones earlier runs left.

## Considered options

- **Trust HTTPS alone.** Rejected: the checksum also catches a truncated or swapped asset, at the cost of one small file.
- **Leave the downloaded Installer in a fixed folder.** Rejected: a stale or planted file could be the one that is opened.

## Consequences

- The Installer is unsigned (SmartScreen may still warn); the checksum comes from the same Release, so it guards against corruption and a wrong file, not against a compromised Release.
- `sha2` is a new dependency.

# Third-party notices are generated for each Installer, under one permissive licence policy

Date: 2026-11-29.

ScopeCreep ships other people's work inside it: about 160 to 190 Rust crates compiled into the app (wgpu, winit, glyphon, ureq with rustls, ring and webpki-roots, and so on, depending on the platform), the OpenFX headers and NVIDIA's CUDA runtime compiled into the Sender, the fonts and icons, and on Windows the Inno Setup installer and uninstaller. Most of these licences (MIT, BSD, ISC, Zlib, Apache-2.0) let us ship them in a commercial product as long as their copyright and licence text go with every copy. Until now `THIRD-PARTY.md` covered only the fonts and icons, and no Installer carried any notices.

The crate list changes every time `Cargo.lock` does. A list kept by hand would be out of date after the next `cargo update`, like an ingredients label printed once and stuck on every batch whatever went into it. The label has to be printed from the recipe each time the batch is made.

## Decision

- **Crate notices are generated, never written or committed.** `scripts/third-party-notices.sh OUT [TARGET]` runs cargo-about (config and template in `packaging/notices/`) on `Cargo.lock` for one platform's target, without build-only or test-only crates, and writes `THIRD-PARTY.md` followed by every crate's licence text. The output is generated data, so it is not in git.
- **`THIRD-PARTY.md` stays the one hand-written source** for everything that is not a crate: fonts, icons, the Rust standard library, OpenFX, the CUDA runtime, Inno Setup, and the compiler runtimes that need no notice.
- **Every Installer carries the result as `THIRD-PARTY-NOTICES.txt`:** beside `INSTALL.txt` in the Linux tarball, in the install folder on Windows, and in `/Library/Application Support/ScopeCreep` on macOS. The release workflow generates it on each platform's runner (cargo-about pinned) and passes it to the package scripts as an optional fifth argument. The workflow sets `SCOPECREEP_REQUIRE_NOTICES=1`, so an Installer cannot be made without it. A local run without the file only warns, so packaging still works on a machine without cargo-about.
- **One licence policy, in `deny.toml`.** Its allow list holds only the permissive licences the crates use today (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, CDLA-Permissive-2.0). CI runs `cargo deny check licenses` on every push, licences only, so a security advisory published overnight never fails a build. The notices script hands the same list to cargo-about, which fails on any crate outside it. No GPL, AGPL or LGPL: a crate offering one of those or an allowed licence (self_cell is `Apache-2.0 OR GPL-2.0-only`) is used under the allowed one.

## Considered options

- **Commit a generated `THIRD-PARTY-CRATES.md` and check that it is current.** Rejected: the repo keeps generated data out of git, and every dependency bump would need a regenerated file in the same commit.
- **Write the crate list by hand.** Rejected: it would be wrong after the next `cargo update`.
- **One notices file for all platforms.** Rejected: it would list crates an Installer does not contain (winit's Wayland crates on Windows, muda off macOS). Generating per target lists exactly what each app is built from.
- **cargo-about's own `accepted` list beside cargo-deny's.** Rejected: two lists drift apart. The script builds cargo-about's config from `deny.toml`, and a harness test checks it reads the whole list.

## Consequences

- Adding a crate whose licence is not on the list fails CI. Allowing a new licence is a deliberate edit to `deny.toml`, reviewed like any other change. A copyleft licence would also need the ScopeCreep Licence to be reconsidered.
- A new non-Cargo component (a library compiled into the Sender, a bundled asset) needs its own entry in `THIRD-PARTY.md`. No tool finds those.
- The CUDA runtime's notice is not a licence to reproduce. It says what NVIDIA's EULA requires of a distributor: the runtime is NVIDIA's, it is used only by the Sender, it may not be extracted, modified or reverse engineered, and the ScopeCreep Licence's permission to change ScopeCreep does not cover it.
- Each Release build gains a pinned cargo-about download and a few seconds of generation per platform. Every push gains one short cargo-deny job.

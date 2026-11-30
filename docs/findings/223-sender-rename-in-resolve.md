# #223: the Sender called ScopeCreep in Resolve, and the Sender's own log (2026-11-30)

What the checks from the standing queue #120 showed on Linux, DaVinci Resolve Studio 21.2.0.6 (Help, About: "Version 21.2 Build 6"), RTX 3070 Ti, the 0.5.2 Sender and app.

## The new name

- ScopeCreep is in the OpenFX list, and `GetToolsInNode()` names the tool `OFX: ScopeCreep` (it was assumed from the old label until now).
- All ten `scopecreep-test-*` projects carry ScopeCreep and no probe: `clone-sender` verified and replaced the nine cloned ones (Sender renders in the Feed, Colour Setup, EXR renders equal to the references, difference 0.0). `scopecreep-test-dwg-p3d65` was swapped by hand on its main timeline and on its `original` and `hidden-branch` timelines; `perf-uhd` and `bench50` were already clean. The node must be labelled `sender`: a node labelled "Corrector" fails the check.

## The Sender's log

- `~/.config/scopecreep/logs/sender.log` holds the load (Sender 0.5.2, CUDA, the GPU), `host name=DaVinciResolve resolve=21.2.0.6 ofx_api=1.4` (the version read from the host's OFX numbers equals Help, About), the Feed creation, each instance with its timeline rate, the staging buffers and the ring, and the app connecting and disconnecting.
- Help, Report a problem… shows the Resolve version, the OFX host version, Feed, Panels open, Feed loop and the Sender log's last lines. One fault: the Colour Setup row shows "DaVinci WG/Intermediate" as `<path>` (#307).

## What to know when driving the test projects from the harness

- **A project that still has the old probe pops up an "OpenFX plugins not available" box** (`com.scopecreep.probesender`) when Resolve opens it. While the box is up Resolve's scripting answers nothing, and the harness stops with "current project database is None". Click OK, and swap the probe on every timeline of the project (a node holding the missing plugin lists no tools).
- **`clone-sender --verify-only` replaces nothing**, so the originals keep the probe. Run `clone-sender` without it to replace the originals with the verified clones.
- **A fresh checkout has no test media or dumps.** `harness.py media` generates the media; `harness.py dump` and `render` make the dumps and the reference renders. Without the media every project shows offline clips, and the Media Pool's Reconnect Media has to be pointed at `.testdata/media` (a dot folder: type the path, or show hidden files, in the picker).
- **A project that fails the colour setup check can be remade** with `harness.py --only <key> projects`, then `dump` and `render` for the same key (done for `dwg-rec709`, `yrgb-rec709g24-full`).
- **Intermittent:** some verify runs failed with "Resolve refused render format exr/RGBFloat" or "could not queue render" on projects that had passed. Not looked into.
- **Resolve is left in the Project Manager** after a run that failed or went through every clone, which stops the next run; open any project first.

## Not verified here

- The old UHD 50 numbers (findings 244, 252) still stand; the UHD 50 bench with the app was re-run on 0.5.2 (finding 117, finding 216, ADR 0063).

# #303 Two NVIDIA cards: why the Sender's copy failed, and what fixed it

What a user report (Windows, 2026-11-30) and the fix for it showed. Resolve 21.1.2, an RTX A5000 for Resolve and an RTX 3080 set to ignore in Resolve's GPU settings, ScopeCreep 0.5.1. Fixed in 0.5.2.

## What happened

- The app showed "sender: the frame could not be queued: invalid resource handle" and the Feed stayed at "no frame". The Sender log had `ERROR sender: the frame copy could not be queued: invalid resource handle` once, one second after it built the ring. Every later frame was counted as "Sender busy".
- The Sender made its CUDA stream, event and staging buffers on the worker thread, which had never chosen a device, so they were on CUDA's default device 0. CUDA numbers cards fastest first by default, so the 3080 was device 0, while Resolve renders on the A5000. An event recorded on Resolve's stream (A5000) and waited on by the Sender's stream (3080) is "invalid resource handle". With one card, or with Resolve on device 0, it never showed (Linux, the test machines and the Stage 0 runs).
- Telling Resolve to ignore a card does not change CUDA's numbering, so the card Resolve uses is not necessarily device 0.

## What the fix does (ADR 0064)

- The frame's GPU is read from its own pointer (`cudaPointerGetAttributes`); when the runtime cannot say, the GPU the render thread is on is used.
- Each GPU that frames come from gets its own stream, event and staging buffers, made on a helper thread the first time a frame from it arrives, never on a render thread. Until they exist that GPU's frames are skipped. A failure is logged and retried every 5 seconds without touching the other GPUs.
- The Feed's memory is pinned as portable, so any GPU's copy can write into it.
- Covered by the design, not tested on a machine with two cards: one card that is not device 0 (the report), several at once (Resolve's multi-GPU setting), a switch of card mid-session.

## Logging added because the report could not show this

The Sender log now lists the CUDA runtime and driver versions and every GPU at load, and a copy error names the frame's GPU, the staging's GPU and the CUDA step. Metal logs its GPUs and names both in its own "different GPU" error. The report's Diagnostics still show only the GPU the app draws on (#304). Two faults in the report itself were found on the way: the Feed loop timings were redacted as paths (`frames/s` looked like a path), and the Sender log's last 15 lines pushed out its load lines.

## Checks

- Linux, one RTX 3070 Ti, 2026-11-30: `make -C sender test` passes and the UHD 50 bench passes with the fix (Sender 49.96 renders a second, the app read every frame after its start-up). That shows the one-card case is unharmed.
- Confirmed by the reporter on their two-card Windows PC with 0.5.2 (2026-12-01): "All working, bug is fixed."
- Not tested: Resolve using several cards at once, and macOS (Apple Silicon has one GPU; the Metal part only logs more).

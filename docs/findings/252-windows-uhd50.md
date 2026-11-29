# #252 UHD 50 on Windows: does the Sender, or the Sender plus the app, slow Resolve down?

What ticket #252 measured on 2026-11-29. Windows 11 Pro 10.0.26200, NVIDIA GeForce RTX 3070 Ti (driver 610.88, WDDM), DaVinci Resolve Studio 21.2.0.6 with GPU processing set to CUDA, the app and Sender from a `release.yml` Test build of `windows-fixes` (commit 642ab70), installed with its setup `.exe`.

## Method

As on Linux (`20-performance-benchmark.md`): the bench project built by `harness/experiments/uhd50_bench/build.py` (YRGB, Rec.709 Gamma 2.4, render cache off, a "sender" timeline of six copies of the UHD test clip with ScopeCreep on its timeline node, a "no-sender" timeline as long without it), loop playback, `run.py` with `SCOPECREEP_BENCH_APP` set to the installed app. Each case: a 15 s warm-up, then 75 s measured. Resolve's fps readout was read from the 12 screenshots per case; the app's frame log gives the frames it read and showed.

## Results

| Case | Resolve fps readout | Frames through the Sender | App | GPU |
|---|---|---|---|---|
| Sender off | 50, green, 12 of 12 | n/a | n/a | 22% mean |
| Sender on, no app | 50, green, 12 of 12 | 49.99 per second | n/a | 31% mean |
| Sender on with the app | 50, green, 12 of 12 | 49.99 per second | read 3,827 of 3,827 (missed 0), 49.2 shown per second, longest wait between shown frames 99 ms | 76% mean, 96% max |

**Pass**, the same result as Linux: Resolve played UHD 50 at 50 fps in every case, and the app missed no frame.

## The first run failed, on DirectX 12

The first Test build drew with DirectX 12. Resolve still held 50 fps (green 50 in all 36 screenshots) and the Sender passed 50.00 frames a second, so Resolve never waited (ADR 0003). But the app read only 33.6 frames a second, missed 1,475 of 4,547 (32%), showed 22 a second with stalls up to 624 ms, and held the GPU at 100%.

Headless on the same card (`cargo run --release -p scopecreep --example panel_gpu_time`), one UHD frame through the default Window:

| GPU time per UHD frame | DirectX 12 | Vulkan |
|---|---|---|
| Upload | 5.2 ms | 2.8 ms |
| The Window's 7 displays measuring | 22.7 ms | 1.0 ms |
| Whole Window | 28.5 ms (142% of the 20 ms frame) | 4.6 ms (23%) |

Each picture Panel's black-bar finder took 4.53 ms on DirectX 12 against 0.19 ms on Vulkan; the Vectorscope and Chromaticity histograms were several times slower too. On DirectX 12 wgpu writes every atomic, even a load, as a full interlocked operation; checking a flag before setting it made the black-bar finder slower (5.6 ms), not faster. The Windows app now draws with Vulkan (ADR 0056), and the run above is with Vulkan. A local Vulkan build gave the same pass before the Test build did (read 3,822 of 3,822).

## Also learned

- The bench now ends with PASS or FAIL from the Sender's rate and the app's frame log (`harness/scopecreep_harness/frame_log.py`). Before, an app that fell behind passed unless someone read its frame log by hand.
- Resolve's fps readout moves with Resolve's window: a fixed screen position misses it. Set `SCOPECREEP_BENCH_GRAB` to the readout, or check the screenshots by eye.
- Results (not in git) were kept on the Windows machine.

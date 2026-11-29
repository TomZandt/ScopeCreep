# On Windows the app draws with Vulkan, not DirectX 12

Date: 2026-11-29 (#252, spec #235). Revises the spec's "wgpu picks DirectX 12".

The first UHD 50 check on Windows (RTX 3070 Ti, driver 610.88, Resolve Studio 21.2) failed on the app's side: Resolve held 50 fps and the Sender passed every frame, but the app read only about two in three of them (33.6 a second, 22 shown) with the GPU at 100%. Timed headless with `panel_gpu_time` on the same card, one UHD frame through the default Window took 28.5 ms of GPU time on DirectX 12 and 4.6 ms on Vulkan. Each picture Panel's black-bar finder took 4.53 ms on DirectX 12 against 0.19 ms on Vulkan, and the Vectorscope and Chromaticity histograms were several times slower too.

The cause is how the scopes' atomics reach the GPU. On Vulkan an atomic store is a store and an add whose result is unused is a fire-and-forget reduction, which NVIDIA's driver makes nearly free. On DirectX 12 wgpu writes every atomic, even a load, as a full interlocked operation that returns a value, and millions of them a frame on a few thousand addresses queue up. Reading before writing made it slower, not faster.

## Decision

On Windows the app asks wgpu for Vulkan (`graphics()` in `app/src/platform/windows.rs`). ScopeCreep needs an NVIDIA GPU with CUDA anyway, and NVIDIA's Windows driver always installs Vulkan. `WGPU_BACKEND` still picks another backend for trying one. The tests and GPU examples use the same `graphics()`, so on Windows they run on what users run.

## Considered and rejected

- **Keep DirectX 12 and rewrite the atomic-heavy shaders** (the black-bar finder, the Vectorscope, Chromaticity): more work in every scope that counts, a risk of changing measurements, and the histograms may not reach Vulkan's speed through interlocked operations.
- **DirectX 12 with DXC** (tried first, for #248): it fixed FXC's minute-long shader compile at start-up and its ACES 2 precision, but not the atomics. Without DirectX the app no longer builds DXC in, which takes 22 MB off the exe and a download off the build.

## Consequences

- The Windows app needs a Vulkan driver: true of every NVIDIA driver ScopeCreep supports.
- Forcing DirectX 12 with `WGPU_BACKEND=dx12` falls back to FXC: slow to start and, for ACES 2, less precise. For trying only.

# ScopeCreep

[![Linux](https://img.shields.io/github/v/release/TomZandt/ScopeCreep?include_prereleases&sort=semver&label=Linux)](https://github.com/TomZandt/ScopeCreep/releases)
[![macOS](https://img.shields.io/github/v/release/TomZandt/ScopeCreep?include_prereleases&sort=semver&label=macOS)](https://github.com/TomZandt/ScopeCreep/releases)
[![Windows](https://img.shields.io/github/v/release/TomZandt/ScopeCreep?include_prereleases&sort=semver&label=Windows)](https://github.com/TomZandt/ScopeCreep/releases)

Real-time video scopes for DaVinci Resolve, on their own screen. For Linux, Windows and macOS.

ScopeCreep shows the picture Resolve is playing in a window of its own, next to its scopes. Put it on a second monitor and arrange the Panels the way you work: the layout is fully flexible (add, move, tab, resize and copy Panels), and each layout you build is kept as a page you can switch to. Panels include:

- **Channel Viewer:** the picture itself, with Y, R, G and B channel chips and a Loupe
- **Waveform:** luma, or Y R G B, with Colorise
- **Vectorscope:** 100 % and 200 % side by side
- **False Colour - Arri** and **False Colour - Stops**
- **Skin Tone**
- **Saturation**
- **Gamut Warning**
- **Neutrals**
- **Chromaticity:** the CIE 1931 diagram with your colour spaces' gamuts

It is built to be:

- **Accurate.** Every pixel is measured at full resolution in 32-bit float, in your project's own colour space. Anything that isn't exact is labelled as approximated.
- **Invisible.** Turning ScopeCreep on does not change Resolve's playback frame rate.
- **Quiet.** Sensible defaults read from your Resolve project, and no clutter.

![ScopeCreep on its own screen: the picture with a vectorscope, saturation view, waveform, false colour and skin tone panels](docs/images/scopecreep-main.jpg)

## What you need

<!-- requirements:start -->
- DaVinci Resolve 21, free or Studio. With Resolve Studio, ScopeCreep reads the project's Colour Setup by itself. With the free Resolve, you set the Colour Setup by hand on the ScopeCreep node. Both are fully supported.
- Linux or Windows (x86-64): an NVIDIA GPU, with Resolve's GPU Processing Mode set to CUDA. AMD and Intel GPUs are not supported.
- macOS: a Mac with Apple Silicon (M1 or later), with Resolve on Metal (the default). Intel Macs are not supported.
<!-- requirements:end -->

## Download and install

Download the Installer for your system from the [Releases page](https://github.com/TomZandt/ScopeCreep/releases): the `.tar.gz` for Linux, the `-setup.exe` for Windows or the `.pkg` for macOS. Then follow the install notes that come with it ([Linux](packaging/linux/INSTALL.txt), [Windows](packaging/windows/INSTALL.txt), [macOS](packaging/macos/INSTALL.txt)). The Installers are not signed yet, so Windows and macOS warn before opening them; the notes say how to get past the warning.

Each Release lists what changed and its known limitations, and has a `SHA256SUMS` file to check your download. While the version starts with 0, releases are early and marked as pre-releases.

## Set up Resolve

<!-- set-up-resolve:start -->
1. In Resolve, set Preferences > System > Memory and GPU > GPU Processing Mode to CUDA (Metal on a Mac). Auto or OpenCL will not do.
2. With Resolve Studio, set Preferences > System > General > External scripting using to Local, so ScopeCreep reads the Colour Setup from your project. With the free Resolve, set the Colour Setup on the ScopeCreep node's controls instead.
3. Restart Resolve. It looks for plugins only when it starts.
4. On the Color page, switch the node editor from Clip to Timeline, add a serial node as the last node and put ScopeCreep on it (Effects > OpenFX > ScopeCreep), with no grade of its own. ScopeCreep sees the picture as it is at that node, so anything done after it is not in the scopes. The last timeline node is the last step in Resolve's pipeline, which is why it is the place to put it.
5. Start ScopeCreep. It shows the picture Resolve is playing, with its scopes.
<!-- set-up-resolve:end -->

## Updates

When ScopeCreep starts, it asks GitHub once whether there is a newer Release. If there is, it offers the update: on Windows and macOS it downloads and checks the Installer and runs it, and on Linux it opens the Release page. This is the only time ScopeCreep goes online by itself, and you can turn it off in Settings.

## Help and problems

In ScopeCreep, **Help > Report a problem…** shows exactly what it will send (no project or clip names, no paths), then fills in a public GitHub issue for you to submit. Never attach client footage. You can also browse the [open issues](https://github.com/TomZandt/ScopeCreep/issues).

## Support ScopeCreep

ScopeCreep is free to use, and one person builds and maintains it. If it saves you time on a grade, or you would like to see it keep improving, a small donation genuinely helps. Never expected, always appreciated.

<a href="https://www.buymeacoffee.com/tomzandtvalentine"><img src="https://img.buymeacoffee.com/button-api/?text=Buy%20me%20a%20coffee&emoji=%E2%98%95&slug=tomzandtvalentine&button_colour=FFDD00&font_colour=000000&font_family=Cookie&outline_colour=000000&coffee_colour=ffffff" alt="Buy me a coffee" height="48"></a>

## Licence

Free to use, including for paid work, under the [ScopeCreep Licence](LICENSE.md): use it on client work, install it across your company and change it for your own use. Selling it, sharing copies outside your company or bundling it with something else needs a commercial licence. [LICENSING.md](LICENSING.md) explains it with examples. The open-source components ScopeCreep includes (fonts, icons, Rust crates, the OpenFX headers) and NVIDIA's CUDA runtime keep their own licences: [THIRD-PARTY.md](THIRD-PARTY.md) lists them, and each Installer carries the full notices as `THIRD-PARTY-NOTICES.txt`.

## How it works

```
DaVinci Resolve                                 ScopeCreep app
┌──────────────────────────────┐               ┌──────────────────────────────┐
│ timeline node tree           │               │ Output Conversion (if needed)│
│  … grades → [ScopeCreep OFX]─┼──────────────►│   ├─► picture                │
│            32-bit float      │ shared memory │   └─► scopes (GPU)           │
└──────────────────────────────┘               └──────────────────────────────┘
```

ScopeCreep comes in two parts. A small OpenFX plugin on Resolve's last timeline node (the Sender) hands each frame Resolve renders to the app through shared memory, without ever making Resolve wait. The app converts the frame to your Output Colour Space when needed and draws the picture and the scopes on the GPU.

What changed in each version is in the [changelog](CHANGELOG.md); what is planned is in the [issues](https://github.com/TomZandt/ScopeCreep/issues?q=is%3Aopen+label%3Aenhancement). To build or change ScopeCreep, start with [CONTRIBUTING.md](CONTRIBUTING.md).

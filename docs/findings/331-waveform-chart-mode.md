# #331 Waveform Chart mode, one shared Chart chip, scene stops and medians

What testing showed while building #331 (spec #322, [ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md), research [chart-exposure-colour-and-medians](../research/chart-exposure-colour-and-medians.md)). Everything here was checked headless at the Feed seam on a GPU, or by independent calculation; nothing was checked in Resolve.

## Scene and display stops are not "bigger and smaller"

The brief expected display stops to be smaller than scene stops through ACES 2.0. The numbers show otherwise (`app/tests/chart_targets.rs`, a Rec.709 ColorChecker taken -2 stops through the Output Conversion):

| Output Conversion | Patch | Scene stops | Display stops |
|---|---|---|---|
| ACES 2.0 to Rec.709 | 19 (white) | -2.00 | -1.75 (compressed) |
| ACES 2.0 to Rec.709 | 20 | -2.00 | -2.03 (slightly expanded) |
| ACES 2.0 to Rec.2100 PQ 1000 | 19 (white) | -2.00 | -2.31 (expanded) |
| Rec.709, DaVinci Wide Gamut (including "with tone mapping") | all greys | applied | applied, to 1e-6 |

The tone scale is an S-curve with contrast above 1 in the mids, so it moves the screen's light by more than the exposure change in some places and by less in others. Display stops are therefore not a scaled-down scene value; they are a different quantity that is not the exposure change anywhere along the greys. That is the reason Scene is the default. The test asserts what is true: scene stops equal the applied change within 0.01 stop on every Output Conversion, display stops equal it exactly where the Output scales light, and display stops differ from it by more than 0.1 stop somewhere on the greys through ACES 2.0. "DWG to Rec.709 with tone mapping" scales light at the grey levels tried, so the two meanings agree there.

## Scene recovery by table inversion

Inverting the forward maths numerically (a table of stops against log luminance in 1/16 stop steps, read by linear interpolation) recovers the applied change to within 0.01 stop on all six Output Conversions under test, with no per-transform inverse. A luminance above the Output's peak gives no scene value and falls back to display stops, marked "(screen)" (`a_luminance_beyond_the_outputs_peak_has_no_scene_stops_and_falls_back_to_display`).

## Medians

On a chart taken -0.6 stop with one grey replaced by pure white, the Waveform's exposure line stays at -0.6; a mean of the six would have read about -0.1 (`waveform_chart_seam`). A patch that read nothing is left out.

## Layout

- At 1920 x 1080, 100 % zoom, a large chart (about 1200 px wide) has room for two lines on each grey ("-0.6 stops", "0.0 ΔE" smaller); a medium chart (about 600 px) has one line; with a cell narrower than seven glyphs the number is dropped and the swatch stays. The label never overlaps another label or a swatch and never leaves the Panel (`chart_overlay_seam`).
- Every number carries its unit, so a bare "0.0" cannot be read as the wrong quantity.
- The overall line sits in the prompt band across the top of the Channel Viewer and covers the top of the picture's first row of cells' margin; it does not cover any sample window in the typical placements tested, but a chart placed with its top edge at the Panel's top can have its first row partly under the band.
- The sample window defaults to 50 % (a quarter of the cell's area); the cell's lower margin is then a quarter of its height.

## Shared Chart chip

The chip is one saved setting per Panel (`chart`), propagated by `DisplaySet::choose` and healed by `DisplaySet::sync_chart` (on if any Panel is on), so a choice on any of the three Panels applies to all and a Panel added or loaded apart catches up on the next Feed tick.

## Test-rig lessons

- Another process held the GPU while testing: `request_device` can fail with `OutOfMemory`. Run GPU seam tests with `-- --test-threads=1` and re-run a failure alone before concluding anything.
- A mode switched on by the test through the mode object is switched off again when the Panel's own saved setting is applied; tests must choose the chip as the window does.

## Not verified

- That a real chart shot and graded in Resolve reads these numbers, and that scene stops equal the Offset the colourist dials in a real ACES 2.0 project (needs a person in Resolve).
- The look of the target bars on the Waveform (contrast against the trace) and the legibility of the labels on the user's display.
- The 0.3 stop tolerance and the 50 % window are judgements; no source gives either.

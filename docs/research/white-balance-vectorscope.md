# The Vectorscope - White Balance Panel: what was looked up (#335, ADR 0066)

Written 2026-12-05 from the repo's own history, not from outside sources: nothing here needed a web page. Each item says where it came from so it can be checked.

## 1. What the first version was, and why it went

- **History:** tags `archive/white-balance-readout` (the box, the three bars, spec #315 build) and `archive/white-balance-mini-scope` (#321: the mini scope in the picture's corner, bars in the Panel's empty space). Recovered with `git show <tag>:app/src/white_balance.rs`. The removal commit is `11f0064` ("remove the White Balance chip, box, bars and mini scope (#315)": 15 files, about 1700 lines gone; the Channel Viewer lost its `WB` chip, `box_pointer`, `readout`).
- **Why it was removed:** the closing comments of #319, #320 and #321 say it was "fiddly to use on real shots"; the commit says it was replaced by the Vectorscope chart mode. The request for #335 says what survives: the plain cloud of the picker's pixels on a vectorscope, as its own Panel, no bars, no extra readouts. So the readout (R, G, B offsets in codes, "Neutral", bars) and the average mark are not rebuilt.
- **What was reusable and is reused** (re-written small, not copied wholesale): the box geometry (`region`, `clamp_centre`: small, medium, large is 16, 32, 64 source pixels, centred, never outside the picture), the usable-pixel rule (a channel at or below 0, at or above 1 or not finite is left out; fewer than half usable reads nothing; a pixel whose cast is beyond the plot's range is not left out but drawn on the edge), the cloud as the Vectorscope's own `chroma`, the GPU read of only the box (never the picture), and "the box moves with no new frame, so it reads the picture on show at once".
- **What was left behind:** the readout layout and its eight style tokens, the placement of two overlays in the Panel's empty space (`place_overlays`), the bars' scale.

## 2. The plot's range

From the archived `SCOPE_HALF_EXTENT` and its comment (#321): real casts read 2 to 10 codes on a chart's grey row (the user's Resolve check), which is Cb or Cr of 0.001 to 0.008, "a pixel or two at the Vectorscope's scale". At 0.025 the plot is a magnifier of 26 times: a 5-code cast moves the average 6 to 10 px, a 10-code cast 12 to 20 px, and the edge is a cast of about 35 codes. That is the default range here (Close). The Vectorscope's own half extent is 0.66 (Full here); 0.1 (Wide) is a middle step chosen so a saturated wall is still findable. Unchecked: whether 0.1 is the right middle step on real footage.

## 3. How the six greys are drawn

- **Reused, not re-derived:** `ChartTargets::render(edition, setup, weights)` gives each patch's Output colour and its Cb/Cr (`ChartTarget.cb/cr`), already passed through the same Output Conversion as the picture, so the targets are right in any Colour Setup the app can place. `ChartTargets::box_half(number, weights)` gives the half side of the square that stands for the colour tolerance (ADR 0065: about 2 delta E 2000, never tighter than the doubt between the two editions). `ChartState::read` supplies both and the words for "no chart" and "unsupported Colour Setup".
- **Sample windows:** `chart_quad::window_corners` / `window_rect` / `Homography::unmap`, the same windows and the same clipped-pixel rule as `chart_quad::read_chart`, so a cloud and the chart's own number for that grey come from the same pixels. The only new thing is that every usable pixel is kept as a point instead of being averaged.
- **The 0.3 stop tolerance:** ADR 0065 flags a grey beyond 0.3 stop in exposure. A Cb/Cr plot has no lightness, so an exposure error does not move a dot (the colour delta E has lightness removed for the same reason). The plot therefore uses only the colour tolerance; the exposure flag stays on the Channel Viewer and the Waveform.
- **Size of the targets at the close range** (measured in the seam, not assumed): the greys' targets are within a pixel or two of the cross and their boxes are a few pixels to a few tens of pixels across at the Close range, nested squares.

## 4. Linking a Panel to a Channel Viewer

- **Existing facts:** every display gets a stable `PanelId` and an instance key ("Channel Viewer", "Channel Viewer 2", ADR 0039); `DisplaySet` already keeps the list of Channel Viewers that are shown (the hidden ones, closed or on another page, are not) for Chart mode's carrier (`refresh_chart`). The picker uses that same list for "on the page".
- **Choices are fixed words:** a `SettingDef`'s choices are `&'static`, so the source setting lists the first eight keys and the popover (`offered_defs`) shows only those on the page; each distinct set is made once and kept (at most 256).
- **Chart carrier:** `ChartMode::choose` already existed (no caller outside tests: nothing in the Window chose a carrier by hand), so the Panel's Chart chip calls it once when its linked viewer changes. `ChartMode::want(id, on)` was used by the Vectorscope, the Waveform and the Channel Viewer for the same purpose.

## 5. Not checked

- Drag the picker on real footage, read a real grey card and a real chart in Resolve: only a person ([finding 335](../findings/335-vectorscope-white-balance.md)).
- Behaviour when #334's per-page Chart mode lands: the Panel reads `ChartMode` only through `want`, `choose`, `probe_if_made`, `carrier` and `on`, and is expected to follow it; to be re-run after that merge.

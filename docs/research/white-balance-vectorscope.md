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

## 6. What Range and Picker size mean, and the default (#345, ADR 0066 addendum)

**The map analogy.** The plot is a map centred on home, a perfect grey. Full is the country, a middle range a street map, a close one your own garden. A slight cast that is a speck on the country map is a clear offset on the garden map. The Range slider is the map's scale; the readout says how far from home the map's edge is, in the unit a colourist uses.

**What the old presets were.** The plot is the Vectorscope's Cb/Cr plane centred on neutral, and the full Vectorscope circle reaches 0.66. "Close, 0.025 at the edge" put the edge at a Cb or Cr of 0.025, so Full was 1 times, Wide (0.1) was 6.6 times and Close (0.025) 26 times magnified. Example: a slightly warm grey card 0.01 from the centre is on the cross at Full and 40 % of the way to the edge at Close.

**Delta E is not one number for a Cb/Cr distance.** Delta E 2000 is worked out in a lightness-aware space, so the same Cb/Cr offset is a different delta E on a darker or lighter grey. It was therefore measured, not assumed, through the Output Conversion the Panel already uses (`ChartTargets::lab`: the Output decoded to display light, in the Output's primaries, to CIE L*a*b*, Rec.709 Gamma 2.4 here), at a dark, a mid and a light grey (Output code 0.15, 0.5 and 0.85: L* 9, 51 and 86). The measurement is the test `app/tests/white_balance_range.rs` (`cargo test -p scopecreep --test white_balance_range -- --nocapture`), which prints it. Delta E here is the mean over the four ways (Cb up and down, Cr up and down) at the same luma, as the chart's tolerance boxes already do (`ChartTargets::box_half`).

| Edge (Cb or Cr) | Dark grey | Mid grey | Light grey | |
|---|---|---|---|---|
| 0.0025 | 1.09 | 0.86 | 0.78 | |
| 0.005 | 2.12 | 1.69 | 1.52 | |
| 0.01 | 4.04 | 3.25 | 2.95 | |
| **0.025** (old Close) | 8.60 | **7.32** | 6.70 | |
| **0.1** (old Wide) | 17.90 | **19.10** | 18.20 | |

Delta E 2000 at the plot's edge, measured. The same table written independently in Python (a separate CIEDE2000, `L*a*b*` and Rec.709 Gamma 2.4 decode, mean of the four delta E values) agrees to 0.01 except at the dark grey at 0.025 and 0.1 (8.66 and 18.42), where the crate's version differs by under 3 % because it takes the mean of four reaches, not the mean of four delta E values (both are in the test, and the 3 % is its tolerance). One delta E is a Cb/Cr of 0.0023 (dark), 0.0029 (mid) and 0.0032 (light) from neutral, so a delta E below 1 is a few thousandths and a 10-bit code step is 0.001.

**The design (the user's decision, 2026-12-06).** The circle is the tolerance: a delta E 2000 setting of this Panel (0.2 to 5, 1.0 by default; to be folded into the shared tolerance of #339). The Range slider is a zoom measured against the circle: the edge is N times the tolerance, N from 1.25 (closest; the circle always fits with room to show how far out you are) to 20, default N = 2 (the circle half way out). Full (the Vectorscope's plane) is a switch beside it. The circle is always drawn, so the aim is plain: get the cloud inside it. Changing the tolerance rescales the plot, so the circle stays about the same size on screen.

**The default.** N = 2 at 1.0 delta E: the edge is 2.0 delta E, a Cb/Cr of 0.0047 on the dark grey, 0.0060 on the mid and 0.0067 on the light (read off the table above, and pinned by the seam test `the_readout_is_for_the_picker_boxs_own_lightness`). One delta E, the circle, is a Cb/Cr of 0.0023, 0.0029 and 0.0032. A grey within 1 delta E is well inside the plot, and a cast of 1.5 delta E is still on the plot, outside the circle, as a clear offset. The old Close (0.025, 7.3 delta E on a mid grey) is about N = 8.6 at a 1.0 delta E tolerance and the old Wide (0.1, 19.1) is past the slider's end (N = 20); a saved "close" reads as N = 8.5, "wide" as N = 20, and a saved "full" turns the Full switch on.

**Edge in delta E, and the circle's share of the plot.** The readout says the edge as exactly N times the tolerance, and the plot is drawn to the Cb/Cr that is that many delta E on the picker's grey. Delta E is a little sublinear in Cb/Cr, so the circle is not exactly 1/N of the plot: it is a half at N = 2 within 4 % for tolerances of 0.5 to 2, and a smaller share at large N (at N = 20 about 0.027 of the plot's radius, not 0.05).

**What the readout says it refers to.** The delta E is for the picker box's own average lightness (the luma of the mean of its usable pixels), so it follows what is being measured; before the box has read, and for the chart's greys, it is for a mid grey (code 0.5). Away from that lightness it is an approximation: a grey a stop lighter or darker moves it by about 10 to 20 % (the table's three greys). The plot's scale follows the lightness: the same delta E is a smaller Cb/Cr on a darker grey, so the plot rescales a little as the box moves from a dark to a light grey.

**What no source gives.** No published guidance says what delta E a white balance plot's edge should be, or how tight a neutral should be held: the 1 delta E circle is a judgement (about the smallest difference a trained eye sees between two patches side by side, but a grey card on a screen is not two patches side by side), and the default of 2 is a choice, not a figure from a source. It is to be settled by use, and the circle's size is to become the settable tolerance of #339. No delta E is quoted for the old presets beyond the measurement above.

**The cloud's look.** The cloud was thinned to at most 1500 rectangles, each a visible 3 px square. It is now one point a 2 px cell (the same thinning, coarser cells only when a cloud would exceed its share of 6000 pieces, and `FlatRects` now holds 8192): a solid 2 px core with a faint halo of two crossed bars at 30 % opacity, so a cloud fades at its edge and overlapping points build a density. Checked on a rendered plot at 600 by 400 with a noisy grey card (scratch run, not kept): the cloud reads as a cloud at the default range, and as a smooth density when it fills the plot.

**Picker size.** The box's side is a slider in source pixels, 8 to 128 in steps of 2 (32 by default; the old Small, Medium and Large were 16, 32 and 64), with the readout "Box 32 px, 1.7 % of the width" (the picture's width is the Channel Viewer's frame width).

**The slider's own number box** reads "2.00 ×" for the Range (a multiple of the circle), "1.0 ΔE" for the Tolerance and "32 px" for the Picker size.

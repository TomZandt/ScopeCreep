# 345: White Balance Tolerance, Range zoom and Picker size, tested

What was tested for the Vectorscope - White Balance Panel's tolerance circle, Range zoom, Picker size and soft cloud points (ADR 0066 addendum, research note [`../research/white-balance-vectorscope.md`](../research/white-balance-vectorscope.md) section 6). The checks were seam tests at the Feed (`app/tests/white_balance_seam.rs`, GPU, no Resolve), pure tests (`white_balance_plot.rs`, `white_balance.rs`), the delta E measurement (`white_balance_range.rs`) and offscreen renders. None of it was run against Resolve or real footage.

## Measured

- **Delta E 2000 of a Cb/Cr edge.** This was measured through the Panel's Output Conversion (Rec.709 Gamma 2.4) at a dark, a mid and a light grey. The table is in the research note, section 6. 1 delta E is a Cb/Cr of 0.0023 (dark), 0.0029 (mid) and 0.0032 (light). The old Close (0.025) is 7.3 delta E and the old Wide (0.1) is 19.1 delta E, both on a mid grey. An independent Python CIEDE2000 agrees to 0.01, or to under 3 % on the dark grey.
- **The design (the user's decisions on #345).** The circle is the Tolerance setting: 0.2 to 5 delta E, default 1.0. The Range is a zoom: the edge is N times the tolerance, N runs 1.25 to 20, and the default is 2. Full is a separate switch.
- **Readout matches the arithmetic.** The label ("Circle = 1.0 ΔE · Edge = 2.0 ΔE · Cb/Cr ±0.0060 · Box 32 px, 1.7 % of the width") matches the plot's own scale at several zooms and tolerances. It uses the picker box's own lightness, or a mid grey before the box has read.
- **The circle.** It is drawn on the plot at every zoom and at Full. It keeps its size on screen when the tolerance changes. A grey within the tolerance plots inside it, in the accent colour. A cast outside the tolerance plots outside it, and the circle turns red.
- **No hidden Full.** A wide edge is capped at the Full plane's radius. The readout then gives the true edge in delta E, and it never says "Full" unless the switch is on.
- **Saved settings.** Saved "close" reads as N = 8.5 and "wide" as N = 20. A saved "full" turns the Full switch on for the plot, but the popover's Full switch still shows Off until it is set again. Saved "small", "medium" and "large" read as 16, 32 and 64 px.
- **The cloud is not large squares.** Each point is a 2 px core with a 30 % crossed-bar halo. The budget is 6000 pieces (`FlatRects` holds 8192, held by a const assertion). In renders at 600 by 400, a noisy grey reads as a cloud inside an accent circle, and a cast reads as a cloud outside a red circle. At a close zoom the cloud blends into a smooth density.

## Not checked, needs a person

Both are a box on the app-check queue #219.

- The sliders, readout and circle in a real window on real footage through the Sender. The renders did not include the label text.
- Whether 1 delta E and N = 2 are good defaults in use. No source gives them (research note, "What no source gives"), and #339 is to make the tolerance shared.

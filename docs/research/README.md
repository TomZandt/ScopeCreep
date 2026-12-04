# Research

What we learned from public sources (manuals, specifications, vendor pages) rather than by testing. Each file records its date and sources, and marks anything inferred. Facts that testing later confirms or contradicts go in [`../findings/`](../findings/). Decisions drawn from research are in [`../adr/`](../adr/).

| File | Question |
|---|---|
| [false-colour-and-skin-tools](false-colour-and-skin-tools.md) | How are ARRI false colour, EL Zone, Resolve's false colour and skin tone tools defined, and what may we build? |
| [colorchecker-reference-values](colorchecker-reference-values.md) | What should each ColorChecker Classic patch read in each colour space and display, which reference data can be trusted (both the After and Before November 2014 editions), how is the chart laid out, and how could a measured patch be compared with its reference? |
| [panel-controls](panel-controls.md) | Which controls do colourists change per shot, set once, or never, on each of ScopeCreep's displays (Resolve, Tektronix, Leader, ARRI)? |
| [colorise-on-the-waveform](colorise-on-the-waveform.md) | Why Colorise is one chip on the luma waveform instead of a separate Colour Waveform Panel (Resolve's Colorize). |

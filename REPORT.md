6077-r3: fix for the medium finding of claude/report-6077-r2-review

Branch: claude/6077-r3
Head: cfab1c77f57b5fa90daa325cf4db0c6ca3253883 (one commit on 6501a7207)
Base: 6501a720770b9979906f57bb4c5d3b5925607d01 (claude/6077-r2), itself on upstream/main ed55d2f8d

What the brief asked, and what I did instead
The review proposed fitting to the table's white (1) instead of the render's peak. I did that first (ClipSpace::fit and
lut_fit with top 1) and measured it: it makes the reviewer's case worse. gamut_map_to holds a colour's luminance, and a
bright red of 2.5 is far outside the table's cube at a luminance below 1, so fitting to 1 pulls it most of the way to
grey/white: Rec. 2020 identity table, red 2.5/0.05/0.05, Saturation 0, 27.5 OkLab dE x100 from the render without a
table, against 20.5 on V31 and 24.8 on r2. When the luminance is above 1, gamut_map_to clamps it to 1 and the colour
collapses to pure white. A second variant, fitting to the peak then scaling the colour down as a whole so its largest
channel is 1 (hue and saturation kept, luminance lost), gave 26.6. Both were worse than V31, so neither landed.

What landed: ClipSpace::fit now returns None when the colour, fitted at the peak, still has a channel above the
table's white. In that case fit_into_table (finish.rs) gives the table the colour mapped into the output first
(gamut_map_to with out_luma and the peak), exactly what V31 gave it. lut_fit in finish.wgsl does the same (it takes
oy, the output's luma, and falls back to the output's gamut map). Colours the fit brings below the table's white keep
the r2 behaviour, so the round-1 gains below white are unchanged. Above white, the table clips anyway, so this only
chooses which colour it clips; V31's choice measured best of the three.

Root cause
hold clamps to the table's white; fit targeted the peak, so hold was not a no-op on bright fitted colours. Fitting to
white does make hold a no-op, but no luminance-preserving fit can keep a bright saturated colour inside the cube
without moving it more than V31's per-channel clip of the output-mapped colour does in OkLab.

Measured, identity Clip table, flat source, sRGB F32Hdr, max_ev 2, OkLab dE x100 from the render without a table
(V31 / r2 as reviewed / this branch):
- Rec. 2020, red 2.5/0.05/0.05, Sat 0: 20.51 / 24.81 / 20.51
- Rec. 2020, same red, Sat +100: 11.31 / 17.7 (review) / 11.31
- Rec. 2020, blue 0.1/0.1/3.0, Sat 0: 16.56 / not measured / 16.56
- Rec. 2020, green 0.05/2.0/0.05, Sat 0: 19.87 / about the same (review) / 19.87
- ProPhoto, red 2.5, Sat 0: 16.98 / not measured / 16.98
- ProPhoto, red 2.5, Sat +100: 7.99 / 18.3 (review) / 7.99
- ProPhoto, blue 0.1/0.1/3.0, Sat 0: 21.52 / 24.9 (review) / 21.52
- ProPhoto, green 0.05/2.0/0.05, Sat 0: 19.54 / 20 to 27 (review) / 19.54
Rejected variants on Rec. 2020 red 2.5 Sat 0: fit to white 27.50, fit to peak then scale to white 26.58.
So above table white this branch renders exactly as V31 (identical to 1e-6), and is never further away.

Tests
- New: color_table_tests::in_hdr_an_identity_table_fits_bright_colours_outside_its_space_no_worse_than_before. The
  reviewer's colours, Rec. 2020 and ProPhoto identity Clip tables; V39 must be no further from the render without a
  table than V31 (+0.5). With the fallback disabled (r2 behaviour) it fails: "Rec. 2020 ... V31 20.51, V39 24.81".
- The r2 tests still pass (identity table below white, muting table sees the colour before the map).
- GPU: hdr_float_render_matches covers bright out-of-table colours on LATEST ("HDR colours outside a clipping table's
  space", k up to 6.5) and passed, so CPU and GPU agree on the fallback. I did not run a shader-only revert.

Checks run
- cargo test -p lightcraft-pipeline --lib color_table, RUST_TEST_THREADS 2: 32 ok, 1 ignored.
- LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 cargo test -p lightcraft-gpu --test it hdr_float_render_matches (llvmpipe): 2 ok.
- cargo fmt --all --check: clean.
Not run (per the brief, and for time): clippy, the full pipeline/develop/engine/mcp/ui-egui suites, wasm check,
xtask ci, any hardware GPU, a shader-only revert of the GPU test.

Docs: docs/process-versions.md V39 row gets one sentence on the fallback and its numbers. docs/xmp-interop.md not
changed (it does not describe the fit's top).

Nits from the review not done (the brief asked for one commit doing only the finding): fit_into_table still sits
between lut_hdr's doc comment and lut_hdr in finish.rs; the over-120-column doc lines in ClipSpace::fit and lut_fit
were rewrapped as part of this change.

Follow-ups
- The review's out-of-scope note stands: Clip tables clip all HDR headroom above their white, neutrals included
  (ClipSpace::hold, color_table.rs), against docs/xmp-interop.md:483 saying such a colour keeps its headroom.
- An OkLab-nearest point in the table's cube would beat V31 above white; not attempted.

Draft PR
Title: HDR: look a wide colour table up before fitting colour into the output (process 39)

Body:

In an HDR render, a profile's colour table that clips to its own space received colour that had already been
fitted into the output's gamut. A table made for a wider gamut than the output (Rec. 2020 or ProPhoto in an sRGB
render) then saw saturated colours folded onto the output's edge. It could not tell them apart, although its lookup
already covers negative output values for them.

From rendering process 39, such a table sees the colour as the output's linear RGB has it, negative components
included, and the output's gamut map comes after the table. A colour outside the table's own space is first brought
into it the way the output's gamut map would do it: towards its luminance, measured as the output measures it, in
the table's linear RGB (`ClipSpace::fit`, `lut_fit`). It is not clipped channel by channel, so a table that changes
nothing still changes nothing visible. A bright colour that this still leaves above the table's white in some channel
is one the table clips anyway; it reaches the table mapped into the output first, as before, because every other
choice measured moved it further from the render without a table. CPU and GPU share the rule
(`FinishParams::lut_signed`, `LUT_SIGNED` and `LUT_LUMA` in `finish.wgsl`). These keep the earlier order:
- SDR renders
- `.cube` profiles
- tables that extend their space
- profiles made for SDR only
- photos on processes 1 to 31

How much it shows:
- A made-up table that mutes colour by 40 % in Rec. 2020 or ProPhoto moved out-of-sRGB HDR colours by 2.8 to 3.0
  OkLab dE x100 on average, and by up to 7.6.
- A gentle warm table moved them by about 1.
- An identity table stays within 1 dE x100 of no table for vivid reds, blues and magentas after Saturation +100, and
  renders bright colours above the table's white exactly as process 31 does.

One difference remains. An SDR render still fits colour into the output before the table. A colour the output can't
hold can therefore come out slightly differently in the HDR and SDR renditions of one photo: by about the amounts
above, and not at all with a table that changes nothing. Colours the output holds render the same in both. The docs
say so. Changing the SDR order too would be a separate decision.

Process numbers: 32 to 38 are taken by open or planned pull requests, so this uses 39. Until those land, 32 to 38
render as 31 in this build. If they land first or are dropped, the number can move.

Tests:
- A CPU test that the table sees the colour before the gamut map.
- A CPU test that an identity table on out-of-table colours matches the render without a table and the SDR
  rendition. It fails without the fit: a mid red became 1.23 instead of 0.59.
- A CPU test that an identity table on bright out-of-table colours is no further from the render without a table
  than on process 31. It fails without the fallback: 24.8 against 20.5 dE x100.
- GPU parity cases for both orders and for bright out-of-table colours.

GPU tests ran on a software Vulkan adapter. I also ran fmt, clippy -D warnings, the develop and pipeline tests, a
wasm check of the changed crates, and the layers, assets and parity checks on the first part of this change; on the
last change only fmt, the colour table tests and the GPU parity test ran. The full ui-egui, engine and mcp suites
did not run.

Fixes #6077

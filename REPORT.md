# 6077-r2: HDR clipping colour table sees the colour before the output's gamut map

Branch: claude/6077-r2
Head: 6501a720770b9979906f57bb4c5d3b5925607d01 (one commit)
Base: ed55d2f8db8de307cd97dbfdbf71604045f237b2 (upstream/main)
Replaces claude/6077-fix (5be3bb94b), after the review on claude/report-6077-review.

## Root cause of the review's finding 1

In signed mode the colour reached `ClipSpace::hold` (color_table.rs) and `lut_hold` (finish.wgsl) unmapped. These
clamp each channel of the table's linear RGB to 0..1. A colour outside the table's own space then lost its negative
channel, which moved its hue and luminance. The reviewer's case was a mid red after Saturation +100: 0.595 became
1.228. Before the change, the output's gamut map had already desaturated the colour, so the clamp never mattered.

I looked once more for a deeper cause. The map into the table must keep the same luminance as the output's map, or
the two maps do not compose into one. The table's own luma does not do that for ProPhoto: its D50 luminance differs
from the output's after Bradford adaptation (0.153 against 0.132 on the reviewer's red, which left 10 % in R). The
fix therefore uses the output's luminance, written as weights on the table's linear RGB: REC2020.luma() times
table->Rec. 2020. For Rec. 2020 tables this is the same as the table's luma.

## What changed (against 5be3bb94b)

- `ClipSpace` gets `luma` (the output's luminance on the table's RGB) and `fit(e, peak)`. It decodes the colour,
  takes it into the table's linear RGB, applies `gamut_map_to` with that luma and the render's peak, takes it back
  and encodes it. `finish_pixels` calls it just before the lookup, only when `lut_signed` holds
  (`fit_into_table`), so `hold` is a no-op for anything below table white.
- GPU: new `LUT_LUMA` field and `lut_fit` in finish.wgsl, which uses `gamut_scale`/`gamut_apply` on
  `LUT_INTO`/`LUT_BACK`. It runs inside the clipping LUT branch when signed.
- The process is now V39 (32 to 38 render as V31). Docs, What's New and the parity rows are renumbered.
- Finding 2 and the doc nit: xmp-interop.md now says that a colour the output holds renders the same in HDR and SDR,
  while from process 39 a colour the output can't hold may differ a little, because SDR still maps before the
  table. process-versions.md says the same, with the size (about 3 OkLab dE x100 on average with a 40 % muting
  table; none with an identity table), and describes the fit. SDR order is unchanged and is left as a maintainer
  decision.

## Tests

- New: color_table_tests::in_hdr_an_identity_table_leaves_colours_outside_its_space_as_they_are. It uses the
  reviewer's colours (red 0.6/0.02/0.02, blue 0.02/0.01/0.6, magenta 0.3/0.02/0.8), Saturation +100, identity Clip
  tables in Rec. 2020 and ProPhoto, and a V39 sRGB HDR render (max_ev 2). The render must be within 2 OkLab dE x100
  of the render without a table, and within 2 of the SDR rendition when that is below white.
  - Measured: Rec. 2020 0.54 / 0.00 / 0.47, ProPhoto 0.97 / 0.08 / 0.20. What is left comes from the bake's
    coarser grid below 0. The review measured 15.7 to 56 for the clamp.
  - Without the fit, it fails: "Rec. 2020 identity table on [0.6, 0.02, 0.02]: [1.2275, 0, 0.0692], without a
    table [0.5947, 0, 0.0832]". That is the reviewer's number.
- The test from the first round (muting Rec. 2020 table, V39 = table then map, V31 > 4x further) still passes; the
  fit is a no-op inside the table's space.
- GPU: hdr_float_render_matches passes on llvmpipe. With only the shader's `lut_fit` call reverted, it fails:
  "HDR saturated colour table that clips to a wider space: mean 1.1581, max 66.554 steps".

## Checks

Ran:
- cargo fmt --all --check: clean.
- clippy -D warnings --all-targets on lightcraft-develop, -pipeline and -gpu: clean.
- Lib tests at RUST_TEST_THREADS=2: develop 103 ok; pipeline 639 ok, 3 ignored.
- lightcraft-gpu `it` test hdr_float_render_matches with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 2 ok.
- wasm32 cargo check of develop, pipeline and gpu: ok.
- xtask layers, assets and parity: OK.
- lightcraft-engine lib tests filtered on "process": 22 ok.

Not run:
- The full `cargo xtask ci --quick` and `cargo xtask wasm`.
- The full gpu, engine, mcp and ui-egui suites.
- Any hardware GPU.

## Is it still an improvement over 31?

Yes. A table that changes nothing now moves colours by under 1 dE x100, against up to 56 in round 1 and 0 on V31.
A table that changes colour gets its look on wide colours (2.8 to 3.0 dE x100 on average, up to 7.6, from round
1). One gap is left: the HDR and SDR renditions differ by that amount for out-of-output colours. It is documented.

## Follow-ups (unchanged from round 1 and the review)

- `ClipSpace::hold` still clamps per channel on main for tables narrower than the output, for example an
  sRGB-primaries table in a Rec. 2020 HDR render (color_table.rs, `hold`). The same fit could serve that case, but
  it would be a process change of its own.
- SDR: a wide Clip table can return a colour outside the output's gamut, which is then clamped per channel at the
  store (finish.rs, the SDR arm of `match &p_lut`). Not verified.
- Saturation +100 renders deep blue 0.02/0.01/0.6 as black with or without a table, because its luminance is
  negative after the edit (finish.rs, the gamut map before the output).
- Open PR #6924 edits the same LUT step in finish.rs and finish.wgsl. The conflict is textual only.

## Draft PR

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
nothing still changes nothing visible. CPU and GPU share the rule (`FinishParams::lut_signed`, `LUT_SIGNED` and
`LUT_LUMA` in `finish.wgsl`). These keep the earlier order:
- SDR renders
- `.cube` profiles
- tables that extend their space
- profiles made for SDR only
- photos on processes 1 to 31

How much it shows:
- A made-up table that mutes colour by 40 % in Rec. 2020 or ProPhoto moved out-of-sRGB HDR colours by 2.8 to 3.0
  OkLab dE x100 on average, and by up to 7.6.
- A gentle warm table moved them by about 1.
- An identity table stays within 1 dE x100 of no table, for vivid reds, blues and magentas after Saturation +100.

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
- GPU parity cases for both orders. They fail with only the shader change reverted.

GPU tests ran on a software Vulkan adapter. I also ran fmt, clippy -D warnings, the develop and pipeline tests, a
wasm check of the changed crates, and the layers, assets and parity checks. The full ui-egui, engine and mcp suites
did not run.

Fixes #6077

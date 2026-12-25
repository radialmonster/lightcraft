# Issue #2307: colour of raws shot in a monochrome picture style

Branch: claude/2307-mono-colour head 0f880bd0bfa84254111f729a8233ccbab2873924, base upstream/main 82937fcdfbe9533bed4e9b4b00dfb2e15f33d328.

## What colour these files get on main

A raw with no colour matrices takes the first of: camera profile (bundled or local) with tone fitted to the JPEG; a
colour look fitted to its own JPEG; spectral matrices for the model; the neutral fallback (camera RGB taken as sRGB).
A grey JPEG gives no colour look, so on main it gets the profile's colour if the model has one, else the spectral
matrices, else the neutral fallback, always with the tone curve fitted to the grey JPEG (#577).

- Panasonic DC-S5: no profile, no spectral row. Colour file: per-file JPEG look. Grey JPEG: neutral fallback.
- NIKON Z 6 (first generation): no profile, no spectral row (the Z 6_2 has both, via the Z f row and a bundled
  profile; nothing maps the Z 6 to them). Grey JPEG: neutral fallback.
- Panasonic DC-S1, NIKON Z 5: same as the DC-S5. Canon EOS 6D, Panasonic DMC-FZ70: no profile or row; neutral
  fallback (their CC0 samples really are shot in Monochrome).
- NIKON Z 6_2: bundled profile, grey JPEG keeps the profile's colour.
- Sony ILCE-7M3, Fujifilm X-T3: spectral rows, grey JPEG takes them.
No body has a matrix in the file (NEF/RW2/CR2/ARW/RAF). Main has no automatic per-body profile from library photos:
`lightcraft-cli calibrate` builds one only when run by hand.

## Measurements (CC0 raw.pixls.us files, render at 600 px; grey JPEG simulated by replacing the proxy the fit sees
## with its own luminance, scratch hook not committed; chroma = mean CIELAB C* of the render vs the same file's normal
## render, dE = mean CIE76 between them)

- DC-S5 P1047510: main 0.47 of chroma (coloured areas 0.43), dE 5.0, dL 0.0. Fix: 1.01 (0.94), dE 2.0, dL 0.0.
- DC-S5 P1047513: main 0.47 (0.42), dE 5.5. Fix: 1.01 (0.90), dE 2.5.
- Z 6 DSC_0750: main 0.48 (0.48), dE 11.4. Fix: 0.97 (0.97), dE 2.9.
- Z 6 DSC_0751: main 0.47 (0.48), dE 11.6. Fix: 0.96 (0.96), dE 3.1.
- DC-S1 P1033119: main 0.42 (0.42), dE 17.9. Fix: 0.88 (0.88), dE 6.1, dL 0.2.
- Z 5 DSC_0517: main 0.43 (0.43), dE 8.1. Fix: 0.90 (0.90), dE 3.1.
- Z 6_2 CZP_0299 (profile): 0.88 (0.85), dE 1.5, unchanged by the fix.
- ILCE-7M3 _DSC0009 (spectral): 1.24 (1.10), dE 3.1, unchanged.
- X-T3 AFXT2720 (spectral): 1.31 (1.30), dE 8.3, unchanged.
- Real monochrome-style files: EOS 6D mean chroma 19.8 -> 45.6 with the fix; DMC-FZ70 (nearly colourless scene)
  1.8 -> 3.9. No colour twin exists for these, so no ratio.
- Every colour-file render above is identical before and after the fix (mean dE 0.0).
- Leave-one-out over the 52 spectral rows (D65 forward matrices, 18 chromatic patches of a standard chart): mean of the
  other bodies' matrices median dE76 3.1 (1.5 to 11.0; D200, D700, D70 worst), chroma 0.84 to 1.23 of the body's own;
  neutral fallback median 22.8 (18.5 to 26.4), chroma 0.43 to 0.61. A per-maker mean is barely better (median 2.8 vs
  3.0 on the 44 bodies with three or more same-maker rows), so the fix uses one mean.

## Root cause

`starting_colour_at` has nothing but the neutral fallback for a model outside the spectral table and the profiles,
and that fallback renders about half the chroma of a real sensor matrix. With a colour JPEG the per-file fit hides
this; a grey JPEG exposes it. Looked once more for a deeper cause: the tone fit is fine (lightness matches, dL 0.0),
and nothing in the raws themselves carries colour calibration, so the missing piece is colour data for the body.

## What changed

- `lightcraft_raw::spectral::typical()`: element-wise mean of every spectral row's ColorMatrix/ForwardMatrix pairs
  (Illuminant A and D65), computed once.
- `camera_preview::starting_colour_at`: when the JPEG is black and white and the model has no spectral row (and, as
  before, no profile, which returns earlier), fill the typical camera's matrices instead of keeping the fallback. Files
  with a colour JPEG, no usable JPEG, a profile, a spectral row or own matrices are untouched. The white-balance scale
  is decided before this and is unchanged (relative or presets, as before).
- LOOK_VERSION 41 -> 42 (smart previews/offline proxies refit), RENDER_CACHE_VERSION 104 -> 105. No process version:
  stored edits of affected photos render more colourful, as with earlier colour-source changes (#577, spectral rows);
  What's New says so.
- Docs: camera-preview-colour.md (precedence, numbers), whats-new.md entry. DNG export of such a raw writes the colour
  it opens with, as for spectral rows.

## Tests

- `a_black_and_white_jpeg_outside_the_table_is_more_colourful_than_the_fallback` (new): a grey-JPEG Z 6 gets
  non-fallback colour more saturated than the fallback on five camera colours; a colour JPEG without a look keeps the
  fallback.
- `a_black_and_white_jpeg_adds_its_tone_on_top_of_the_colour_it_gets_otherwise` (updated): its EOS 7D half pinned the
  old fallback; it now checks the typical matrices reach the tone fit and white stays white.
- Both fail with the one-line fix reverted (run and seen: 2 failed), pass with it.

## Checks

Run and passed: cargo fmt --check; cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings;
lightcraft-raw lib tests (129 passed); lightcraft-engine lib tests at RUST_TEST_THREADS=2 (4078 passed, 0 failed,
12 ignored); cargo xtask layers, assets, parity, roots, wasm (after installing the wasm32 target).
Ran and failed, not from this change: cargo xtask ci --quick stops at clippy on drop_non_drop in untouched ui-egui
test files (see follow-ups), so its own test step did not run.
Not run: ui-egui and mcp test suites, integration tests, the Windows leg, corpus tests (no corpus here).
Manual: release CLI renders of the 11 CC0 raws above before and after.

## Overlap with PR #3902

It changes the camera toe's dark-pair check in pairs.rs (shadows of fine dark detail), on a base from LOOK_VERSION 13.
No shared logic with this colour-source change; both bump LOOK_VERSION and touch whats-new.md, so whichever lands second
takes the next number. It does not fix this issue.

## Not done / follow-ups

- No notice in the GUI, CLI or MCP says a photo's colour is approximate. Main has no such notice for any colour source
  (not even the neutral fallback), so adding one is a separate feature: e.g. a `colour_source` field on SourceInfo
  (crates/engine/src/files/load.rs:280) shown in the info panel and `photo.info`. The approximation is stated in the
  docs and What's New only.
- NIKON Z 6 shares its sensor with the Z 6_2 (whose rows the table already has); a SAME_SENSOR row
  (crates/raw/src/spectral.rs:56) would give it measured colour. Panasonic DC-S5/S1/S5M2, Z 5, EOS 6D and FZ70 have no
  sensor data in the table at all; exact colour for them needs spectral sensitivities or a chart/profile measurement.
- Clippy `drop_non_drop` errors in untouched ui-egui tests (point_color_controls_tests.rs:271,
  history_sdk_action_tests.rs:375) fail `cargo xtask ci --quick` on this toolchain; pre-existing.

## Draft PR

Title: Give raws shot in a monochrome picture style a typical camera's colour

Body:
A raw shot in a camera's black-and-white picture style has a grey camera JPEG, so no colour look can be fitted. For a
camera without a camera profile or spectral matrices it fell to the neutral fallback, which shows about half the
chroma of the same camera's colour photos (0.42 to 0.48 on six CC0 files of four such bodies, with the grey JPEG
simulated). Such a photo now takes the mean of the spectral table's matrices: 0.88 to 1.01 of the colour look's chroma,
mean CIE76 2.0 to 6.1 from it, where the fallback was 5.0 to 17.9. Leave-one-out over the table, that mean is a median
3.1 from a body's own matrices against 22.8 for the fallback. Photos with a colour JPEG, a profile or spectral matrices
are unchanged. LOOK_VERSION and the render cache version are bumped; edited photos of these cameras look more colourful.
The colour is approximate; a calibrated camera profile replaces it.

Tests: a new engine test and an updated one fail without the change. Checks run: fmt, clippy -D warnings --all-targets for lightcraft-raw and lightcraft-engine, raw and engine lib tests, layers, assets, parity, roots and wasm checks; cargo xtask ci --quick stops at clippy on pre-existing errors in untouched ui-egui tests.

Fixes #2307

## Reply for the issue

Thanks for the report. A raw shot in a monochrome picture style records full colour, but its camera JPEG is grey,
so LightCraft cannot learn the camera's colour from it. For cameras without a camera profile or measured colour data
(the DC-S5 and the first Z 6 among them) it then used a generic colour that shows about half the saturation. A fix on
branch claude/2307-mono-colour gives such photos a typical camera's colour instead, about as saturated as the same
camera's colour shots (within a few percent on the files we measured). It is an approximation; running
`lightcraft-cli calibrate` on your own colour photos from the same camera builds a profile that gives its exact colour,
and that already works today.

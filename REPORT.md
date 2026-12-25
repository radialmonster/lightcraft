# Independent review: claude/2307-mono-colour (0f880bd0b, on upstream main 82937fcdf), Fixes #2307

Verdict: NOT CLEAN

## Findings

1. High: raws without an as-shot white render with a strong colour cast, including monochrome-sensor bodies.
   Location: crates/engine/src/camera_preview/colour.rs:208.
   Scenario: Pentax K-3 Mark III Monochrome PEF (raw.pixls.us data folder K3III.PEF; licence not checked, used locally
   only, numbers only). The decoder reports cfa BGGR and wb None, and its camera JPEG is grey, so it now takes the
   typical camera. With no multipliers and no as-shot tags the white is D65, so wb comes from the averaged
   ColorMatrix's D65 neutral (0.43, 1, 0.76), which works out to multipliers of about (2.3, 1, 1.3) applied to equal channels. Normal render at
   1200 px: on main mean sRGB (141.0, 141.1, 141.0), channels within 0.4; on the branch (178, 124, 145), mean CIE76
   24.7 from main (strong magenta). The DNG export of that file carries the same cast (dng_colour takes t.wb). The
   same happens on any colour body outside the table whose file has neither multipliers nor as-shot tags: the averaged
   neutral is not this camera's (the table's rows have red neutrals from 0.32 to 1.01 and blue from 0.55 to 1.18 at G = 1). On
   main the fallback's neutral is (1, 1, 1). measured_colour (look_fit.rs:72-87) and as_shot_white_through
   (spectral.rs) already refuse exactly this case.
   Fix: use the typical camera only when the file names an as-shot white (valid wb_multipliers, as_shot_neutral or
   as_shot_white_xy, the condition as_shot_white_through uses), and not for a sensor that records no colour. Add a
   test: a raw_of(..) without multipliers or as-shot tags and with a grey JPEG keeps unit wb (grey stays grey).
   The new tests do not catch this because raw_of sets no white and the assertions only check t.matrix·(1,1,1).

2. Low: infrared photos change too, and the PR text does not say so. FitPolicy::InfraredPhoto goes through the same
   starting_colour_at (colour.rs:63-71). An infrared-marked raw of an unmeasured body with a grey JPEG (common for
   infrared shooters) now gets the averaged matrices, so its false colour is about twice as saturated. Either exclude
   the infrared policy or mention it in docs/camera-preview-colour.md and docs/whats-new.md.

3. Low: the user-facing text says more than the code does. docs/whats-new.md ("photos with a colour camera JPEG are
   unchanged") and the PR body ("Photos with a colour JPEG ... are unchanged") are not quite true. A colour-style JPEG
   of a scene grey within 0.002 in all but 1 pixel in 1000 also takes the typical camera, because monochrome() reads
   pixels, not the picture style. docs/camera-preview-colour.md says this for the tone fit; the new paragraph and
   whats-new should say it too.

Root cause: the half chroma comes from the neutral fallback (step 5) itself, not from the black-and-white JPEG. With
this PR, an unmeasured body still renders at half chroma when its colour JPEG gives no look (dark or pushed frames,
refused fits) or when it has no readable JPEG. Within one burst, the grey-JPEG frames now get full chroma and those
frames don't. Limiting the change to grey JPEGs is a defensible first step, but the PR should say why, and the wider
change should be a follow-up (below), not part of this PR.

## Nits
- colour.rs:212: the profiling line now prints "camera colour from spectral sensitivities:  typical camera" (the make
  is empty, so there are two spaces, and it is an average, not this body's sensitivities).
- tests.rs:1186-1190: the new test pins the real "NIKON Z 6" as a model outside the table. Adding it to SAME_SENSOR
  (see below) would break the test for a reason unrelated to what it guards. Use a made-up model name.
- spectral.rs typical() and the docs paragraph call the source "every spectral row" and "the table's 52 bodies"
  without saying that the mean is unweighted over a set of 22 Canon, 11 Nikon and 11 Sony rows plus a cinema
  camera, a 360 camera and two drones. Worth a clause; the data stays the Apache-2.0 rawtoaces-data already
  credited in NOTICE and ATTRIBUTION.
- The PR body's after-change figures (0.88 to 1.01 of the chroma, CIE76 2.0 to 6.1) are not in the docs; the docs give
  only the before figures.

## Independent measurement (numbers only)
Three CC0 raw.pixls.us files of bodies outside the table, without a bundled profile and not ORF. sha256 matches
xtask/src/raw_samples.rs: Canon EOS 80D CR2 (1294), Nikon D7500 14-bit lossless NEF (1534), Pentax K-1 PEF (2469).
A scratch hook, never committed, replaced the camera JPEG proxy that the fit sees with its Rec.2020 luminance. Each file was rendered at
1200 px and compared with the normal render: Lab chroma ratio over all pixels (and over pixels with chroma above 10), mean CIE76.
- EOS 80D: main with a grey JPEG 0.46 (0.43), CIE76 6.8; branch 0.97 (0.91), CIE76 3.0.
- D7500: main 0.51 (0.51), 5.7; branch 1.11 (1.08), 3.2.
- K-1: main 0.60 (0.63), 4.1; branch 1.24 (1.31), 3.6 (it overshoots; the PR's 0.88 to 1.01 range does not hold for every body).
- Lightness unchanged (mean dL within 0.1). The normal renders (colour JPEG) are byte-identical on main and the branch
  for all three files.
- Table check (python over spectral_table.rs, published ColorChecker Lab D50 values): reproduces the leave-one-out
  median CIE76 3.15 (1.53 to 11.05), chroma 0.85 to 1.22, fallback 22.8 (18.5 to 26.4) and 0.43 to 0.60.
  The averaged ForwardMatrices map camera white to D50 (0.9643, 1, 0.8251) under both illuminants, so neutrals stay neutral
  when the white is known. The averaged ColorMatrices are well conditioned (cond 2.7); rendering through the averaged ColorMatrix
  instead of the averaged ForwardMatrix differs by 0.34 CIE76 (single rows: median 0.06). So they are valid as DNG matrices. dng_colour
  writes a ForwardMatrix from t and a declared generic ColorMatrix in any case.

## What else was checked (no finding)
- Which files change: colour JPEG (fit accepted) returns before the new code; no JPEG, or a JPEG that cannot be read,
  gives black_and_white false (look_fit.rs:33-36); a camera profile (bundled or local) gives a look in fit_preview
  whenever its matrix inverts; a spectral row, alias or SAME_SENSOR row takes `measured` first; a matrix in the file and DNG
  return early, and DNG is not a file_local_look format (Leica Monochrom and K-3 III Monochrome DNGs are unaffected).
- White balance: WbScaleOf is built from the file's own colour before the fill (files/load.rs:158-164,
  colour.rs:383). The relative or Kelvin classification, As Shot, the catalog's relative_wb_camera, the Kelvin presets
  (Panasonic, Pentax, Sony, Leica) and camera_color (stays None) are therefore unchanged. Temp/Tint edits go through
  legacy_white from Temp/Tint, not from the matrices.
- Saved edits re-render with the new colour, as intended and stated. Smart previews re-fit on the LOOK_VERSION bump
  (smart.rs:925, 1012). LOOK_VERSION 42 and RENDER_CACHE_VERSION 105 do not clash with main; an open PR on the same
  numbers would only need the next number.
- Hygiene: no CRLF, no scratch files, no other vendors' product names in new prose, one commit with one issue.
  No duplicate open PR for #2307 was found.

## Could it be simpler
The change is already small: one condition and an unweighted mean computed once. A precomputed constant would need
regenerating with the table, so the current approach is the simplest. Finding 1 needs one more condition, not a
different design.

## NIKON Z 6 (first generation) and the Z 6_2 data
By the table's own rule (SAME_SENSOR: bodies built on a covered camera's sensor), it is sound. The generated aliases
already map Z 6_2 to the Z f as "different model, same sensor". The Z 6 uses the same 24.5 MP back-side-illuminated
sensor as the Z 6II, so a ("Nikon", "Z 6", "Z f") row fits the rule as X-T30 to X-T3 does. A check of one Z 6 colour
JPEG fit against the Z f matrices would still be worth doing before relying on it.
It does not belong in this PR. It changes every Z 6 raw, not only grey-JPEG ones: the partial look takes the measured
colour (measured_colour), and the Kelvin scale's As Shot switches from the built-in Z 6 presets (kelvin_builtin, #6349)
to the matrices in WbScaleOf and relative_wb_camera. It needs its own issue, measurement and version bump. It would
also break this PR's new test (nit above).

## Out-of-scope follow-ups
- Use the typical camera for every no-look raw of an unmeasured body, not only grey JPEGs, with the as-shot-white guard
  from finding 1. Location: crates/engine/src/camera_preview/colour.rs:203-217 on main. Scenario: an unmeasured body's
  pushed dark frames or refused fits render at about half chroma, while the grey-JPEG frames of the same burst now don't.
- Monochrome-sensor PEF decoded as a Bayer mosaic: the K-3 Mark III Monochrome PEF reports cfa BGGR in
  craft-raw/lightcraft-raw (rawinfo). Scenario: on main it develops through demosaic as a colour mosaic, with no
  white balance in the file. It should be a one-channel sensor, which would also rule it out of any colour model.
- Add a NIKON Z 6 SAME_SENSOR row (crates/raw/src/spectral.rs:57-67 on main), as described above.

## Checks
Run at 0f880bd0b, CARGO_TARGET_DIR in scratch, RUST_TEST_THREADS=2:
- cargo fmt --all --check: passed.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings: passed.
- lightcraft-raw lib tests: 129 passed.
- lightcraft-engine lib tests filtered to camera_preview, files:: and smart::: 429 passed, 2 ignored.
- Revert check: with colour.rs reverted to main (typical() kept), both a_black_and_white_jpeg_adds_its_tone... and
  a_black_and_white_jpeg_outside_the_table_is_more_colourful... fail; with the change they pass.
- cargo xtask wasm: passed.
- Release lightcraft-cli builds of main and the branch with the scratch hook, used for the measurement above.
Not run: the full engine lib suite, the lightcraft-ui-egui suite, layers, assets, parity and roots (the PR reports running them; the
diff adds no asset, dependency or crate root), the Windows and macOS legs, GPU renders and the app UI.

# Issue #2307, second round: claude/2307-r2

Branch claude/2307-r2, head da2aebb23a12877ef755e43ebd354e1707b74e70, one commit on upstream/main d58fb4dc9 (rebased from claude/2307-mono-colour
0f880bd0b, base 82937fcdf).

## What changed against 0f880bd0b, apart from the rebase

1. crates/raw/src/spectral.rs: new `pub fn names_as_shot_white(color, wb_multipliers)` (usable multipliers,
   AsShotNeutral or AsShotWhiteXY); `as_shot_white_through` now calls it instead of its own copy of the condition
   (same behaviour). `measured_colour` keeps its own wb-equality check (it also catches other mismatches); untouched.
2. crates/engine/src/camera_preview/colour.rs: `starting_colour_at` takes the `FitPolicy`; the typical camera is used
   only when the JPEG is black and white AND the policy is not InfraredPhoto AND `names_as_shot_white` holds.
   Otherwise the neutral fallback, exactly as on main. The profiling line now says "camera colour: the mean of the
   spectral table's matrices (black-and-white JPEG)" for the mean, and keeps the old wording for a real spectral row.
3. crates/engine/src/camera_preview/tests.rs: the colourfulness test uses a made-up model ("Nobody" / "Nobody
   Unmeasured 1") instead of NIKON Z 6; new test
   `a_black_and_white_jpeg_without_an_as_shot_white_or_of_an_infrared_photo_keeps_the_fallback` (no multipliers or
   tags and a grey JPEG: fallback matrix, ColorData untouched, same white xy as main, equal camera channels stay equal;
   infrared policy with a grey JPEG: fallback, ColorData untouched). Three existing `starting_colour_at` calls pass
   `FitPolicy::StandardPhoto`.
4. `spectral::typical()` doc: unweighted mean of 52 rows (22 Canon, 11 Nikon, 11 Sony, 3 Fujifilm, 1 Panasonic, a
   cinema camera, a 360 camera, two drone cameras; chart rows left out), and only when the file names its white.
5. LOOK_VERSION 42 note mentions the as-shot-white and infrared conditions. RENDER_CACHE_VERSION 105 -> 106 (main
   took 105 for #2976 meanwhile).
6. docs/camera-preview-colour.md: the #2307 paragraph rewritten: exactly which photos change (camera JPEG grey in its
   pixels, whatever the reason; no profile or spectral row; as-shot white named; not infrared), what the mean is made
   of, before/after figures with their full range over nine files of seven bodies (0.42-0.60 -> 0.88-1.24 of the
   normal chroma, dE 4.1-17.9 -> 2.0-6.1; EOS 80D 0.97, D7500 1.11, K-1 1.24 named), and why it is limited to these
   photos. The black-and-white tone paragraph says the typical camera needs an as-shot white.
7. docs/whats-new.md entry rewritten the same way (grey camera JPEG whatever the reason, measured range, some bodies
   overshoot, only with a recorded white balance, infrared unchanged).
8. Commit message rewritten to match.

## Tests and revert runs

- With the guard reverted (`typical = black_and_white`): the new test fails at tests.rs:1215 (no as-shot white).
- With only the infrared condition reverted: it fails at tests.rs:1224 (infrared).
- Restored: all five `a_black_and_white_*` tests pass.

## Re-check on CC0 raw.pixls.us files (numbers only)

sha256 checked (raw_samples.rs / raw.pixls.us). Release lightcraft-cli of this commit with a scratch hook, never
committed: LC_SCRATCH_GREY replaces the JPEG proxy the fit sees with its Rec.2020 luminance, LC_SCRATCH_MAIN switches
the typical camera off (main's behaviour). Render 1200 px, compared with the file's normal render; Lab chroma ratio
over all pixels (pixels with chroma > 10), mean CIE76, mean dL.
- Canon EOS 80D CR2: grey JPEG, fallback 0.46 (0.43), dE 6.8, dL 0.0; typical 0.97 (0.91), dE 3.0, dL +0.1.
- Nikon D7500 NEF: fallback 0.51 (0.51), dE 5.7; typical 1.11 (1.08), dE 3.2, dL +0.1.
- Pentax K-1 PEF: fallback 0.60 (0.63), dE 4.1; typical 1.24 (1.31), dE 3.6, dL 0.0.
- Normal renders (colour JPEG) of all three: byte-identical with the typical camera on and off.
- Pentax K-3 Mark III Monochrome PEF (CC0, getfile 7082, sha256 2d47df98...7d514a), no colour filters, grey JPEG,
  no multipliers or as-shot tags: before (typical off) and after byte-identical, mean sRGB (141.0, 141.1, 141.0),
  mean Lab chroma 0.3. (0f880bd0b gave it a strong magenta cast; the review measured CIE76 24.7.)

## Follow-up asked for: is the K-3 Mark III Monochrome PEF developed as a colour mosaic? Yes.

- The file: IFD0 PhotometricInterpretation 34892 (LinearRaw), SamplesPerPixel 1, no CFARepeatPatternDim/CFAPattern
  in IFD0 and no Exif CFAPattern (0xA302).
- Decision, craft-libs rev ef61dfc, crates/raw/src/pef.rs:216-228: with neither CFA tag, `cfa_from_exif` returns
  None and the decoder assumes `Cfa::bayer_static("BGGR")`, setting `notices.assumed_cfa`; pef.rs:250 stores
  `cfa: Some(cfa)`. The photometric interpretation is not consulted. No white-balance levels: `wb_multipliers` None.
- LightCraft: crates/raw/src/convert.rs:177-198 (`image`) copies `cfa` and drops `notices`, so nothing reports the
  assumption. Demosaic, craft-libs crates/develop/src/sensor/demosaic.rs:88-113: `(Some(cfa), _)` runs the Bayer
  demosaic; only `(None, _)` would replicate the one channel to grey.
- What it does to the picture: each pixel's value is taken as one colour and the other two are interpolated from
  neighbours. Flat areas stay grey (unit white balance, equal channels), but fine detail and edges get demosaic false
  colour and lose resolution. Main, full size (6272x4190): 0.59 % of pixels have sRGB channels more than 4/255 apart,
  99.9th percentile 112, max 255; mean spread 0.52. No fix made.

## Checks

Run and passed: cargo fmt --all --check; cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets
-D warnings; lightcraft-raw lib tests (129 passed); lightcraft-engine lib tests at RUST_TEST_THREADS=2 (4118 passed,
0 failed, 12 ignored); cargo xtask layers, parity and wasm (wasm32 target installed first). ui-egui shows 13 existing compiler warnings in the wasm check, untouched here.
Not run: ui-egui and mcp suites, integration tests, assets/roots, Windows/macOS legs, GPU renders, the app UI.

## Draft PR

Title: Give raws with a grey camera JPEG a typical camera's colour

Body:
A raw whose camera JPEG is grey in its pixels (shot in a monochrome picture style, or a scene almost without colour)
teaches no colour. For a camera without a camera profile or spectral matrices it fell to the neutral fallback, about
half the chroma of the same camera's colour photos. Such a photo now takes the unweighted mean of the spectral
table's matrices, only when the raw records its as-shot white and is not marked infrared. Without a recorded white the
mean's own neutral would cast the picture (magenta on a sensor without colour filters), and infrared false colour
has nothing to gain, so those stay as they were, as does every photo whose camera JPEG has colour.

Why only grey JPEGs: they can never teach a colour. A colour JPEG that gives no look (dark or pushed frames, refused
fits) and raws without a usable JPEG also keep the fallback; extending the change to them is a separate, wider one.

Measured on CC0 raws with a simulated grey JPEG, nine files of seven bodies: 0.42 to 0.60 of the normal chroma
before, 0.88 to 1.24 after (EOS 80D 0.97, D7500 1.11, K-1 1.24, so some bodies overshoot), mean CIE76 from the normal
render 4.1 to 17.9 before, 2.0 to 6.1 after, lightness unchanged. Colour-JPEG renders are byte-identical; a
monochrome-sensor PEF is unchanged. LOOK_VERSION 42 and RENDER_CACHE_VERSION 106: edited photos of these cameras
re-render more colourful.

Tests: two engine tests fail without the change (the colour one, and one that keeps the fallback without an as-shot
white or for infrared). Checks run: fmt, clippy -D warnings --all-targets for lightcraft-raw and lightcraft-engine,
their lib tests, cargo xtask layers, parity and wasm. Not run: ui-egui and mcp suites, Windows and macOS legs.

Fixes #2307

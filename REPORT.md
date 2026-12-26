# Review of claude/6852-fix (3b8c4ccc7) for #6852

Verdict: NOT CLEAN

Base: upstream/main c652b3c11 (the branch's merge base). PR text read from claude/report-6852.

## Findings, most severe first

1. A look that brightens clips a band of highlights to flat SDR white (V36 only).
   crates/pipeline/src/lib.rs:1199-1203 (keep_headroom: `held` and `above`).
   Case: an SDR-only imported look with Exposure +1, HDR on (peak 3), raw ramp from 0.02 to 4. I ran a scratch
   probe of the same shape as the branch's test. V36 gives exactly 1.0000 from x=80 to x=112, where V31 gives 1.06,
   1.41, 1.76, 2.11, 2.46. Then it rises again (1.23 at x=120). About 1.2 stops of highlights turn into one flat
   white plateau in an HDR export or gain map. That is the clipping xmp-interop.md promises an SDR-only profile
   never does. Cause: the merge holds the full-look render at SDR white and lets through only the excess of the
   render without the look's tone. Where the look lifts a pixel above white and the photo alone stays below it,
   nothing carries the difference. The test (tests_hdr.rs, Exposure -1) and the GPU cases (Exposure -1, Contrast
   +20, a darkening curve) only darken, so they miss this.
   Fix: make the split monotone in scene brightness for lifting looks too. For example, keep the larger of the two
   renders' excesses, or derive the split from one reference render. Add a lifting look (Exposure +1, Whites +) to
   the test.

2. Cost: an HDR export runs the whole pipeline twice, not just the finish. Peak memory is about 3x at the merge.
   crates/pipeline/src/lib.rs:1162-1164 and crates/gpu/src/lib.rs:964-970.
   The PR text says "An affected HDR render costs a second finish pass; nothing else does", and the report says
   the stage caches are shared. That holds only for cached view renders. Export jobs (session.rs
   export_job_with_alpha), hdr_histogram (lib.rs:1013) and Visualize HDR (lib.rs:1265) call render() with no
   StageCache (Src::Borrowed, cache None). So prepare_cpu resamples and runs WB, spots, noise reduction and lens
   blur twice. On the GPU, run_one also runs everything twice and reads back two images.
   Memory: an F32Hdr Rendered is never deep_only, so each one carries 12 B/px of floats plus a 4 B/px 8-bit
   companion. In keep_headroom, `with`, `rest` and `out` are all alive at once. For a 60 MP export that is about
   2.9 GB, against about 1 GB on V31, and `rest` (about 1 GB) is also held for the whole second render. The two
   discarded companions and histograms are computed for nothing. On the web build (4 GB address space), a large
   HDR export is much more likely to fail.
   Root-cause fix: plan twice, prepare once (Plan::lin_key, lib.rs:777, and the planes don't depend on the Light
   or Curve settings), run finish_deep twice, make the second deep-only, and merge into `with`'s samples in place.
   Also correct the cost line in the PR text.

3. The photo's own vignette treats the headroom differently depending on unrelated parts of the look (V36 only).
   crates/pipeline/src/finish.rs:554, with profiles.rs without_tone.
   Case: an SDR-only look with Exposure -0.5 only, the photo's post-crop vignette at -50, HDR export. The render
   without the look's tone has an empty look, so profile_look_applied is false there and Vig::keep_headroom is off.
   The merged headroom comes from that render, so the photo's vignette now darkens the corners above SDR white,
   which V31 (#5619) kept. Add Vibrance +1 to the same look and the headroom is un-vignetted again. The author
   flags this as a follow-up, but it is a behaviour change this PR introduces in a released guarantee.
   Fix: give the second render the original look's applied state for the vignette rule, so one rule holds.

4. The slope breaks at SDR white for darkening looks (low). No step and no hue step: the above-white term starts
   at 0, and my blue-curve probe showed the blue/red ratio the same as V31 above white.
   For a neutral pixel the output is A held + (B - 1). Below white the slope is dA; above it is dA + dB. With
   Exposure -1, dB is about 2dA, so the slope roughly triples where a sky gradient crosses SDR white. That can show
   as a visible contrast seam (Mach band). A soft knee in the split would avoid it.

5. Process docs are incomplete (low). docs/process-versions.md "Adding a process" step 4 asks for
   docs/parity-checklist.md updates, which V31 did (row LRC-DEV-PROCESS, line 755, and a revision line at 837).
   This branch adds neither, and doesn't say whether procedural scenes were compared on both processes.

## Nits
- If the GPU's second half (`with`) fails after `rest` succeeded, the CPU fallback renders twice again: four
  renders.
- with_look clones the whole profile map (Arc entries) on every HDR render it applies to: cheap, but it could
  swap one entry in place.
- `Rendered { alpha: with.alpha.clone(), .. }` could move the alpha out of `with`.

## Questions from the brief
- Is rendering twice the simplest right answer? Two evaluations are needed, because the look's sliders are merged
  into the settings before any stage runs. But they should be two finishes over one prepare, not two full renders
  (finding 2).
- A step or hue shift at SDR white? There is no value step and no hue step. There is a slope break (finding 4),
  and lifting looks get a flat plateau (finding 1).
- Amount: at 0 the resolved settings are equal, so headroom_source returns None and there is one render (correct).
  The 50 % case is covered only by the GPU test, which did not run here.
- A photo without the profile, or with a profile missing from the snapshot: get() returns None, so there is one
  render (correct). An SDR render or the SDR rendition (peak 1): also one render.
- New process: ALL, LATEST, version, base_tone, the grain matches and the docs row are done.
  settings_saved_before_process_versions_load_as_v1 passes. The decision reads the resolved process, and
  persistent keys already include the resolved process from V3 on. Numbering is a note, not a finding: open PRs
  hold 29 (#5563), 32 (#6877), 33 (#6879), 34 (#4103) and 35 (#6917, #3664). 36 is free.

## Hygiene
No CRLF, no scratch files, no other vendors' names in the added lines. The commit message matches the diff, apart
from the cost claim in the PR text (finding 2).

## Checks
Ran, all at RUST_TEST_THREADS=2:
- cargo fmt --all --check: ok.
- clippy -D warnings --all-targets on lightcraft-develop, lightcraft-pipeline and lightcraft-gpu: ok.
- Lib tests: develop 103 ok; pipeline 638 ok, 3 ignored; gpu 75 ok, 8 ignored. The gpu integration tests passed,
  but hdr_float_render_matches printed "skipped (gpu): no GPU adapter".
- Revert check: with the wrapper in render_impl disabled, an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo
  fails ("above SDR white: 0.398, look 0.398, photo 1.037").
- cargo xtask wasm: ok.
- Two scratch probe tests (a lifting look and a blue-channel curve), not committed.
Not run: GPU equivalence on a real adapter, the engine and ui-egui suites, full cargo xtask ci,
layers/assets/parity, and Windows or macOS.

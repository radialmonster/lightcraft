Review of claude/6852-r2 (354adbd86, process 38) for #6852
Base: upstream/main 47d9fef1b (merge base). PR text read from claude/report-6852-r2; previous review claude/report-6852-review.

Verdict: NOT CLEAN

Round-1 findings 2 (cost: one prepare, two finishes, merge in place, one from_deep), 3 (vignette rule from the first plan) and 5 (docs) are settled. Masks (alpha cache keyed by exposure, so range masks are evaluated again for the second plan; copies keep the view cache's), grain (same model in both finishes), CPU against GPU against bands, SDR, older processes and HDR-capable profiles (headroom_plan returns None, one plan, unchanged path) check out. Findings 1 and 4 are not settled: the new merge rule trades the plateau for two other defects.

Findings

1. A darkening look no longer applies to the upper SDR range; its highlights are pushed above SDR white.
   crates/pipeline/src/sdr_headroom.rs:72-73 (keep_headroom: `held` from the look's render, `above` from the photo's render, each with its own knee).
   Scenario: SDR-only look Exposure -1, HDR on (peak 3), neutral raw ramp, scratch probe through render() (not committed). Look's own render vs merged: 0.389 -> 0.475, 0.460 -> 0.835, 0.555 -> 1.266, 0.722 -> 1.783 (V31 equals the look's value). Pixels the look places a stop below SDR white land 0.9 to 1.3 stops brighter, above SDR white. The look shapes the tones only up to about 0.39, not "up to SDR white" as xmp-interop.md and process-versions.md promise. An HDR export with a gain map shows it directly: the SDR base is the whole look (peak 1, one render), the HDR rendition is the photo's tone from 0.4 up, so the gain map brightens the look's highlights inside the SDR range.
   Cause: the photo's term starts at the photo's own 0.75, which a darkening look's render reaches a stop earlier, and nothing ties the two crossovers together. Round 1's rule had the same shape (min(a,1) + max(b-1,0)); the 0.75 knee moves it a quarter lower.
   The docs claim "Below 0.75 the result is the whole look exactly" (docs/process-versions.md:57, commit message) holds only when both renders are below 0.75. The test misses it because it checks "below" only where both renders are under 0.7 (crates/pipeline/src/tests_hdr.rs:406).
   Fix direction: drive both terms from one reference so they cross over at the same scene brightness (for example a weight from the look's render alone, with the photo's excess measured from where the look meets SDR white, or a 1-D transfer of the photo's render to the look's built from the two plans). Test where the look's render alone is below the knee.

2. A brightening look still gets a near-flat shelf at SDR white (round-1 finding 1 only settled formally).
   Same lines. Scenario: SDR-only look Exposure +1, same ramp. Over x 56..80 the photo's render rises 0.387 -> 0.990 (1.35 stops) and the look's 0.977 -> 2.478, but the merged rises 0.899 -> 0.987 -> 0.998 -> 1.086: about 0.27 stops of output for 1.35 stops of scene, and 0.011 over one 0.5-stop step (x 64->72) where the renders move 0.5 and 0.19. Both renders keep their contrast there; the merge alone flattens the highlights about 5 to 20 times, a visible band of near-flat white in skies.
   Cause: `held` saturates (soft_white slope e^-(m-0.75)/0.25 is 0.05 at m=1.5) while `above` is still 0 because the photo has not reached the knee.
   The test's guard `dn > 0.0` (tests_hdr.rs:418) passes any slope above zero. Assert a lower bound relative to the renders' own steps (e.g. no less than a fixed fraction of the smaller of da, db) for both darkening and brightening looks.
   Same root-cause fix as finding 1.

Nits
- docs/process-versions.md and xmp-interop.md say the result is "eased across SDR white so that no gradient flattens"; per finding 2, it flattens strongly, just not to zero.
- with_look still clones the profile map per qualifying render (cheap, as noted in the PR).

Out-of-scope follow-ups
- None new. The PR's own follow-ups (Effects in Look::without_tone, Rendered::from_deep cost) stand.

Hygiene
No CRLF, no scratch files, no unrelated changes. Added prose names no other vendor (the parity row's existing text keeps its earlier mentions). Commit message matches the diff except the "Below 0.75 ... exactly" claim (finding 1). Process number: no open PR mentions V38; 32 to 37 reserved as documented.

Checks (RUST_TEST_THREADS=2)
Ran: cargo fmt --all --check ok; clippy -D warnings --all-targets on lightcraft-develop, lightcraft-pipeline, lightcraft-gpu ok; lib tests develop 103 ok, pipeline 640 ok (3 ignored), gpu 75 ok (8 ignored); gpu integration equivalence::hdr_float_render_matches and storage_bands_* with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 3 passed (software adapter only); cargo xtask wasm ok.
Revert check: with headroom_plan disabled in render_impl, an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo fails; the vignette test passes (it guards round 1's rule, as stated).
Scratch probe (Exposure +-1 ramp through render(), values above), not committed.
Not run: GPU on real hardware, engine and ui-egui suites, full cargo xtask ci, layers/assets/parity/roots, Windows and macOS.

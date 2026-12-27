Reviewed: cdc0f23bc00569417d6b89bba9fddd7f7efc94cc
Verdict: CLEAN

Pull request #6941 (typical camera colour for raws with a grey camera JPEG, #2307), whole diff 9ec9a6037..cdc0f23bc, newest commits read closely (188f603ae merge of main, cdc0f23bc estimated white + restore order). The head also merges cleanly with today's upstream main fe6ee4a86.

Neighbour list (mine, made before reading the author's report)
- The new mark ColorData::wb_estimated: where it is set (raw convert.rs fill_estimated_wb, full decode and header probe), every ColorData copy that must keep it (dcp applied_to, engine dng_colour, merge output Camera frames, spectral as_shot_white_through's clone), every reader (names_as_shot_white -> typical gate in colour.rs AND as_shot_white_through -> WbScaleOf::new in files/load.rs:421), serialization (skip when false; ColorData is not persisted by the engine), DNG writing (bridge, dngwrite: the mark is not written, the DNG has matrices so the gate never runs on it).
- Whether anything else guesses a white the mark misses: craft-raw decoders (erf, mef, kodak, mrw, crw, rw2, srw, arw, cr2/sraw read at the pinned rev), raw convert.rs finish_sony_ycbcr_wb, engine learn_as_shot_wb.
- Every path to the gate: loupe/thumbnail decode, the kept tone under an imported profile (starting_colour_at_file_gain), Export as DNG, Convert to DNG (reuse of an older DNG), import Copy as DNG, Photo Merge tags (merge.rs starting_colour_tags), web worker (same decode).
- Restore of an older Copy as DNG: memory order vs main, the memory gate weight, input changed between the two reads, infrared photos' neutral DNGs, Sony legacy AnalogBalance DNGs, a missing or non-DNG file, files the change can't affect.
- Caches and versions: LOOK_VERSION, RENDER_CACHE_VERSION, source_identity key, infrared_fits in source_facts / decoded_fits / cached_source_stands_in / frame_reads, smart previews, negative scan inputs.
The author's list covers all of these except the second reader of names_as_shot_white (see nit 1).

Root cause
- Guessed ERF white (PRRT_kwDOU1ac_M7JQZBE). My own trace: the gate asked names_as_shot_white, which took any positive wb_multipliers as the file's; for ERF (and MEF) those multipliers are filled in by raw convert.rs decode -> estimated_wb, so the value lost its provenance at that one assignment. The fix sets the provenance there (fill_estimated_wb, the only estimator; I read the craft-raw decoders at the pinned rev and found none that fills a white the file lacks: they give recorded gains, None, or unit gains for pre-balanced layouts, which samples_carry_white_balance already rules out), carries it in ColorData beside the gains through every copy, and the gate reads it. That removes the cause, not a symptom. Other paths to the same fault that I tried by reading: header probe (marked too, tested), DNG writers (same gate, tested in the engine test), restore eligibility (neutral_may_change_dng_colour shares typical_camera_reads_white, so it can't drift), Photo Merge tags (same gate), DCP applied_to (keeps the mark). MEF is not a file-local-look format, so it never reaches the gate at all. No other path found.
- Second mosaic (PRRT_kwDOU1ac_M7JQZBH). Cause: d9 retained the decoded source to build two references for every file. The fix restores main's consuming order (source -> reference, then decode the DNG) and only re-reads the input for a neutral reference after a mismatch of an eligible source. That removes the retained state rather than adding a limit. Every DNG main accepts is still accepted: when neutral_may_change_dng_colour is false both references are identical, so skipping the second pass loses nothing.
- Version numbers (PRRT_kwDOU1ac_M7JQZBK): head has LOOK_VERSION 43 and RENDER_CACHE_VERSION 107; main (merge base and today's fe6ee4a) has 42 and 106. Settled.
- The pre-balanced rule (samples_carry_white_balance) is a layout rule, not a model list; telling it from the decoder needs a craft-libs field (decoders live there), as the author's follow-up says. Accepted.

Scenarios run on this head
- Guessed white: camera_preview::tests::an_estimated_white_keeps_the_fallback_and_a_recorded_one_takes_the_typical_camera and raw convert::tests::an_estimated_white_is_marked_as_estimated pass. With the mark ignored in names_as_shot_white, the engine test fails (run here).
- Second mosaic: import::job::tests::restore_verifies_a_dng_converted_before_typical_camera_colour and restore_verifies_both_sony_dng_generations_and_rejects_changed_colour pass; with the eligibility forced on (second read for every mismatch) both fail (run here). The number of live mosaics is checked by reading, as the author says: the second pass holds the decoded DNG, the re-decoded source and the reference bytes, then DNG + reference, only on a mismatch of an eligible source.
- Versions: read and compared against both main commits; git merge-tree with today's main is clean.

Regression pass (inputs whose result differs from main), whole diff
- Starting colour (colour.rs starting_colour_at): differs only for a raw of a file-local-look format (CR2, NEF/NRW, ARW, RW2, RAF, PEF, SRW, ORF, CRW, MRW, ERF ...) with no colour matrices in the file, no camera profile and no spectral/chart row for the model, whose camera JPEG is black and white (or a colour scene with almost no colour) but not nearly black, whose file records its white (not ERF/MEF estimates), whose samples are not pre-balanced (not M/S ARW, sRAW/mRAW, small NEF), and that is not infrared. Those take the typical camera's matrices instead of the neutral fallback, with the grey JPEG's tone refitted on them; edited photos of that kind change too. Intended by the issue and said in What's New. Every other camera and photo renders as on main: models with a profile or measured matrices, colour JPEGs, DNGs, infrared photos, ERF/MEF, pre-balanced layouts, dark frames.
- Kept tone under an imported profile without a tone curve: same set of raws, tone fitted on the typical camera; an infrared photo's stored choice keeps the neutral tone. Intended.
- DNG colour (Export / Convert / Copy as DNG, Photo Merge): same set of raws get the typical camera's tags; infrared photos (stored choice, also under a profile) keep neutral tags. Intended.
- Convert to DNG reuse: an older neutral DNG beside an affected raw is no longer reused; a second DNG is written next to it, which is left alone. Intended, in What's New.
- Restore check: accepts a superset of main's DNGs (also the typical-colour one for an affected raw); refuses the same changed files.
- as_shot_white_through (spectral.rs:120): refactor is equivalent to main for recorded whites; differs only for an estimated white with a measured row, which no table has today (nit 1).
- Cache checks: infrared_fits adds the stored choice; differs only for photos with infrared stored under an imported profile (re-decode once, key "infrared-kept-tone"). Negative ScanInputs now compares the stored choice under a profile, within one import only. Intended.
- LOOK_VERSION / RENDER_CACHE_VERSION bump: every cached look and render rebuilds once. Intended.

Findings
None that block.

Nits
1. crates/raw/src/spectral.rs:121: as_shot_white_through now also returns None for an estimated white, because it was refactored onto names_as_shot_white. Its purpose is the As Shot temperature the catalog shows, and an estimated white is still the photo's As Shot. No input changes today (no Epson or Mamiya row in either table), but a measured row added for an ERF body later would lose its As Shot Kelvin reading. Keep main's condition there (or ignore wb_estimated in that one caller). The PRRT_kwDOU1ac_M7JQZBE reply says "the field is read only by the typical-camera gate"; that is not quite true, and should say it is also read by as_shot_white_through, with no effect on any camera in today's tables.

Out-of-scope follow-ups
- None beyond the author's (craft-libs provenance for pre-balanced layouts; one infrared predictor for import Copy as DNG).

Checks run (RUST_TEST_THREADS=2, at cdc0f23bc)
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -- -D warnings: clean (this covers the non-test lib build, the maintainer's P1).
- cargo test -p lightcraft-raw -p lightcraft-engine --lib -- camera_preview import::job convert estimated thumbnail_hash spectral infrared dng: engine 360 passed, 1 ignored; raw 24 passed.
- Reverted runs: names_as_shot_white without the mark plus eligibility forced on: the estimated-white engine test and both restore tests fail (3 failed). The raw estimate test was not reached in that run (cargo stopped after the engine failures).
- cargo xtask wasm: passes.
Not run: full engine, web, merge and ui-egui suites, integration tests, cargo xtask ci, real ERF/MEF or other corpus raws, the app on screen.

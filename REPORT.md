Reviewed: 972aa8a1ea73d03fc4f2842b2f1247ba810fc901
Verdict: CLEAN

Review of PR #6941 as a whole at claude/6941-d8, against merge base e8d58db2d. I read the two new commits closely: 7828a9108 (Convert to DNG drops the second pass and reuses only a DNG that develops like the photo) and 972aa8a1e (its test reads As Shot the way loading does). Nobody had reviewed them.

Neighbour list (my own, made before I read the author's report)
- Convert to DNG: write_or_find_dng / find_same_dng / same_dng_image, the taken checks (held_in_library, held_in_batch, Local records), relink and reload_wb_op after a reuse, the Redo proof (ConversionProof.image, check_dng_redo), Undo then Convert again, help text convert.rs and parity row LRC-LIB-CONVERT.
- Import: probe_legacy_dng / restores_dng (record repair), Copy as DNG (commit.rs write_dng_with, always a new unique file).
- Other DNG writers: Export as DNG (prepare.rs), Photo Merge (merge.rs:218).
- How a DNG develops after conversion: its own matrices, As Shot from the declared white (WbScaleOf, balanced_white).
- Infrared or stored-choice photos (neutral_dng_colour) and their own neutral DNGs.
- Web loader and worker wire (d7 change).
- Cost on the UI thread: Convert runs in the command.
- CLI, control channel, MCP: same command.
The author's list has all of these.

Earlier points, checked at this head
- d7 review finding 1 (reuse of a DNG in another colour): settled at the root. The second pass is gone; the reuse rule is again only same_dng_image. An earlier neutral DNG is left byte-identical and the new DNG takes the next free name.
- d7 review finding 2 (doubled read and encode): settled. One read and one encode per raw, as on main.
- Thread PRRT_kwDOU1ac_M7JLUOa: frame_reads still compares decodes_infrared on both sides (unchanged since d6).
- P1 test-only wrappers and P2 kept tone under a profile: unchanged since the d6 review, which found them settled; clippy is clean.
- Help text ("same raw data and sensor/colour tags is reused") and the parity row are true again. No leftover references to conversion_colours or has_other_dng.

Regression pass (whole diff against main; inputs whose result differs)
I agree with the d6 and d7 reviews' lists, unchanged by d8: starting_colour_at (a grey, not nearly black JPEG, no measured matrices, not infrared, not pre-balanced, a named white: typical camera; intended), DNG writers' colour (neutral for a stored infrared choice; intended), source and cache keys under an imported profile (intended; needless re-decodes remain a follow-up), frame_reads store (intended), probe_legacy_dng (either colour; intended, the record already points at that file), auto_read and negative_read (intended), web loader and worker (infrared only without a profile; unreachable today), LOOK_VERSION 42 / RENDER_CACHE_VERSION 106 (clash with #7013, a note only).
New at d8, against main:
- Convert, a raw of this kind with an older neutral DNG beside it: main reuses it; now shot-2.dng in the photo's colour, the old file untouched. Intended (it develops otherwise; What's New says so).
- Same, the older DNG held by another library photo: main skips "already in the library"; now shot-2.dng is written and the photo relinked, so two library photos sit on two DNGs of one raw. Intended by the same rule (a held DNG that doesn't match was already handled this way on main); no file is lost or overwritten (write_new_unique_open).
- A raw with its own matrices or a colour JPEG, or a stored-infrared photo: same colour, same single read, same result as main.
- restores_dng: matches(false) || matches(true), the same order and result as d6/d7.

Outside reader's pass
No new work on the UI thread (d8 removes d7's probe and second encode); reused/converted flags come from the one encode; the Redo proof is the job's own encode; no delayed cleanup, background jobs or fixed waits added. Repeating Convert after Undo reuses this version's DNG (test case), so no pile of files.

Findings
None.

Nits
- The test's develop helper calls starting_colour_for_photo without lens geometry or an embedded preview, unlike load.rs:173; fine for the synthetic raw, but it covers the plain path only.
- Commits 7828a9108 and 972aa8a1e should be squashed on merge (the author says so).

Out-of-scope follow-ups (unchanged; main or earlier commits behave the same)
- Needless re-decode under a profile with its own tone curve or no longer imported: quick.rs:225 (source_identity), cache.rs:702 (infrared_fits).
- merge.rs:218 still uses starting_colour_tags (neutral false); main refuses merges of infrared photos.
- restores_dng can run two restore+encode+decode passes on a DNG that matches neither colour (import probe only).

Reply lines
- PRRT_kwDOU1ac_M7JLUOa line: true at this head.
- REVIEW line: true. The proposed PR-body sentence ("Converting such a raw to DNG again writes a second DNG in the new colour beside the one converted before, which is left as it was.") matches the code and the test.

Checks run (RUST_TEST_THREADS=2, at 972aa8a1e)
- cargo clippy -p lightcraft-engine -p lightcraft-web --lib --tests -- -D warnings: clean.
- cargo fmt --check (engine, web, raw), git diff --check, CRLF: clean. No other vendors' product names in d8's added prose or commit messages.
- cargo test -p lightcraft-engine --lib -- convert dng import::job: 152 passed.
- cargo test -p lightcraft-engine --lib -- camera_preview infrared thumbnail_hash: 212 passed, 1 ignored.
- cargo test -p lightcraft-web --lib: 91 passed.
- Revert check: putting d7's second pass back in write_or_find_dng makes converting_reuses_only_a_dng_that_develops_as_the_photo_does fail (the earlier neutral DNG is reused).
- Read: files::as_shot_shown matches loading (WbScaleOf from the raw before the fit, balanced_white of the colour after it, load.rs:164-277).
Not run: full engine and web suites, integration tests, ui-egui, mcp, cargo xtask wasm, cargo xtask ci, a real-raw corpus conversion.

Reviewed: 972aa8a1ea73d03fc4f2842b2f1247ba810fc901
Verdict: NOT CLEAN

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
1. (Medium, root cause; added by the root-cause check below) The stored infrared choice under an imported camera profile rides on the existing `infrared` field of RawDecode / SourceRef::File / DecodedSource, whose meaning now depends on whether a camera profile is attached; every reader has to re-derive it by hand, and the sites are not in step. crates/engine/src/media/quick.rs:180 (decodes_infrared puts the stored choice in that field), read differently at files/load.rs:144 vs :173, media/source.rs:475, media/cache.rs:703 (`!a.from_proxy && a.camera_profile.is_some()`), media/session.rs:1141-1144, media/quick.rs:225, apps/lightcraft-web/src/wire.rs:172, apps/lightcraft-web/src/store.rs:152. wire.rs:172 strips it for the File arm, but the Loaded and Fit arms beside it (wire.rs:173-174) still send `src.infrared` / `from.infrared` as the worker's infrared look.
Scenario: a raw with a fitted look and a stored infrared choice, an imported camera profile selected, in the web app with workers. Auto (Session::source_now, media/session.rs:1067-1074) decodes on the main thread through the store loader and caches a DecodedSource labelled camera_profile Some, infrared true (the kept-tone meaning). The next render takes it as SourceRef::Loaded (cached_source_stands_in passes, infrared_fits sees the profile), workers.rs:521 builds WireJob with infrared true, the worker misses its cache (the key includes infrared, wire.rs:275) and decodes the original with RawDecode { dcp: None, infrared: true } (wire.rs:358-360): the infrared camera look on a photo whose look is off under the profile. On main this field is false under a profile. Not reachable today only because the web can't load an imported profile (dcp_profiles reads files from disk); the code path itself is wrong, and it is the same fault d7 fixed for the File arm only.
Fix at the cause, as the maintainer's P2 asked ("carry the stored infrared choice separately"): leave `infrared` with main's meaning (uses_infrared, the infrared look) everywhere, and add one separate field for the kept-tone choice (e.g. `kept_tone_infrared`) on RawDecode, SourceRef::File and DecodedSource, set from p.fitted_look() && settings.infrared only when a camera profile is attached, read only by files/load.rs:144, and compared by plain equality in infrared_fits, source_identity and the frame_reads store test. Then wire.rs:172, store.rs:152, source.rs:475, load.rs:173 and cache.rs:703 go back to main's code with no profile special cases, and decodes_infrared goes away. Test: WireJob::from_job for File, Loaded and Fit sources under a profile all send no infrared look; a source decoded with the other kept-tone choice does not stand in.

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

Root cause
Done after the review above, over the whole pull request; for each fix I found the cause from the diff before reading the author's report (claude/report-6941-d8) or this review's text. No code changed.
- Typical camera colour for a black-and-white camera JPEG (#2307, cd883e94f): cause is that such a JPEG teaches no colour and a model without measured matrices fell to the neutral fallback (camera RGB as sRGB, about half the chroma). The fix chooses the colour at the one place it is chosen, starting_colour_at (camera_preview/colour.rs:241-244), which the loupe, thumbnails, import and every DNG writer reach. Root fix.
- Pre-balanced M/S, sRAW and small-NEF layouts (f2381a6dc, 4af42d2f7): cause is that unit multipliers on samples that already carry the camera's balance name no white, yet names_as_shot_white accepted them. The fix judges the layout (raw/src/convert.rs:152) in the same condition, for every format with that layout, not one model list. Root fix; tried another path: Copy/Export/Convert to DNG go through the same starting_colour_at, so they agree.
- Nearly black JPEGs (f2381a6dc): cause is that monochrome() can't tell a dark colour JPEG from a grey one. The fix is in the classification itself (Grey::of, mono.rs:56). Root fix.
- Infrared photo stays off the typical colour (6af9d32a4, 5e574c595): the infrared flag is part of PhotoFit at the colour choice (colour.rs:239). Root fix for the look; DNG writers take it as `neutral` from one helper per caller (convert.rs:551, prepare.rs:417, job.rs:1441).
- Kept tone of a stored infrared choice under an imported profile (f2381a6dc, 48586995a, 5e24387f4, d7 web change): NOT at the root. The cause of the bot's P2 was that the decode carried only "infrared look on" and the profile path needs "this photo is infrared". Instead of a second field, the PR redefined the existing `infrared` field to mean the stored choice when a camera profile is attached (quick.rs:180, source.rs:134), so each reader must now check the profile to know what the bit means. Three later findings came from readers that didn't: the frame_reads store (thread PRRT_kwDOU1ac_M7JLUOa, fixed by a third condition at that one caller, session.rs:1141-1144), the web worker and loader (d7, fixed with `&& camera_profile.is_none()` at wire.rs:172 and store.rs:152), and now the Loaded and Fit arms of the same wire.rs match (finding 1 above), plus track_decode_change (lib.rs:1582), which still compares only uses_infrared and so neither forgets the photo's sources nor its failed scan when the stored choice changes under a profile (no wrong output found there: infrared_fits and the scan hash catch it later, but it shows the list is kept by hand). These are the signs REVIEW.md names: a special case per caller and a list to keep in step. The cause can be removed (finding 1).
- Cache store decision (48586995a, thread PRRT_kwDOU1ac_M7JLUOa): symptom of the same overload; with a separate field it becomes one more field equality with no profile test.
- Convert to DNG reuse (7828a9108, 972aa8a1e): cause of the d6/d7 findings was a second pass that reused a DNG in another colour. d8 removes it: reuse is decided only by same_dng_image of the one encode, as on main. Root fix. Tried another order: Undo then Convert again reuses this version's DNG (test case); an older neutral DNG held by another photo gets shot-2.dng, nothing overwritten.
- probe_legacy_dng accepting either colour (5e574c595): this is an identity check of the library's own earlier Copy as DNG, not a reuse for developing, so accepting the older colour is the cause-level rule there; not a symptom fix.
Probes tried by reading (no build): smart-preview rebuild (previews.rs:1443 resets infrared to the smart path's own before original_only drops the profile, safe); origin_ref_of (cache.rs:653, no profile attached, consistent); negative scans (negative_read.rs:231 and ScanInputs carry the stored choice, consistent); export render under a profile (source_ref, consistent); Photo Merge (merge.rs:218, neutral false; main refuses infrared merges, follow-up as listed).
Checks for this section: reading and grep only at 972aa8a1e; no build or test run (the scenario of finding 1 is settled by reading wire.rs:171-174, 275, 358-365 and session.rs:1067-1074; it needs an imported profile on the web, which can't be loaded there today, so it can't be shown end to end).

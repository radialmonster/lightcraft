Reviewed: 2d4cd420cc8eb6fbf8a90e4eb49ead1fdd76b000
Verdict: NOT CLEAN

Review of PR #6941 as a whole at claude/6941-d7, against merge base e8d58db2d. The newest commit, 2d4cd420c, had not been reviewed. It makes Convert to DNG reuse a DNG converted before this change (d6 review finding 1), shares one colour rule with the import probe, and changes the web loader and worker infrared choice (d6 nit).

Neighbour list (my own, made before I read the author's)
- Convert to DNG: find_same_dng / same_dng_image, existing_dng_names, the taken and held checks (library, batch, Local records), reload_wb_op and relink after a reuse, the Redo proof (ConversionProof.image), SetDngOrigin, help text convert.rs:616, parity row LRC-LIB-CONVERT.
- Import: probe_legacy_dng / restores_dng (re-import, record repair), Copy as DNG write_dng_with.
- Other DNG writers: Export as DNG (prepare.rs), Photo Merge tags (merge.rs:218).
- How a DNG develops: the DNG's own matrices (no refit), dng_tone_eligible, As Shot from the DNG's declared white.
- Web: store.rs loader and wire.rs from_job (both drop the profile); load.rs decode branches.
- Cost: Convert runs inside the command (the UI thread for the app), so every extra decode is on an interactive path.
- Failure part way: the second read failing, the raw changing between reads, a match that is taken.
The author's list has all of these except how the reused file develops afterwards and what the second pass costs for a raw that has its own matrices. Both are findings below.

Regression pass (whole diff against main; inputs whose result differs)
I re-checked the d6 review's list against the diff and agree with it: starting_colour_at (a black-and-white, not nearly black JPEG, no measured matrices, not infrared, not pre-balanced, a named white: typical camera; intended), the DNG writers' colour (neutral for a stored infrared choice; intended), the source and cache keys under an imported profile (intended; needless re-decodes stay follow-ups), frame_reads store (intended), probe_legacy_dng (either colour; intended), LOOK_VERSION 42 / RENDER_CACHE_VERSION 106 (clash with #7013, a note only). New in d7:
- Convert, raw with a grey JPEG, no measured matrices, older neutral DNG beside it: main reuses it (same colour then). Before d7 a new shot-2.dng was written. Now the old file is reused although it develops differently from the photo on the raw. Not intended: finding 1.
- Convert, any raw with an unrelated or non-matching DNG of its name beside it (including every raw that has its own colour matrices, where both colours are identical): main reads, encodes and verifies the raw once, then decodes each DNG beside it once. Now it does all of that twice. Not intended: finding 2.
- Convert, older neutral DNG beside the raw that another library photo holds: skipped as "already in the library", the same as main. Before d7 a new file was written. Same as main, fine.
- restores_dng: conversion_colours(false) = [false, true], the same order and result as before.
- Web loader and worker: infrared is sent only without a profile. Without a profile it is unchanged. Under a profile it now matches load.rs:173 (infrared && dcp.is_none()). Unreachable on the web today.

Findings
1. Medium. crates/engine/src/cmd/convert.rs:120-135 (write_or_find_dng, the conversion_colours loop): Convert reuses a DNG that does not develop like the photo, so converting changes the photo's colour and still reports success.
   Scenario: a body without measured colour, with a grey camera JPEG and a recorded white. On main the person converted shot.nef and undid it; shot.dng (neutral fallback tags) stayed on disk. After this PR the photo on shot.nef renders with the typical camera's colour, about twice the chroma (colour.rs:233-235). They edit it and convert again. The second pass matches the old file, so the photo is relinked to shot.dng with `reused: true` and no warning. It now develops with the fallback's forward matrix. I checked with a scratch test on grey_jpeg_raw: the As Shot white is the same (6500 K, 0 tint) but the forward matrix differs completely (row one 0.29 0.54 0.14 against 0.79 0.12 0.05). The look the person edited changes when they convert. Undo brings it back, but nothing tells them.
   This also breaks the rule reuse was built on: same_dng_image (convert.rs:217) is "would two decoded DNGs develop the same". The command's help text (convert.rs:616) and the LRC-LIB-CONVERT row in docs/parity-checklist.md still promise reuse only for "the same raw data and sensor/colour tags". The import probe case is different: there the record already pointed at that neutral file, so accepting it changes nothing about how the photo looks.
   Fix at the root: do not reuse a file in another colour for a conversion. Drop the second pass and write the new DNG as before d7. Answer d6 finding 1 as not valid: the old file is not the same conversion, and the reuse rule is "develops the same". If reuse is wanted anyway, it has to be an explicit choice. Return a warning naming the colour change, change the help text and parity row, and add a test that the photo's develop doesn't change on reuse. That would fail today.
2. Low. crates/engine/src/cmd/convert.rs:123-130 (has_other_dng gate): the second pass reads, decodes, encodes and verifies the raw again, then decodes every DNG of its name again, whenever any such DNG is there. That includes the ordinary case where both colours are identical: every raw with its own colour matrices (with_starting_colour_for returns at colour.rs:466), and every raw that isn't black-and-white.
   Scenario: shot.cr2 (matrices of its own) has shot.dng beside it from another converter. Each Convert does the whole conversion twice inside the command, roughly doubling its time on the UI thread, for a comparison that cannot find anything new. A scratch test (grey_jpeg_raw given matrices, an unrelated DNG beside it) counted 2 reads, and the second encode changed nothing.
   Fix (if the reuse stays): before reading again, skip when the first raw has its own matrices, or when the two colours' tags are equal. Decode the DNGs beside the raw once and compare them with both images. Add a read-count case for a raw with matrices to the test.

Nits
- convert.rs:1361 test: it covers the reuse but not how the reused photo develops (finding 1), and has no case for a raw with matrices (finding 2).
- The PR-body sentence proposed in the author's report ("the file is reused as it is, so it opens as it did") is true of the file but hides that the photo's colour changes from how it looked on the raw.

Out-of-scope follow-ups (unchanged from d6, main or earlier commits behave the same)
- Needless re-decode under a profile with its own tone curve or no longer imported: quick.rs:225 (source_identity), cache.rs:702 (infrared_fits).
- merge.rs:218 still uses starting_colour_tags (neutral false); main refuses merges of infrared photos (issue 6841).
- restores_dng can run two restore+encode+decode passes on a DNG that matches neither colour (import probe only).

Reply lines
- The PRRT_kwDOU1ac_M7JLUOa line is true at this head (frame_reads compares decodes_infrared on both sides; the d6 review checked it, and I found no change since).
- The REVIEW line is true as a description of d7. It presents the reuse as settled; finding 1 disputes that.

Checks run (RUST_TEST_THREADS=2, at 2d4cd420c)
- cargo test -p lightcraft-engine --lib, filtered: convert:: 20 (+1 scratch), dng 102, import::job 9, infrared 19, camera_preview 172 (1 ignored), thumbnail_hash 29. All pass.
- Scratch tests (removed afterwards, not pushed): the legacy and current DNG tags and As Shot for grey_jpeg_raw; read count for a raw with matrices and an unrelated DNG beside it (2 reads).
- cargo fmt --check -p lightcraft-engine -p lightcraft-web: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-web --lib --tests -- -D warnings: clean.
- cargo test -p lightcraft-web --lib a_file_job_under_a_camera_profile: 1 pass.
- git diff --check, CRLF and a search for other vendors' names in the added lines and commit messages: clean.
Not run: the full engine and web suites, engine integration tests, ui-egui, mcp, the wasm check, cargo xtask ci, a real-raw corpus render, and a revert run of the new convert test (the author reports one).

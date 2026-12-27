# 5558-d12 (pull request #5558)

Branch claude/5558-d12: head 540cc50801700e84d3f8d6f33098158f6e72c0a3. Base claude/5558-d11 3c7a07be6. Upstream main merged at f5ebd81e2.
Commits: d324631db merges upstream main (no conflicts; main still holds render cache 106 and smart SOURCE_VERSION 3, so this branch keeps 107 and 4). 540cc5080 is the one fix commit: d11 review finding 1 and nits 2 to 4.

## Root cause
Symptom (review finding 1): a profile that this build calibrates at an estimated white (G6 CRW, ERF, MEF...) is read by an older release, which decodes those raws at unit gains or at its own estimate and applies the profile anyway. Every photo of the model gets the wrong colour, without a warning.
Why chain:
1. Older releases apply any profile whose file passes valid(). v0.9.1 and main: `self.version == VERSION` with VERSION 1 (camera_profiles.rs valid), and serde ignores unknown fields.
2. d11 recorded the white in a new field `white`, and still wrote version 1 for every profile (CameraProfile::new, VERSION = 1).
3. So the only field an older reader checks said "the same format" for a file whose meaning had changed. The decision that makes the fault possible: the format version did not follow the meaning of the data. The next why (what older readers do) is outside this code, so this is the cause.
Other symptoms of the same cause: two installs (stable and a newer build) sharing one profile folder; a synced config folder on a second machine; a downgrade. All are fixed by the same change. No other reader of the profile folder exists (grep: load and get_from only).
Fix: one rule in one place, WhiteBasis::format_version: 1 at the recorded white, 2 at any other. new() and on() (the only ways the white is set) write it, the field is now private, and valid() requires version == white.format_version(). So the wrong state, a file whose version and white disagree, is neither written nor read. Profiles at the recorded white stay version 1, so older releases keep using them, and every built-in file is unchanged.
Is this a recurring pattern? Yes. Every round of this PR found another thing derived from the decoded white that did not record which white it was. d11 made the profile record it. This round makes the record visible to the one reader that could not understand it. No flag or special case was added: the version field already exists and is the documented way to say "you can't read this".
What released versions do with a version 2 file (read in v0.9.1, v0.7.1 and main): v0.9.1 and v0.7.1 print "lightcraft: ignoring camera profile <path>: not a usable camera profile (version 2, ...)" to stderr, and use the built-in profile for the model, or none (then the look is fitted per file). Main skips it silently while scanning the folder, with the same fallback. Nothing deletes or rewrites the file. calibrate in those versions never reads the folder. It writes <model>.json (version 1, calibrated at what they decode) only for the models it calibrates, by the user's command, as it would over any older file. This build then reads that file as recorded and uses it only for raws that record their white, with the usual "calibrate again" warning otherwise.

## Neighbour list
- CameraProfile::new, on: changed (write the version that goes with the white). with_tone: keeps both (struct update). Pool::fit: uses on(), covered.
- valid / parse / load / get_from (user folder) / bundled: changed through valid. Built-in files: version 1, no white, unchanged, covered by the existing built-in test.
- save: writes what the struct holds, covered by the new test.
- cache keys (profiles_key / cache_key hash file bytes): not affected; a rewritten file changes the key as before.
- version field: now private. Grep: no use outside the module (the ui-egui thumbnail test builds its own LoadedCameraProfile).
- Older releases and main reading the folder: refuse version 2 (read above). CLI calibrate, MCP and control channel: same engine code. Web: built-in profiles only, all version 1.
- wb_estimate neutral(): same result for every in-bounds row; an out-of-range row (not reachable by construction) now returns false instead of panicking.

## What changed
- crates/engine/src/camera_profiles.rs: WhiteBasis::format_version; version written from the white; valid() checks they agree; VERSION constant removed.
- crates/raw/src/wb_estimate.rs: neutral() takes the row with checked arithmetic and get() (nit 2). The VERSION doc says that a raise also needs RENDER_CACHE_VERSION and smart SOURCE_VERSION (nit 3).
- docs/camera-preview-colour.md: the version rule, and that ERF/MEF may shift a little (nit 4). docs/whats-new.md: an entry for the PR (it had none), including the ERF/MEF sentence and the profile format.

## Tests
- camera_profiles::tests::a_profile_at_another_white_is_a_format_older_releases_refuse (new). For recorded, unbalanced, today's estimate and another estimate version, it saves, loads back, checks that an older reader (version == 1) accepts only the recorded one, and checks that the same file with the other version is refused. A version 1 file without `white` reads as recorded; version 2 without `white` is refused.
- Without the change it does not compile (format_version, and version is private). Half-right variants, each run and each failing: (A) valid() accepts versions 1 and 2 whatever the white; (B) unbalanced written as version 1; (C) on() does not set the version; (D) the full revert of the logic (version always 1, valid == 1).
- Nit 2 has no failing test: the bounds held by construction before, so no input panicked; this is never-crash hardening only.

## Regression pass (merge and this commit)
- Merge: main changed only tests in the files this PR touches (camera_profiles.rs: a preview-build test; tests/import.rs: SetDeleted gained deleted_at). Both build and pass. Main has taken neither 107 nor smart source version 4.
- Inputs whose result differs from d11: a version 1 file with a white other than recorded is now refused (only d11 test builds wrote those; nothing released). A profile calibrated at an estimate or at no white is written as version 2 (intended). A version 2 file with no white or the recorded white is refused. All other files: same result. Compared with main: profiles at the recorded white are the same bytes and the same result, and the rest is as in the d11 review's regression pass.
- Outside reader's pass: commit messages, docs and What's New name no other products. The What's New entry is plain and says what changes once.

## Thread lines (checked on this head)
- PRRT_kwDOU1ac_M7JQU0E: Fixed. The opening scan no longer reads originals to sniff their container. Every raw proxy is rebuilt once (smart source version 4), and an offline original keeps its proxy without holding back the folder's marker, so the next opening does not scan again (test opens the library twice).
- PRRT_kwDOU1ac_M7JQU0G: Fixed. The render cache is 107 on this head, after merging current main, which is still at 106.
- PRRT_kwDOU1ac_M7JQU0I: Fixed. A preview of no usable size (empty or too large) now falls back to grey world, with a test.
- PRRT_kwDOU1ac_M7JQU0L: Fixed. The body now says grey world is the fallback for every scene with too few neutral cells, strongly coloured ones too, and why.
- PRRT_kwDOU1ac_M7JQU0M: Fixed. The test helper with the clippy allow went away with the container sniff tests. No allow is left in the diff.
- PRRT_kwDOU1ac_M7JQU0N: No longer applies. The container probe was removed from the app, so there is nothing to move to craft-libs.
- PRRT_kwDOU1ac_M7JQY8S: Fixed. Restore decides from the original's lack of a recorded white, not from whether today's estimator succeeds. It takes derived colour from the copy and compares everything else exactly. The test covers an old estimate that today's estimator declines.
- PRRT_kwDOU1ac_M7JQY8V: Fixed. 107 at integration (same as U0G).
REVIEW: A camera profile fitted at a white other than the recorded one is now saved as format version 2. Older versions skip it instead of applying it to raws they decode another way, and profiles at the recorded white stay version 1 and unchanged. The estimator's neutral check uses bounded reads, and the docs and What's New say ERF and MEF may shift a little.

## Checks
Run (RUST_TEST_THREADS=2), on the final head:
- cargo fmt --all -- --check: clean.
- cargo test -p lightcraft-raw --lib: 140 passed.
- cargo test -p lightcraft-engine --lib -- camera_profiles camera_preview smart: 326 passed, 1 ignored. camera_profiles alone: 27 passed.
- cargo test -p lightcraft-cli --test it calibrate: 1 passed.
- cargo clippy -p lightcraft-raw -p lightcraft-engine -p lightcraft-cli --all-targets -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw: builds. Its warnings are all in files this PR doesn't touch (preview pool, face_download, immich, devices), as on main.
Not run: cargo xtask ci (full), layers, parity, the raw integration tests (raw crate change is the get() only), the full engine and ui-egui suites (memory), real CRW/ERF/MEF files, an actual older release binary (its code was read instead).

## Follow-ups
- Main's get_from skips a refused user profile silently (camera_profiles.rs get_from, `load(&path).ok()`), where v0.9.1 printed "ignoring camera profile". With version 2 files around, a stderr line there would help. Main's behaviour, not changed here.
- The stale-profile note goes to stderr only (d11 review nit 1).
- An offline original at the opening scan (d11 review follow-up; main behaves the same).

## PR title
Estimate the white balance of raws that record none

## PR body (full, final state)
Fixes #1273

A raw that records no as-shot white balance (no gains, neutral or white point) and has no colour matrix developed at unit gains, which renders grey as green. A look fitted to the camera JPEG keeps that cast. This happened for CRWs of several early Canon bodies (D30, G1, G6) and can happen for any container whose maker data gives no white: a CR2 without usable colour data, a Kodak DCS without its vendor directory, and others.

What changes
- The raw crate decides once, from the decoded header, whether a white balance must be estimated: no recorded white and no colour matrix, for a red, green and blue mosaic, whatever the container. A file that records a white keeps the fast header path and decodes exactly as before. Estimates are marked (ColorData::wb_estimated), from the header probe as from the full decode.
- The estimate measures green/red and green/blue in mosaic cells whose preview pixels are all neutral and unclipped, binned on a grid common to the preview and the mosaic, with the active-area black level. A grey, toned, or grey-with-an-accent preview (99 % of pixels share one chroma) gives no references. With fewer than 64 usable cells, or a preview of no usable size, grey world is used, also for strongly coloured scenes. No gains would leave the green cast, which the fitted look does not remove. Grey world is exact when a scene's colours balance out and off when one hue dominates.
- Epson ERF and Mamiya MEF photos were estimated before too, by an earlier estimator, so their colour may shift a little.
- A raw whose header reads but whose samples are damaged still probes, without an estimate; the full decode reports the damage. A new layout probe reads the headers without the estimate, for callers that need only size or orientation (orientation re-read and Synchronize Folder, merge planning).
- Camera profiles made by `lightcraft-cli calibrate` record the white their photos were balanced at (recorded, estimated, or none). A raw balanced at another white does not use the profile: its look is fitted as for a model without one, and a warning says to calibrate the model again. Profile files from before count as calibrated at the recorded white, so every body that records its white (all built-in profiles) is unchanged. A profile calibrated for a body that records none (balanced then at no gains, or for ERF and MEF at an earlier estimate) is no longer used until the model is calibrated again. calibrate fits a model on the white most of its photos have and names the ones it leaves out.
- A profile fitted at the recorded white is still saved as format version 1. One fitted at an estimate or at no white is saved as version 2, which earlier versions of LightCraft skip, so they don't apply it to raws they decode another way. A file whose version and white disagree is refused.
- Smart previews: every raw's proxy is rebuilt once by the opening scan (source version 4), since only the original can tell which raws record no white. An offline original keeps its proxy and does not hold the scan back. Thumbnails re-render once (render cache 107).
- Restore of an older Copy as DNG record checks, exactly, that the DNG holds the original's samples and what the original records. Colour this app derives is taken from the copy: the white of a raw that records none (an older estimate, none, or one today's estimator declines), and for a raw without colour matrices (its own or measured) the matrices, exposure and look fitted to it. Everything else must match exactly, and a copy with other samples or another recorded white is refused.

Known one-time change
- For a raw that records no white, As Shot is now the estimate. A white balance edit saved before as an offset from As Shot (Temp and Tint of a raw without colour matrices or white-balance presets) keeps its offset from the new As Shot, so such a photo's white changes once. Edits are not rewritten. A film negative measured on such a raw keeps its measurement until it is measured again.

Tests
Synthetic fixtures only: vendor raws of every container without a white, the layout probe against the header probe, the estimator on neutral, striped, saturated, grey and odd-origin frames, a preview of no usable size, four-colour and incomplete mosaics, a CRW with a damaged sensor stream, the smart-preview rebuild with an original offline across two openings, Restore of copies at other estimates, with none, with another fit, and with changed samples or tags, camera profiles calibrated at unit gains, at an estimate and before the field, against raws balanced each way, including pools that mix them, and the profile format version each white is saved with, as an earlier version reads it.

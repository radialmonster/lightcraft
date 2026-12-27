Reviewed: 540cc50801700e84d3f8d6f33098158f6e72c0a3
Verdict: CLEAN

Review of pull request #5558 as a whole (claude/5558-d12) against its merge base f5ebd81e2 with upstream main (main at a85c3e7a0 still holds render cache 106 and smart SOURCE_VERSION 3). Newest commit: 540cc5080 (profile format version follows the white it was fitted at; get() in neutral(); docs, What's New). d324631db is a clean merge of main.

## My neighbour list (made before reading the author's report)
- Raw decode modes: Header (probe_info), Layout (probe_layout, new), Full, decode_reduced (DNG reduced copies only, never estimates, as main), header-reads-but-samples-damaged fallback.
- probe_info callers: import probe, catalog ProbeInfo, Restore; probe_layout callers: sidecar orientation re-read / Synchronize Folder, merge PhotoSize.
- white_basis / for_raw: look_fit::fit_preview (loupe, export, thumbnails, smart preview build, Copy as DNG via with_starting_colour), calibrate Pool (add, merge, fit, files), CLI output.
- Profile files: user folder (config dir or LIGHTCRAFT_CAMERA_PROFILES), bundled 13, save, parse/valid, cache and render-cache keys, an older release reading the same folder, an older release's calibrate writing into it, a later WB_ESTIMATE_VERSION.
- Develop: As Shot, relative Temp/Tint offsets, Kelvin edits and the catalog's as_shot_wb, film negative measure, presets/sync (no code change there).
- Smart previews: SOURCE_VERSION 4, opening scan, offline originals, an older release meeting v4 proxies (from_newer_build).
- Render cache 107. HDR/pano merge output (wb_estimated false). DCP applied_to (keeps the flag).
- Copy as DNG of an estimated raw (records AsShotNeutral, so Recorded on reread; has matrices, so no profile lookup) and Restore of legacy copies.
- Web/wasm: same decode code; 32-bit share arithmetic (u128).
Compared with the author's: same places. The author does not mention a bundled model shadowed by a user profile at another white (nit 1).

## Findings
None that block.

## Root cause
- 540cc5080 (an older release applies a profile fitted at an estimate). Cause as I found it before reading the author: the profile file's only field older readers check (version == 1, unknown fields ignored, main camera_profiles.rs valid/parse) did not change when the file's meaning changed. The fix puts the rule in one place (WhiteBasis::format_version), writes it from the only two setters (new, on), makes the field private, and valid() requires version and white to agree. That removes the cause, not a symptom: no flag, no caller check. Other paths to the same fault, tried: a synced config folder or a downgrade (same reader, same fix); main's get_from skips a refused file with load().ok() and falls back to the built-in profile or none, nothing is deleted or rewritten (read on main); an older release's calibrate writes version 1 at what it decodes, which this build reads as recorded and refuses for estimated raws with the "calibrate again" note; bundled files are version 1 without white and parse unchanged (test). Probe: a half-right variant (valid() accepting version 1 or 2 whatever the white) makes a_profile_at_another_white_is_a_format_older_releases_refuse fail at camera_profiles.rs:1332 (run, then reverted).
- neutral() get(): never-crash hardening only; same result for every in-bounds row.
- Earlier rounds' fixes on this head (needs_estimate decided once from the decoded header; probe_layout at the API; Restore eligibility from the original's lack of a recorded white; grey world for a preview of no usable size): each removes its cause at the decision point, re-checked in the regression pass below.

## Regression pass (whole diff vs main)
- decode/probe_info: a cpp-1 mosaic holding R, G and B, with no gains, neutral, white xy or matrix, in any container, now gets an estimate and wb_estimated (intended: CRW of D30/G1/G6 and similar, CR2 without ColorData, DCS without its vendor directory, any non-DNG body whose maker white craft-raw can't read). ERF/MEF: new estimator, small shift (stated now). Four-colour or incomplete mosaics, cpp 3, monochrome (no CFA), DNGs with a matrix: unchanged. A file that records a white: same header path, same bytes. Header probe of affected raws decodes samples (as main did for ERF/MEF); damaged samples still probe, without an estimate.
- as_shot_rgb, preview empty or over 2^24 px: grey world instead of none (intended, thread U0I).
- Profile lookup: raw recording its white + v1 file: same profile as main. Raw at an estimate or none + profile from before the field: no profile + stderr note (intended, stated). Profile file v2 at a non-recorded white: this build uses it only for raws at that exact white; main and releases skip it. v1 with a non-recorded white, v2 with recorded or no white: refused (only unreleased d11 test builds wrote such files).
- calibrate: pools per (model, white); majority white fitted, minority reported as an error line; files() reports the majority count.
- SOURCE_VERSION 4: every raw proxy rebuilt once at the opening scan or by Build; an offline original's proxy kept and the folder marked (main's rule). RENDER_CACHE_VERSION 107: every thumbnail once.
- Restore: for a raw recording no white, the copy's well-formed neutral is taken; for a raw without own or measured matrices, the copy's matrices, baseline exposure, hue/sat table and tone curve are taken (also for raws that record a white: nit 2); samples, geometry, levels, CFA, recorded white, AnalogBalance, CameraCalibration and other tags still compared exactly (tests).
- Relative WB offsets on affected raws: shift once (stated). Kelvin edits: catalog relearns as_shot_wb.
- sidecar orientation and merge planning via probe_layout: same orientation and size, no sample decode.
Each difference is intended by the issue and stated in the body, docs or What's New, except nits 1 and 2.

## Answers to the brief
- Which photos change colour once: raws with no recorded white and no colour matrix (the bodies above), ERF and MEF a little, photos of such bodies that used a profile calibrated before (now fitted per file until calibrated again), relative WB edits on them; thumbnails and proxies re-render once. What's New and docs/camera-preview-colour.md say each of these.
- Can a photo whose file records its white change: decode, no (same header path; full decode estimates only when needs_estimate). Profile: no, with built-in profiles and any profile written before the field or at the recorded white. Only exception found: nit 1.
- A library opened by this build, then by an older release: nothing is lost. The older release skips v2 profiles (built-in or none instead), leaves v4 proxies alone (from_newer_build) and uses them offline (so offline it shows this build's estimate, online its own decode), keeps the source marker (a newer value stays), keys its render cache by its own version. Copy as DNG copies this build made record AsShotNeutral, which the older release reads as any DNG; its own Restore would refuse to repair from them (exact check), with no change to the record. No catalog schema change.

## Threads on this head
- PRRT_kwDOU1ac_M7JQU0E: settled. The container sniff and per-run unread list are gone (previews.rs is not in the diff); an offline original no longer defers the marker, and the second opening does not scan (test an_offline_original_does_not_make_every_opening_scan_for_a_raw_decode_change, passed). Reply line true.
- PRRT_kwDOU1ac_M7JQU0G / PRRT_kwDOU1ac_M7JQY8V: settled. 107 on this head, main still at 106.
- PRRT_kwDOU1ac_M7JQU0I: settled. wb_estimate.rs as_shot_rgb falls back to grey world for an empty or oversized preview.
- PRRT_kwDOU1ac_M7JQU0L: settled in the body text the author gives (grey world for every scene with too few neutral cells, and why). The PR body itself must be updated when the replies are posted.
- PRRT_kwDOU1ac_M7JQU0M: settled. No allow attribute in the diff's non-test lines (grep).
- PRRT_kwDOU1ac_M7JQU0N: settled by removal. No container probe in the app.
- PRRT_kwDOU1ac_M7JQY8S: settled. legacy_dng_matches (import/job.rs:1063) decides from the original's lack of a recorded white, not from today's estimate, and takes the copy's valid neutral; restore_takes_the_fitted_colour_of_a_copy_of_a_raw_without_matrices covers a copy whose estimate today's estimator declines (passed).
- The maintainer's earlier P2 (32-bit share): mostly() compares in u128. The other P2 (offline then online reopen): the inconclusive-format path it was about is gone; what remains is main's offline rule (follow-up 1).

## Nits
1. camera_profiles.rs:289 for_raw: when the user folder holds a profile of a bundled model fitted at another white (calibrate on mostly no-white files of, say, a NIKON D750), get_from returns it, it doesn't fit a raw that records its white, and that raw gets no profile at all rather than the built-in one (main used the user profile). Rare; fall back to bundled(model) when the user profile doesn't fit.
2. import/job.rs:1079 `fitted` relaxes Restore's colour comparison for every raw without matrices, including ones that record their white, whose derived colour this PR does not change. Safe (samples and recorded tags exact) and stated in the body, but wider than the issue.
3. camera_profiles.rs:289: the stale-profile note goes to stderr only (as the d11 review said).

## Out-of-scope follow-ups
1. Offline original at the opening scan keeps an old-decode proxy for good: crates/engine/src/cmd/previews.rs:2323 refresh_stale (marks the folder after keeping offline proxies). With source 4 a CRW whose drive is unplugged at the first opening keeps its green proxy until Build Smart Previews. Main does the same for every look/source bump, in code this PR doesn't touch.
2. Main's get_from skips a refused user profile silently (load(&path).ok()); with v2 files around a stderr line would help.

## Checks
Run (RUST_TEST_THREADS=2, on 540cc5080):
- cargo fmt --all -- --check: clean.
- lightcraft-raw lib tests: 140 passed.
- lightcraft-engine lib, filters: camera_profiles 27 passed; camera_preview 163 passed, 1 ignored; import::job 11 passed; smart_previews 14 passed; an_offline_original 3 passed.
- Half-right probe of the new test (valid accepting 1 or 2): fails as it should; reverted.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --lib --tests -- -D warnings: clean.
- Hygiene: no CRLF, no other vendors' names in added lines, no scratch files, commit messages carry only attribution lines.
Not run: wasm check, raw integration tests (it), CLI calibrate test, full engine and ui-egui suites, cargo xtask ci, real CRW/ERF/MEF files, an actual older release binary (its profile reader was read on main instead), a revert run of the whole new commit (its test uses the new API and does not compile without it).

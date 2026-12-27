Reviewed: 3c7a07be631fd5596ea8af2324e586fe2617d94e
Verdict: NOT CLEAN

Review of pull request #5558 as a whole (claude/5558-d11) against merge base 03aa29a7b with upstream main. The new commits are 9fb1d198b and 3c7a07be6 (camera profiles record the white they were calibrated at; probe_layout; three-colour rule). The decode, Restore and smart-preview side is the same as d10, which the d10 review covered. I re-checked it only in the regression pass.

## My neighbour list (made before reading the author's report)
- Profile lookup: camera_profiles::get, now cfg(test). for_raw is the only production lookup, called from look_fit::fit_preview, and only when the raw has no matrix (colour.rs starting_colour_at, matrix_is_fallback). Matrix DNGs never reach a profile.
- Profile files: save() writes version 1. parse()/valid(). Older releases read the same folder (config dir or LIGHTCRAFT_CAMERA_PROFILES) and check only version == 1.
- Built-in profiles (13, Canon EOS D60 is a CRW body that records ColorBalance).
- calibrate (CLI): Pool::add, merge, fit, files.
- Caches: profiles_key/cache_key hash the files, unchanged. RENDER_CACHE_VERSION 107 covers profiles skipped at the update. Smart previews rebuilt by SOURCE_VERSION 4.
- Where wb_estimated comes from: full decode, header probe, DCP applied_to (kept), merge output (false), decode_reduced (DNG reduced copies only, never estimates). A LightCraft DNG copy records a neutral, so it is Recorded, but it has matrices, so no profile is looked up.
- probe_layout callers: sidecar orientation (re-read, sync) and merge PhotoSize. Import probe and Restore stay on probe_info.
- Two installs on one profile folder (an older release and this one), and a later WB_ESTIMATE_VERSION bump.
Compared with the author's list: same, except the author says "an older build reading a new file ignores `white` and applies the profile as it always did" and treats that as harmless. Finding 1 shows it is not harmless.

## Findings

1. Medium. An older release applies a profile calibrated at an estimate to raws it decodes at unit gains. That is the double correction this commit set out to remove, in the other direction.
   Code: crates/engine/src/camera_profiles.rs:111 (CameraProfile::new always writes version: VERSION = 1, line 25), :235 save, and the serde-default `white` field. Main's valid() (upstream main camera_profiles.rs:91) accepts any file with version == 1 and ignores unknown fields.
   Scenario: a user on this build runs `lightcraft-cli calibrate` over PowerShot G6 CRWs. The profile is fitted on samples balanced at the estimate and is saved as {"version":1,...,"white":{"estimated":1}} in the shared camera-profiles folder. They then open the library with the previous release: a downgrade, a second machine with a synced config folder, or stable next to a newer build. That release decodes the CRWs at unit gains and applies the profile, whose matrix assumes balanced input. Every G6 photo then renders with the wrong colour, with no warning. ERF/MEF profiles mismatch the old estimator in the same way, by less.
   Probe: a temporary test serialised an Estimated profile and read it back with a struct that has only version and model, as main's has. It parsed, with version 1 (passed, then removed).
   Root-cause fix: the format version is the one field older builds check, so make it carry the basis. Write version 2 when white != Recorded, accept 1 (no field, read as Recorded) and 2 in valid(), and keep writing 1 for Recorded profiles so older builds keep using those. Older releases then refuse such a file with their existing "not a usable camera profile" warning. Test: a profile saved at Estimated or Unbalanced has version 2 and passes valid(); a Recorded one has version 1; a version-1 file with a non-Recorded white is refused.

## Root cause
- The finding d11 answers (a profile applied to input balanced at another white): the cause is that the profile's identity and format had no record of the white the samples were balanced at. d11 records it and the only production lookup compares it, and get() is gone from production builds. For this build that removes the cause rather than a symptom: there is no flag, retry or list to keep in step. I tried other paths to the same fault. Pool mixing whites: keyed by white now. DCP: applied_to keeps the flag, and DCP matrices don't use profiles. DNG copies: have matrices, so no lookup. A future estimator change: the version is in the basis. Matrix DNGs without a recorded white: never reach fit_preview, so the "absent field = Recorded" default doesn't drop them. One path remains: an older build reading a file this build writes (finding 1). The record exists, but the reader that can't understand it is not stopped. Fix at the format version, as above.
- Three-colour rule in needs_estimate: removes the cause (the estimator reads three colours) rather than guarding the estimator. Fine.
- probe_layout: removes the sample decode from size and orientation callers at the API, not per caller. Fine.

## Regression pass (inputs whose result differs from main, whole diff)
- decode / probe_info: a mosaic raw (cpp 1, all of R, G, B in the CFA) with no gains, neutral, white xy or matrix, in any container, gets estimated gains and wb_estimated. Intended. These are CRWs of D30/G1/G6, CR2 without ColorData, DCS without its vendor directory, and any non-DNG body whose maker-note white craft-raw can't read. Non-DNG raws carry no matrix in craft-raw, so this is every such file. ERF/MEF: still estimated, but by the new estimator, so their look shifts (see nit 4). A raw that records gains: same fast path, same bytes.
- Header probe of those raws: decodes samples (as main did for ERF/MEF). probe_layout callers no longer do.
- 4-colour or colour-missing mosaics without white or matrix: not estimated (same as main, which estimated only ERF/MEF).
- as_shot_rgb with a preview of no usable size: grey world instead of none (intended).
- Profiles: a raw at an estimate, or with no white, together with an older user profile: no profile, plus a stderr note (intended, stated). A raw that records its white: same profile byte for byte (built-ins and user files). A file of a model whose profile was fitted on another basis: no profile (intended). calibrate: per (model, white). The majority white is fitted, the minority is named as an error line, the exit code is unchanged when something is written, and the "only n usable" count is the majority count.
- SOURCE_VERSION 4: every raw proxy is rebuilt once. RENDER_CACHE_VERSION 107: every thumbnail re-renders once.
- Restore: copies of raws without a recorded white or without matrices take derived colour from the copy (d10, reviewed then).
- Relative WB offsets on affected raws shift once (stated in the body and docs).
Each difference is intended by the issue and stated, apart from finding 1 and nit 4.

## Answers to the brief
- Bodies that record a white render as on main with built-in and with user-made profiles. A legacy file reads as Recorded, white_basis is Recorded for gains, a neutral or a white xy, and the built-in test checks all 13 files are identical with the field. Confirmed by reading and by the tests passing.
- An older release reading a new file: not safe for non-Recorded profiles (finding 1).
- Which photos change look, and does the text say so: the PR body names the CRW bodies, "any container whose maker data gives no white", user profiles of such bodies, relative WB edits and the one-time rebuild. It does not say plainly that ERF and MEF photos shift too (nit 4).
- Smallest lookup: yes. One comparison in for_raw, one field, and the model-only lookup made test-only. A yes/no field would not survive the next estimator change, so recording the version is justified.
- Is a stderr warning enough: for the person who ran calibrate (a CLI user), calibrate now prints the basis. In the desktop app nobody sees stderr, but main's existing "ignoring camera profile" warnings go to stderr as well, and the PR body states the one-time loss. Acceptable for this PR, as nit 1 explains. Finding 1 matters more: the silent case is in the older release.

## Nits
1. camera_profiles.rs:289: the stale-profile note goes to stderr only. When the app later reports which camera profile a photo uses (Info panel, ui.inspect), include this note.
2. crates/raw/src/wb_estimate.rs:140 (neutral): `px[start..start + 3 * cell.width]` indexes with values derived from the file. The bounds hold by construction (cells inside pw x ph, px length checked in as_shot_rgb), but the never-crash rule asks for get(): `let Some(row) = px.get(start..start + 3 * cell.width) else { return false };`.
3. wb_estimate.rs:13: the VERSION doc should say that raising it also needs RENDER_CACHE_VERSION and smart SOURCE_VERSION bumps, since neither is keyed on it.
4. PR body: add one plain line that Epson ERF and Mamiya MEF photos may also shift slightly, because their estimate changed.
5. crates/raw/src/lib.rs:122 decode_reduced never estimates. Only a DNG with reduced copies and no matrix or white would get a thumbnail that differs from the loupe. Such a DNG is outside the spec. Note only.

## Out-of-scope follow-ups
- Opening scan with an original offline marks the folder, so the proxy stays old when the original returns: crates/engine/src/cmd/previews.rs refresh_stale_smart_previews. Main behaves the same (d10 review).

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --lib --tests -- -D warnings: clean.
- lightcraft-raw lib tests: 140 passed.
- lightcraft-engine lib, filter camera_profiles: 26 passed. Filter camera_preview::tests: 162 passed, 1 ignored.
- Probe for finding 1 (temporary test, removed): passed, which confirms the finding.
- Hygiene: no CRLF in the diff, no other vendors' names in the new lines, commit messages carry only attribution lines.
Not run: the raw integration tests (it), the CLI calibrate test, the wasm check, the full engine and ui-egui suites, cargo xtask ci, real CRW/ERF/MEF files or real user profiles, revert runs of the d11 tests (they use new API and don't compile without it; the author's half-right variants were read, not re-run).

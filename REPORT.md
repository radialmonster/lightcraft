# Review of claude/7029-d1 (b7c4b73dd, PR #7029), last commit against its parent c24e923a24

Verdict: NOT CLEAN

The journal, kept-profile, refusal-toast, interaction-serial, AI-mask undo and stale-decode fixes are each settled at their root, and pastes that bring no conversion are unchanged (MeasurePlan::none, no auto_wb). One finding: the Auto white balance worked out on the worker is not the number the in-place commit used to store, and the reply line for that thread claims more than the commit does.

## Findings

1. Medium: the worker works out Auto on the preview-size scan. Every other Auto path, and the commit before this change, works it out on the thumbnail.
   crates/engine/src/cmd/negative.rs:512 calls work_out_auto_wb on src.image, the SCAN-level read (SourceLevel::Preview, up to 2560 px). The commit used to reach refresh_auto_wb_in (lib.rs:2732), which reads SourceLevel::Thumb. With the scan cached, that is SourceRef::Fit: a Lanczos fit of the preview to 512 px (media/source.rs:413-419). develop.wb auto, own_auto_wb, refresh_auto_wb and the import's auto read all use Thumb as well. auto_wb box-fits to 256 px after the nonlinear positive(), so the two inputs give different numbers.
   Measured: a probe test (not committed) used a 2400x1600 synthetic negative on Auto and ran the in-place develop.paste of a copied conversion. It stored temp 5640, tint 5. refresh_auto_wb on the same settings at thumbnail level, which is what the parent commit stored, gives temp 5627, tint 4.
   Scenario: paste a conversion onto raws on Auto. They get numbers that differ from the photo's Auto everywhere else. Pressing Auto again, or a later edit that re-derives Auto, moves temp and tint with no visible cause. In one paste, a measured target gets preview-level Auto and an unmeasured one gets thumbnail-level Auto. The in-place path (CLI, MCP, wait: true, journal replay) changes the same way. Live and replay still agree with each other, but no longer with main.
   Fix: on the worker, fit src.image to SourceLevel::Thumb.max_edge() with resample::fit(..., Filter::Lanczos3), exactly as SourceRef::Fit does, and work out Auto on that. Fit the alpha the same way if one is present. The cost stays on the worker.
   Test gap: a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read (tests/negative.rs:2483-2509) compares the worker path with the in-place paste. Both now take the same new path, and its 96x64 frames are below 512 px, so Preview and Thumb are the same image. Compare instead with refresh_auto_wb or develop.wb auto on a scan larger than 512 px.

2. Low: the worker's Auto replaces d.wb even where the commit would not have worked Auto out.
   negative.rs:536-539 sets d.wb and lists the photo in auto_wb for every asked photo on Auto. refresh_auto_wb_in only does this when needs_own_auto(before, d) holds (lib.rs:594). Scenario: a target on Auto that is already converted with the same preset and has no measurement (a flat frame). Pasting the same conversion leaves it flat again. Before, nothing changed: no op and no undo step. Now its stored Auto is replaced by the worker's number, giving changed: 1, a History entry and a sidecar write that change only temp and tint (more likely while finding 1 stands). Fix: in fill, apply the worker's wb only when needs_own_auto(develop_of(id), d-with-measurement) holds. Better still, hand the numbers to refresh_auto_wb_in as precomputed values for its needy photos, so one rule decides.

## Checked and settled
- Flat frame / no measurement: the worker uses measured = None, the same positive the commit would use. A failed or stale-profile read gives no wb, so the commit re-reads that photo as before (on the UI thread, only on that failure path). Virtual copies and targets that share a file get one read and one ReadFacts per photo. ReadFacts::of matches the facts sources_with gives (session.rs:1165-1168), and the profiles cannot change unnoticed in between (Unchanged).
- A target whose white balance is part of the paste: an Auto from the source is re-derived on the target's scan, and As Shot or Custom is left alone (mode is read from the planned settings).
- Journal: NotSaved is returned only after the command succeeded and its append failed (lib.rs:1423-1440), so treating it as applied is exact. PartlyApplied is not journaled by the in-place path either, so forgetting it matches. record_call and forget_call get the same stripped params. dispatch strips interaction, null included, the same way (lib.rs:1229).
- Profiles key: profiles_key is a content digest cached per RESCAN_EVERY. A new plan takes the new key, so it cannot refuse forever. fits_profiles is true for non-raw decodes, so the read check never refuses JPEG or TIFF scans. Only the Unchanged check refuses non-raw work when the profile folder changes mid-run. The author lists that as a follow-up, so it is a nit.
- Kept profile: notes are re-added inside the writing command, and the set dedups them for the in-place path.
- Pending.rewinds is taken at Pending::new and checked in check_current, both on activation and at finish.
- Hygiene: no CRLF, no scratch files, no other vendors' names. The test temp dir is per process with a unique name. The FullDrive fixture is local.

## Nits
- Report checks: an_undo_while_the_ai_masks_are_computed_writes_nothing is #[cfg(feature = "sam")], and sam is off for lightcraft-engine alone. It ran only if the engine was built together with lightcraft-ui-egui, which turns sam on. The report's "engine lib tests" line does not say how it was built.
- Reply PRRT_kwDOU1ac_M7JGjMn and report item 5 say the test gives the "same Auto as the in-place paste". That is true but circular (see finding 1). The reply should not suggest that the numbers match those of main.
- The proposed PR body is accurate apart from the Auto sentence, which needs finding 1 fixed to stay true in spirit.

## Follow-ups (out of scope)
- Convert Negative of a selection still works out Auto on the UI thread at commit (crates/engine/src/cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in). The author lists it. When it moves to the worker, use the thumbnail fit from finding 1.

## Checks
Ran: cargo test -p lightcraft-engine --lib with filters negative, cmd::paste, segment::paste (RUST_TEST_THREADS=2): 166 passed (sam off, so the AI-mask test was not built). cargo fmt --check on lightcraft-engine and lightcraft-ui-egui: clean for the commit's files. A temporary probe test for finding 1 ran: output above, not committed.
Not run: clippy, the ui-egui tests, the wasm check, the sam-feature tests, the GPU tests, any test with the fixes reverted.

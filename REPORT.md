# Report: 7189-d3 (slot A, FIX)

Branch claude/7189-d3, head b698a83c4, base claude/7189-d1 20ea00654 (on upstream/main bc6d81685). One commit, no merge of main. Answers finding 1 and the notes of claude/report-7189-d1-review.

## Root cause
Symptom (finding 1): Locate Photo freezes the window while a raw is decoded and encoded.
Why: photo.relink runs on the UI thread (ui-egui menus/run.rs:3060 -> app.run -> session.execute), and held_back (missing.rs) called the whole promotion_upgrade closure in place, build included (previews.rs with_verified_source + encode_smart).
Why it was possible: the question "does this promotion need a replacement?" and the build lived in one closure, so a caller that may not build had no way to ask the question alone. Main already built there for an old facts-less file; d1's wider rule only made it the ordinary case.
Fix of that decision: PromotionCheck::plan (previews.rs) is the one place that answers the question (file checks and one Smart Preview load, no raw read). promotion_upgrade runs plan and then the build on the workers; promotion_needs_replacement runs plan only and is what Relink calls. Relink never builds: a photo that needs a replacement is relinked but held preview-only (existing facts_for / keep_stamp path) with a warning naming Reload and Recheck Preview-Only Photos. Without such a Smart Preview it is promoted at once, as on main. Code removed: Relink's use of the build closure.
Other symptoms of the same cause: none left in Relink; Reload and Recheck run the closure on workers. The sidecar reads stay out of scope (claude/report-7189-d2).
Sidecar check (brief): Relink reads no sidecar settings (in relink() the only sidecar touch is step.leave_sidecars, which prevents a write), so the white balance trap of the d2 report does not apply. Its reload_wb_op sets the source white (SetSourceWb) from the held facts, as d1's held path did, and the later Reload sets it again from its own probe.
UI-thread cost: the question is proxy_identities stats on the sensor and own candidates, two any_file_exists, and one path.load() of a Smart Preview. Main's relink ran the same load plus a facts-header read (has_legacy_sensor_proxy) on the UI thread, and then a raw decode for a facts-less file; now no raw read happens there at all.

## Neighbour list
- Reload (app worker, photo.reload), Recheck (worker), convert reload upgrade_job: same closure, same behaviour (plan is the old body moved); covered by d1 tests, which stay.
- Relink of the photo and family copies at the destination: changed (one question per photo), tested.
- Relink to an ORF destination (with_orf false), non-raw or still preview-only file: plan returns None, promoted / unchanged as before.
- Disconnected chosen folder, non-ORF: plan returns Ok(None), promoted as before (relink_does_not_wait_for_a_disconnected_smart_previews_folder passes).
- Plan errors (unreadable proxy identities, retired folder): held with the reason, as before.
- Undo/redo of the held Relink: tested (path back, still preview-only, Smart Preview fits).
- wasm: new items are cfg(not wasm32); check shows the same 18 warnings as before, none in changed files.
- cfg(windows)/macos search: promotion_upgrade signature unchanged; promotion_needs_replacement, PromotionCheck, RELINK_HELD have no other users (grep over the whole repo).
- Desktop app: photo.relink's warnings are not shown by the app (see New issues).

## What changed
- previews.rs: PromotionCheck {new, plan} + PromotionPlan; promotion_upgrade = plan + build; promotion_needs_replacement.
- missing.rs: held_back asks the question only, RELINK_HELD warning; photo.relink help text and comments (review note 2).
- reload.rs: upgrade_job comment no longer says only an old facts-less file is replaced.
- docs/camera-preview-colour.md: the paragraph now says Relink holds and Reload/Recheck build.
- Tests (smart_interpretation.rs): new relink_holds_a_promotion_whose_smart_preview_needs_a_raw_decode (current, old facts-less, none: counting failing loader reads 0 times; held + warning + Smart Preview still fits; undo/redo; then Reload promotes with a sensor Smart Preview, old file kept; none promotes at once with no warning). d1's test now covers Reload and Recheck only (unchanged otherwise). relink_ignores_wrong_destination_pixels...: Relink holds, Reload promotes, the build count assert removed (review note: it counted the valid file). relink_replaces_a_pre_facts_proxy... renamed relink_holds_a_pre_facts_proxy_until_reload_replaces_it and relink_checks_the_destination_format_when_the_old_photo_was_an_orf: both asserted Relink's own build, which the brief takes away; they now assert the hold and the Reload promotion.
- Fails without the fix (d1's held_back restored): the new test (loader read 1 time), the two changed relink tests and the ORF one: 4 failures.
- Half-right tried: hold every promotion without asking the question: the new test's "none" case and relink_does_not_wait_for_a_disconnected_smart_previews_folder fail.
- Inputs whose result differs from d1/main: a preview-only raw that decodes now with a Smart Preview the sensor can't use (from the embedded preview, or facts-less) is no longer promoted by Relink but held with a warning; main promoted (current one) or built (facts-less). All other Relink inputs as before.

## Checks
- Ran: cargo fmt --all --check (clean); cargo +stable clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4494 passed, 0 failed, 13 ignored; cargo +stable check -p lightcraft-engine --target wasm32-unknown-unknown (ok, 18 warnings as before).
- Not run: cargo xtask ci, ui-egui / desktop app clippy and tests (not touched, no public API change), e2e tests.

## New issues
- The desktop app does not show photo.relink's `warnings` (app.rs shows warnings only for photo.convertToDng); a Locate Photo that is held gives no message in the window. Steps: preview-only raw with a Smart Preview, update so it decodes, move the file, Locate Photo. Result: relinked, still preview-only, no message. Expected: a toast with the warning. Main has it too (its failed-build hold was silent as well).
- From d1, still open: disconnected chosen Smart Previews folder promotes a non-ORF without a replacement (previews.rs plan, the read_dir branch). Main has it too.

## Body
Title: Smart Previews: a promotion builds the sensor Smart Preview before dropping the preview one

When a raw this version could not decode is preview-only and has a Smart Preview made from its embedded preview, Reload and Recheck Preview-Only Photos now build the sensor Smart Preview before promoting the photo. Before, only ORF photos got this: another raw was promoted and lost its fitting Smart Preview, so its offline edit had nothing to show.

The check is now one rule for every raw: when the photo has no usable sensor Smart Preview and any file sits at its present names or at the sensor name, a verified replacement is built first, on the Reload or Recheck worker. If that build fails or is stopped, the photo stays preview-only with its Smart Preview as it was, and the reason is shown as a warning. The old file is kept for Undo.

Relink (Locate Photo) runs while the window waits, so it never decodes the raw for this: a photo that needs a replacement is relinked but stays preview-only with its Smart Preview, with a warning that Reload or Recheck Preview-Only Photos decodes it. This replaces the build Relink used to run for an old Smart Preview without decoder facts. A photo without such a Smart Preview is promoted by Relink at once, as before.

Read Metadata from File, the folder read and Synchronize Folder still promote without this check and are left for a follow-up.

Tests: a new test covers Reload and Recheck with a current and an old Smart Preview, and a failed build that leaves the photo unchanged; another covers Relink holding (no raw read), undo, the later Reload, and the promotion without a Smart Preview. Three existing Relink tests expected Relink to build or promote at once and now expect the hold and the Reload promotion.

Part of #7189

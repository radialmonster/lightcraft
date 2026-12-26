# 6866-r3: Find Subject results reach every copy of the settings that holds their mask

Branch: claude/6866-r3, head 5e85957aead5a4fb20fd612e8da8bff85e38f8bd (one commit)
Base: storytold/lightcraft main ed55d2f8db8de307cd97dbfdbf71604045f237b2
Replaces: claude/6866-fix at 2cba846ee (review: claude/report-6866-review, NOT CLEAN)

## Root cause
A waiting Subject / Background component is an empty Object, and nothing in it said which Find Subject
request it waited for. The request was kept beside the current settings only, keyed by (photo, mask id,
component index). Undo and redo steps, the photo's History steps and a drag's start keep their own copies
of the settings, so any of them could bring back a waiting component with no request (#6866, #6276).
2cba846ee kept per-step index records next to the settings; the review showed why that is fragile: records
taken at the wrong moment (drags), for photos the step never touches, and none for the catalog History.
The deeper cause is that the waiting component has no identity of its own.

## What changed (smallest design where each copy carries only what it brings back)
- develop: MaskShape::Object gets `subject: Option<u64>`, `#[serde(skip)]`: in memory only, saved format
  unchanged, not part of the render hash (pipeline/masks.rs ignores it). Every copy of the settings now
  carries its own request number, so a step records exactly what its own op brings back, with no records.
- engine/segment.rs: Segmenter.subjects is keyed by request number (photo, invert). Session::settle_subject
  is the one place a result or failure lands. It fills or removes what holds the number in: the photo's
  current settings and every History step (one journaled SetHistory, via apply_system), every undo and redo
  op (SetDevelop, SetHistory, PushHistory, nested batches), and a running drag's original and superseded
  settings. No undo or History step of its own; during a drag on the photo the current settings change as
  a preview (apply_silent), because apply_system would mark the drag superseded.
- forget_stale_subject_requests and the index-moving code are gone: a result fills only what holds its
  number, so a later mask that takes the same id is never filled.
- The "object at the point" fallback clicks carry their request (PendingClicks.request, Tag::Clicks.request,
  part of the worker's supersede key), replacing SubjectFill.at. The user's own clicks on that component no
  longer drop or supersede them, so the request is always answered.
- User clicks on a waiting component: they take its place in one "Object Mask" step as before (with its
  inversion); the request stays running and still settles the earlier steps.
- mask.add / mask.addComponent (Subject, Background) give the waiting Object its number when they create it
  (Session::new_subject_request). lensBlur.findSubject sets it in its "Lens Blur Subject" step, now made
  before the search starts; on a failed start it undoes both steps.
- Docs: docs/ai-masks.md (one undo step; fills every step; no-op steps stay; restart / virtual copy /
  snapshot come back as an Object waiting for a click). What's New entry.

## Review findings settled
1. Undo on another photo: no per-step records exist any more; the component holds its number wherever it
   moves. Test an_undo_on_another_photo_keeps_a_moved_request (reviewer's, reworded).
2. History out of step: History steps are settled with the settings. Tests
   the_history_step_holds_what_the_photo_shows_after_an_undo (reviewer's) and a History check in
   a_failed_subject_leaves_no_waiting_mask_in_the_history.
3. Drag during the search: the drag's start is settled too. Test
   a_subject_found_during_a_drag_stays_found_when_the_drag_is_undone (reviewer's).
Nits: no-op steps keep their labels (documented in ai-masks.md and below). A failure no longer adds any
History step (no "Find Subject" label). Memory: steps copy nothing extra; a copy is made only for a step
that holds the request (holds() before Arc::make_mut). merge_undo is untouched (no records to merge). The
PR text and docs no longer claim more than is done.

## Tests (crates/engine/src/segment.rs)
New: a_failed_subject_leaves_no_waiting_mask_in_the_history (#6866), a_redone_subject_mask_is_still_filled_by_its_request
(#6276), and the three review tests above.
Run against main ed55d2f8d (same scenarios written for main's types, in a scratch worktree, not committed):
4 FAILED (#6866, #6276 redo, drag, History); an_undo_on_another_photo_keeps_a_moved_request passes on main
(it guards the regression 2cba846ee had, as the review said). All 5 pass on the branch.
Adjusted to the new types, same relations asserted: the Subject/Background flow test (renumbers requests
instead of overwriting records; checks the fallback clicks carry their request),
reset_forgets_a_waiting_subject (now checks that an Object mask taking the freed id stays untouched instead of
"the record is gone"), stale_subject_results_..., a_failed_subject_before_another_moves_...,
an_undone_subject_request_never_fills_a_later_object_mask, a_foreground_failure_... (calls settle_subject),
find_subject_results_fill_the_waiting_mask. Constructions of MaskShape::Object in other crates' tests gained
`subject: None`. No test weakened or removed.

## Checks
Ran:
- cargo fmt --all --check: clean
- cargo clippy -D warnings --all-targets for develop, pipeline, catalog, engine (with sam), gpu: clean;
  engine --all-targets without sam: clean; ui-egui lib: clean. ui-egui --all-targets fails on
  clippy::drop_non_drop in test files this change does not touch (point_color_controls_tests.rs,
  history_sdk_action_tests.rs, date_picker/interaction_tests.rs, icon_button_tests.rs); not checked on main.
- cargo test -p lightcraft-engine --features sam --lib (RUST_TEST_THREADS=2): 4226 passed, 0 failed, 12 ignored
- cargo test -p lightcraft-engine --lib without sam (RUST_TEST_THREADS=2): 4168 passed, 0 failed, 12 ignored
- develop / pipeline / catalog lib tests: 599, 103 and 637 passed, 0 failed
- cargo test -p lightcraft-gpu --test mask_geometry: 1 passed
- ui-egui lib, filtered to masking, mask_range and red_eye_controls_flow: 254 passed, 0 failed
- cargo xtask wasm: passes (after installing the wasm32 target here; warnings only in untouched ui-egui files)
Not run: cargo xtask ci --quick, full ui-egui suite (out of memory here), mcp / cli end-to-end tests, the app.

## Stays open (why Part of #6276)
- A mask still waiting when the library is closed, copied to a virtual copy or kept in a snapshot (Versions)
  comes back as an Object waiting for a click: the number is not saved. Saving it needs a format decision.
- Cancelling a drag after the result arrived during it: the photo shows the filled start, but that state is
  journaled only with the next edit of the photo (a crash or quit first brings back the waiting mask on reopen).
- Paste still reports a waiting Subject as "Object mask ... needs an include point" (segment/paste.rs:261).

## Follow-ups (present on main)
- #6951: settle_subject removes a component without moving the armed eyedropper index (as drop_waiting did).
- Worker restart: pending clicks are cleared when the worker is idle (segment.rs segment_poll); a fallback's
  request then stays running for good and its waiting component is never settled.
- Nothing cancels a Subject search (the worker never supersedes Subject jobs).

## Diff against 2cba846ee
`git diff 2cba846ee 5e85957ae -- crates docs` (24 files that either commit touches): +524 / -386.
Main differences: the per-step `UndoEntry.subjects` records, waiting_subjects, reconnect_subject_requests,
subject_request, after_removal and settings_in are gone (lib.rs back to main except the removed
forget_stale_subject_requests calls); MaskShape::Object.subject added; settle_subject now also settles
History, SetHistory / PushHistory snapshots and the drag's start, and journals instead of committing and
popping a step; Lens Blur's step order; Tag::Clicks.request; the three review tests added.

## Draft PR
Title: Fill or remove a Find Subject mask in every undo, redo and History step that holds it

Body:
A Subject or Background mask waits as an empty Object while its subject is found. Nothing in the mask said
which search it waited for, and the search was linked only to the current settings. Undo, Redo, History and
a slider drag keep their own copies of the settings, so they could bring back a mask that nothing would
fill: after a failed search (#6866), after undoing and redoing Add Mask, after undoing the fill, after going
back in History, and after a drag made during the search.

The waiting Object now holds its search's number, in memory only (the saved format does not change). When
the search ends, every copy of the photo's settings that holds the number is settled in one place: the
current settings, the History steps, the undo and redo steps and a running drag's start. The mask is
filled, or, when a Subject or Background search fails or finds nothing, removed as before. Filling is no
longer an undo or History step of its own, so Undo after Add Mask removes the mask. A step whose only change
was a mask removed this way stays in Undo and History and then changes nothing.

Still open: a mask still waiting when the library is closed, copied to a virtual copy or kept in a snapshot
comes back as an Object waiting for a click; pasting a waiting Subject reports it as an Object mask without
an include point.

Tests: five new engine tests. Four fail on main (#6866, #6276 redo, a drag during the search, History after
Undo); the fifth guards undo on another photo while a mask waits. Ran fmt, clippy -D warnings, the engine lib
tests with and without sam, develop / pipeline / catalog lib tests, targeted ui-egui tests and the wasm check.

Fixes #6866
Part of #6276

# Review of claude/6866-r3 at 5e85957ae (for #6866, Part of #6276)

Verdict: NOT CLEAN

Read only: no build, no tests run. Line numbers are on 5e85957ae.

The three earlier findings are settled by reading: the waiting Object now carries its request number
(MaskShape::Object.subject, serde(skip)), and settle_subject (segment.rs:963) fills or removes every holder in
the undo and redo ops (SetDevelop, SetHistory, PushHistory, nested batches), the catalog History (one
SetHistory through apply_system) and a running drag's original and superseded settings. Saved format is
unchanged (serde skip; pipeline/masks.rs:384 leaves it out of the render hash). No new unwrap, indexing or
unchecked arithmetic in production code (q.comp -= 1 is guarded by q.comp > comp). A result can no longer
fill another photo's or another mask's component: it only matches its own number, and only on fill.photo, so
even a library switch with reused photo ids is safe. One regression and two smaller gaps remain.

## Findings

1. Regression: Lens Blur's Find Subject mask is created without its number, so undoing one step leaves a
   mask nothing fills. crates/engine/src/cmd/develop.rs:845-873.
   lensBlur.findSubject makes two undo steps: mask.add {kind: object} ("Add Mask", shape_from at
   cmd/masks.rs:63 sets subject: None), then edit "Lens Blur Subject", which is the first place the Object
   gets subject: Some(request). So the state after step 1 (the inverse of step 2 on the undo stack, and the
   "Add Mask" History step) holds an empty Object with no number.
   Scenario (background mode, the app): Lens Blur > Find Subject, press Undo once while the search runs.
   Lens Blur goes off, the "Lens Blur Subject" mask stays as an empty Object with subject None. The result
   then settles only the redo step; the photo keeps an empty mask that never fills. On main, the record
   (photo, mask, 0) still matched that component and the result filled it, so this is a regression. Going
   to the "Add Mask" History step, or Undo after the fill, also gives the empty mask (the latter as on main).
   Root-cause fix: the Object must carry its number in the step that creates it. Either let mask.add take
   the request (an internal parameter, as add_sam_subject already does at cmd/masks.rs:133) and call
   new_subject_request before mask.add, or add the mask and set Lens Blur in one edit step. Then the failed
   start needs one undo again. Add a test: findSubject, undo once, send the result, the mask is filled
   (or a waiting request remains).

2. A duplicated waiting mask or component keeps the number, and only the first holder is settled.
   segment.rs:145 (settle_in uses find_map: the first matching component only); copies come from
   cmd/masks.rs:1069 (mask.duplicate clones the mask) and mask.component action duplicate.
   Scenario: Add Subject mask (waiting), Duplicate Mask (or Duplicate and Invert) before the result. The
   result fills mask 9 and removes the number from the map; the copy "Mask 9 copy" stays an empty Object
   waiting for nothing, in the settings and in every step that holds both. On a failure only the first is
   removed. After a reorder the copy is filled and the original is not. Present on main in another form
   (the record pointed at one place), but the new design claims every copy is settled.
   Fix: settle_in fills (or removes) every component in the settings that waits for the number, not the
   first one; then return the place of the first for refine/pending bookkeeping.

3. Undoing a photo's removal brings back its waiting mask with no request. segment.rs:186-200 (settle_op).
   Op::AddPhoto { photo } (catalog/src/lib.rs:112, the inverse of RemovePhoto) carries the photo's develop
   and History, but settle_op walks only SetDevelop, SetHistory, PushHistory and Batch.
   Scenario: Add Background mask on photo A, remove A from the library while the search runs, the result
   arrives (catalog.photo(A) is None, settle_subject returns after the undo walk, the number is dropped),
   Undo: A comes back with an empty Object waiting for nothing in its settings and History. Same on main.
   Fix: settle_op also settles AddPhoto's photo.develop and photo.history when photo.id matches.

## Nits
- segment_subject_later inserts into subjects before segment_wait (foreground, `?` at segment.rs:886) and
  before segment_queue (background): on their error the entry stays, held by nothing. Harmless today (the UI
  does not read the map), but a later user click on a redone copy then takes that entry's inversion. Insert
  after the request is accepted, or remove it on error.
- Foreground (CLI/MCP) failure: the caller's edit.undo leaves a redo step whose Object holds a number that
  is gone; edit.redo brings back an empty Object. Same as main; worth one line in docs/ai-masks.md.
- docs/ai-masks.md:29-33 ("in every undo, redo and History step made while it waited") is not true for Lens
  Blur until finding 1 is fixed; whats-new.md likewise.
- UndoEntry.retry_inverse (lib.rs:325) is not walked; by reading it holds no develop ops today.

## Out-of-scope follow-ups (present on main)
- XMP auto-write: the fill (and the failure's removal) is applied from segment_poll outside execute, so
  auto_write_sidecars_since (lib.rs:1396) never runs for it; with "write changes into XMP" on, the sidecar
  keeps the empty Object until the next edit of the photo. Same on main (set_develop outside execute).
  Read only, not run.
- Worker restart clears pending fallback clicks (segment.rs:1037) and their request stays in the map for
  good (author's own follow-up).
- A user's clicks on a waiting component that find nothing (or fail) settle the still running Subject
  request as failed (segment.rs:1104-1112), removing the component from every step; same as main's
  drop_waiting.
- #6951 eyedropper index (author's).

## Other areas checked (reading)
- Drag: settle_subject uses apply_silent on the dragged photo, settles original and superseded; end and
  cancel then commit or restore settled settings. Journaling gap on cancel is stated in the PR text.
- Undo limit and merge_undo: entries are walked as they are; dropped steps are ignored.
- Paste and sync to another photo copy the number, but settle only touches fill.photo, so another photo is
  never filled; it keeps an Object waiting for a click (stated for paste in the PR text).
- No process, look or cache version touched. No other crate builds MaskShape::Object outside those updated
  (grep over crates, apps, xtask). No CRLF in the diff, no scratch files, no other vendors' names, the
  What's New entry is in docs/whats-new.md.
- PR text matches the diff, except the Lens Blur claim (finding 1).

## Checks
Run: none (the brief asked for a review by reading only). Not run: fmt, clippy, any test, reverting the
author's tests, wasm, the app, Windows and macOS.

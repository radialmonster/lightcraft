# Review of claude/6866-fix at 2cba846ee (for #6866 and #6276)

Verdict: NOT CLEAN

The idea is sound: the request now travels with the undo and redo steps whose settings wait for it, and one place,
Session::settle_subject, fills or removes the component. Two of the findings below are regressions against main. The
third leaves #6276 open on a common path. All three have a reproduction test, run at RUST_TEST_THREADS=2; the test
code is below each finding. These tests are mine, written for this review and not committed.

## Findings

1. Regression: an undo on another photo loses a moved request, and its mask waits for nothing again.
   crates/engine/src/lib.rs:1515 (commit) and crates/engine/src/segment.rs:963 (waiting_subjects). Every step records
   the waiting requests of every photo. Inside settle_subject (segment.rs:1012), the other records move up only when
   the step's own op holds that photo's settings, which is never the case for another photo.
   Scenario: on photo A, mask 9 has two waiting Background components, r1 at index 0 and r2 at index 1, added as two
   steps. Edit photo B. r1 fails, so component 0 goes and r2 is now at index 0. In B's step the record of r2 still says
   index 1. Undo B's edit: reconnect_subject_requests puts r2 back at index 1, then forget_stale_subject_requests drops
   it, because nothing waits at index 1. r2's result is then ignored, and A's component waits for good.
   Test review_undo_on_another_photo_keeps_a_moved_request: it fails on the branch ("the moved request still fills
   A") and passes on main 47d9fef1b.
   Root-cause fix: a step records only the requests of the photos whose settings its op brings back, which is what
   settings_in walks. A step that brings back no settings of that photo has nothing to reconnect. This also stops each
   step from copying every photo's requests (see the memory nit below).

2. Regression: after an undo, the saved History in the catalog no longer matches the photo.
   segment.rs:209 (settings_in). settle_subject rewrites the step's Op::SetDevelop but not the Op::SetHistory in the
   same batch, and not the History steps in the catalog.
   Scenario: Add Subject or Background mask, then change Mask Exposure while the search runs, then the result
   arrives, then Undo. The photo now shows the filled mask. History's current step is still "Add Mask", and that step
   holds the empty waiting mask. Going to that step (develop.history goto/previous, or a click in the History panel)
   brings back a mask that nothing fills: the #6276 symptom through another way in. A failed search does the same
   for #6866: the History steps still hold the mask that was removed. On main, the fill was a step of its own, so
   History and settings agreed (though the mask was broken).
   Test review_history_step_matches_settings_after_undo: it fails on the branch (History at 1 of ["Import", "Add
   Mask"], waiting Object against the filled Prompt).
   Root-cause fix: settle every stored develop state the step brings back. That means the snapshots in
   SetHistory/PushHistory inside the entry's op, and the photo's catalog History steps that hold the waiting
   component at the recorded place. Or state plainly that History still holds it and refuse or settle on goto. The
   first is the real fix, because the catalog History is saved.

3. #6276 still happens after a slider drag on the photo during the search.
   lib.rs:1515 with end_interaction (lib.rs:3175-3180). During an interaction, the fill is a preview of the drag. The
   drag's step is committed later, with the requests waiting at commit time, and by then the fill has removed the
   request. The step's inverse is the drag's start, which still holds the waiting component.
   Scenario: Add Background mask, start dragging any slider, the result arrives, release, Undo. The mask is back
   empty with no request. This is the most likely way a user meets #6276, because people adjust the mask while it is
   found. The same happens on main, so it is not a regression. But docs/ai-masks.md:31 now says "Undo and Redo never
   return a mask that waits for nothing", and that is not true.
   Test review_fill_during_a_drag_survives_undo_of_the_drag: it fails on the branch.
   Root-cause fix: record the requests when the inverse's settings are taken, that is at begin_interaction, or
   at superseded, and carry them into the drag's commit. Also have settle_subject settle the running interaction's
   original/superseded settings. The general rule: take the records from the same moment as the settings the inverse
   brings back, not from the moment of the commit.

## Nits
- Steps that become no-ops keep their labels. After a failure, a redo "Add Mask" or an undo "Mask Exposure" on the
  removed mask changes nothing but stays as a step. Acceptable, but the PR text should say so.
- A failed search now adds a History step labelled "Find Subject" (it was "Subject"). That step removes the mask, so
  the label is misleading.
- Memory: each step copies all waiting requests of every photo (up to UNDO_LIMIT = 1000 steps). Also, settings_in
  uses Arc::make_mut, so a settled step no longer shares its settings with the catalog History and gets a copy of its
  own. This is small with Arc'd SegMask data, but it grows with brush strokes over many steps. Finding 1's fix removes
  most of the first part.
- merge_undo applies the oldest record's (mask, comp) to every SetDevelop in the merged batch for that photo. In the
  intermediate snapshots, that place can be a different waiting component. It is harmless today, because the last op
  wins.
- The PR body says that "Undo and redo reconnect a request that still runs" in general. Findings 1 and 3 are
  exceptions, so correct this along with docs/ai-masks.md.

## Out-of-scope follow-ups (present on main)
- Deleting an earlier component of a mask strands a later waiting request (crates/engine/src/segment.rs:949,
  forget_stale_subject_requests; called at crates/engine/src/cmd/masks.rs:270). Scenario: mask 9 has [Brush, waiting
  Background r]. Delete the Brush component. The record (9,1) is now stale and is forgotten, and the waiting
  component at index 0 is never filled.
- Clicks given to a waiting Subject or Background before its search ends (author's own follow-up, segment.rs
  Tag::Clicks without a request). Confirmed by reading only.

## Other areas checked
- Undo limit: before_step/oldest handling is unchanged and correct. Requests held only by dropped steps are
  correctly ignored.
- Same id after an undo: a new commit clears the redo history and its records, so an old result can't fill the new
  mask.
- Builds without sam and wasm: Waiting is an empty enum, and clippy is clean without sam. See wasm below.
- No render, process or cache version is touched.
- Hygiene: no CRLF, no scratch files, no other vendors' names. The What's New entry is in docs/whats-new.md, as on
  main.

## Checks
Ran, on 2cba846ee unmodified:
- cargo fmt --all --check: clean
- cargo clippy -p lightcraft-engine --all-targets -D warnings, with and without --features sam: clean
- cargo test -p lightcraft-engine --features sam --lib at RUST_TEST_THREADS=2: 4184 passed, 0 failed, 12 ignored
- cargo xtask wasm: passes (13 lightcraft-ui-egui warnings on the wasm target, in files this change does not touch)
Ran, with my scratch tests added (not committed): the three tests above fail on the branch. Test 1 passes on main
47d9fef1b. Tests 2 and 3 were not run on main; on main, the fill was a step of its own, so test 2 is a regression and
test 3 is the same on main.
Not run: the author's two tests with the fix reverted (I took the report's word for it), engine lib tests without
sam, ui-egui tests, mcp and cli end-to-end tests, the app itself, Windows and macOS.

## Test code (append to the tests module of crates/engine/src/segment.rs)
        // ---- review of #6866 (scratch, not committed)
        #[cfg(feature = "sam")]
        fn review_send(s: &mut Session, id: PhotoId, mask: u32, comp: usize, request: u64, result: Result<Option<SegMask>, String>) -> Polled {
            let tag = Tag::Subject { photo: id, mask, comp, point: Point::new(0.5, 0.5), request };
            s.segmenter.results.0.send(worker::Outcome { tag, result, superseded: false, notice: None }).unwrap();
            s.segment_poll()
        }
    
        #[cfg(feature = "sam")]
        fn review_filled_or_waited(s: &Session, id: PhotoId) -> bool {
            let d = s.develop_of(id).unwrap();
            let filled = d.masks.iter().all(|m| m.components.iter().all(|c| !matches!(c.shape, MaskShape::Object { seg: None, .. })));
            filled || !s.segmenter.subjects.is_empty()
        }
    
        /// A slider drag on the photo while its Subject is found: undoing the drag.
        #[cfg(feature = "sam")]
        #[test]
        fn review_fill_during_a_drag_survives_undo_of_the_drag() {
            let (mut s, id) = waiting_subject_mask(41);
            s.begin_interaction("Exposure").unwrap();
            let mut d = (*s.develop_of(id).unwrap()).clone();
            d.light.exposure = 1.0;
            s.set_develop(id, d, "Exposure").unwrap();
            assert!(review_send(&mut s, id, 9, 0, 41, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed);
            s.end_interaction().unwrap();
            s.undo_step().unwrap();
            assert!(!s.develop_of(id).unwrap().masks.is_empty());
            assert!(review_filled_or_waited(&s, id), "undoing the drag brings back a mask nothing fills: {:?}", s.develop_of(id).unwrap().masks[0].components[0].shape);
        }
    
        /// Two waiting components on photo A, an edit of photo B, the first one fails, undo B's edit.
        #[cfg(feature = "sam")]
        #[test]
        fn review_undo_on_another_photo_keeps_a_moved_request() {
            use lightcraft_develop::{MaskComponent, MaskOp};
            let (mut s, id) = waiting_subject_mask(51);
            let mut d = (*s.develop_of(id).unwrap()).clone();
            let waiting = MaskShape::Object { hint: vec![], exclude: vec![], seg: None, detail: vec![], edge: 0.0 };
            d.masks[0].components.push(MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting });
            s.set_develop(id, d, "Add to Mask").unwrap();
            s.segmenter.subjects.insert((id, 9, 1), SubjectFill { request: 52, invert: Some(true) });
            let other = s.catalog.photos().map(|p| p.id).find(|p| *p != id).unwrap();
            let mut d2 = (*s.develop_of(other).unwrap()).clone();
            d2.light.exposure = 1.0;
            s.set_develop(other, d2, "Exposure").unwrap();
            assert!(review_send(&mut s, id, 9, 0, 51, Err("boom".into())).changed);
            assert_eq!(s.develop_of(id).unwrap().masks[0].components.len(), 1);
            s.undo_step().unwrap();
            assert!(review_send(&mut s, id, 9, 1, 52, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed, "the moved request still fills A");
            assert!(review_filled_or_waited(&s, id));
        }
    
        /// History panel: after undoing an edit made while the mask waited, the History step the photo is at
        /// holds the settings it shows.
        #[cfg(feature = "sam")]
        #[test]
        fn review_history_step_matches_settings_after_undo() {
            let (mut s, id) = waiting_subject_mask(61);
            let mut d = (*s.develop_of(id).unwrap()).clone();
            d.masks[0].adjust.exposure = 1.0;
            s.set_develop(id, d, "Mask Exposure").unwrap();
            assert!(review_send(&mut s, id, 9, 0, 61, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed);
            s.undo_step().unwrap();
            let p = s.catalog.photo(id).unwrap();
            let at = p.history_index().unwrap();
            let labels: Vec<_> = p.history.iter().map(|h| h.label.clone()).collect();
            assert_eq!(*p.history[at].settings, *p.develop, "History is at {at} of {labels:?}");
        }

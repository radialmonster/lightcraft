# PR #7005, round c2

Branch claude/7005-c2, head 0d13847b2 (one commit on claude/7005-c1 23dc7b624, which is one commit on the PR head 502984937). Base sha 23dc7b624. Not rebased, main not merged.

## c1 checked
- Auto Sync receivers (PRRT_kwDOU1ac_M7JE1t1): settled by c1. The mark names one photo (UndoEntry::masks_in_place: Option<PhotoId>); a step that Auto Sync carried to B is not in place for B, and the panel asks about the target's own photo. Covered by a_mask_edit_auto_synced_to_another_photo_replaces_its_masks.
- mask.applyEffect (PRRT_kwDOU1ac_M7JE1t6): settled by c1 for the engine (both branches record provenance; a_mask_effect_edits_the_masks_in_place). The thread also asks for a mixed interaction in the headless test: added here (range edit + effect in one drag, Undo and Redo keep the eyedropper).
- No other fault found in c1. merge_undo keeps a mark when every folded step names the same photo; no caller folds mask steps today (import, sync, library, duplicate, catalog import), so not changed: see follow-ups.

## Root causes (the two remaining threads)
1. Recreation inside one interaction (PRRT_kwDOU1ac_M7JE1ty). The interaction's mark only asked "was every preview a mask edit of this photo". A drag can delete a mask and add another, which takes the same id (or delete a component and add one at the same index); at the step's ends that looks like an edit of the one mask, so Undo kept the eyedropper on the restored range.
2. Replay over a preview (PRRT_kwDOU1ac_M7JE1t4). Redo does not end an open drag; it applies the step over the drag's preview, and its inverse captures that preview. Redo copied the mark to the inverse whatever it captured, so the following Undo put the preview back as an "in place" edit.

## What changed (crates/engine/src/lib.rs only, plus tests)
One rule, checked against the real ends of each edit or replay, no new flags:
- In a drag, an edit keeps the mark only if it leaves the masks' layout (mask ids and each mask's component count, `mask_layout`) as shown, or is the drag's first layout change (the layout shown is still the drag's start, `Interaction::base`). A second change (delete then add) clears it. A drag that adds one component, as the gradient tools do, stays in place, as before.
- Undo and Redo keep a step's mark for the opposite step only while its photo shows what the last commit left (`replayed_masks_in_place`): if an open drag on that photo shows a preview other than its base, the mark is dropped.

## Tests (RUST_TEST_THREADS=2)
- engine tests::mask_effects::a_mask_made_anew_in_a_drag_is_no_edit_in_place: one added component in a drag stays in place; delete mask + add colorRange (same id) and delete component + add component in a drag are not.
- engine tests::mask_effects::a_redo_over_a_preview_is_no_edit_in_place: Redo over what Undo left keeps the mark; Redo over a drag's preview (mask deleted and made anew) does not.
- ui-egui tests::masking::a_color_range_made_anew_in_a_drag_is_not_the_one_undo_brings_back: Pick on a range made anew in a drag, Undo puts the eyedropper down; a drag of a range edit and a mask effect keeps it through Undo and Redo.
Revert check: with lib.rs back at c1, both engine tests fail (the delete+add assertion and "the undo would bring the preview back"); with the fix both pass.

## Checks
Ran: cargo fmt --all --check (clean); cargo test -p lightcraft-engine --lib (4172 passed, 0 failed, 12 ignored).
cargo test -p lightcraft-ui-egui --lib filtered to tests::masking, red_eye, undo: 295 passed, 0 failed, 2 ignored (includes the new headless test and the PR's an_undo_is_told_a_mask_edit_by_what_made_it_not_by_its_label). The headless test was not run with the fix reverted (no time for a second ui-egui build); the engine tests carry the revert check.
Not run: clippy -D warnings --all-targets (no time for a clippy build of engine and ui-egui in this container), cargo xtask ci, the full ui-egui suite (runs out of memory here), engine integration tests, wasm check (shared code changed only in engine lib.rs; no new dependencies or platform code).

## Follow-ups
- crates/engine/src/lib.rs merge_undo (masks_in_place of folded steps, around the `let masks_in_place = folded.first()` line): folding a delete-mask step and an add-mask step of the same photo would keep the mark. No caller folds mask steps today; if one does, apply the same layout rule.
- From c1, still open: crates/ui-egui/src/panels/masking.rs edits_masks_in_place treats any direct mask.* command as in place for every photo.

## Replies (one per thread)
- PRRT_kwDOU1ac_M7JERsm (CodeRabbit, Auto Sync batch): Fixed earlier in this round: the step records which photo's masks it edited in place, and the panel asks about the target's own photo, so Auto Sync's replacement of another photo's masks goes through the told-apart check.
- PRRT_kwDOU1ac_M7JERsn (CodeRabbit, mask-only producers): Fixed: both mask.applyEffect branches, the failed waiting-component removal, both Find Subject fills and the AI Mask Detail fill record mask provenance, so their previews keep a drag's in-place mark.
- PRRT_kwDOU1ac_M7JE1ty (recreation under the same id): Fixed. A drag keeps the in-place mark through at most one added or deleted mask or component; a second (delete then add) clears it. Engine and headless tests cover a mask and a component made anew in one drag.
- PRRT_kwDOU1ac_M7JE1t1 (Auto Sync receivers): Fixed: the mark names the photo whose masks were edited in place; a receiver whose masks Auto Sync replaced is not that photo, so Undo there goes through the told-apart check.
- PRRT_kwDOU1ac_M7JE1t4 (redo over a preview): Fixed. Undo and Redo keep the mark only while the photo shows what the last commit left; a replay that puts a drag's preview aside drops it. Engine test covers Redo over a preview with a mask made anew.
- PRRT_kwDOU1ac_M7JE1t6 (mask.applyEffect): Fixed: both effect branches record mask provenance, and the headless test now covers a drag that edits the armed range and applies an effect; Undo and Redo keep the eyedropper on it.

## PR body change
Add after c1's paragraph: "A drag keeps the mark through at most one mask or component added or deleted, since a second can put another in the place of one under the same id. Undo and Redo keep it only while the photo shows what the last commit left, not a drag's preview that the replay puts aside." Title unchanged.

## Draft commit/PR title
#6954: a mask made anew in a drag, or a redo over a preview, is no edit in place

# PR #7005, round c1

Branch claude/7005-c1, head 23dc7b624669a78d9ace58c264649971cb79df7a: the PR head 502984937 plus one commit. Not rebased, main not merged.

## Thread PRRT_kwDOU1ac_M7JERsm (crates/engine/src/lib.rs:1552): real, fixed
Root cause: the in-place mark was one bool for the whole undo step, but Auto Sync's ops in the same step put the active photo's masks in place of the other selected photos'. Now `Session::editing_masks` and `UndoEntry::masks_in_place` hold the photo whose masks were edited in place (`Option<PhotoId>`); `UndoEntry::edits_masks_in_place(photo)` asks about one photo, and the Masking panel passes the target's photo. Folded steps keep it only when all name the same photo; a drag's end names the drag's photo. New helper `Session::editing_masks_of(id, f)` (set_develop_of_masks uses it).
Reply: Fixed. A step now records which photo's masks it edited in place, not a flag for the whole batch, and the panel asks about the target's own photo. Auto Sync's replacement of another photo's masks no longer counts as in place, so Undo there goes through the told-apart check again.

## Thread PRRT_kwDOU1ac_M7JERsn (crates/ui-egui/src/panels/masking.rs:2396): real, fixed
mask.applyEffect now uses set_develop_of_masks for the single-photo branch and editing_masks_of(active) around the batch commit (other photos' masks are not marked; the effect changes only adjustments there, so the panel's told-apart check keeps such a target anyway). Failed waiting-component removal, both Find Subject branches and AI Mask Detail use set_develop_of_masks. This also covers nit 1 of claude/report-6954-review.
Reply: Fixed. Both mask.applyEffect branches and the failed waiting-component removal, both Find Subject fills and the AI Mask Detail fill now record mask provenance, so their previews keep a drag's in-place mark. A test covers an effect applied during a mask-edit drag.

## Tests (crates/engine/src/tests/mask_effects.rs)
- a_mask_edit_auto_synced_to_another_photo_replaces_its_masks: mask.add with Auto Sync on two photos; the step is in place for the active photo, not the other.
- a_mask_effect_edits_the_masks_in_place: an effect inside an "Edit Mask" drag of mask.adjust keeps the step in place; the effect with photos "selected" is in place for the active photo only.
Revert check: with the per-photo check made whole-step again and mask_effects.rs back at the PR head, both tests fail. The segment.rs fills need the SAM model and have no test; each is a one-word change from set_develop to set_develop_of_masks.

## Checks (RUST_TEST_THREADS=2)
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib -D warnings (clean); cargo test -p lightcraft-engine --lib (4170 passed, 12 ignored); cargo test -p lightcraft-ui-egui --lib filtered to tests::masking, red_eye, undo, history (341 passed, 2 ignored; includes the PR's test and the updated Debug string).
Not run: cargo xtask ci, clippy --all-targets, the full ui-egui suite, engine integration tests, sam-feature tests, wasm.

## Whole-diff look
The other set_develop calls near masks (spots, red eye, point colour) do not touch masks; nothing else changed.

## Follow-up (on main before the PR, not changed)
crates/ui-egui/src/panels/masking.rs edits_masks_in_place: a direct mask.* command counts as in place for any target photo, so with Auto Sync a mask command on the active photo that replaces another photo's masks would skip the told-apart check for a target kept on that other photo. Unverified whether a target can stay on a non-active photo while its eyedropper is armed.

## PR title/body
Body: add one paragraph after the description of the mark:
"The mark names the photo whose masks the step edited in place: masks Auto Sync carried to other selected photos in the same step replace theirs and do not count. mask.applyEffect and the Find Subject, AI Mask Detail and failed-selection fills record it too." Title unchanged.

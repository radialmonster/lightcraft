# 7005-d1 report

Branch claude/7005-d1, head 04080c05e6341c63c5bca28a7da639b7a26b4d24 = PR head de5eaf4fbcfebe021e9cbddb128c68419e602a92 plus one commit. Not rebased.

## What changed per finding

1. Maintainer P2 / bot 1 (Color Range turned into another shape and back in one drag still counted as in place). Valid. crates/engine/src/lib.rs: new `color_range_kind_changed(a, b)` (pairs masks by id, components index by index, true if exactly one side of a pair is a Color Range). The preview branch of `set_develop_with` now also requires `!color_range_kind_changed(&shown_now, &settings)` for `in_place`. Since `i.masks_in_place &=` is sticky, the drag loses its mark at the first step that changes the kind, so the result is the same when the end looks like the start. Changes within one kind (samples, Refine) and fills keep the mark.
   Tests: engine `tests::mask_effects::a_color_range_turned_into_another_shape_and_back_is_no_edit_in_place` (a drag labelled "Drag": a samples-only change stays marked; Color Range -> linear -> Color Range with other samples is not marked). Headless test `tests::masking::a_color_range_turned_into_another_shape_and_back_in_a_drag_is_not_the_one_undo_brings_back` runs the maintainer's sequence with the label "Drag": mask.update to linear, mask.update to a Color Range with other samples, end, Pick on the new range, Undo. Asserts the old range is back and the eyedropper is put down.
2. Bot 2 (Redo during a drag that touches no mask drops the mark). Valid. `replayed_masks_in_place` now compares only the masks with the drag's base, as suggested. The existing `a_redo_over_a_preview_is_no_edit_in_place` still passes: that preview holds a mask made again, so its masks differ.
   Test: engine `tests::mask_effects::a_redo_over_a_preview_that_touches_no_mask_keeps_the_mark` (sample, sample, undo, start an Exposure drag with develop.set light.exposure, redo: the redone step is marked).

## Checks
- With the fix: cargo test -p lightcraft-engine --lib mask_effects passed (29). cargo test -p lightcraft-ui-egui --lib -- color_range undo_is_told passed (22, including the new test and the existing PR #7005 / #6954 tests). RUST_TEST_THREADS=2.
- Fix reverted (crates/engine/src/lib.rs back to the PR head): all three new tests FAIL (the two engine tests at mask_effects.rs:643 and :659, the headless test at masking.rs:3802). The fix was then restored.
- cargo fmt --check on engine and ui-egui: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -D warnings: the only errors are the 20 known drop_non_drop errors in ui-egui test files (widgets/tests_text_button.rs, widgets/icon_button_tests.rs, date_picker/interaction_tests.rs, history_sdk_action_tests.rs, point_color_controls_tests.rs). None is in the files this change touches.
- Not run: wasm check (the wasm32 target isn't installed here; the engine change is plain Rust with no platform code), the full engine and ui-egui suites, cargo xtask ci.

## Thread replies
PRRT_kwDOU1ac_M7JIoRK: Fixed: a preview that turns a component into or out of a Color Range now clears the drag's in-place mark (`color_range_kind_changed` in set_develop_with), so Color Range, linear, Color Range ends up unmarked. Covered by an engine test and a headless test of this sequence with the label "Drag", where Undo puts the eyedropper down.
PRRT_kwDOU1ac_M7JIoRM: Taken as suggested: the replay compares only the masks with the drag's start, so Redo over an Exposure preview keeps the mark. A new engine test covers that, and the existing redo-over-a-new-mask test still gets no mark.
REVIEW: The compound shape replacement now breaks continuity: a change into or out of Color Range during one interaction clears the in-place mark, also when the end looks like the start. The headless test runs your sequence (to a radial-like linear shape, back to a Color Range with other samples, Pick, Undo) and expects the eyedropper to be put down. The merge_undo fold thread is a separate route and is unchanged here.

## Follow-ups
- The open merge_undo thread (two committed steps folded together) is untouched, as the maintainer noted it is a separate public-API route.
- `color_range_kind_changed` pairs components by index only within a mask. A single preview that both adds or deletes a component and changes another component's kind in the same mask could be paired wrongly. No command does both in one step today.

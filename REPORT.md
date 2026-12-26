# 7005-d5

Branch claude/7005-d5, head f205da4f2 = PR #7005 head 04080c05e plus one commit. No merge of main (base for review: main 2c204b43).

## What changed

PRRT_kwDOU1ac_M7JLJ0D (valid). `color_range_kind_changed` (crates/engine/src/lib.rs) zipped components by index, so deleting or duplicating the shape before a Color Range compared the range with its neighbour and dropped the in-place mark. New `changed_components` puts aside the unchanged components at both ends of the mask; the kind check then needs the shorter remainder's kinds to appear, in order, in the longer one's. A pure insertion, deletion or duplication leaves one side empty (no kind change); with equal counts it is the old positional comparison, so a Color Range turned into a Linear at the same component is still rejected.

PRRT_kwDOU1ac_M7JLJ0H (valid). New `Interaction::masks_replaced`, false at `begin_interaction`, set by any preview (mask command or not) that takes a Color Range away: a kind change (aligned as above) or fewer ranges in a mask afterwards (component or mask deleted). `replayed_masks_in_place` keeps the mark during a drag only if `!masks_replaced` and the masks equal the drag's base. Same mistake looked for in the rest of the PR: the deleted-then-made-again route (delete the range, add a Color Range component, set its samples back) had the same hole and is covered by the same flag. An Exposure preview sets nothing, so its redo keeps the mark. The panel (masking.rs `moved_to`) already aligns by its own rule; nothing else in the PR compares components by index.

## Tests (crates/engine/src/tests/mask_effects.rs)

- a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place: [Linear, Color Range] with the Linear duplicated; then deleted plus the range's samples edited; then deleted alone. All in place. Fails without the fix (duplicate assertion; with that assertion skipped, also the delete-then-edit one).
- a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark: committed sample change undone, then a drag that (1) previews Exposure only: redo keeps the mark; (2) turns the range into a Linear and back to its exact shape: redo loses it; (3) deletes the range, adds a Color Range and sets its exact shape: redo loses it. Asserts the masks equal the drag's start before each redo. Fails without the fix (case 2); with only the deletion part of the flag removed, case 3 fails.

## Checks

Run: cargo test -p lightcraft-engine --lib (filters mask_effects, masks_in_place, in_place: 41 passed, RUST_TEST_THREADS=2); the two new tests reverted as above (failed); cargo fmt --check; cargo clippy -p lightcraft-engine --lib --tests -D warnings (clean); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok).
Also run: cargo test -p lightcraft-ui-egui --lib with filters tests::masking and color_range: 174 passed, 1 ignored.
Not run: full engine suite, full ui-egui suite, cargo xtask ci.

## Replies

PRRT_kwDOU1ac_M7JLJ0D: Fixed: the kind check now sets aside the components a deletion, insertion or duplication left unchanged at both ends and compares the survivors in order, so deleting or duplicating the shape before a Color Range stays one edit in place, while a Color Range turned into a Linear at the same component is still rejected; covered by a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place.
PRRT_kwDOU1ac_M7JLJ0H: Fixed: the interaction now remembers (masks_replaced) that a preview took a Color Range away, by a change of shape or a deletion, and an undo or redo during the rest of that drag loses the mark even after an exact restore; an Exposure-only preview still keeps it. Covered by a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark.
REVIEW: Both new findings are fixed in one commit with a test each that fails without it; the deleted-and-made-again route had the same gap and is closed by the same flag.

## PR body: sentences to add

Add: "Components are compared by kind only after setting aside those a deletion, insertion or duplication left unchanged, so deleting or duplicating the shape before a Color Range is still an edit in place."
Add: "Once a preview in a drag turns a Color Range into another shape or deletes it, an undo or redo in the rest of that drag no longer keeps the in-place mark, even if the masks are put back exactly; a drag of other settings, such as Exposure, still keeps it."

## Follow-ups

A deliberate trade-off, not a bug: a drag that duplicates a Color Range and then deletes the copy also counts as taking a range away (crates/engine/src/lib.rs color_range_replaced), so a redo during the rest of that drag loses the mark and Pick has to be armed again. No other follow-ups.

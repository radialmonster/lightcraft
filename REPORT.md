# 7005-d6

Branch claude/7005-d6, head 0fdbf5435cff295434abed239f6bc940fbd19b4a = claude/7005-d5 (f205da4f2) plus one commit. No merge of main (base for review: main 2c204b43b).

## Root cause (finding 1 of review-7005-d5)

`Interaction::masks_replaced` describes the drag's base (the masks a preview took a Color Range away from), but the base could move without it: `follow_edit_in_interaction` and `remember_committed_develop` set `superseded` (the new base) directly and left the flag. After a Redo in the drag the masks shown are what that Redo committed, yet the flag still said they hold another range, so a second Redo in the same drag lost the in-place mark, and so did the Undo of that step after the drag.

## What changed (crates/engine/src/lib.rs)

- New `Interaction::rebase(settings, edited)`: the one place the base moves. It sets `superseded` and clears `masks_replaced` together. Both writers (`follow_edit_in_interaction` after a commit or a redo; `remember_committed_develop` after an undo/redo replay, a system op, or what a partly applied step left) call it.
- `superseded` and `masks_replaced` are now private fields (no other crate or module used them), so nothing else can move the base without the flag.
- `changed_components` removed. The kind check is a subsequence test on kinds (the shorter side's kinds in the longer's, in order); setting aside equal components at either end cannot change its answer (if a common head H or tail T is matched on both sides, `H+x+T` embeds in `H+y+T` exactly when `x` embeds in `y`, because the greedy match of H ends inside H and the last |T| elements of the shorter side must land in T or after `y`), and with equal lengths it is the positional comparison either way. So both strips were dead weight, not only the tail one; all mask_effects tests, including a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place, still pass without it.

## Neighbour list

- Writers of the drag's base: follow_edit_in_interaction (commit_op: any commit of the dragged photo during the drag, a mask.applyEffect batch or Auto Sync recipient included; redo) - changed. remember_committed_develop (apply_with_files: undo and redo replays; apply_system: journal-only ops such as the as-shot white of a decode; the partly applied remainder) - changed. begin_interaction (superseded None, flag false) - covered, unchanged.
- Readers: replayed_masks_in_place (undo, redo) - covered by the new test. base() in set_develop_with's one_step layout check - not affected, because it only reads the base. end_interaction and cancel (take superseded) - not affected, read only.
- Undo during a drag: edit.undo ends the drag first, so the flag is never read on an undo inside a drag; the later Undo after the drag is covered by the test (it reads the mark the second Redo's step carries).
- A committed edit during the drag discards the redo stack, so only a step without an undo entry (apply_system) can be followed by a redo in the same drag; that route is tested. A committed edit through commit_op has no later redo or undo in the drag to observe the flag; it goes through the same rebase.
- color_range_kind_changed callers: the preview's in_place check and color_range_replaced - covered by the existing mask_effects tests, result unchanged (proof above).
- Panel (masking.rs edits_masks_in_place / moved_to), CLI, control channel, MCP, web: they read UndoEntry::edits_masks_in_place only - not affected, the mark is computed in the engine. GPU, caches, files on disk: not affected, the undo stack and the interaction are in memory only.

## Tests (crates/engine/src/tests/mask_effects.rs)

an_edit_committed_in_the_drag_ends_what_a_replaced_range_says: three sample changes on a Color Range; a drag turns the range into a Linear and back to its exact shape.
- With two steps undone: Redo, Redo again in the same drag, end the drag (it leaves no step of its own), Undo. Marks: first Redo lost (a preview it puts aside remade the range), second Redo kept, the step the Undo puts on the redo stack kept.
- With one step undone: an edit committed without an undo step (apply_system SetDevelop, Exposure +0.5) during the drag, then Redo, end, Undo: both kept.
Without the fix (rebase not clearing the flag): fails, [false, false, false]. Half-right version tried: the flag cleared only on the commit/redo path (follow_edit_in_interaction) and not in remember_committed_develop: fails on the committed-edit case, [false, false]. The other half-right version (cleared only in remember_committed_develop) passes, because a redo goes through both writers and a commit_op commit cannot be followed by a redo in the drag; the one-place setter makes that split impossible anyway.

## Regression pass over the whole PR against main (where Pick stays armed or goes down differently)

On main the panel kept Pick armed over an undo/redo by the step's label (a list of nine labels). Inputs whose result now differs:
1. A step whose label is in the list but was not made by a mask command (develop.merge or a preset naming "Color Range", a History step): main kept Pick armed, now it goes down unless the range is told apart by content. Intended (#6954).
2. Mask-command steps whose labels were not in the list (Add/Delete Mask, Add Component, Move Up/Down, Apply Effect, Subject / Find Subject / AI Mask Detail fills): main put Pick down when the target's component changed; now in place, so Pick follows. Intended (commits 23dc7b624, c53100339).
3. A drag labelled "Edit Mask": main always in place. Now in place only if every preview was a mask edit, at most one added or deleted something, and no component turned into or out of a Color Range. Intended (0d13847b2, 04080c05e).
4. Auto Sync recipients of a mask step: main in place by label on every photo; now only the edited photo. Intended.
5. Undo/redo inside a drag whose preview changed the masks, or replaced a range: main kept by label; now lost. Intended (04080c05e, f205da4f2).
6. This commit: a Redo after the base moved in the drag (a second Redo, or an edit committed without an undo step) now keeps the mark again, as main did; only the flag's stale state is dropped.
7. Two mask steps merged into one (merge_undo): marked only if all were mask steps of the same photo; main used the merged label. Intended.
8. develop.cancelInteraction: unchanged (always in place, as on main; see follow-up).
Nothing found that the PR does not intend.

## Checks

Run: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib with filters mask_effects (32 passed), masks_in_place (1), in_place (15), undo (154); the new test with the fix removed and with the half-right fix (both fail, as above); RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib with filters tests::masking (174 passed, 1 ignored) and color_range (21 passed); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok).
Not run: full engine and ui-egui suites, clippy of lightcraft-ui-egui (unchanged by this commit), cargo xtask ci.

## Follow-ups

- (from review-7005-d5, out of scope) develop.cancelInteraction always counts as in place in the panel (crates/ui-egui/src/panels/masking.rs:2394, same on main): with Pick armed through the control channel on a range a drag made anew, cancelling brings back the start's range at that index and Pick stays armed on it.

## Replies

PRRT_kwDOU1ac_M7JLJ0D: Fixed: the kind check compares the components that survive an insertion, deletion or duplication in order, so deleting or duplicating the shape before a Color Range stays one edit in place, while a Color Range turned into a Linear at the same component is still rejected; covered by a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place.
PRRT_kwDOU1ac_M7JLJ0H: Fixed: the interaction remembers that a preview took a Color Range away, by a change of shape or a deletion, and an undo or redo in that drag loses the mark even after an exact restore, until an edit committed in the drag (a Redo included) moves the drag's base, which clears it; an Exposure-only preview keeps the mark. Covered by a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark and an_edit_committed_in_the_drag_ends_what_a_replaced_range_says.
REVIEW: The replaced-range flag now moves with the drag's base in one place, so a second Redo in the same drag and the later Undo keep the mark; the head-and-tail strip of the kind check turned out to change nothing and is gone.

## PR body: sentences

Keep: "Components are compared by kind only after setting aside those a deletion, insertion or duplication left unchanged, so deleting or duplicating the shape before a Color Range is still an edit in place." Reword to: "Components are compared by kind in order, so a deletion, insertion or duplication of the shape before a Color Range is still an edit in place, while a Color Range turned into another shape is not."
Add: "Once a preview in a drag turns a Color Range into another shape or deletes it, an undo or redo in the rest of that drag no longer keeps the in-place mark, even if the masks are put back exactly, until an edit committed in the drag (a Redo included) becomes the drag's new starting point; a drag of other settings, such as Exposure, still keeps it."

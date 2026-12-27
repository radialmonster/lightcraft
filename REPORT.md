Reviewed: 0fdbf5435cff295434abed239f6bc940fbd19b4a
Verdict: NOT CLEAN

Review of PR #7005 (fix/issue-6954) as a whole at claude/7005-d6, against merge base 2c204b43b (upstream main).

Neighbour list (mine, made before reading the author's report)
- Writers of UndoEntry.masks_in_place: commit_op (lib.rs:1618, from editing_masks), merge_undo (fold, lib.rs:2000), undo_step (lib.rs:2279), redo_checked_step (lib.rs:2423), the retry-inverse entry (lib.rs:2349).
- Writers of editing_masks: set_develop_of_masks / editing_masks_of (masks_edit at cmd/masks.rs:267, mask_effects apply_effect single and batch, segment.rs Subject / Object Mask / Find Subject / AI Mask Detail fills), end_interaction (lib.rs:3342).
- Interaction state: masks_in_place and masks_replaced set by every preview in set_develop_with (lib.rs:2772-2778), whatever command made it: mask commands, develop.set, develop.merge, presets and pastes applied as previews over the control channel or MCP.
- Writers of the drag's base: follow_edit_in_interaction (commit_op, redo), remember_committed_develop (undo/redo replay, apply_system, partly applied remainder), begin_interaction.
- Readers: replayed_masks_in_place (undo, redo); the panel's color_range_target_after / edits_masks_in_place (masking.rs:2372-2401) through app.rs after every command; develop.cancelInteraction (panel treats it as in place, same as main).
- Not affected: catalog and sidecars (the mark is never stored; persist.rs and filesystem_history.rs only add the new field to literals), GPU/CPU, caches, web (wasm check is engine-only, the field is in-memory), Auto Sync recipients (only the edited photo is marked).
The author's list matches mine except that it does not consider previews made by non-mask commands (develop.merge, presets, paste) as a way to replace a range; see finding 1.

Maintainer notes written on an older head
- PRRT_kwDOU1ac_M7JQZHv (P2, Redo keeps Pick armed on a recreated range): settled for its exact scenario. A preview that turns the range into a Linear sets masks_replaced (lib.rs:2778), and replayed_masks_in_place (lib.rs:2468-2470) then drops the mark, so the redo entry is not in place and the panel (masking.rs:2373) needs the range told apart by content, which B is not. Covered by a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark (exact A recreated, Redo inside the drag). But the same fault is still reachable when the range is swapped by a preview that is not a mask command: finding 1.
  Truthful reply: "Fixed for a range turned into another shape or deleted in the drag: the redo loses the in-place mark even after an exact restore (lib.rs:2778, 2468). A range swapped for another one by a develop.merge preview and then restored still keeps the mark; that is being fixed."
- PRRT_kwDOU1ac_M7JQZHw (P3, a deletion before a range on mask A disarms Pick on mask B): settled. color_range_kind_changed (lib.rs:608-618) now compares the shorter side's kinds as an ordered subsequence of the longer's, so [Linear, ColorRange] -> [ColorRange] is no kind change. Probe run on this head: drag deletes component 0 of mask 1 ([Linear, ColorRange]) and changes the samples of the Color Range of mask 2; step mark true, and after Undo the redo entry's mark true. The PR has no committed test with the range on another mask, as the maintainer asked; the same-mask case is in a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place. Nit 1.
  Truthful reply: "Fixed: surviving components are compared in order across the one insertion or deletion (lib.rs:608), so the deletion on mask A no longer takes the mark from the change on mask B; checked with that exact sequence."

Findings

1. Medium. Replacement is detected only by a change of kind or fewer ranges, so Hv is still reachable through a develop.merge preview. lib.rs:2778 (color_range_replaced, lib.rs:623).
Scenario (probe run on this head, interaction verified still open at the Redo): a committed sample change of a Color Range A -> B, Undo. develop.beginInteraction; develop.merge {"settings": {"masks": [...]}} with the range's samples changed to C (another range under the same id and index); develop.merge with the start's masks exactly (A again); arm Pick on it; edit.redo. Result: the redo entry's mark is kept (true), so the panel takes the in-place path (masking.rs:2372-2373) and Pick follows to B; the next canvas click samples into B, not into the range the user armed. ColorRange -> ColorRange by a non-mask command changes no kind and no count, so masks_replaced stays false and masks == base by value. Issue #6954 itself is about develop.merge, and the panel's own doc (masking.rs:2387-2389) says a paste, preset or History step can put other masks under the same ids.
Root-cause fix: the interaction must remember any preview that changed the masks without being a mask edit in place, not only a kind change: in the preview block, masks_replaced |= color_range_replaced(..) || (self.editing_masks != Some(id) && shown_now.masks != settings.masks). Tried locally: the probe's mark becomes false and all mask_effects, in_place and undo filtered tests still pass (196). Add a headless test with the merge swap.

2. Low. remember_committed_develop clears masks_replaced through rebase (lib.rs:585-588, 1631-1636) also for apply_system, whose SetDevelop would be built from the catalog's current develop, which during a drag is the preview (holding the remade range). The base then freezes the preview, the flag is cleared, and a following Redo keeps the mark over a range the drag remade: Hv again. The new test asserts exactly this as intended: an_edit_committed_in_the_drag_ends_what_a_replaced_range_says, mask_effects.rs:760-768 ([true, true]), and its comment says this is "the as-shot white of a decode". That is not so: the decode applies Op::SetAsShotWb (media/session.rs:993), which sets_develop (lib.rs:636) does not count, so it never rebases (probe: mark false). No production apply_system op today is a SetDevelop, so nothing reaches this now, but the test locks in the wrong answer for the first one that does. Fix: clear the flag only where the base's masks come from history (an undo/redo replay or a commit_op), not in apply_system; or keep it there when the new base's masks equal the preview's. Change the committed case's expectation to [false, ...] or drop it, and fix the comment.

Root cause
The fault: the panel's Pick target follows a component across an undo/redo only if the step "edits the masks in place", and the engine answers that for a step replayed inside a drag by comparing the shown masks with the drag's base by value. Equal values do not mean the same range. The newest commit (0fdbf54) moves the base and the flag together in one setter, which is the right shape and removes the stale-flag fault for a Redo (checked: with the clear removed the new test fails with [false, false, false]). But masks_replaced is still a symptom-level detector: it recognises a replacement only by its form (a Color Range turning into another kind, or a mask holding fewer ranges), so a replacement of another form (develop.merge swapping the range, finding 1) passes, and the rebase clears it also when the base is taken from the preview itself (finding 2). The cause is fixed at that place when every preview that changes the masks other than as an in-place mask edit marks the drag as replaced, and only a base taken from history clears it.

Regression pass (whole diff vs main; inputs whose result differs)
1. A step labelled like a mask edit but made by develop.merge, a preset or History: main kept Pick by label; now not in place, Pick stays only if told apart by content. Intended (#6954).
2. Mask-command steps with labels not in main's list (Add/Delete Mask, Add Component, Reorder Masks, Toggle Mask Section, Mask Point Color, Mask Adjustment, Rename/Invert/Toggle Mask, Brush, Refine Edges, Apply Effect, Subject / Find Subject / AI Mask Detail fills): main put Pick down when components changed; now in place. Intended.
3. "Edit Mask" drags: main always in place; now only if every preview was a mask edit of that photo, at most one add/delete, and no kind change. Intended. Just inside the limit: one deletion, or one duplication, before a range keeps the mark (tested); just outside: two layout steps, or a delete then add, loses it (tested).
4. Auto Sync recipients: main in place by label on every photo, now only the edited photo. Intended.
5. Undo/redo during a drag whose preview changed masks or replaced a range: main kept by label; now lost. Intended; but see findings 1 and 2 for forms still kept.
6. A Redo after the base moved in the drag (second Redo): kept, as main. Intended.
7. merge_undo: marked only if every folded step was a mask step of the same photo. Intended.
8. develop.cancelInteraction and direct mask.* commands: unchanged (panel decides by id, masking.rs:2394).
9. Mask commands that use set_develop, not set_develop_of_masks: none found (retouch spots, red eye, point colour are not masks). Nothing else differs.

Nits
1. No committed test for PRRT_kwDOU1ac_M7JQZHw's exact form (range on another mask); the probe passes on this head, so it is cheap to add.
2. The author's report says the half-right version clearing only in remember_committed_develop passes the test; that means the test cannot tell the two writers apart. Fine given the single setter, but the test name says more than it proves.

Out-of-scope follow-ups
- develop.cancelInteraction counts as in place in the panel (crates/ui-egui/src/panels/masking.rs:2394, same on main): Pick armed on a range a drag made anew stays armed on the start's range after cancel.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- mask_effects in_place undo: 196 passed (with my three probe tests added locally, not pushed).
- Revert check: rebase without clearing masks_replaced: an_edit_committed_in_the_drag_ends_what_a_replaced_range_says fails ([false, false, false]).
- Probes on this head: Hv merge form (mark kept: finding 1), Hw on another mask (settled), SetAsShotWb during the drag (no rebase, mark false).
- Proposed fix for finding 1 tried locally: probe mark false, the same 196 tests pass.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- tests::masking color_range: 174 passed, 1 ignored.
Not run: full engine and ui-egui suites, clippy of lightcraft-ui-egui, wasm check, cargo xtask ci, the app itself.

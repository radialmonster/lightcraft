Reviewed: 3025035c9acfd89ecc9e19364e8924468e9b0b2d
Verdict: CLEAN

Review of PR #7005 (fix/issue-6954) as a whole at claude/7005-d7, against its merge base with upstream main 51efa7e9b. I wrote my neighbour list before reading the author's report (claude/report-7005-d7).

Neighbour list (mine)
- Writers of UndoEntry::masks_in_place: commit_op (lib.rs:1646, from editing_masks), merge_undo (lib.rs:2029), undo_step (lib.rs:2308), redo_checked_step (lib.rs:2452), the retry-inverse entry (lib.rs:2378).
- Writers of editing_masks: set_develop_of_masks / editing_masks_of (masks_edit and masks_edit_or_replace in cmd/masks.rs:258-276; mask_effects apply_effect for one photo or a batch; segment.rs fills Subject, Object Mask, Find Subject, AI Mask Detail) and end_interaction (lib.rs:3389).
- Interaction state: masks_in_place and masks_changed are set by every preview in set_develop_with (lib.rs:2817-2821), whatever command made it: mask commands, develop.set, develop.merge, presets, paste, and background fills that land on the dragged photo. The base moves only through Interaction::rebase (lib.rs:613): follow_edit_in_interaction (commit_op), remember_committed_develop (undo or redo replay and partly-applied remainder: from history; apply_system: not from history).
- Writers that do not go through preview or rebase: apply_silent SetDevelop (attach_masks in mask.objectPoint, cmd/masks.rs:~670, and segment.rs) turns masks onto the photo and keeps the same ranges. end and cancel of the interaction. AutoWb::Keep settings end the drag first (lib.rs:2744).
- Readers: replayed_masks_in_place (lib.rs:2498) is reached in practice only from Redo, because edit.undo ends the drag first (cmd/edit.rs:10). The panel's color_range_target_after / edits_masks_in_place (masking.rs:2406, 2424) runs after every command through app.rs. Nothing else reads the mark. grep finds no other reader of masks_in_place or masks_changed, and `superseded` has no reader outside lib.rs now that it is private.
- Panel producers of drags: Refine and Luminance Range sliders, Object/Prompt Edge (mask.update of the same kind, masking.rs:1496, 1572, 1625, 1671), mask.adjust sliders (1017-1044), canvas handle drags (detail/masks.rs:1746, 2009, same kind), drawing a new Linear or Radial (detail/masks.rs:1875: mask.add or mask.addComponent, then same-kind updates), Brush (mask.brushStroke). None changes a component's kind. Global Develop sliders use develop.set.
- Not affected: catalog and sidecars (the mark is in memory only; persist.rs and filesystem_history.rs just add the field to literals), caches, GPU/CPU, the web worker wire (the wasm check passes), CLI, control channel and MCP (same commands; the engine decides), Auto Sync recipients (only the edited photo is marked). merge_undo callers: import (dialogs/import/task.rs:868, 899), sync.rs:1159 and lightroom_job tests. None folds mask steps.
- Platform cfg: UndoEntry literals in every cfg are in persist.rs, filesystem_history.rs and red_eye_controls_flow_tests.rs, and all are updated. No cfg(windows), cfg(macos) or cfg(wasm32) code builds an UndoEntry or an Interaction.
The author's list matches mine. Mine adds one item: background fills that land on the dragged photo during a drag are previews, so they set the flag. That only errs on the safe side.

Open threads, checked on this head
- PRRT_kwDOU1ac_M7JQZHv (Redo keeps Pick armed on a range put back during an open drag): settled at the cause. Any preview that changes the masks sets masks_changed (lib.rs:2821). Only a base taken from history clears it (lib.rs:613-616). replayed_masks_in_place (lib.rs:2498) then drops the mark for the Redo whatever the shown masks look like. Covered with the exact sequence in both forms (shape change and merge swap), plus the Exposure-only form where Pick follows: a_redo_over_a_range_put_back_in_a_drag_puts_the_eyedropper_down. It passes here.
  Reply: "Fixed: an Undo or Redo inside a drag keeps the in-place mark only if no preview of that drag has changed the masks since its base was last taken from the history, so exact A put back after a Linear or a merge swap no longer carries Pick to B; covered by a headless test with Redo in the open drag."
- PRRT_kwDOU1ac_M7JQZHw (a deletion on mask A disarms Pick on mask B): settled. No kind comparison is left in the drag (the deleted color_range_kind_changed and is_color_range), so the deletion cannot take the mark. Committed test with the range on another mask: a_component_deleted_on_another_mask_keeps_the_eyedropper_on_its_range. It passes. I did not rerun the author's positional half-right version.
  Reply: "Fixed: the drag no longer compares component kinds at all, so deleting the Linear on mask A leaves the step in place and Pick on mask B survives Undo and Redo; covered by a headless test with the range on another mask."
- PRRT_kwDOU1ac_M7JLJ0D: settled for the same reason as Hw. The mask.update kind change, which that thread wanted rejected, is now declared by mask.update itself (cmd/masks.rs:558-565), and a_color_range_turned_into_another_shape_and_back_is_no_edit_in_place covers it. The author's reply line is true.
- PRRT_kwDOU1ac_M7JLJ0H: settled. The flag the thread asked for now exists in a more general form: it is set by any preview that changes the masks, not only by a kind change. The Exposure-only redo keeps the mark (a_redo_over_a_preview_that_touches_no_mask_keeps_the_mark). The author's reply line is true.
- The brief's question: is any path left where Pick stays armed on a range the person did not arm? I found none.
  - A Redo inside a drag is in place only when no preview changed the masks since the last base from history.
  - The drag's own step is in place only when every preview was a mask command of that photo, at most one add or delete happened, and no mask.update changed a kind. mask.sampleColor and mask.objectPoint refuse a component of another kind (cmd/masks.rs:634, 694), so no mask command other than mask.update can change a kind.
  - A commit during the drag clears the redo stack, so the flag it clears cannot be read by a later Redo.
- Is Pick put down where main keeps it in ordinary use? Plain slider drags of a mask (Refine, Luminance Range, mask.adjust, handles, Brush) are marked by who made them. Their Undo and Redo outside a drag carry the mark through the replays (undo_step and redo_checked_step see no interaction). With two masks, the untouched mask's components compare equal, so Pick stays there by content. The only difference I found is a Redo pressed while a mask drag is still held. Probe on this head: a Refine drag (mask.update of the same kind) followed by edit.redo of a sample step leaves the mark false, where main kept it by its label. Pick then stays only if the range is told apart by content. That is the harmless side the brief accepts, it needs a key press with the pointer held, and the author's regression item 6 lists it. Not a finding.

Findings
None.

Root cause
I worked the cause out before reading the author's: the panel keeps Pick on a component across an undo step only if the step "edits the masks in place". For a step replayed inside an open drag, the engine decided that from how the shown masks looked: equal to the base, the same kinds, the same counts. Equal values do not make the same range, so every round left another form open.
This head removes that cause. One flag records whether anything other than the history has changed the masks since the base was last taken from the history. Every preview sets it (lib.rs:2821). Only a base from history clears it (lib.rs:613-616): a commit, a replayed step, or the applied part of a partly applied step. Bookkeeping keeps it and adds to it. In each case where it clears, the shown masks are that step's.
I tried to reach the fault by other paths:
- Merge swap and put back, delete and add, kind change and back: tested and passing.
- A background fill on the dragged photo during the drag: it is a preview, so it sets the flag.
- attach_masks through apply_silent: the same ranges, so keeping the mark is right.
- A commit inside the drag clears the flag, but it also clears the redo stack, so no Redo can read it.
- apply_system SetDevelop: keeps the flag (tested). No production apply_system op is a SetDevelop today.
The drag's own step keeps two narrower rules: at most one layout step, and mask.update declaring a change of kind. Both are about which command made the change, not how the result looks. The first is needed for a delete and add under the same id by mask commands alone (a_color_range_made_anew_in_a_drag_is_not_the_one_undo_brings_back). The second covers the maintainer's 12-26 finding. Neither is a symptom patch: each states what a command did.
Half-right versions I built and ran myself, each failing a committed test:
- V1, only previews not made by a mask command set the flag (the d6 review's proposal): a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark fails at mask_effects.rs:730 ("deleted and made again"), and so does a_redo_over_a_preview_is_no_edit_in_place.
- V2, a base from history does not clear the flag: an_edit_committed_in_the_drag_ends_what_a_replaced_range_says fails at mask_effects.rs:770 ([false, true, true]).
The author's runs of the code reverted to d6, and of their half-right versions B, C and D, were not repeated here.

Regression pass (whole diff against main 51efa7e9b: inputs whose result differs)
1. Steps labelled like a mask edit but made by develop.merge, a preset, a paste or History: main kept Pick by label. Now they are not in place, and Pick stays only if the range is told apart by content. Intended (#6954). Tested with and without a drag.
2. Mask-command steps whose labels were not in main's list (Add/Delete/Delete All Masks, Add Component, Reorder Masks, Rename/Invert/Toggle Mask, Mask Adjustment, Mask Point Color, Toggle Mask Section, Brush, Refine Edges, Apply Effect, the Subject / Find Subject / AI Mask Detail fills): main judged them by content, now they are in place. The panel still needs one_edited, and moved_to for a changed count. I checked Add Component undone before an armed range (moved_to keeps index 0) and Delete Mask (target gone, Pick down). Intended.
3. "Edit Mask" drags and other labelled drags: main was in place by label. Now a drag is in place only if every preview was a mask command of that photo, there was at most one add or delete, and no mask.update changed a kind. Just inside the limit: one deletion or duplication before a range (tested). Just outside: two layout steps, delete then add, kind change and back (tested). A drag that mixes a mask edit with a Develop slider is not in place: harmless.
4. mask.update to another kind outside a drag: main was in place by label, now it is not. Undo or Redo with Pick on another range of the mask keeps Pick by content. Pick on the changed component was already put down by the command. No visible change.
5. Auto Sync recipients: main marked every photo by label, now only the edited photo is marked. Intended.
6. Redo inside an open drag: main kept by label. Now it is kept only if no preview changed the masks since the base was last taken from history. Exposure-only drags are unchanged. A mask drag held during Redo now loses the mark (probe above, harmless). After attach_masks during a drag it is kept.
7. merge_undo: marked only if every folded step was a mask step of the same photo. No current caller folds mask steps.
8. develop.cancelInteraction and direct mask.* commands in the panel: unchanged (masking.rs:2428).

Outside reader's pass
- UI thread: each preview does one by-value comparison of the masks and builds two small sorted layout vectors. That is the same order of cost as the develop clone the preview already makes. No file system work, no lock, no status query.
- No success message after partial work. No value saved by one path and read unchecked by another (the mark is never stored). No reply built from current state where the job's own was due, no delayed cleanup, no background job.
- Tests use the neighbours' settle helper and no frame count of their own.
- One test asserts the interaction serial survives the Redo, so it proves the drag is still open. That is good.

Nits (do not affect the verdict)
1. Interaction::masks_in_place is not reset when the base is taken from history again (lib.rs:613). Previews from before a Redo in the drag, which the Redo puts aside, still decide the drag's own step. This errs only on the safe side; resetting it to true in rebase when from_history would be exact.
2. Test name an_edit_committed_in_the_drag_ends_what_a_replaced_range_says (mask_effects.rs:736): nothing in it commits; it runs a Redo and a bookkeeping op.
3. `i.masks_changed |= ...` (lib.rs:2821) evaluates the comparison even when the flag is already set. The author lists the short-circuit as a follow-up.

Out-of-scope follow-ups
- develop.cancelInteraction counts as in place in the panel (crates/ui-egui/src/panels/masking.rs:2428, the same on main). If Pick is armed through the control channel on a range a drag made anew, Cancel leaves it armed on the start's range at that index.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean. No CRLF in the diff. No scratch files. No other vendors' names in new prose or commit messages.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok. Its warnings are only in files this PR does not touch.
- lightcraft-engine lib filters: mask_effects 32 passed, in_place 16, undo 160, masks 58, interaction 23.
- lightcraft-ui-egui lib filters: tests::masking 177 passed (1 ignored), color_range 21, mask_range_controls 8, red_eye_actual_parent_post_selection_immediate_enter 1.
- Half-right versions V1 and V2 built and run (see Root cause), plus a probe of Redo in a Refine drag. All were reverted; nothing was pushed to the code branch.
Not run: clippy --tests of lightcraft-ui-egui (main's known drop_non_drop failures), the full engine and ui-egui suites, cargo xtask ci, the desktop app, the author's reverted-to-d6 runs.

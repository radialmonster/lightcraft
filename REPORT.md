# 7005-d7

Branch claude/7005-d7, head 3025035c9acfd89ecc9e19364e8924468e9b0b2d.
= claude/7005-d6 (0fdbf5435) + merge of upstream main 51efa7e9b (8ea0b5c16, its own commit) + one commit (3025035c9).
Base for review: upstream main 51efa7e9b.

## Merge
One conflict, crates/engine/src/lib.rs, struct Interaction: main added `auto_failed_at` (Auto white balance retry), this PR added `masks_in_place` / `masks_replaced` and the helpers after the struct. Both kept; `begin_interaction` (auto-merged) initialises all of them. No catalog, look or cache number is involved (the mark is in memory only).

## Root cause
Symptom (PRRT_kwDOU1ac_M7JQZHv, review-7005-d6 finding 1): during an open drag, Redo brings in range B while Pick is armed on a range A the drag put back; the panel follows Pick to B and the next click samples into B.
Why 1: the panel keeps Pick on the component only when the step "edits the masks in place" (masking.rs:2406, `edits_masks_in_place` reads `UndoEntry::masks_in_place`).
Why 2: for a step replayed inside a drag, the engine decided that mark in `replayed_masks_in_place` (d6 lib.rs:2523-2525) by comparing the masks shown with the drag's base BY VALUE, plus `masks_replaced`.
Why 3: `masks_replaced` was set by `color_range_replaced` (d6 lib.rs:647-652), which recognises a replacement by its FORM: a component turning into or out of a Color Range, or a mask holding fewer ranges.
Why 4 (the decision): "is this still the range the user armed" was answered by how the masks look (equal values, kinds, counts), not by who changed them. Equal values do not mean the same range. Every round of this PR (d1 layout counts, c2 kind change, d5 replaced flag, d6 ordered kind comparison and rebase) added one more form; each left the next form open: same kind and count swapped by develop.merge (d6-review finding 1, probe), and a rebase from bookkeeping clearing the flag (finding 2).
Other symptoms of the same cause, all closed by this change: a paste or preset preview inside a drag that swaps a range and is put back (same as merge); a range deleted on one mask and another of the same kind added (old rule needed the count to drop); a kind change between two non-range shapes compared positionally (Hw / J0D: the ordered kind comparison existed only to read "how the masks look" across a deletion).
Rule now, in one place: an Undo or Redo inside an open drag keeps the mark only if NO preview of that drag changed the masks since the base was last taken from the history (start, committed step, step done again). One flag, `Interaction::masks_changed`, set by any preview whose masks differ from those shown (lib.rs preview block), cleared only by `Interaction::rebase(.., from_history: true)`. It can only err on the harmless side: Pick is put down (main's own fallback, when the range can't be told apart by content).
The drag's own step mark (not a replay) still needed one thing beyond "who": the de5eaf4 maintainer finding, mask.update turning a Color Range into another shape and back in one drag. That is a mask command, so "who" alone says in place. The smallest who-rule: mask.update with a shape of another kind says itself that it puts a new component in the place of one (cmd/masks.rs, `masks_edit_or_replace`, commits through set_develop rather than set_develop_of_masks). The drag then compares no kinds at all. A person cannot reach this from the panel (every panel mask.update keeps the kind: masking.rs:1496, 1572, 1625, 1671; detail/masks.rs:1746, 2009); automation can.
Removed: `color_range_replaced`, `color_range_kind_changed` (the ordered comparison, used only by the drag), `is_color_range`, the by-value `masks == base` comparison in `replayed_masks_in_place`, `masks_replaced`.
Non-test code against main: before (d6 merged) +150 / -33 lines; after +142 / -41.

## Neighbour list
- Writers of the flag: preview block in set_develop_with (changed: any preview, any command); Interaction::rebase via follow_edit_in_interaction (commit_op, redo: from history, changed), remember_committed_develop from apply_with_files (undo/redo replay and partly applied remainder: from history, changed) and from apply_system (bookkeeping: not from history, changed: keeps the flag and sets it if the base's masks change); begin_interaction (false, changed name only).
- Reader: replayed_masks_in_place (undo_step, redo_checked_step) changed. Undo during a drag ends the drag first: not affected.
- apply_silent writers of the dragged photo's develop during a drag: attach_masks (segment.rs:597, cmd/masks.rs:670) converts masks onto the photo, same ranges: not affected, keeps the mark (d6 dropped it by the value comparison; harmless either way). end/cancel interaction: not affected.
- apply_system producers today (sidecar.rs:1890, media/session.rs:1008, previews.rs:1264, focus_scan.rs:296, lens_refresh.rs:324/470, face_recognize.rs:436, recheck.rs:153): none is a SetDevelop, so none rebases now; covered by the test that applies one.
- mask.update (changed); other masks_edit commands and mask_effects/segment fills: not affected (in place, as before; segment fills replace a waiting AI component by its result, never a range).
- Panel edits_masks_in_place / color_range_target_after: not affected (reads the mark); direct mask.* still in place by id (masking.rs:2428).
- develop.merge, paste, presets, Auto Sync previews in a drag: covered by the new flag (merge tested); recipients never marked.
- CLI, control channel, MCP: same commands, engine decides. Web: shared engine code (wasm check). Catalog, sidecars, caches, older libraries: not affected, the mark and flag are in memory only. Switch of photo mid-drag: flag is per interaction, filtered by its photo.

## What changed per finding
- review-7005-d6 finding 1 (merge swap keeps the mark): fixed by the who-rule; engine test case "swapped for another range by a merge and back", headless test form "merge".
- review-7005-d6 finding 2 (bookkeeping rebase clears the flag): only a base from history clears it; a bookkeeping rebase keeps it, and sets it if the masks it brings differ from the base's. The test an_edit_committed_in_the_drag_ends_what_a_replaced_range_says now expects [false, false] for that case and its comment no longer calls it the as-shot white of a decode (that is SetAsShotWb, which never rebases).
- Nit 1: committed headless test with the range on another mask (a_component_deleted_on_another_mask_keeps_the_eyedropper_on_its_range).
- Nit 2: the test cannot tell the two from-history writers apart; with one setter taking `from_history` that split is gone; noted, no change.

## Tests
Engine (crates/engine/src/tests/mask_effects.rs): a_redo_after_a_range_was_replaced_in_the_drag_loses_the_mark gains the merge form; an_edit_committed_in_the_drag_ends_what_a_replaced_range_says corrected; Exposure-only drag keeps the mark (existing case in the same test, and a_redo_over_a_preview_that_touches_no_mask_keeps_the_mark).
ui-egui (crates/ui-egui/src/tests/masking.rs): a_redo_over_a_range_put_back_in_a_drag_puts_the_eyedropper_down (Hv exactly: A to B committed and undone, drag turns A into a Linear and back to exact A, or merges another range and back; Pick pressed on A with the drag still open; Redo; Pick goes down. Exposure-only form: Pick follows). a_component_deleted_on_another_mask_keeps_the_eyedropper_on_its_range (Hw exactly, committed: delete the Linear before a range on mask 1, change the samples of mask 2's range, in one drag; Pick on mask 2's range survives Undo and Redo).
Without the fix (lib.rs and masks.rs of d6, new tests): engine merge case fails (line 732), bookkeeping case fails ([true, true] vs [false, false]), headless merge form fails ("Pick is not left on B (merge)"). The Hw headless test passes on d6 too (d6 settled it); see the half-right versions.
Half-right versions tried (each built and run, each fails its test):
- A: the flag set only by previews made by a mask command: the engine merge case fails (mask_effects.rs:732).
- B: a bookkeeping rebase clears the flag like a history one: the bookkeeping case fails ([true, true] vs [false, false], line 780).
- C: mask.update keeps calling a shape of another kind an edit in place: a_color_range_turned_into_another_shape_and_back_is_no_edit_in_place fails (line 643).
- D: a positional Color Range kind comparison in the drag (the 04080c05e form): the Hw headless test fails (Pick is put down after Undo: (Some(0), "") vs (Some(0), "colorRange")).

## Regression pass (whole diff against main 51efa7e9b: inputs whose result differs)
1. A step whose label is in main's list but made by develop.merge, a preset, a paste or History: main kept Pick by label; now not in place, Pick stays only if told apart by content. Intended (#6954).
2. Mask-command steps whose labels were not in main's list (Add/Delete Mask, Add Component, Reorder, Apply Effect, Subject / Find Subject / AI Mask Detail fills, ...): main put Pick down when components changed; now in place. Intended.
3. "Edit Mask" drags: main always in place; now only if every preview was a mask edit of that photo, at most one mask or component added or deleted, and no mask.update to a shape of another kind. Just inside: one deletion or duplication before a range (tested); just outside: two layout steps, a delete then add (tested), a kind change and back (tested).
4. mask.update to a shape of another kind outside a drag: main in place by its "Edit Mask" label; now not in place. Undo/Redo of it: Pick armed on another range is kept by content (one component changed, the range is not it); Pick on the changed component was already put down by the command itself. No visible difference found.
5. Auto Sync recipients: main in place by label on every photo; now only the edited photo. Intended.
6. Undo/Redo inside an open drag: main kept by label. Now kept only if no preview of the drag changed the masks since the base was last taken from the history. Against d6: a drag that changed the masks and put them back exactly (a Radial handle moved and back), then Redo in the drag: d6 kept, now lost (harmless: Pick goes down unless told apart by content; a person rarely presses Redo with a drag held). After masks attached to the photo during a drag (attach_masks): d6 lost, now kept (same ranges).
7. merge_undo: marked only if every folded step was a mask step of the same photo. Intended.
8. develop.cancelInteraction and direct mask.* commands in the panel: unchanged.

## Outside reader's pass
UI-thread work: one by-value comparison of the masks per preview step (`|=` evaluates it also once the flag is set; a short-circuit is a possible one-line follow-up, tried and tested locally, left out to keep this one commit); no file system or lock. No success message after partial work, no value saved by one path and used unchecked by another, no reply from the wrong state, no delayed cleanup, no background job. Tests use the neighbours' settle helper, no fixed frame count of their own. Nothing found.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. With --tests on ui-egui: only main's known drop_non_drop errors in ui-egui test files (icon_button_tests.rs, tests_text_button.rs, interaction_tests.rs, history_sdk_action_tests.rs, point_color_controls_tests.rs); none in files this PR touches.
- lightcraft-engine lib filters: mask_effects 32 passed, in_place 16, undo 160, masks 58.
- lightcraft-ui-egui lib filters: tests::masking 177 passed (1 ignored), color_range 21 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok.
- Revert run and the four half-right versions, as above.
Not run: full engine and ui-egui suites, cargo xtask ci, the desktop app.

## Thread replies
PRRT_kwDOU1ac_M7JLJ0D: Fixed differently: the drag no longer compares component kinds at all, so deleting or duplicating the shape before a Color Range cannot look like a kind change; mask.update with a shape of another kind says itself that it replaces the component. Covered by a_component_deleted_or_duplicated_before_a_color_range_is_an_edit_in_place and a_component_deleted_on_another_mask_keeps_the_eyedropper_on_its_range.
PRRT_kwDOU1ac_M7JLJ0H: Fixed: an undo or redo inside a drag keeps the in-place mark only if no preview of the drag changed the masks since its base was last taken from the history, whatever command made the preview and even if the masks were put back exactly; an Exposure-only drag keeps it.
PRRT_kwDOU1ac_M7JQZHv: Fixed at the cause: the engine now tells by who changed the masks, not by how they look, so exact A recreated after a Linear, or after a merge swapped in another range, is no step's and Redo puts Pick down; covered by the headless test a_redo_over_a_range_put_back_in_a_drag_puts_the_eyedropper_down (both forms, plus Exposure-only where Pick follows).
PRRT_kwDOU1ac_M7JQZHw: Fixed: the kind comparison that zipped mask A's components is gone, so a deletion on mask A no longer takes the mark from a range edited on mask B; the headless test a_component_deleted_on_another_mask_keeps_the_eyedropper_on_its_range keeps Pick on B over Undo and Redo, and fails with a positional kind check.
REVIEW: The shape-replacement finding (a Color Range turned into a radial and back in one drag) is handled by mask.update itself: a shape of another kind is a new component, so that drag's step is not an edit in place (a_color_range_turned_into_another_shape_and_back_is_no_edit_in_place). Redo during a drag that touches no mask keeps the mark (a_redo_over_a_preview_that_touches_no_mask_keeps_the_mark). Main merged; the only conflict was the Interaction struct.

## PR title and body (draft, final state)
Title: Masks: tell an edit in place by what made it, not by its label

Body:
Fixes #6954

The Color Range eyedropper (Pick) stays on its range across Undo and Redo only when the step edits the masks in place; otherwise the panel keeps it only if it can tell the range apart by its content, and else puts Pick down. Until now that was decided by the step's label, which develop.merge and develop.beginInteraction let any caller choose, so a merge labelled like a mask edit could leave Pick armed on a different range and the next click sampled into it.

Each undo step now records which photo's masks it edited in place, from what made it:
- Mask commands, mask effects and the fills of AI masks mark the step for the edited photo. Masks Auto Sync carries to other selected photos replace theirs, so those photos are not marked.
- A drag is marked when every preview in it was such a mask edit of its photo and at most one of them added or deleted a mask or a component (a second can put another in the place of one under the same id).
- mask.update with a shape of another kind puts a new component in the place of the old one, so it is not an edit in place; a Color Range turned into another shape and back is another range.
- Steps folded into one keep the mark only if all were mask steps of the same photo.
- An Undo or Redo inside an open drag keeps the mark only if no preview of that drag has changed the masks since the drag last took its starting point from the history (its start, or a step committed or done again during it). Masks put back exactly as they were may still hold another range, so this is told by who changed them, not by how they look. It can only err on the safe side: Pick goes down. A drag of other settings, such as Exposure, keeps the mark. LightCraft's own bookkeeping during a drag does not count as a step.

The Masking panel reads that mark instead of a list of labels.

Tests: engine tests for mask effects, Auto Sync recipients, masks made anew in a drag, redo over a preview, a range turned into another shape and back, deletions before a range, and ranges put back in a drag by a shape change, a delete and add, or a merge; headless panel tests for Undo of a merge labelled as a mask edit, a range made anew in a drag, Redo over a range put back in an open drag, and a deletion on one mask while the range of another is edited.

Checks: cargo fmt; clippy -D warnings for lightcraft-engine (lib and tests) and lightcraft-ui-egui (lib); engine tests mask_effects, in_place, undo, masks; ui-egui tests tests::masking and color_range; wasm check of lightcraft-engine. Not run: the full suites and cargo xtask ci.

## Follow-ups
- develop.cancelInteraction counts as in place in the panel (crates/ui-egui/src/panels/masking.rs:2428, same on main): Pick armed through the control channel on a range a drag made anew stays armed on the start's range at that index after Cancel.
- The preview comparison could short-circuit once the flag is set (lib.rs preview block): `i.masks_changed = i.masks_changed || ...`; behaviour-neutral, tried and tested locally.

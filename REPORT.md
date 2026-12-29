# 6988-w2: reused edit copy not stacked with nothing selected (thread PRRT_kwDOU1ac_M7JrnhK)

Branch claude/6988-w2, head 35dcce4b1bffa73aeef8697a1c69fee78c9c31c8, base 6240c0c41840eebea08caaaad4312f717a8e6798 (PR head) + ONE commit. No merge of main.

## Confirmed first
Test external_edit_again_of_a_named_photo_stacks_the_copy_with_nothing_selected, on the base: FAILS (result `stacked: false` with the warning; the copy stays hidden/unstacked). Covered: a copy under its original in a collapsed stack and a copy restored from Recently Deleted, each with `select: false` and with `select` left out, selection empty.

## Root cause
Symptom: Edit In of a named photo with nothing selected reuses its unchanged copy but leaves it hidden or unstacked, with a warning.
Why: edit_copy -> stack_on_top (crates/engine/src/cmd/convert.rs:718) runs `stack.group` with `ids: [copy, original]`.
Why refused: Session::dispatch (crates/engine/src/lib.rs:1308) applies the command's `enabled` gate, `has_selection`, unless the spec opts into `explicit_targets`; stack.group did not (crates/engine/src/cmd/organize.rs:199-205 on the base), so a call that names both photos was judged by the selection it does not use.
Why it only shows here: a NEW copy is imported, and import selects it, so the gate passed by accident; a duplicate-only import (reused copy) or a restore selects nothing (crates/engine/src/cmd/library/import.rs:182-194).
The one decision: stack.group tied "may I run" to the selection even when the call names its photos. Same cause, other symptom: any control/MCP caller grouping named photos with nothing selected got "disabled: no photos selected". Both go with this fix.
Fix (the repository's own rule, no new mechanism): stack.group gets `explicit_targets: true`; its ids handling is safe: unknown ids are filtered by Catalog::group_ops (crates/catalog/src/stacks.rs:72-97) and fewer than two photos are refused there; a call naming no photo is still gated by dispatch; `ids: []` (targets empty) runs the same `has_selection` rule inside the command, so with nothing selected it is refused as on the base, and with a selection it does exactly what the base does. Pattern copied from edit_external's own `ids: []` handling (convert.rs:571-575).
Simpler design considered: an internal grouping function called from stack_on_top. It would leave the same gate for every other caller naming photos, i.e. treat only this symptom.

## Neighbour list
- stack_on_top, both callers (new copy, reused/restored copy): changed (both go through stack.group).
- Other commands edit_external runs: library.import (enabled `always`): not affected. Export is a direct call (export_batch), no command gate.
- stack.group from the menu, shortcut Cmd+G, grid context menu (crates/ui-egui/src/panels/grid.rs:2025, own `several` check): not affected, `enabled` still drives menus; explicit_targets only skips it for calls carrying ids/id.
- stack.group from control channel / MCP with ids and a selection: same as base. With ids and no selection: now grouped (that is the fix).
- stack.group's end `s.selection = single(top)`: unchanged; edit_external restores the person's selection at the end when `select: false` (convert.rs, `kept`), checked by the new test.
- Other stack.* commands (ungroup, remove, setTop, moveUp/Down, split use in_stack; toggle already explicit_targets): not run by Edit In; not changed.
- Undo/journal: unchanged (spec.journal still true; one "Group into Stack" step as before).
- cfg(windows)/macos/wasm32: no signature, type or field change; grep of "stack.group" over crates and apps finds only callers with ids or with a selection (ui-egui tests, merge dialog): not affected.

## What changed
crates/engine/src/cmd/organize.rs: stack.group wrapped in `CommandSpec { explicit_targets: true, ..}`, empty `ids` gated by has_selection, params text says the named photos are grouped whatever is selected.
Inputs whose result differs from the base: only calls that name at least one photo with nothing selected (before: Disabled; now: grouped if they make two photos, else the existing "select at least two photos" error).

## Tests (both fail without the fix: reverted organize.rs, ran, 2 FAILED)
- tests::xmp::external_edit_again_of_a_named_photo_stacks_the_copy_with_nothing_selected (4 cases above).
- tests::grouping_named_photos_needs_no_selection: named photos grouped with nothing selected; no ids and `ids: []` refused as Disabled; one id and [id, unknown] refused; no stack made.
Half-right fix tried: explicit_targets without the empty-list gate -> grouping test FAILS (`ids: []` gave "no photos" instead of the selection rule). An internal function only in stack_on_top would leave the grouping test failing (not run, by reading).

## Checks
Run (rustc 1.101.0, `cargo +stable`): cargo fmt --all --check ok; clippy -p lightcraft-engine --all-targets -D warnings ok; engine lib tests filtered stack|edit_external|editExternal|extedit|explicit|command|doc|params: 150 passed; filtered grouping_named_photos|external_edit|stack|an_edit_copy: 40 passed; ui-egui lib tests filtered edit_in|editors|external_edit: 10 passed.
Not run: full engine/ui-egui suites, clippy of other crates (only engine changed), wasm check (no wasm-specific code changed), desktop app build.

## Reply
PRRT_kwDOU1ac_M7JrnhK: Confirmed with a test, then fixed at the cause: stack.group now groups the photos a call names whatever is selected (explicit_targets, as photo.editExternal), while a call naming no photo or an empty list is still refused by the selection rule. A reused or restored edit copy now ends on top of an open stack with the selection left empty under `select: false`.

## Pull request text
Add one sentence: "Group into Stack (`stack.group`) now groups the photos a call names even when nothing is selected, so Edit In stacks a reused copy on its original while the selection is left alone."

## New issues
None found.

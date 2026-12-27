# 6988-d7: Edit In from the Flatpak, findings of the d6 review on #6988

Branch: claude/6988-d7
Head: 7f23cbabb2cd1c5f89cd901721e4e82614b76e47
Commits: 84a85e562 (the fix, its tests and docs) and 7f23cbabb (the same tests split into helpers: clippy's cognitive
complexity limit failed on them after the first push, and a force-push to make it one commit is not allowed; squash
them on merge if one commit is wanted)
Base: a919b80f89fbd3d46f7a5ff6911017b9325a4074 (claude/6988-d6; no merge of main)

Rule settled at the root: an Edit In or Open Original asked for before the editor lookup ends works on what was asked
for, and leaves what the user did meanwhile alone.

## Root causes
1. Finding 1: photo.editExternal checked the selection (enabled = has_active) even when the call named its photos.
   The Flatpak resume names the photos pinned at ask time, so a selection cleared, or an active photo removed, during
   the lookup refused the whole Edit In. The same rule refused a control, MCP or CLI call naming ids with nothing
   selected on main. Looking once more: still_there's "none left" refusal read the selection the removal left behind
   (a real Delete Permanently selects another photo), so it said "no active photo" instead of the refusal for none.
2. Finding 2: the engine selects the copies (photo.editExternal's own rule). On main that happens in the frame the
   user asked. After a lookup it replaced whatever the user selected meanwhile.
3. Nit 1: originals_still_there dropped every photo gone meanwhile silently, also those the caller named by id. Main
   lists a named photo that isn't there in `skipped` as "no such photo".

## What changed
- crates/engine/src/cmd/convert.rs: photo.editExternal has explicit_targets: true, as the develop commands, Reload
  and Delete have. A call naming `ids`/`id` skips the selection rule. edit_external already fails "no photo N" for a
  named photo that isn't there. An empty `ids` list runs the selection rule itself (as photo.setMeta does), so
  `{"ids": []}` keeps main's exact refusal in both states: "not available right now: no photo selected" with nothing
  selected, and "no active photo" with an active photo.
- crates/ui-egui/src/menus/files.rs:
  - edit_in_inner (Lookup branch): records the selection (ids and active photo) at ask time. At resume, if the
    selection is no longer that one, the user's present selection is put back after photo.editExternal runs, so the
    copies don't take it. If it is unchanged, the copies are selected as on main. The result and toast are unchanged
    ("opened for editing"). The start watch that ends later (EditInReport::finish) never touches the selection;
    checked, unchanged.
  - still_there: with none left it gives the engine's refusal for nothing selected (Disabled "no photo selected"),
    not one read from the selection the removal left.
  - originals_still_there: a photo named by `ids`/`id` that left the library is added to `skipped` with "no such
    photo"; one taken from the selection is left out silently, as Session::selected leaves it out. A new
    names_photos helper is shared with pin_targets. NO_SUCH_PHOTO is the shared reason text.
- docs/control-protocol.md: the Flatpak sentence now says the photos are those selected or named at ask time
  whatever is selected by then, that a named one gone meanwhile is in Open Original's `skipped`, and that the copies
  become the selection only when the selection and active photo are unchanged.

## Callers of photo.editExternal (finding 1), and what changes
- Menu items Edit in PhotoCraft / Edit in Other Editor: enabled rule is menus.rs:63 (active photo and open_with),
  unchanged, so they stay disabled with nothing selected as on main.
- Shortcut and menu run photo.editInExternal / editInPhotoCraft with {} (no ids): the engine rule still applies, same
  refusal text as main.
- Grid context menu (panels/grid.rs:1877): runs with {}; unchanged.
- Flatpak lookup resume: pins ids, so a cleared selection or a removed active photo no longer refuses it. Intended.
- Control channel / MCP connect / CLI / headless MCP, calling photo.editExternal or photo.editInExternal with `ids` or
  `id` and nothing selected: main refused ("not available right now: no photo selected"); now the named photos are
  copied (and the copies selected, as main does for any copy). This is the intended change: the call says which photos.
  With `{"ids": []}` or no ids, the refusal is main's, word for word.
- command list `enabled` (control.rs commands, MCP): spec.enabled without params, unchanged.
- Trash at work: refuse_while_trashing runs first, unchanged (engine trash tests pass).

## Neighbour list
- Native Edit In (Found / None branches): not affected by the selection restore (no lookup, copies made in the frame
  asked, selected as on main). Affected by finding 1 only for calls naming ids with nothing selected (above).
- Open Original: never changes the selection; the table test asserts it for every case. Its files are resolved at ask
  time, so a cleared or changed selection doesn't change what opens.
- Start watch ending later (both commands): reads the job's own report; no selection change. Covered.
- Library switch during the lookup: look_up_then doesn't run resume; nothing restored or selected. Unchanged.
- Undo / redo: the restore is a plain assignment in the same frame as the command, not a history step. Undo of the
  Edit In removes the copies as before; redo is unchanged. Undo of an import during the lookup is covered by test.
- Removal during the lookup: Delete Permanently (select_after_deletion) and undo of an import, both through the real
  commands now (nit 2).
- Two Edit Ins in a row during one lookup: each compares against the selection it was asked from; the first resume
  selects its copies (if unchanged), which then differs from the second's, so the second keeps the first's copies
  selected. Same as two presses on main would leave the last copies selected, except the second set isn't selected.
  Acceptable: the user's present selection is kept.
- web / wasm: check_editor is None; not affected. CLI render path: not affected.

## Tests
- engine tests::xmp::an_edit_copy_of_named_photos_needs_no_selection (new): with nothing selected, `{}` and `{"ids":
  []}` give the same refusal; `ids: [y]` copies y; a missing id fails "no photo N"; with an active photo `ids: []` is
  refused "no active photo" and makes no copy.
- ui-egui tests::masking::an_editor_lookup_leaves_what_the_user_did_meanwhile (new): a table over Edit In / Open
  Original x ids given or not x meanwhile (nothing, selection cleared, another photo selected, same photos with
  another active, active photo deleted permanently). Checks what was copied or opened (exactly the photos asked for
  that are still there), `skipped`, and the selection afterwards (the copies only when nothing changed; otherwise
  exactly the user's selection).
- ui-egui tests::masking::an_editor_lookup_edits_only_the_photos_still_there (changed, nit 2): removals now go through
  photo.deletePermanently (the active photo, which selects another) and edit.undo of an import (Open Original, ids
  given or not, then redo).
Reverted runs (each built and run):
- explicit_targets back to false: engine test fails; table fails at
  "Edit In named=false Cleared" with "not available right now: no photo selected".
- has_active check for an empty list removed: engine test fails at the `{"ids": []}` assertion ("an empty list is
  no photo").
- selection restore removed: table fails at "Edit In named=false Cleared: what the user selected meanwhile stays
  selected".
- still_there back to no_photo_to_edit: the changed test fails at the "only photo removed" assertion ("no active photo" instead of the
  refusal for none).
- named photos not added to skipped: the changed test fails at the named Open Original assertion.
Half-right versions tried:
- restore compared only the ids, not the active photo: table fails at "Edit In named=false ActiveMoved: what the
  user selected meanwhile stays selected".
- every photo gone added to skipped, named or not: the changed test fails at the not-named loop ("a selected photo
  that left is left out, as the selection leaves it").
- never selecting the copies: fails "Edit In named=false Nothing: the copies are selected, as on main" by reading
  (that case asserts the copies are the selection); not built separately.

## Regression pass (this commit, inputs whose result differs from d6 / main)
- photo.editExternal with ids or id and no usable selection (any frontend): main refused; now copies. Intended
  (finding 1).
- photo.editExternal with ids naming a missing photo and nothing selected: main "not available right now"; now "no
  photo N". Intended (the call is about that photo).
- photo.editExternal {ids: []}: same as main in both states.
- Flatpak Edit In resume with selection changed in any way: copies no longer selected (finding 2). Unchanged
  selection: copies selected as main.
- Flatpak Edit In, all pinned photos removed: text is now always the refusal for none (d6 could say "no active
  photo" when the removal selected another photo).
- Flatpak Open Original, a named photo removed during the lookup: in `skipped` as "no such photo" (main's text);
  a selected one: left out silently, as before. Toast now counts it as skipped, with its reason, when named.
- Everything else: unchanged.

## Outside reader's pass (whole final diff of the PR)
Checked: no new work or folder probe on the interface thread (the selection compare is in memory); no success
message after no work (Edit In's toast follows the copies actually made; refusals are errors); no value saved by one
path and used unchecked by another (pinned ids are rechecked against the catalog at resume); replies are built from
the job's own result and library generation; no delayed cleanup on something reused (the restore runs in the same
frame as the command, with the selection read right before it); two background jobs on one folder: two lookups can
run, each making its own copies, as two presses do on main; tests wait on channels and step_until, the few fixed
step loops only let frames pass while a lookup is held by the test, not for correctness.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all -- --check: clean.
- engine lib: an_edit_copy_of_named 1 passed, external_edit 11, edit_copy 5, tests::trash 124, tests::persist 49,
  explicit 39: all passed.
- ui-egui lib: editor_lookup 3 passed, external 73 passed (1 ignored, pre-existing), edit_in 6, open_original 2,
  watched_start 1: all passed.
- lightcraft bin editors: 29 passed.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -- -D warnings: only the 20 known
  drop_non_drop errors in ui-egui test files this change doesn't touch; nothing else (after the second commit; the
  first had two cognitive_complexity errors in the new tests, fixed there).
- The reverted runs were made on the first commit's tests (the split only moves code into helpers). On 7f23cbabb,
  the ui-egui editor_lookup filter was run again: 3 passed. The other filters above ran on 84a85e562.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web: builds; six unused-import or
  unused-variable warnings, all in files this change doesn't touch (face_download.rs, settings/performance.rs,
  lightroom_import.rs, app/input.rs, panels/detail.rs).
Not run: cargo xtask ci (and --quick), the full ui-egui suite (runs out of memory here), mcp crate tests, a real
Flatpak round trip.

## Replies
PRRT_kwDOU1ac_M7JKeKP: Fixed. The reaper thread now starts through thread::Builder, and a failed start is ignored, so the failures the watch found are still reported and the editor keeps running. A test with a failing spawner covers it.
PRRT_kwDOU1ac_M7JKeKR: Fixed. Edit In and Open Original record the library they ran in. When another library is open by the time the outcome is known, they show no toast and set no save notice, but still send the full result to the control caller. A lookup that is still running during the switch opens nothing and answers with an error.
PRRT_kwDOU1ac_M7JKeKT: Fixed. The save error is kept apart from the photo shortfall and shown only while the library is still unsaved, so a save that recovered during the wait is not reported again. The shortfall and copy errors are unchanged.
PRRT_kwDOU1ac_M7JK9PS: Fixed. In the Flatpak the editor is looked for off the UI thread, and Edit In and Open Original then go on with the photos asked for, even if the selection was cleared or its active photo removed meanwhile; a selection the user changed meanwhile stays selected instead of being replaced by the copies. Tests hold the lookup open while the user clears, changes or deletes, with ids given or not.
PRRT_kwDOU1ac_M7JK9R-: Fixed. The Open Original toast now says how many originals were skipped and gives the first reason. It stays up as long as an error toast, and the mixed-selection test checks the message.
REVIEW: Since the head these threads were written on, the lookup moved off the UI thread, and the later pushes make it act only on what was asked for: no photo means an immediate refusal, photos that left the library are left out (a named one is listed as skipped in Open Original), Edit In copies the photos named even when the selection was cleared meanwhile (photo.editExternal now takes named photos whatever is selected, as the develop commands do), and the copies are selected only if the user's selection is unchanged. Helper threads that can't start give an error instead of a panic, and the lookup shows in the activity list.

## PR body: sentences for the final state
- "In the Flatpak, when an editor is named, the editor is looked for on a worker, not the interface thread, and shown
  in the activity list. Edit In and Open Original answer `pending` and go on with the editor found, using the photos
  selected (or named) when they were asked for, whatever is selected by then. Photos that leave the library meanwhile
  are left out (Open Original lists a named one as skipped, "no such photo"). With no photo, Edit In is refused at
  once. Edit In's copies are selected only if the selection is still the one it was asked from; otherwise the user's
  selection stays. A control caller gets one final answer. If another library was opened meanwhile, nothing is opened
  and no toast is shown. With no editor named (the system default), both answer at once as before."
- "`photo.editExternal` now copies the photos a call names in `ids` or `id` even when nothing is selected (it used to
  be refused); with no ids, or an empty list, it is refused as before."
- "Open Original's message says how many originals were skipped and gives the first reason."

## Follow-ups
- None new from this change.

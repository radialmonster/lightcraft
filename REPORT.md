# 6988-d8: Edit In from the Flatpak, finding 1 of the d7 review on #6988

Branch: claude/6988-d8
Head: 8c2f578e90ed1f59d7c6b03e277fcbced64ccb8c
Base: 7f23cbabb2cd1c5f89cd901721e4e82614b76e47 (claude/6988-d7; one commit on top, no merge of main)

## Root cause
Symptom (d7 review finding 1): Edit In of x, the user goes to y (and edits it) during the editor lookup; when the copy
is made, y becomes the "previous photo" and gets an automatic version, so Paste Settings from Previous pastes y's
settings instead of x's, and an extra automatic version of y counts against the limit.
Why chain, with evidence:
1. previous_active becomes y and y is versioned because Session::run_command saw the active photo change from y
   (crates/engine/src/lib.rs:1383-1387: depth 0, active() != was_active -> previous_active, auto_version).
2. The active photo changed because photo.editExternal selected the copies (crates/engine/src/cmd/convert.rs, old
   line 603: s.selection = copies) unconditionally.
3. The UI then assigned the user's selection back (d7 crates/ui-egui/src/menus/files.rs:322-326), after
   run_command's bookkeeping had already run. Repair after the fact: the selection was right, its side effects not.
4. Deeper, found by the new engine test: even without the final assignment, the command moves the selection: each
   copy's stacking runs stack.group, which selects the stack top (crates/engine/src/cmd/organize.rs:220), i.e. the
   copy. So "skip the last assignment" alone still leaves the copy selected (half-right run below fails at "the
   selection stays"). The one decision: photo.editExternal let its steps' selection leak and always chose the
   copies, so a caller had no way to make copies without moving the person.
Other symptoms of the same cause: any caller of photo.editExternal that does not want the copies selected (none but
the resume today) would get previous_active, an automatic version, and a filmstrip/loupe jump to the copy. The
d7 compare-and-restore also could not undo those. This change leaves none: the command decides its final selection
in one place, from `select`.
Rounds in common: d6 and d7 both patched the UI around an engine command that owned the selection (d6 restored,
d7 restored only when changed). This round moves the decision into the command, as a parameter, so the wrong state
is never made instead of being repaired.
Design choice: `select` parameter (default true) rather than "the engine never selects, the caller selects". The
default keeps main's behaviour for every present caller (menu, shortcut, grid menu, native Edit In, control, MCP,
CLI) with no change at any of them; the other design would need every frontend to select copies itself, and a
selecting step through library.select would still be a second active change. The restore assignment is removed.

## What changed
- crates/engine/src/cmd/convert.rs: photo.editExternal reads `select` (absent or null = true; a bool; anything else
  is refused before any copy, like format/bitDepth). It keeps the selection it started with; at the end the
  selection is the copies when `select`, else the one it started with, so stacking's selection never leaks out of
  the command. Spec text documents `select?`.
- crates/ui-egui/src/menus/files.rs: the lookup resume passes `select: false` when the selection is no longer the
  one asked from; the `present` capture and the assignment that put it back are gone.
- docs/control-protocol.md (Flatpak paragraph) and docs/whats-new.md (an Agents line).

## Neighbour list
- Native Edit In, Flatpak with editor found at once, system default: no `select` -> copies selected as on main
  (stacking's in-between selection was overwritten by the copies before, too). Not affected.
- Lookup resume, selection unchanged: no `select` -> copies selected, as d7 and main. Covered (table "Nothing").
- Lookup resume, selection cleared / changed / active moved / active removed: select false. Changed; covered by
  the table and the new probe.
- Control channel, MCP connect, headless MCP, CLI: new optional parameter, default unchanged; MCP lists no
  per-command params (grep crates/mcp/src: none). Covered by the engine test.
- Open Original: never selects; not affected.
- run_command bookkeeping (previous_active, auto versions): no active change when select false. Covered.
- Journal: the resume's call is recorded with select false; a replay makes the copies without selecting, which is
  what happened. Not affected otherwise.
- Undo/redo: selection is not in history; undo of Edit In removes the copies as before. Not affected.
- Filmstrip scroll / loupe: they follow the active photo, which no longer changes. Changed for the better.
- notMade (a later copy fails): selection is copies made (select) or the starting one. Covered by reading;
  external_edit tests pass.
- First copy fails (error): nothing selects before the first copy's stacking, so the selection is untouched, as main.
- Library import inside edit_copy (album branch selects): not reached (no album param); would be covered by `kept`
  anyway.
- Web / wasm: no Edit In lookup; builds (see checks).
- The later start report (EditInReport::finish): toast, toast_once_saved, unsaved notice only; external_edits gets
  the copies (the action the person asked for). Nothing else done to the session the person did not do. Checked.
- Two Edit Ins during one lookup: see follow-ups.

## Tests
- engine tests::xmp::an_edit_copy_can_leave_the_selection_alone (new): x, y; y edited after being returned to;
  `select: "no"` refused with no copy; `select: false` makes a copy and leaves selection, previous photo and y's
  versions; default selects the copy, makes y previous and versions y.
- ui-egui tests::masking::an_editor_lookup_leaves_the_previous_photo_alone (new, the reviewer's probe): x, y, z;
  y and x edited; Edit In from x; during the lookup y selected and edited; after: y still selected, previous photo
  still x, y's versions unchanged, develop.pastePrevious on z pastes from x.
- The existing table an_editor_lookup_leaves_what_the_user_did_meanwhile: passes unchanged.
Reverted runs (built and run):
- files.rs back to d7 (restore after the command), engine fix kept: the probe fails "the previous photo is still
  x" (left Some(2), right Some(1)).
Half-right versions tried (built and run):
- engine honours select only by skipping the final assignment (no kept selection): engine test fails "the selection
  stays" (the copy, selected by stacking); probe fails "y stays selected"; the table fails at "Edit In named=false
  Cleared".
- By reading: `select` not validated (non-bool treated as true): the engine test asserts the refusal and no copy.
- Test strictness: both new tests first passed vacuously on the versions check (y already versioned when left); they
  now edit y after returning to it, so the default path's version is observed (engine) and the old code's extra
  version would be (UI).

## Regression pass (inputs whose result differs from d7 / main)
- photo.editExternal `select: false`: new, leaves the selection. `select` not a bool and not null: refused (was
  ignored). No present caller passes it (grep).
- Lookup resume with the selection changed: selection as d7; previous photo and automatic versions no longer change.
- Everything else: same final selection as main.

## Threads
PRRT_kwDOU1ac_M7JKeKP: Fixed. The reaper thread now starts through thread::Builder, and a failed start is ignored, so the failures the watch found are still reported and the editor keeps running. A test with a failing spawner covers it.
PRRT_kwDOU1ac_M7JKeKR: Fixed. Edit In and Open Original record the library they ran in. When another library is open by the time the outcome is known, they show no toast and set no save notice, but still send the full result to the control caller. A lookup that is still running during the switch opens nothing and answers with an error.
PRRT_kwDOU1ac_M7JKeKT: Fixed. The save error is kept apart from the photo shortfall and shown only while the library is still unsaved, so a save that recovered during the wait is not reported again. The shortfall and copy errors are unchanged.
PRRT_kwDOU1ac_M7JK9PS: Fixed. In the Flatpak the editor is looked for off the UI thread, and Edit In and Open Original then go on with the photos asked for, even if the selection was cleared or its active photo removed meanwhile. If the user chose other photos meanwhile, the copies are made without being selected (photo.editExternal's new `select: false`), so the photo they are on stays active, doesn't become the previous photo and gets no automatic version. Tests hold the lookup open while the user clears, changes, edits or deletes, with ids given or not.
PRRT_kwDOU1ac_M7JK9R-: Fixed. The Open Original toast now says how many originals were skipped and gives the first reason. It stays up as long as an error toast, and the mixed-selection test checks the message.
PRRT_kwDOU1ac_M7JQZFe: Fixed. In the Flatpak with an editor named, the lookup runs on a worker (shown as activity editorLookup); the action resumes with the photos asked for and the library it started in, and leaves the selection the user has then, and its previous photo, as they are. A test holds the lookup open while frames and commands run.
PRRT_kwDOU1ac_M7JQZFi: Fixed. The Open Original toast adds the skipped count and the first reason and stays up longer; the mixed-selection test asserts the message.
PRRT_kwDOU1ac_M7JQZFo: Fixed. The report after the start watch shows no toast when another library was opened meanwhile, shows the save error only while the library is still unsaved, and always sends the control reply.
PRRT_kwDOU1ac_M7JQZFr: Fixed. The reaper, the lookup reader and the timeout reaper all start through thread::Builder; a reader that can't start stops the command with an error, a reaper that can't start leaves the helper unreaped; tests with a failing spawner cover both.
REVIEW: Since the head these threads were written on, the lookup moved off the UI thread, and the later pushes make it act only on what was asked for: no photo means an immediate refusal, photos that left the library are left out (a named one is listed as skipped in Open Original), Edit In copies the photos named even when the selection was cleared meanwhile, and when the user chose other photos meanwhile the copies are made without selecting them, so their photo, its previous photo and its versions are left alone. Helper threads that can't start give an error instead of a panic, and the lookup shows in the activity list.

## PR title
Edit In and Open Original start the editor outside the Flatpak sandbox (#4609)

## PR body (full)
Fixes #4609

When LightCraft runs as a Flatpak, Edit in PhotoCraft always said PhotoCraft isn't installed. It looked on the sandbox's own PATH, desktop entries and home folders and ran `flatpak info` inside the sandbox, which has none of them.

What changes:
- LightCraft asks the computer outside its sandbox with `flatpak-spawn --host` (granted through org.freedesktop.Flatpak in both Flatpak manifests). Lookup order: PhotoCraft's Flatpak (user or system installation), then the host PATH, then (only if the PATH has none) its desktop entries, then an AppImage in ~/Applications or ~/.local/bin, the newest by version.
- PhotoCraft's Flatpak is started outside with the photo forwarded into its sandbox (`flatpak run --file-forwarding … @@ files @@`); any other program is started with the files as arguments. Arguments only, never a shell.
- The editor set in Settings ▸ External Editing and Open Original in Other Editor go the same way. A relative path there is refused; a name is looked up on the host PATH.
- An editor file outside the sandbox that the user can't execute (a downloaded AppImage not yet marked executable) is reported with what to do. The PATH lookup skips it, as a shell would.
- One Edit In or Open Original looks for the editor once, however many photos it opens. The lookup has a 3 second limit and stops at the first unanswered question; lookups run with `--watch-bus`, so a host program killed at the limit ends outside too. A flatpak-spawn that fails outright is reported as a host that couldn't be asked, never as a missing editor.
- When an editor is named (PhotoCraft or the one in Settings), the lookup runs on a worker, not the interface thread, and shows in the activity list. Edit In and Open Original answer `pending` and go on with the editor found, using the photos selected (or named) when they were asked for, whatever is selected by then. Photos that leave the library meanwhile are left out (Open Original lists a named one as skipped, "no such photo"). With no photo, Edit In is refused at once. If another library was opened meanwhile, nothing is opened and no toast is shown. With no editor named (the system default), both answer at once as before.
- Edit In's copies are selected only if the selection is still the one it was asked from. Otherwise they are made without being selected, so the photo the user is on stays active, does not become the previous photo for Paste Settings from Previous, and gets no automatic version.
- A start outside the sandbox is watched for up to 2 seconds on a worker. An editor that stops at once with an error (a script whose interpreter is missing, a program for another processor) is reported instead of counted as opened; one still running, or one that handed the file to a window already open, counts as opened and runs on. A control caller gets one final answer, once this is known.
- Helper threads that can't be started give an error instead of a panic.
- Paths only the sandbox has (/tmp, /var/tmp, /app) are refused with why, also when a link leads there; Open Original skips such an original with the reason and opens the others. Its message says how many originals were skipped and gives the first reason.
- Host paths are built with `/` on every system, since the host is always Linux.
- `photo.editExternal` now copies the photos a call names in `ids` or `id` even when nothing is selected (it used to be refused); with no ids, or an empty list, it is refused as before. It takes `select: false` to make the copies without changing the selection.
- Nothing else changes outside a Flatpak.

Tests:
- apps/lightcraft/src/editors.rs, against a fake host: each kind of install is found, in order; non-executable files, unreachable hosts, failed searches, hanging host commands, sandbox-only files and links, early start failures and threads that can't start are reported; the fake host rejects any path that isn't POSIX.
- crates/ui-egui/src/tests/masking.rs: several photos look for the editor once; a held lookup keeps the window answering; a table over Edit In and Open Original, with ids or not, while the user clears, changes, moves the active photo or deletes; the previous photo and versions of the photo the user went to are left alone; a watched start reports only what still holds after a save or a library switch.
- crates/engine/src/tests/xmp.rs: an edit copy of named photos needs no selection; `select: false` leaves the selection, previous photo and versions.

Not tested: a real Flatpak round trip, that is, editing a copy in the PhotoCraft Flatpak from a packaged LightCraft Flatpak and seeing the saved change, with a document-portal source and a file name with spaces. No Flatpak was available; the tests check the forwarding arguments.

Docs: What's New; install guide note; control protocol.

## Checks
Run (RUST_TEST_THREADS=2), on the final code unless said:
- cargo fmt --all -- --check: clean.
- engine lib: an_edit_copy 3 passed, external_edit 11, edit_copy 6, explicit 39: all passed.
- ui-egui lib: editor_lookup 4 passed (incl. the probe and the table), external 73 passed (1 ignored, pre-existing),
  edit_in 6, open_original 2, watched_start 1: all passed.
- lightcraft bin editors: 29 passed.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -- -D warnings: only the 20 known
  drop_non_drop errors in ui-egui test files this change doesn't touch; nothing in engine or in the changed files.
- cargo xtask layers: OK.
- cargo xtask parity: OK.
- cargo xtask wasm: failed at first because the wasm32 target was not installed here (error in lightcraft-wincolor:
  "can't find crate for std"); after rustup target add, cargo check --target wasm32-unknown-unknown -p
  lightcraft-engine -p lightcraft-ui-egui -p lightcraft-web builds, with unused-import/variable warnings only in
  files this change doesn't touch. The full xtask wasm was not rerun.
Not run: cargo xtask ci (and --quick), the full ui-egui suite (runs out of memory here), mcp crate tests (MCP lists
no per-command parameters, so nothing there names `select`), a real Flatpak round trip.

## Follow-ups
- Nit (not fixed: not a few lines at its cause): two Edit Ins of the same photos while the first lookup runs each
  pin those photos, so two sets of copies are made and opened (crates/ui-egui/src/menus/files.rs edit_in_inner,
  Lookup branch). Scenario: Flatpak, editor named, press Edit In twice before the host answers. Fix would be one
  pending lookup per action that a second press joins or is refused by, which needs state in app.tasks keyed by
  the photos; a follow-up.

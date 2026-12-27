# 6988-d6: Edit In from the Flatpak, review round on #6988 (findings of the d5 reviews)

Branch: claude/6988-d6
Head: a919b80f89fbd3d46f7a5ff6911017b9325a4074 (one commit)
Base: fa24edd90a9699aab22451d43de3ecdbd728a9cd (claude/6988-d5; no merge of main)

## Root causes
1. Finding 1 (empty selection): pin_targets pinned nothing when there was nothing to act on, so the lookup ran and
   the copies were of whatever was selected when it ended.
2. Finding 2 (photos gone during the lookup): pinned ids bypass Session::selected's presence filter, so a photo that
   left the library reached edit_copy and failed "no photo N". Looking once more: Open Original's Flatpak path had the
   same mistake one level up. It fixes its files when asked, so the original of a removed photo still opened. Fixed
   here too, because it is the same mistake.
3. run_until (new code, runs on the lookup worker) started its reader and its reaper with std::thread::spawn, which
   panics when no thread can be made. The worker then died and the control reply was dropped.

## What changed
- crates/ui-egui/src/menus/files.rs
  - pin_targets: with no photo to act on (nothing selected and no active photo, or `ids: []`), Edit In is refused at
    once with the engine's own message (no_photo_to_edit runs photo.editExternal with no photos: it can only refuse).
    Nothing is looked for. It returns whether the ids came from the selection.
  - still_there: when the lookup ends, ids taken from the selection are cut to the photos still in the catalog, as
    Session::selected does. The others go on. With none left, the same engine refusal is given. Ids the caller named
    stay as given, as on main.
  - originals_still_there: Open Original's files of photos gone meanwhile are left out. With none left it returns
    main's "no photo selected", or nothing_to_open when only skipped originals remain.
  - The lookup task now has an activity row (kind `editorLookup`, label "Looking for the editor").
- apps/lightcraft/src/editors.rs: run_until -> run_until_with(spawn). The reader and the reaper are started by a
  SpawnThread (thread::Builder in production; the SpawnReaper type is now SpawnThread). If the reader can't start,
  the command is killed and the result is None, which is no answer. host_launcher turns that into "the computer
  couldn't be asked for the editor outside LightCraft's Flatpak sandbox", the lookup's error, so the control caller
  gets that reason. If the reaper can't start, it is ignored.
- docs/control-protocol.md: the Flatpak sentence now holds only when an editor is named (the system default is
  answered at once). It also names the activity row and covers the empty / gone-meanwhile cases.
  docs/background-tasks.md: a row for the lookup task.
- Point 4 (canonicalize on the interface thread): not done. Open Original's originals() already calls
  engine::open_path::openable on the interface thread for every original, on main and unchanged. That call does
  std::fs::metadata and canonicalize on the same path before refuses() runs. A stalled share therefore holds the
  window in openable first, so moving only refused_on_host's canonicalize off the thread would not keep the window
  answering. Moving originals() to a worker would change the native path as well, which point 4 rules out. Edit In
  likewise writes its copies next to the originals on the interface thread (engine render, main).

## Neighbour list
- Edit In with the PhotoCraft or other editor, from the menu, shortcut, context menu or control channel / MCP
  connect: changed (Lookup branch only). The Found and None branches (native, system default, web, CLI) are not
  affected: they don't pin and run at once as on main.
- Open Original from the menu, context menu or control: changed (Lookup branch only). Native is not affected.
- Engine photo.editExternal: not changed. It is only called with no photos to get its refusal; edit_external fails
  on an empty target list before doing anything.
- Session::targets / selected / has_active: not changed. Their rule is now followed by the resume step.
- Ids the caller named (`ids`/`id`): covered. They are not filtered for Edit In, as on main (a named missing photo
  still fails "no photo N"). Open Original filters every file; see the differences below.
- run_on_host callers: host_env, first_host_file, find_photocraft_on_host and desktop-entry reads all go through
  run_until, so all are covered. run_until's own tests are unchanged and pass.
- watch_starts' reaper: covered (same SpawnThread type, behaviour unchanged).
- Library switch during the lookup: covered by the d5 guard before resume. Not affected.
- Control reply: still exactly one. The early refusal returns Err before look_up_then takes reply_later.
- Undo or redo during the lookup: an undo of an import removes the photo, which is covered. A redo that brings a
  photo back before the lookup ends keeps it, as selected() would.
- wasm/web: check_editor is None. Not affected; the wasm check is clean.
- Activity stack: a Cancel::No row for at most 3 s. The headless settle waits for tasks as before.

## Tests (each run with its part reverted)
- ui-egui tests::masking::an_editor_lookup_edits_only_the_photos_still_there (new):
  - With nothing selected and no active photo, the control call is answered at once with the exact text the
    engine gives for an Edit In of none. No lookup runs (counter 0), no activity row appears, and photos selected
    afterwards are not copied.
  - Two selected photos, one removed during the lookup: the other is copied and there is no notMade.
  - The only photo removed: refused with the same text as with none, and no copy is made.
  - Open Original of two files, one removed meanwhile: only the other opens. The only one removed: refused with the
    same text as an Open Original of none.
  - The activity row shows while the lookup runs and ends with it.
  - Reverted runs:
    - Item 1 reverted (pin_targets returns Ok when empty): fails ("answered" not received; the lookup ran instead).
    - still_there removed: fails ("notMade: no photo 2").
    - originals_still_there removed: fails (both originals opened).
- lightcraft editors::tests::a_host_question_without_a_thread_is_no_answer (new): with a spawner that fails, the
  question returns None at once (well before the deadline), the command is stopped (its delayed marker file never
  appears), and host_launcher reports "couldn't be asked".
  - Half-right fix tried: return None without killing the child. It fails ("the question was stopped").
  - A full revert can't be run: std::thread::spawn can't be made to fail, and the seam is part of the fix.
- Half-right versions not tried: checking only the first pinned id, and allowing slack in the refusal text. The
  assertions compare the whole id list and the exact engine text, so both would fail by reading.

## Every way in whose result now differs from main (merge base 47d9fef1)
Native (Windows, macOS, Linux outside a Flatpak), web and CLI: as in the d5r review (items 1 to 5 there); nothing in
this commit changes them.
Flatpak, editor named:
- Edit In with nothing selected, over control: now the same as main (refused at once, main's message). The d5
  difference is gone.
- Edit In, a selected photo removed during the lookup: it is left out and the others are copied, as main's
  selection would. The d5 failure "no photo N" is gone. Remaining difference: if the removed photo is the active
  one, or the selection is cleared during the lookup, the engine's has_active refuses Edit In ("not available right
  now: no photo selected") although other pinned photos remain. Main would refuse the same way for the same state
  at run time, but on main there is no window in which to change it. See the follow-ups.
- Open Original, a photo removed during the lookup: left out (main: not opened either). A photo named in `ids` and
  removed meanwhile is now left out silently. Main would list it in `skipped` as "no such photo".
- A computer that can't start a thread: the lookup ends with "the computer couldn't be asked ..." (toast and control
  error). d5 panicked on the worker and dropped the reply. Main had no lookup.
- An activity row "Looking for the editor" while the lookup runs (up to 3 s). New.
- The other Flatpak differences (host lookup, refused relative path, /tmp originals skipped, library switch) are
  as in the d5r review, items 6 to 9 and 12.

## Checks
Run on the final code (head a919b80f8):
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft -p lightcraft-ui-egui --all-targets -- -D warnings: the only errors are the 20 known
  drop_non_drop errors in ui-egui test files this change doesn't touch (icon_button_tests.rs, tests_text_button.rs,
  date_picker/interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs). With
  -A clippy::drop_non_drop: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web: clean.
- lightcraft bin, filter editors, RUST_TEST_THREADS=2: 29 passed.
- lightcraft-ui-egui lib, RUST_TEST_THREADS=2:
  - external: 73 passed, 1 ignored (the ignore was already there)
  - edit_in: 6 passed
  - open_original: 2 passed
  - watched_start: 1 passed
  - editor_lookup: 2 passed
Not run: cargo xtask ci (and --quick), the full ui-egui suite (it runs out of memory here), and a real Flatpak round
trip (no Flatpak host here).

## Follow-ups
- crates/engine/src/cmd/convert.rs:1235 (photo.editExternal enabled = has_active): Edit In with pinned or named ids
  is refused when the active photo is gone or nothing is selected, although the named photos exist.
  Scenario (Flatpak): select A and B with A active, choose Edit In, then undo A's import during the 3 s lookup.
  Edit In is refused, and B gets no copy.
  The same happens on main over control: library.select {ids: []}, then photo.editExternal {ids: [B]} is refused
  "not available right now". A possible fix is explicit_targets: true for that command, as develop commands have.
- crates/ui-egui/src/tasks.rs poll: a worker that dies still drops the control reply sender. This was already the
  case before this change.
- Native find_photocraft still runs on the interface thread (already the case before this change).

## Replies
No review thread's text changes from the d5 replies. If the maintainer asks about the review points:
- Point 4: "The canonicalize in refused_on_host stays on the window's thread. Open Original already reads and
  resolves each original there before it (open_path::openable, unchanged from main), so moving only this call
  would not keep the window answering on a stalled share. Moving the whole resolve would change the native path."
REVIEW: This push fixes the last review points on the Flatpak lookup. An Edit In with no photo is refused at once,
before the editor is looked for. Photos that leave the library during the lookup are left out of Edit In and Open
Original, and the others go on. The lookup's helper threads report "couldn't be asked" instead of panicking when
none can be started. The lookup shows in the activity list.

## PR body: sentences for the final state
- "In the Flatpak, when an editor is named, the editor is looked for on a worker, not the interface thread, and shown
  in the activity list. Edit In and Open Original answer `pending` and go on with the editor found, using the photos
  selected when they were asked for. Photos that leave the library meanwhile are left out. With no photo, Edit In is
  refused at once. A control caller gets one final answer. If another library was opened meanwhile, nothing is
  opened and no toast is shown. With no editor named (the system default), both answer at once as before."
- "Open Original's message says how many originals were skipped and gives the first reason."

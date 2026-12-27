Reviewed: 16396ddee88c63128ae424b5ee8cf610da2e1621
Verdict: CLEAN

Review of pull request #6988 (Edit In / Open Original from the Flatpak) at claude/6988-d10, whole diff against merge base 5c895eda8 (upstream main), newest commit 16396ddee read with care.

Neighbour list (made before reading the author's report)
- Open Original on every way in: menu/shortcut/context menu (open_original_in), control channel and MCP --connect (engine.execute -> app.run, reply_later), web (check_editor None), native launcher (EditorCheck::Found), Flatpak host lookup (EditorCheck::Lookup).
- Refusal inputs: no photo, too many (51, MAX_ORIGINALS), demo photo, missing file, unreadable type, unknown named id, mixed selections; crossed with no editor check, editor not installed, foreign `app`, host lookup.
- Edit In on the same ways in: native order (requested_editor, check, engine) and Flatpak (requested_editor, check -> Lookup, pin_targets, resume, still_there).
- State across the wait: only PinnedPhotos ids cross; files worked out again at the resume (rename, move, offline, undo of import, delete, library switch).
- Disk work on the window's thread: openable() stats in originals().
- Maintainer's four points: lookup off the window's thread; skipped originals in the toast; deferred notice vs a recovered save and a switched library; thread creation failure (lookup reader, watcher, both reapers).
Compared with the author's list: same places; the author also lists the menu enabled() predicate (untouched). Nothing missing.

Root cause
- d9's finding (Open Original asked the editor before the photos): my own cause, found before reading the author's: at d9 open_original_inner made originals() the only place that both derives paths and decides "nothing to open", and moved it past the check so paths would not cross the wait; the refusal moved with it. d9 patched one form back (unknown named ids, a partial check in pin_originals).
- The fix (files.rs:596-613) calls originals() once right after pin_originals, before requested_editor and check_editor, on every path; the None/Found arms use that result (disk touched once), the Lookup arm drops it and works the files out again at the resume (only ids cross, as d9). The partial check in pin_originals is removed. One rule, at the place the order is decided: the cause, not a symptom.
- Tried by other paths/inputs (test run on this head, see checks): demo/missing/unknown, named and active, x no check / not installed / foreign app / host lookup: every cell gives main's text, no lookup row, no pending reply. Order vs main (main files.rs:407-441: targets, none/too many, file pass, requested_editor, check) is now identical; native Found reuses the first result. Edit In native: requested_editor -> check -> engine, as main (files.rs:291-296). Control/MCP and menu share open_original_in/edit_in, so no way in differs.
- Half-right fixes tried: files.rs reverted to d9 -> new test fails (masking.rs:3125, refused with the editor's text). Early refusal but the first result carried across the wait (resume uses the ask-time files) -> open_original_takes_the_files_as_they_are_once_the_editor_is_found fails (masking.rs:2721). So the tests pin both halves.
- Maintainer's four points on this head (unchanged by the newest commit, re-read): lookup runs through look_up_then/tasks::spawn (files.rs:397-432), editors::check_in only returns a closure in the Flatpak (editors.rs:44-51); toast_originals counts skipped and names the first reason (files.rs:684-708); EditInReport::finish and the Open Original watch gate the toast on library_generation and drop not_saved once session.unsaved() is None (files.rs:526-531, 654-660), the control reply is still sent; reaper, lookup reader and timeout reaper use Builder::spawn via SpawnThread (editors.rs:160-171, 552-589), a failed reader kills the command and answers None, a failed watcher task answers the caller now (files.rs:495-499, 664-668). All true.

Findings
None.

Regression pass (whole diff vs main; inputs whose result differs)
- Open Original, native and system default (check Found or None): refusal texts and order for no photo, too many, demo, missing file, unknown id, foreign app, editor not installed: no difference from main (table in the new test, run). With something to open: same files, same commands (Found.open_all vs main's open_all_with), one launcher lookup fewer; toast adds the skipped count and uses the error toast when something was skipped: intended (thread JK9R-).
- Open Original, Flatpak: lookup on a worker, pending reply, files found again at the resume, sandbox-only paths skipped, starts watched: intended. A call with nothing to open is refused at once with main's text, no lookup.
- Edit In native: same order and commands as main. Flatpak: no photo refused before the lookup; named ids not checked until the engine runs after the lookup; copies not selected when the selection moved (select:false): intended.
- engine photo.editExternal: named ids copied with nothing selected (explicit_targets): intended, documented; `ids: []` gives main's refusals; new `select` param, default = main, non-bool refused.
- control.rs: the three commands take reply_later; answered at once unless a task took it, as main for native.
- Docs, manifests, parity row: match the code.

Nits
- Edit In in the Flatpak refuses "no photo selected" before the editor (a lookup would be pointless), while native Edit In refuses on the editor first (as main). The author's neighbour line "Edit In ... Same order as main" holds for native only; in the Flatpak main had no host lookup. Not a loss of anything; consistent with Open Original's new photos-first order.
- Edit In in the Flatpak with only named ids the library doesn't have starts a lookup (pending, activity row) and is refused after it; Open Original refuses that at once now. Harmless; pin_targets could check the catalog as originals() does.
- When the watcher task can't be created, Open Original answers "Couldn't open the editor: Starting the editor: could not start: ..." (files.rs:664-668) though the helper was already spawned and the editor may be running; "couldn't be confirmed" would be truer. Thread-limit case only.
- Open Original in the Flatpak stats the originals on the window's thread twice (at ask, as main, and again at the resume, files.rs:607). The second is what keeps paths from crossing the wait (the d8 finding) and a mount that hangs already stalls the first, as on main.
- Reply line JK9PS: "a call with nothing to open is refused before any lookup starts" is true for Open Original; say "an Open Original with nothing to open" so it isn't read for Edit In's named-unknown case.

Out-of-scope follow-ups
- Open Original stats originals on the window's thread (main the same, crates/ui-egui/src/menus/files.rs open_originals on main): a hung network mount stalls the window.

Checks run (RUST_TEST_THREADS=2, rustc 1.98.1 as installed; rustup update not run)
- cargo fmt --all -- --check: clean. No CRLF in the diff; no stray files; no new vendor names in new prose or the commit message.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- lightcraft-ui-egui lib tests on the head, filters editor_lookup (4), edit_in (6), open_original (4), watched_start (1): all passed.
- New test with files.rs reverted to d9 (86626eed4): fails at masking.rs:3125. Half-right variant (first result carried across the wait): open_original_takes_the_files_as_they_are_once_the_editor_is_found fails at masking.rs:2721.
Not run: clippy --tests and for the desktop app (newest commit touches only ui-egui files.rs and a test file), the desktop app's editors tests and engine tests (untouched by the newest commit; reviewed at d9), wasm check (no shared code changed in the newest commit), xtask ci, full ui-egui suite (OOM here), a real Flatpak round trip.

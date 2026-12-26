Reviewed: fa24edd90a9699aab22451d43de3ecdbd728a9cd
Verdict: CLEAN

Pull request #6988 (Edit In / Open Original from the Flatpak), whole branch claude/6988-d5 against merge base 47d9fef1, newest commits 5420a788b and fa24edd90 read most closely.

Neighbour list (mine, made before the author's report)
- Callers of CheckEditorFn: Edit In (PhotoCraft and other editor; menu, shortcut, context menu, control channel), Open Original (same ways in); desktop wiring apps/lightcraft/src/session.rs; web wiring apps/lightcraft-web/src/web.rs (None); tests that set check_editor.
- services.open_with / open_all_with users that bypass the check (Open SAM model folder: default launcher, unaffected).
- Control reply plumbing: control.rs `later` ids, tasks.reply_later handed through the lookup, the start watch and its spawn failure; exactly one reply; control_server await_reply on a dropped sender.
- State that can change while the lookup runs: selection, the editor setting, file settings, a library switch, undo removing a photo, a second Edit In, quitting, a save that recovers or fails.
- Programs started: flatpak-spawn --host lookups (find, head, printenv, flatpak info) with the 3 s budget, host starts (HostProgram, HostFlatpak), the 2 s start watch and the reaper thread; native paths unchanged.
- Toasts: delayed toasts after a library switch, toast_once_saved, Open Original skipped notes on native too.
- wasm (tasks run inline; check_editor is None there), headless settle waiting on tasks.
The author's list covers all of these; nothing missing with a real scenario.

Each point at its root
- Discovery off the interface thread (maintainer P2): settled at the root. check_in returns Lookup only in a Flatpak with an editor named; the closure computes its deadline when it runs, on the worker. Both actions fix editor, file settings and photos at ask time (pin_targets; Open Original resolves files first). One reply: look_up_then takes reply_later, lends it to resume so the start watch can take it, and sends otherwise; a task that can't start gives it back and errors at once. Native and default-editor paths stay Found, unchanged.
- Skipped originals in the toast (P3): done on the immediate and watched paths; the mixed test asserts the note.
- Reaper thread: Builder::spawn, error ignored, watch result kept.
- Library switch: guarded at lookup (nothing made or opened, error reply, no toast) and at both watch callbacks (reply sent, no toast, no toast_once_saved).
- Save recovered: not_saved shown only while session.unsaved() is Some; the older synchronous test (masking.rs ~1828) still requires the save error in the toast, so dropping it outright would fail.
- Reply lines: true as written.

Tests against half-right fixes
- a_slow_editor_lookup_keeps_the_window_answering fails without pin_targets (selection changed during the lookup), without the lookup guard (Open Original would open, Edit In would toast "no photo"), and hangs with the lookup on the UI thread. Temp dirs are per-test and per-pid: no race at RUST_TEST_THREADS=2.
- a_watched_start_tells_only_what_still_holds covers both watch guards and the save filter.
- The reaper test was not run reverted (seam added by the fix), as the author says.

Findings: none blocking.

Nits
1. apps/lightcraft/src/editors.rs:550 and :563: run_until still starts its reader and reaper with std::thread::spawn, which panics when the system can't make a thread. That code now runs on the lookup worker, outside the dispatch catch_unwind: the task ends as "Looking for the editor failed" and a control caller gets "the app dropped the request" instead of the lookup's reason. Same class as the reaper thread just fixed; use thread::Builder and return None (no answer) on error.
2. crates/ui-egui/src/menus/files.rs:355: the lookup is a quiet task (kind None): up to 3 s with no sign that anything is happening after choosing Edit In. An activity row ("Looking for the editor") would tell the user and discourage a second press, which makes a second set of copies.
3. crates/ui-egui/src/menus/files.rs:319: with nothing selected or active (control channel only; the menu is disabled then), pin_targets pins nothing and the photos are those selected when the lookup ends. Failing early with "no active photo" would match the docs' "photos selected when the command was asked for".
4. crates/ui-egui/src/menus/files.rs:654: any skipped original now makes the toast error-styled, also natively (a selection with one demo photo). Intended by the P3 answer; noting the ordinary-case change.

Out-of-scope follow-ups
- crates/ui-egui/src/tasks.rs poll: a worker that dies drops the control reply sender, answered only with the generic "the app dropped the request" (author's follow-up too; pre-existing).
- Native find_photocraft still runs on the UI thread (author's follow-up; pre-existing).

Checks run
- cargo fmt --all -- --check: clean.
- cargo test -p lightcraft-ui-egui -p lightcraft --no-run, then the built binaries with RUST_TEST_THREADS=2: ui-egui lib filtered to editor, edit_in, open_original, watched_start, external: 139 passed, 0 failed, 1 ignored; lightcraft bin filtered to editors: 28 passed.
Not run: clippy, wasm check, the full ui-egui suite, cargo xtask ci, revert runs of the new tests (settled by reading), a real Flatpak round trip (no Flatpak host here).

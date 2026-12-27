Reviewed: fa24edd90a9699aab22451d43de3ecdbd728a9cd
Verdict: NOT CLEAN

Regression pass, pull request #6988 (claude/6988-d5, all six commits) against merge base 47d9fef1. Every way into Edit In (PhotoCraft, other editor) and Open Original: menu, shortcut, grid context menu, control channel / MCP connect; native Windows, macOS, Linux, and Flatpak; one, several, missing and demo photos. No change was made to the branch.

Neighbour list (mine)
- Callers: menus/run.rs:2323-2325 (the three ids), panels/grid.rs:1874-1882 (context menu), shortcuts, control.rs execute (the `later` ids), ui.menu.invoke / ui.key over control.
- Services: desktop session.rs:76-78 (open_with, open_all_with, check_editor), web.rs:351-353 (all None), CLI headless (Services default, check_editor None), Open SAM model folder (open_with, default opener only).
- Engine: photo.editExternal target resolution (Session::targets / selected), its 50-photo cap, edit_copy errors and notMade, notSaved and Session::unsaved.
- State during the wait: selection, library switch, undo/removal of a photo, a save that recovers, a second press, quit.

What differs from main, input by input
Native (Windows, macOS, Linux outside a Flatpak):
1. Edit In, any editor, one or many photos: same copies, same open command per copy (open_in on the launcher found once, instead of open_with re-running launcher per copy), same toasts and result. PhotoCraft is looked for once per action instead of once per copy plus once in the check: intended (fewer lookups, same answer).
2. Open Original: same files, same single start (found.open_all = open_all_in = old open_all_with on the desktop, which always set open_all_with), same all-or-nothing error. refuses() is None natively. No difference in what opens.
3. Open Original toast with any skipped photo (demo, missing file, unread type): text now appends "1 original skipped: <why>" / "<n> originals skipped; the first: <why>" and is error-styled (kept up longer); before, a plain toast with the count opened only. Text intended by the P3 review point; the error styling is the author's choice (earlier nit 4). Not a regression.
4. Control channel: the three ids now set reply_later; natively nothing takes it, so execute answers wrap(r) synchronously exactly as before (control.rs:595-603). Same reply.
5. Errors: missing PhotoCraft, refused `app`, no photo, nothing to open: same messages, same order (check before any copy; Open Original resolves originals before the check as on main).
Web and headless CLI: check_editor None, unchanged.

Flatpak (Linux/FreeBSD with /.flatpak-info):
6. Editor named (PhotoCraft or a program): looked for outside the sandbox on a worker (up to 3 s), answered pending, then started with flatpak-spawn --host and watched 2 s. On main PhotoCraft was "isn't installed" and a named program was spawned inside the sandbox (usually failing to start). Intended by #4609.
7. A named editor given as a relative path, or one that exists only inside the sandbox (/app, runtime /usr): main tried it in the sandbox; now refused with "give the editor's full path" / "wasn't found on this computer". Intended (the editor runs outside).
8. System default (no editor named): Found at once, xdg-open in the sandbox via the portal, as on main. Unchanged.
9. Open Original of a file under /tmp, /var/tmp, /app (or a link into them) with a host editor: skipped with the reason, others still open. New; intended.
10. Edit In with nothing selected and no active photo (control only; the menu is disabled): main failed at once ("no active photo"); now pin_targets pins nothing, the lookup runs, and the copies are of whatever is selected when it ends (or the same error, toasted up to 3 s later). See finding 1. Earlier nit 3: this is a difference against main, Flatpak only, control only.
11. A pinned photo removed while the lookup runs (undo of its import, a remove from the library): main resolved the selection when it ran, which skips a photo no longer there (Session::selected filters on catalog presence); now the pinned id reaches edit_copy and fails "no photo N" (convert.rs:622): the whole Edit In fails if it is first, otherwise it and every later photo go to notMade. See finding 2.
12. Library switched during the lookup or start watch: nothing opened, error reply, no toast. New, intended.

Earlier review's nits against main
- Nit 1 (run_until's std::thread::spawn, editors.rs:550 and :563): not a regression. run_until and the whole host lookup are new; main had no such thread. It is a never-crash gap in new code (a panic on a worker that can't make a thread becomes "Looking for the editor failed" plus a dropped control reply), still worth thread::Builder.
- Nit 3: a regression against main only in the Flatpak lookup path with an empty selection over the control channel (item 10). Not on native, not from the menu.

Findings (both low, Flatpak lookup path only, inside its 3 s window)
1. crates/ui-egui/src/menus/files.rs:319-329 (pin_targets): with no ids and nothing selected, nothing is pinned. Scenario: an agent calls photo.editInPhotoCraft with an empty selection, then selects photos while the host lookup runs: copies are made of photos the call never named. Fix: when targets() is empty, fail at once with the engine's "no active photo" (or pin `ids: []` so editExternal fails the same way after the lookup).
2. crates/ui-egui/src/menus/files.rs:326 with crates/engine/src/cmd/convert.rs:622: pinned ids bypass Session::selected's presence filter. Scenario: select 3 photos, Edit In, undo the import of the first during the lookup: Edit In fails "no photo N" and makes no copies, where main (resolving at run time) would copy the other two. Fix: when resuming, drop pinned ids the catalog no longer has (as selected() does), or pin through the same filter at resume.

Nits
- docs/control-protocol.md:56: "When LightCraft runs as a Flatpak, these three are answered once it is known whether the editor ... started": with no editor named (system default) they are still answered at once.
- apps/lightcraft/src/editors.rs:591 (refused_on_host): std::fs::canonicalize per original runs on the interface thread in Open Original (files.rs:711); on a stalled network mount it can hold the window, the thing the P2 change set out to avoid. Flatpak only.

Out-of-scope follow-ups
- Pre-existing clippy failures with this toolchain (drop_non_drop) in crates/ui-egui/src/widgets/icon_button_tests.rs, tests_text_button.rs, date_picker/interaction_tests.rs, panels/edit/point_color_controls_tests.rs, panels/right/history_sdk_action_tests.rs: files this PR doesn't touch.

Checks run
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft --all-targets -D warnings: clean.
- cargo clippy -p lightcraft -p lightcraft-ui-egui --all-targets -D warnings: 20 errors, all drop_non_drop in the untouched test files above; none in changed files.
- cargo test -p lightcraft --bin lightcraft editors, RUST_TEST_THREADS=2: 28 passed.
- lightcraft-ui-egui lib test binary, RUST_TEST_THREADS=2, filters edit_in 6, open_original 2, watched_start 1, editor_lookup 1, external 73 passed (1 ignored), 0 failed.
Not run: wasm check, cargo xtask ci, full ui-egui suite (runs out of memory here), revert runs (no code changed by this review), a real Flatpak round trip (no Flatpak host here).

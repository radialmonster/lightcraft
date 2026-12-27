Reviewed: 8c2f578e90ed1f59d7c6b03e277fcbced64ccb8c
Verdict: NOT CLEAN

Pull request #6988 (Edit In / Open Original from the Flatpak, #4609) reviewed as a whole at claude/6988-d8 against merge base 47d9fef1; the newest commit 8c2f578e9 read with care.

Neighbour list (made before reading the author's report)
- photo.editExternal and its new `select`: every caller (menu, shortcut, grid menu, native Edit In, Flatpak resume, control channel, MCP connect, headless MCP/CLI, journal replay); a non-bool `select` passed through photo.editInExternal (params other than `app` are copied over).
- Session::run_command's depth-0 bookkeeping on an active-photo change (previous_active, auto_version) and the steps inside edit_copy that select (stack.group selects its top; library.import's album branch).
- The kept selection after stacking: an original in the kept selection that ends up under its copy (stack expanded, so still shown).
- partial failure (notMade), first copy fails, duplicate render reusing an existing copy, undo of Edit In.
- The deferred resume: selection unchanged / cleared / changed / changed and back / active moved / active removed; library switch; save recovering during the 2 s watch; thread creation failure.
- State captured before the lookup and used after it: Edit In's pinned ids; Open Original's ids AND resolved file paths and skip list (rename, move, folder move, file going offline meanwhile).
- Two Edit Ins / Open Originals during one lookup.
- Text from disk on the host that can become a command or argument.
The author's list has all of these except Open Original's paths captured before the lookup, which is where finding 1 lives.

Findings
1. (Medium: a photo's original can be mixed up with another photo's file) Open Original in the Flatpak opens the file paths resolved before the editor lookup, not the photo's file when the lookup ends.
   crates/ui-egui/src/menus/files.rs:596 (originals() resolves paths before the lookup), :606-610 (the resume reuses `files`), :621-637 (originals_still_there checks only that each id is still in the library).
   Scenario (confirmed by a probe test on this head, local only, not pushed): photos x (x.png) and y (y.png). Select x, Open Original with an editor named (lookup pending). Meanwhile photo.rename x to "q" and y to "x" (or a `{seq}` re-numbering rename of a folder, a folder.move, an agent over the control channel). Release the lookup. Result: {"opened":[{"id":1,"path":".../x.png"}]} and the editor is handed .../x.png, which is now y's file. The user edits and saves y's raw believing it is x. The same capture also opens a file that went missing or offline meanwhile and reports it as opened. On main there is no window between asking and opening. Edit In does not have this: it pins ids and reads the catalog when it resumes.
   Root-cause fix: pin the photo ids (as Edit In's pin_targets does, keeping whether they were named) and run originals() at the resume for those ids, so paths, openable() and the skip reasons are worked out from the catalog as it is then; originals_still_there is then not needed (a removed photo is already "no such photo" in originals()). Test: the probe below, plus a missing-file-meanwhile case.
   Probe (crates/ui-egui/src/tests/masking.rs, built like an_editor_lookup_leaves_the_previous_photo_alone): import x.png, y.png; select x; engine.execute photo.openOriginalInExternal {}; wait for editorLookup; exec photo.rename {ids:[x], template:"q"} then {ids:[y], template:"x"}; release; assert the handed paths do not include y's current path (and equal x's current path). Fails on this head: handed [".../x.png"] = y's file.

Root cause
- Newest commit (d7 review finding 1: previous photo and automatic version left behind by restoring the selection after the copies were selected). My own trace before reading the author's: run_command (crates/engine/src/lib.rs:1383-1387) records previous_active and auto-versions when the active photo changes at depth 0; edit_external chose the selection unconditionally, and its stacking (organize.rs:220 via stack_on_top) also selects. The fix moves the decision into the command (`select`, convert.rs:581-585, kept selection restored at :614), so the wrong state is never made and run_command sees no active change. That removes the cause; the stacking leak is covered by `kept`. Probed other paths: the selection changed and back (select true, previous photo = x, as main), active removed (select false), named ids, a caller passing `select` itself (the resume only forces false). No other deferred resume in the diff runs a command that changes the active photo (Open Original never selects). Root fix.
- Finding 1 above is a separate cause the PR added: the deferred Open Original acts on derived state (paths) captured before the wait instead of re-deriving it from the photo ids it pinned. originals_still_there is a check added at one place (presence only) on top of that captured state, so it is the symptom-shaped part; the fix belongs where the paths are resolved.

Nits
- A non-bool `select` passed to photo.editInExternal in the Flatpak is refused only after the lookup (the engine checks it), natively at once. Harmless.
- Two Edit Ins of the same photos during one lookup each pin those photos; the second usually reuses the first copy (same bytes, convert.rs edit_copy) and opens it again. Main also makes and opens two files on a double press. No loss; listed as the author did.
- EditInReport::finish shows the captured save error when the library is still unsaved, even if the reason has since changed. Cosmetic.

Regression pass (whole diff; inputs whose result differs from main)
Native, web, CLI:
- Edit In / Open Original: the editor is looked up once per action; same launch commands (open_in/all_command refactor, Windows explorer, macOS open -a). Same.
- photo.editExternal with ids/id and nothing selected: main refused, now copies the named photos. Intended. Named missing id: "no photo N" instead of "not available". Intended. ids []: main's text. Same.
- photo.editExternal `select: false`: new, leaves the selection, previous photo and versions. `select` not bool/null: refused before any copy (was ignored). Intended; no existing caller passes it (grep).
- select absent/true: final selection = copies, as main (stacking's in-between selection was overwritten on main too).
- Open Original toast: skipped count and first reason, error-style, native too. Intended (JK9R-).
- Edit In toast drops notSaved once saved meanwhile (native: same frame, so same).
Flatpak, editor named:
- Lookup on a worker, activity editorLookup, pending reply. Intended.
- Empty selection: refused at once. Same as main.
- Selection cleared / active removed meanwhile: acts on the photos asked for. Intended.
- Selection changed meanwhile: copies made with select:false; previous photo and versions untouched (fixed this round). Intended.
- Photos removed meanwhile: left out; all gone: refused. Intended.
- Open Original with a photo renamed/moved/offline meanwhile: opens the old path (finding 1).
- Library switched meanwhile: nothing opened, error reply; watch outcome after a switch: no toast, full reply. Intended.
- Thread creation failure: error, no panic. Intended.
Flatpak, system default: answered at once as before. Same.

Text from disk that can become a command or argument (Flatpak; native lookups are main's, unchanged)
- Host printenv: PATH dirs and HOME/XDG dirs used only when they start with `/` (on_host_path, desktop_entry_dirs filtered before `head`, HOME filtered). They become `find`/`head` operands, never options.
- Desktop entries ($XDG_DATA_HOME, XDG_DATA_DIRS/applications/<id>.desktop): only the first token of Exec= is taken (desktop_exec), only if its file name contains "photocraft", and only an absolute path or a bare name joined onto absolute PATH dirs (on_host_path); first_host_file keeps candidates starting with `/` and confirms each with find -type f/-executable. So a desktop entry can choose which PhotoCraft-named executable is started, but cannot add arguments, options or a shell. Someone who can write the user's ~/.local/share/applications can already run code as the user.
- AppImage search: names from find in ~/Applications and ~/.local/bin, kept only if in those folders and named *photocraft*.appimage. A file name with a newline could forge a listed line, but only one inside those folders with such a name, which then has to exist and be executable to run. No new reach.
- The editor in Settings: user-chosen; control/MCP cannot choose another (requested_editor). Relative paths refused.
- Photo paths given to the editor: absolute (openable), so never options; `@@` framing for flatpak run --file-forwarding is safe with absolute paths. No `sh -c` anywhere.
Nothing found that runs a program the user didn't choose.

Threads in threads/6988.md, settled on this head
- PRRT_kwDOU1ac_M7JKeKP: settled (watch_starts reaps through the passed spawner, spawn_reaper uses thread::Builder, failure ignored; editors tests pass).
- PRRT_kwDOU1ac_M7JKeKR: settled (look_up_then and EditInReport::finish / Open Original's watch gate on library_generation; reply always sent).
- PRRT_kwDOU1ac_M7JKeKT: settled (not_saved shown only while session.unsaved() is Some, files.rs:531).
- PRRT_kwDOU1ac_M7JK9PS: lookup is off the UI thread and the resume checks library and pinned photos; but Open Original's resume still uses paths resolved before the wait (finding 1), so "resume the action with the resolved editor" is right for Edit In and not fully for Open Original.
- PRRT_kwDOU1ac_M7JK9R-: settled (toast_originals adds count and first reason; mixed-selection test asserts it).
- PRRT_kwDOU1ac_M7JQZFe: as JK9PS (finding 1 is in the selection/state-used-to-start-it part for Open Original).
- PRRT_kwDOU1ac_M7JQZFi: settled.
- PRRT_kwDOU1ac_M7JQZFo: settled.
- PRRT_kwDOU1ac_M7JQZFr: settled (reader and timeout reaper through spawn_helper/Builder; reader failure kills the child and is no answer).
The author's reply lines are true for the code they describe; the JK9PS/JQZFe replies say the actions "go on with the photos asked for", which for Open Original is the paths asked for, not the photos.

Tests of the newest commit
- Reverted run (convert.rs and files.rs back to 7f23cbabb, tests of the head kept): engine an_edit_copy_can_leave_the_selection_alone fails (xmp.rs:2777, `select: "no"` not refused); ui an_editor_lookup_leaves_the_previous_photo_alone fails "the previous photo is still x" (left Some(2), right Some(1)). The table passes reverted, as expected (it checks selection only).
- Half-right versions, by reading: engine without `kept` fails "the selection stays" (stacking selects the copy); resume that always passes select:false fails the table's Nothing rows (copies selected as on main); select ignored fails the engine refusal and selection asserts. Tests use per-test temp dirs with the process id and case name; no shared ids.

Checks run (head 8c2f578e9, RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: clean.
- engine lib: an_edit_copy 3 passed; external_edit 11 passed.
- ui-egui lib: editor_lookup 4 passed; edit_in 6 passed; open_original 2 passed (plus my probe, failing as in finding 1); watched_start 1 passed.
- lightcraft bin: editors 29 passed.
- Revert runs above.
- Hygiene: no CRLF in the diff; no other vendors' names in new prose (adobeRgb and the parity row's existing text are main's).
Not run: clippy, wasm check, cargo xtask ci, the full ui-egui suite (runs out of memory here), mcp tests, a real Flatpak round trip.

Out-of-scope follow-ups
- None beyond the nits.

# 6988-d9: Open Original pins the photos and finds their files once the editor is found

Head: 86626eed4287de5cf6d7c1c039abfd0606e21ff0 (branch claude/6988-d9)
Base: claude/6988-d8 8c2f578e90ed1f59d7c6b03e277fcbced64ccb8c, with upstream main 189649f6b42843a3a7377b3ec07ecb1056f53492 merged in as its own commit (1de29df18).
Commits: 1de29df18 merge of main (one conflict, docs/whats-new.md: both sections kept, this PR's first); 86626eed4 the fix.

## Root cause
Symptom (d8 review, finding 1): in the Flatpak, Open Original with an editor named; while the editor is looked for, photo x is renamed to q and y renamed to x. When the lookup ends, the editor is handed .../x.png, which is now y's file. Also: a file that went missing meanwhile is reported as opened; a photo moved to another folder is opened at its old path.
Why chain:
- The editor was handed `files` (crates/ui-egui/src/menus/files.rs at d8, open_original_inner: `let (files, skipped) = originals(app, p)?` before the `check_editor` match, reused inside the `look_up_then` closure).
- `files` are paths: state derived from the catalog and the disk at the moment of asking, carried across a wait in which the catalog and the disk can change. Edit In carries only photo ids (pin_targets) and asks the engine at the resume; Open Original carried the derived result.
- originals_still_there (d8) re-checked only one property of that stale state (is the id still in the library), which is why the rename, move and missing-file cases passed through.
- The decision that made it possible: computing what to open before the wait instead of after it. Next "why" leaves the code.
Other symptoms of the same cause, all fixed by the same change: a photo whose file became unreadable or a non-photo link meanwhile (openable's checks ran at ask time only); a file that came back online meanwhile was still skipped; the skip reasons could be from before the wait. Same-cause check on Edit In: it carries ids, format settings and the editor name, and the engine resolves files at the resume (convert.rs edit_copy), so it has no stale paths.
Earlier rounds: d5..d8 each added a check at the resume (library generation, photos still there, selection unchanged). What they had in common is state captured before the wait and patched after. This change removes the captured derived state for Open Original instead of patching it: only identities (photo ids, whether named) cross the wait, and the one function originals() derives everything from them at the moment of opening. originals_still_there is deleted; there is no second rule for photos that left.
Simpler design considered: pin ids and call originals() at the resume. That is what this is. The only addition is PinnedPhotos (ids + named) because "named" decides whether a photo that left is reported ("no such photo") or left out as the selection leaves it; before, the same flag was carried separately as `named`.

## What changed
- files.rs: pin_originals (the photos: named or selected; refused at once with none, too many, or none of them in the library, which needs no disk); originals(app, &PinnedPhotos) works out paths, openable() and skip reasons, and is called at once without a lookup and at the resume with one. originals_still_there removed.
- masking.rs: open_original_takes_the_files_as_they_are_once_the_editor_is_found, a table over (named, selected) x (swapped names, missing file, moved to another folder).
- whats-new: one sentence (Open Original opens each photo's file where it is once the editor is found).

Values kept across the lookup, and why each may be old (brief item 2):
- Edit In: the editor name and the Settings file format (photocraft_file/external_file) and the call's overrides as they were when asked: kept on purpose, the copy is made as the person asked for it; a Settings change meanwhile applies from the next Edit In. Pinned ids: identities, resolved by the engine at the resume (gone photos left out by still_there). `asked` (the selection then): compared only, to decide whether the copies are selected. Library generation: compared only. Reply channel: the caller's.
- Open Original: editor name (as above); photo ids + named (identities); library generation and reply (as above). Nothing path-, file- or disk-derived is kept any more.

## Neighbour list
- Open Original without a lookup (native, system default, Found): covered, same pin + originals at once; results identical to d8.
- Open Original with a lookup, named or selected: changed.
- Edit In with a lookup: not affected, carries ids only (read convert.rs edit_copy path resolution and files.rs still_there).
- Watched start (open_originals_with's confirm task): not affected, it starts from the result made at the resume.
- Library switch during the lookup: covered by look_up_then (resume not run).
- Undo of an import / removal during the lookup: covered by originals(): named → "no such photo", selected → left out; all gone → NO_PHOTO / nothing_to_open as before (existing test open_original_while_imports_are_undone passes).
- Rename, folder rename, photo.moveToFolder, folder.move, file deleted or offline, CLI/control/MCP: all reach the catalog or disk the resume now reads; tested: rename, moveToFolder, deleted file.
- Web/wasm: check_editor is None there (no lookup); wasm check builds.
- cfg(windows)/cfg(macos): grep for originals, originals_still_there, pin_originals, PinnedPhotos over the whole repo: only crates/ui-egui/src/menus/files.rs, which has no cfg blocks. Nothing under cfg(windows), cfg(target_os = "macos") or cfg(target_arch = "wasm32") uses them.
- Caches, catalog format, sidecars, presets, undo: not touched.

## Inputs whose result differs from d8 (and main)
- Flatpak with an editor named, every selected photo has no openable file (missing, demo, not a photo type): d8 and main refused at once ("nothing to open: ..."); now the lookup runs and it is refused when it ends, with the same text (or the lookup's own error if no editor is found). Wanted by the brief (what can be opened is worked out at the end); a file that comes back meanwhile now opens.
- Same, some photos without a file: skipped reasons are those at the end of the lookup.
- Renamed/moved/missing meanwhile: the new path / skipped with "the original is missing". The fix.
- Nothing selected, too many, or only named photos not in the library: refused at once, same text as d8.
- Native and system-default paths: no difference.

## Tests
- New: open_original_takes_the_files_as_they_are_once_the_editor_is_found (6 cases). Fails with files.rs reverted to d8 (run): "Swapped named=false: each photo's own file as it is now", handed [x.png, y.png] where x's file is now q.png and x.png is y's.
- Half-right versions:
  - Pinning only for the selection form, named calls keeping paths from before (run): fails "Swapped named=true".
  - d8's code plus a check at the resume that each kept path still exists (by reading): Missing passes, Swapped fails (x.png exists, it is y's) and Moved fails (old path gone, x skipped instead of opened).
  - Re-resolving at the resume but dropping a missing file silently (by reading): Missing fails (asserts x in skipped with a reason).
- The existing an_editor_lookup_edits_only_the_photos_still_there caught a first version of this commit that no longer refused at once a call naming only photos not in the library; pin_originals now refuses that at once again (catalog only).

## Checks (RUST_TEST_THREADS=2)
Run on the final code:
- cargo fmt --all -- --check: clean.
- ui-egui lib filters editor_lookup, edit_in, open_original, watched_start: 14 passed.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: only the 20 known drop_non_drop errors in widget/history test files this PR doesn't touch (same as d8's report); none in files.rs or masking.rs.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web: builds; unused-import warnings in files this PR doesn't touch.
Run on the merge plus this fix before its last edit (pin_originals' catalog check), and not affected by it:
- engine lib external_edit, edit_copy: 14 passed.
- lightcraft bin editors: 29 passed.
Not run: cargo xtask ci (and --quick), clippy for engine and the desktop app on this head (they have no change of ours since d8 beyond main's merge), cargo xtask wasm/layers/parity, the full ui-egui suite (runs out of memory here), mcp tests, a real Flatpak round trip.

## Regression pass (merge + this commit)
- Merge: main changed convert.rs (DNG/look, metadata names), control.rs (photo server status), lib.rs, tasks.rs (a test-only helper), background-tasks.md. None touches edit_external, look_up_then, tasks::spawn or reply_later; the PR's background-tasks row merged cleanly. Compiles and the tests above pass on the merge.
- This commit: read as a new change. Rule added: "what to open is decided at the end". Ordinary cases now treated differently: listed above under "Inputs whose result differs". Just inside/outside limits: 50 photos (MAX_ORIGINALS) still checked at once on the pinned count, unchanged; duplicates: ids.dedup() as before.
- Outside reader's pass: originals() stats each file on the window's thread at the resume, as main and the native path do when asked (not new work, moved later; a hung mount there blocks as on main: see follow-ups). No success message after partial work (skipped counted in the toast). Reply built from the resume's result. No fixed frame counts or sleeps as waits in the new test (step_until / answer with timeouts).

## Threads in threads/6988.md, checked on 86626eed4
- PRRT_kwDOU1ac_M7JKeKP: settled. The reaper is started with thread::Builder (apps/lightcraft/src/editors.rs spawn_reaper); if it can't start, the editor runs on and the collected start results are still reported.
- PRRT_kwDOU1ac_M7JKeKR: settled. Edit In's and Open Original's late reports check the library they were started in (files.rs look_up_then, EditInReport::finish, the Open Original watch): after a switch no toast or save warning is shown, and the control caller still gets its full answer.
- PRRT_kwDOU1ac_M7JKeKT: settled. The delayed Edit In report shows the save error only while the library is still unsaved (files.rs, not_saved filtered on session.unsaved()).
- PRRT_kwDOU1ac_M7JK9PS: settled. The editor lookup runs on a worker and the window keeps drawing and answering (test a_slow_editor_lookup_keeps_the_window_answering). Both actions resume with the editor found; Open Original now also finds the photos' files at that moment (this commit), so a rename, move or missing file meanwhile is handled.
- PRRT_kwDOU1ac_M7JK9R-: settled. Open Original's toast says how many originals were skipped and the first reason; the mixed-selection test asserts it.
- PRRT_kwDOU1ac_M7JQZFe: settled, as JK9PS. The resume checks the library, acts on the photos asked for (as they are then: removed ones left out, files found anew), and a gated lookup test shows input is processed meanwhile.
- PRRT_kwDOU1ac_M7JQZFi: settled, as JK9R-.
- PRRT_kwDOU1ac_M7JQZFo: settled, as JKeKR and JKeKT together (a_watched_start_tells_only_what_still_holds).
- PRRT_kwDOU1ac_M7JQZFr: settled. The reaper, the lookup reader and the timeout reaper start through thread::Builder; a failure is an error, never a panic (editors tests).
REVIEW: not yet reviewed; another lane reviews this head.

## Follow-ups
- Open Original stats each original on the window's thread when it opens (main does this too, at once): an original on a hung mount can stall the window. Scenario: photo on an NFS share that stops answering, Open Original. Cause is in originals() (files.rs) running openable() on the UI thread; a fix would run it in the worker with the lookup and hand the result back with the catalog generation checked. Not new in this PR.
- Nit from d8, unchanged: two Edit Ins of the same photos during one lookup each make and open copies.

## Pull request text
Title: Edit In and Open Original work from the Flatpak

Fixes #4609

When LightCraft runs as a Flatpak, Edit in PhotoCraft always said PhotoCraft isn't installed. It looked on the sandbox's own PATH, desktop entries and home folders and ran `flatpak info` inside the sandbox, which has none of them.

What changes:
- LightCraft asks the computer outside its sandbox with `flatpak-spawn --host` (granted through org.freedesktop.Flatpak in both Flatpak manifests). Lookup order: PhotoCraft's Flatpak (user or system installation), then the host PATH, then (only if the PATH has none) its desktop entries, then an AppImage in ~/Applications or ~/.local/bin, the newest by version.
- PhotoCraft's Flatpak is started outside with the photo forwarded into its sandbox (`flatpak run --file-forwarding … @@ files @@`); any other program is started with the files as arguments. Arguments only, never a shell.
- The editor set in Settings ▸ External Editing and Open Original in Other Editor go the same way. A relative path there is refused; a name is looked up on the host PATH.
- An editor file outside the sandbox that the user can't execute (a downloaded AppImage not yet marked executable) is reported with what to do. The PATH lookup skips it, as a shell would.
- One Edit In or Open Original looks for the editor once, however many photos it opens. The lookup has a 3 second limit and stops at the first unanswered question; lookups run with `--watch-bus`, so a host program killed at the limit ends outside too. A flatpak-spawn that fails outright is reported as a host that couldn't be asked, never as a missing editor.
- When an editor is named (PhotoCraft or the one in Settings), the lookup runs on a worker, not the interface thread, and shows in the activity list. Edit In and Open Original answer `pending` and go on with the editor found, on the photos selected (or named) when they were asked for, whatever is selected by then. What happened to those photos meanwhile counts: photos that left the library are left out (Open Original lists a named one as skipped, "no such photo"), and Open Original finds each photo's file only when the editor is found, so a photo renamed, moved or whose file went missing meanwhile is opened where it is now or skipped with why, never another photo's file. With no photo, or only named photos that aren't in the library, both are refused at once. If another library was opened meanwhile, nothing is opened and no toast is shown. With no editor named (the system default), both answer at once as before.
- Edit In's copies are selected only if the selection is still the one it was asked from. Otherwise they are made without being selected, so the photo the user is on stays active, does not become the previous photo for Paste Settings from Previous, and gets no automatic version.
- A start outside the sandbox is watched for up to 2 seconds on a worker. An editor that stops at once with an error (a script whose interpreter is missing, a program for another processor) is reported instead of counted as opened; one still running, or one that handed the file to a window already open, counts as opened and runs on. A control caller gets one final answer, once this is known.
- Helper threads that can't be started give an error instead of a panic.
- Paths only the sandbox has (/tmp, /var/tmp, /app) are refused with why, also when a link leads there; Open Original skips such an original with the reason and opens the others. Its message says how many originals were skipped and gives the first reason.
- Host paths are built with `/` on every system, since the host is always Linux.
- `photo.editExternal` now copies the photos a call names in `ids` or `id` even when nothing is selected (it used to be refused); with no ids, or an empty list, it is refused as before. It takes `select: false` to make the copies without changing the selection.
- Nothing else changes outside a Flatpak.

Tests:
- apps/lightcraft/src/editors.rs, against a fake host: each kind of install is found, in order; non-executable files, unreachable hosts, failed searches, hanging host commands, sandbox-only files and links, early start failures and threads that can't start are reported; the fake host rejects any path that isn't POSIX.
- crates/ui-egui/src/tests/masking.rs: several photos look for the editor once; a held lookup keeps the window answering; a table over Edit In and Open Original, with ids or not, while the user clears, changes, moves the active photo or deletes; the previous photo and versions of the photo the user went to are left alone; Open Original opens each photo's file as it is once the editor is found after a rename onto another photo's old name, a move to another folder or a deleted file; a watched start reports only what still holds after a save or a library switch.
- crates/engine/src/tests/xmp.rs: an edit copy of named photos needs no selection; `select: false` leaves the selection, previous photo and versions.

Not tested: a real Flatpak round trip, that is, editing a copy in the PhotoCraft Flatpak from a packaged LightCraft Flatpak and seeing the saved change, with a document-portal source and a file name with spaces. No Flatpak was available; the tests check the forwarding arguments.

Docs: What's New; install guide note; control protocol.

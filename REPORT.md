# 6988-d10: Open Original refuses on the photos before the editor again

Head: 16396ddee88c63128ae424b5ee8cf610da2e1621 (claude/6988-d10)
Base: claude/6988-d9 86626eed4, plus merge of upstream/main (0389f03f5, its own commit; one conflict: docs/whats-new.md, both sections kept: main's "Preview Color Grading Blending" entry first, then this pull request's "Edit In works from the Flatpak").
Task: finding 1 and the first nit of claude/report-6988-d9-review; nothing else changed.

## Root cause
Symptom (review finding 1): on every path, native included, Open Original asked the editor before the photos. A demo-only or missing-file selection with an editor that isn't installed was refused with the editor's error, a foreign `app` with the `app` refusal, and in the Flatpak a host lookup started (reply pending) for a call with nothing to open.
- Why: open_original_inner at d9 (crates/ui-egui/src/menus/files.rs, d9 lines 596-598) ran pin_originals, requested_editor, check_editor, and only then originals(). On main, open_originals ran the whole file pass (catalog source + openable() -> "nothing to open: ...") before requested_editor and check_editor.
- Why was originals() moved after the check: d9 had to stop file paths crossing the lookup, and did it by making one place both work out the paths for opening and decide the refusal "nothing to open". Moving the path derivation past the wait moved the refusal with it.
- d9 noticed one case of that (photos named that aren't in the library) and patched it with a second, partial early check inside pin_originals (d9 :756-761: "only photos the library doesn't have: refused now"). That check covered one form only; demo photos, missing files and unreadable types slipped past it. Two mechanisms for one rule, the patched one incomplete: that is the cause.
- Other symptoms of the same cause (all closed by this change, all in the table below): the same wrong order for missing files and for files of a type LightCraft doesn't read, not only demo photos; and in the Flatpak a host lookup started, with its activity row and a pending reply, for a call that can open nothing.
- Earlier rounds: d8 kept paths across the wait (fixed in d9 by deriving at the resume). d9 kept the derivation right but moved the refusal. Common to both: the order "photos, then editor, then open" was held implicitly by where code sat, not by one rule. Now originals() is the single rule for "what this call can open, or why nothing": it runs first, before requested_editor and the check, on every path; with no lookup its result is used directly (the disk is touched once); with a lookup it is thrown away and run again at the resume, so only photo ids cross the wait (as d9). pin_originals' partial check is removed (code removed rather than added).
- Simpler design considered: folding originals() into pin_originals. Rejected only for shape: it would make pin_originals return the paths too, and the lookup arm must drop them anyway; calling it once in open_original_inner is the same rule with fewer types.

## Neighbour list
- Open Original native launcher (EditorCheck::Found): changed (files first, result reused).
- No check service (web build, check_editor None): changed (files first, result reused).
- Flatpak lookup (EditorCheck::Lookup): changed (files first for the refusal, worked out again at the resume; no lookup for nothing to open).
- pin_originals (none, too many): covered; its catalog-only refusal removed, now covered by originals() ("nothing to open: no such photo", main's text).
- originals() at the resume: not affected (unchanged; still the only source of paths after the wait).
- Edit In (edit_in_inner): not affected. Main checks the editor before the engine refuses on photos; head does the same natively, and in the Flatpak pin_targets refuses no photo before the lookup starts. Same order as main.
- engine photo.editExternal, control.rs reply_later, look_up_then, watched start: not affected (untouched).
- Menu enabled() state of photo.openOriginalInExternal: not affected (separate predicate, untouched).
- CLI / MCP: dispatch through the same command; covered by the control-path test.
- Other systems: no type, field, parameter or enum changed; open_original_inner and pin_originals have no cfg(windows)/macos/wasm32 variants (grep of crates and apps for pin_originals/originals( finds only files.rs).
- Undo/redo, library switch, rename/move during the lookup: not affected (resume path unchanged, covered by the existing tests that still pass).

## What changed
- crates/ui-egui/src/menus/files.rs: open_original_inner calls originals() right after pin_originals, before requested_editor and check_editor; the None and Found arms use that result; the Lookup arm re-derives at the resume as before. pin_originals loses its partial catalog-only refusal; doc comments updated.
- crates/ui-egui/src/tests/masking.rs: new test open_original_refuses_on_the_photos_before_the_editor (the probe and the table); helper lookups_running; the older lookup tests (a_slow_editor_lookup_keeps_the_window_answering, an_editor_lookup_edits_only_the_photos_still_there, open_original_while_imports_are_undone) wait with step_until for the editorLookup activity row(s) instead of three fixed frames.

## Refusal order, Open Original, compared with main (rows x editor)
Each cell is the error a control call gets. "= main" means the same text main gives (main runs the file pass before the editor). Columns: no check (web), editor not installed (native), foreign `app` (native), Flatpak host lookup.
- no photo: "no photo selected" in all four, = main; d9 the same.
- too many (51): "51 photos selected: open at most 50 ..." in all four, = main; d9 the same.
- demo (named or active): "nothing to open: a demo photo has no original file" in all four, = main. d9: no check = main; not installed: the editor's error; foreign app: the `app` refusal; Flatpak: lookup started, pending, then "nothing to open".
- missing file (named or active): "nothing to open: <why it can't be opened>" in all four, = main. d9: as demo.
- unknown id (named): "nothing to open: no such photo" in all four, = main. d9: same text (its partial check), the one row it had covered.
In every cell of the head no lookup starts, no editorLookup row shows, and the reply has no "pending". The test asserts these as relations (each column equals the no-check column, carries the row's reason, never the editor's text).

## Regression pass over this commit (inputs whose result differs from d9 / from main)
- Native and system default: no difference from main for any refusal above (table) or for a selection with something to open (files worked out once, before the check, as on main; then the same open). The differences left from main are the intended ones of the pull request: the toast counts skipped originals (thread JK9R-), one launcher lookup.
- Differs from d9: every "nothing to open" row with a failing or foreign editor (now main's text), and the Flatpak no longer starts a lookup for a call that can open nothing. Nothing else: with something to open, the order of opening, the resume and the skipped list are as at d9.
- Ordinary cases near the rule: a mix of a demo photo and a good file passes originals() and goes on to the editor as before (existing test open_original_in_external_editor_hands_over_the_raw_itself, the mixed-selection test); a named id list with one unknown and one good id goes on (open_original_while_imports_are_undone, named case).

## Tests
- New: open_original_refuses_on_the_photos_before_the_editor (7 rows x 4 editors).
- With files.rs reverted to d9 (86626eed4): fails at "demo, named x NotInstalled: refused on the photos: PROBE editor isn't installed".
- Half-right tried: originals() after requested_editor but before the check: fails at "demo, named x ForeignApp ... Edit In opens only the editor set in Settings". Half-right reasoned, not run: an early originals() only in the Lookup arm leaves the NotInstalled column as at d9 (the check's Err returns before the match), so the same row fails.
- Passing on the head (RUST_TEST_THREADS=2): ui-egui lib filters editor_lookup (4), edit_in (6), open_original (4), watched_start (1).

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all -- --check: clean. git diff --check: clean; no CRLF.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: fails only on the known drop_non_drop in test files on main (icon_button_tests.rs, point_color_controls_tests.rs, ...); none in masking.rs or files.rs.
- lightcraft-ui-egui lib tests, filters editor_lookup (4 passed), edit_in (6 passed), open_original (4 passed, including the new test), watched_start (1 passed).
- cargo test -p lightcraft --bins -- editors: 29 passed.
- cargo xtask wasm: passes (warnings only, none in changed files).
- New test with files.rs reverted to d9, and with one half-right version: both fail (see Tests).
Not run: the full ui-egui suite (runs out of memory here), engine lib tests (engine untouched), cargo xtask ci, a real Flatpak round trip.

## Thread replies (the nine lines of the last report stay true)
- PRRT_kwDOU1ac_M7JKeKP: settled. The reaper is started with thread::Builder (apps/lightcraft/src/editors.rs spawn_reaper); if it can't start, the editor runs on and the collected start results are still reported.
- PRRT_kwDOU1ac_M7JKeKR: settled. Edit In's and Open Original's late reports check the library they were started in (files.rs look_up_then, EditInReport::finish, the Open Original watch): after a switch no toast or save warning is shown, and the control caller still gets its full answer.
- PRRT_kwDOU1ac_M7JKeKT: settled. The delayed Edit In report shows the save error only while the library is still unsaved (files.rs, not_saved filtered on session.unsaved()).
- PRRT_kwDOU1ac_M7JK9PS: settled. The editor lookup runs on a worker and the window keeps drawing and answering (test a_slow_editor_lookup_keeps_the_window_answering). Both actions resume with the editor found; Open Original finds the photos' files again at that moment, so a rename, move or missing file meanwhile is handled, and a call with nothing to open is refused before any lookup starts.
- PRRT_kwDOU1ac_M7JK9R-: settled. Open Original's toast says how many originals were skipped and the first reason; the mixed-selection test asserts it.
- PRRT_kwDOU1ac_M7JQZFe: settled, as JK9PS. The resume checks the library, acts on the photos asked for (as they are then: removed ones left out, files found anew), and a gated lookup test shows input is processed meanwhile.
- PRRT_kwDOU1ac_M7JQZFi: settled, as JK9R-.
- PRRT_kwDOU1ac_M7JQZFo: settled, as JKeKR and JKeKT together (a_watched_start_tells_only_what_still_holds).
- PRRT_kwDOU1ac_M7JQZFr: settled. The reaper, the lookup reader and the timeout reaper start through thread::Builder; a failure is an error, never a panic (editors tests).
All nine checked against this head: the only one whose wording touches this commit is JK9PS (Open Original's file pass), and it stays true; the sentence about a call with nothing to open is added.
REVIEW: Open Original again refuses a selection with nothing to open (no photo, too many, demo photos, missing files, unknown ids) with that reason before it looks at the editor, on every path as before; in the Flatpak no host lookup starts for such a call. Older lookup tests wait for the lookup's activity row.

## Pull request text
One sentence of the d9 body changes. In the bullet starting "When an editor is named (PhotoCraft or the one in Settings)", replace
"With no photo, or only named photos that aren't in the library, both are refused at once."
with
"With no photo, both are refused at once; Open Original also refuses at once, before looking for the editor, when none of the photos has a file to open (demo photos, missing files, photos not in the library), as before."
The rest of the d9 body (title "Edit In and Open Original work from the Flatpak", Fixes #4609) stands as given in claude/report-6988-d9; "Nothing else changes outside a Flatpak." is now true for the refusal order too.

## Follow-ups
- The d9 body said Edit In is refused at once with only named photos that aren't in the library; in the Flatpak it looks for the editor first and the engine refuses afterwards (files.rs pin_targets checks only for an empty list). Natively main also checks the editor first, so this is not a change from main; the corrected sentence above no longer claims it.
- Open Original stats each original on the window's thread (main does this too): an original on a hung mount can stall the window (files.rs originals(), openable()). Now it runs once before the lookup and once at the resume in the Flatpak, still on the UI thread, as main runs it once.
- Two Edit Ins of the same photos during one lookup each make and open copies (Conflict::Unique, nothing overwritten).

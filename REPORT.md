Reviewed: 658489d8192e92e5367dba6bdac01aff25ac9562
Verdict: CLEAN

Pull request #7002 as a whole (claude/7002-d6, 8 commits) against merge base 2c204b43b with upstream main. Newest commit 658489d81 read with care.

Own neighbour list (made before reading the author's report): failed-save warning and recovery (app.rs save_status 1100-1129); every toast_once_saved writer and reader (keep_after_save, keep_notice_after_save, Edit In menus/files.rs:345 and :371, ui.set carry-over control.rs:752); toast/toast_for/toast_error and their durations; the colour-label third field; tell() and join_notice; the Local listing-error toast and its noticed map; the per-row told map for caps (place, path, request); flatten's admit closure and the origin tail check; ui.inspect localExpansion (pending, errors, new capped); folder.expandAll descendantLimit; one folder under two places; close and reopen; refresh; same-frame order of save_status and publish; a toast replaced by a user's toast while saving fails; an expired toast; the headless simulated clock the tests rely on. The author's list covers the same paths; nothing with a real scenario is missing.

Regression pass, whole diff against main (inputs whose result differs):
1. Plain save failure then recovery while the warning is up: "Library saved" for 1.4 s, now the same as main (d5's 6 s is gone).
2. Edit In with only the save failing, then recovery: "Library saved" for 1.4 s and no pair, as main (keep_after_save maps rest None to None, as main's rest.map did).
3. Edit In with a save problem plus something saving doesn't fix, toast still up at recovery: text becomes the rest, as main; deadline now at least 1.4 s after the recovery instead of possibly a frame. Intended.
4. Local listing error with nothing on screen: 6 s instead of 1.4 s. Intended (a notice says what to do).
5. Local listing error or cap notice while another toast is up: joined after it as a sentence, deadline max(own, now + 6 s), label colours dropped; text already present is not repeated. Intended.
6. A notice told while saves fail survives the save landing as "Library saved. <notice>" (or after the kept rest of an Edit In toast). Main replaced it with "Library saved". Intended. Any other toast text on screen at recovery (e.g. an export error) is dropped as on main.
7. Recursive expansion over 256 folders: a toast and a localExpansion.capped {place, path} entry; 256 or fewer: nothing, as main. Which rows open is unchanged (closure returns admit's result).
8. ui.inspect localExpansion gains "capped"; pending and errors unchanged.
9. Same expansion closed and reopened: told once per place, path and request; a new request is told again.
No difference that the issue does not intend.

Newest commit (answer to finding 1 of the previous review): settled at its root. The warning no longer registers a pair, and rest None now means no pair everywhere, which also fixes the same mistake through Edit In's save-only toast. A notice joined to either still gets its pair from keep_notice_after_save's unsaved_seen branch. Checked the new rule just inside and outside: notice told before the first failure (no pair, as no recovery is coming), told in the same frame as the recovery (recovery first: joins "Library saved", no pair; notice first: pair taken by the recovery), told into an expired Edit In toast (stale pair dropped, new pair from unsaved_seen), Edit In's error path with only the save failing (pair (shown, text), unchanged). The reply line in the author's report is true.

Findings: none.

Nits
- app.rs:1113: the first failed-save warning still replaces whatever toast is up, so a Local notice told in the frames just before a save first fails is cut short and, being recorded as told, is not repeated. Main's warning does the same to every toast (the listing-error toast on main too); no file, edit or setting is at stake. Could join instead, in a later change.
- Tests compare remaining toast time with TOAST_SECONDS / ERROR_TOAST_SECONDS - 1.0 on the headless simulated clock (1/60 s per frame), so they are deterministic unless a request runs about 60 busy frames; fine here.

Out-of-scope follow-ups: none new (the Trash notSaved toasts setting no pair, trash_run.rs:268 and trash_files.rs:290, as listed before).

Checks run (at 658489d81, RUST_TEST_THREADS=2, rustc 1.98.1):
- cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved edit_in once_saved: 49 passed.
- Revert of app.rs and menus/files.rs to a60493b3f, tests kept: library_saved_after_a_plain_recovery_is_told_briefly and library_saved_after_edit_ins_failed_save_is_told_briefly fail, the other 40 local tests pass. Restored after.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: 20 drop_non_drop errors, all in test files the PR does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, widgets/date_picker/interaction_tests.rs, panels/edit/point_color_controls_tests.rs, panels/right/history_sdk_action_tests.rs); known on main.
- cargo fmt --all --check: clean. git diff --check: clean. No CRLF, no scratch files; commit messages and new prose name no other vendor's product.
Not run: wasm check, the full ui-egui suite, MCP/e2e tests, a windowed run.

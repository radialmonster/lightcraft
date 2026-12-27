# 7002-d6

Branch: claude/7002-d6, head 658489d81, base claude/7002-d5 a60493b3f (one commit on top, no merge of main).

## Root cause
Finding 1 of report-7002-d5r-review. The failed-save warning was recorded as a recovery pair (warning, "Library saved"). A save that landed while the warning was still up took the keep-the-rest branch (app.rs save_status), which keeps the old deadline: "Library saved" stayed up to 6 s, while on main it stays 1.4 s like any confirmation.
Deeper cause: keep_after_save turned rest None into a pair whose rest is "Library saved". Edit In uses the same path when the save is all that went wrong (menus/files.rs:372, rest None), so its "Library saved" also kept Edit In's 6 s error deadline. That is the same mistake through a neighbour, so it is fixed here too.

## What changed
- app.rs save_status: the warning no longer registers a pair (the line the review named is dropped).
- app.rs keep_after_save: rest None now means no pair (toast_once_saved = None), as on main for Edit In. A pair now exists only when it keeps something beyond "Library saved"; the recovery still keeps that rest for at least TOAST_SECONDS.
- A notice joined to the warning or to Edit In's save-only toast still survives the recovery as "Library saved. <notice>", through keep_notice_after_save's unsaved_seen branch, which never needed the pair.

## Neighbour list
- Failed-save warning (app.rs:1103): changed.
- Recovery branch (app.rs:1115-1125): not changed. With no pair it falls back to toast() and TOAST_SECONDS, as on main.
- keep_after_save writers: Edit In error path files.rs:345 (always passes Some): covered, unchanged. Edit In success-with-problems path files.rs:372 (Some or None): changed for None. keep_notice_after_save (always Some): covered.
- keep_notice_after_save: covered. With no pair it takes the unsaved_seen branch; when unsaved_seen is false it returns, as in d5.
- Edit In toast shown before the first failure is seen: the warning replaces the toast on the next frame, as in d5 and on main (pre-existing follow-up from d5, app.rs:1113).
- A stale pair left from an earlier Edit In: the warning no longer overwrites it. On recovery the warning text cannot match it, so the toast falls back to "Library saved" for 1.4 s, as on main.
- ui.set carry-over of toast_once_saved (control.rs:752): not affected, because it copies whatever value is there.
- Local tell / join_notice, expired-warning path: covered by the existing tests.
- Trash toasts with notSaved (trash_run.rs:268, trash_files.rs:290): not affected, because they set no pair (pre-existing follow-up).
- CPU/GPU/web worker, caches, CLI and MCP: not affected. This is UI toast state only; engine results are unchanged.
- Docs: library-shortcuts.md says nothing about toast durations. The PR body states no durations either, so nothing there is made wrong.

## Inputs whose result differs from d5
- Save lands while the plain warning is up: "Library saved" now gets 1.4 s instead of the rest of the warning's 6 s, as on main.
- Edit In with only the save failing (warning already seen), then the save lands: "Library saved" now gets 1.4 s instead of up to 6 s, as on main.
- Edit In with only the save failing clears an older pair instead of setting one, as on main.
No difference from main beyond the PR's intended ones.

## Tests (panels::left::local)
- library_saved_after_a_plain_recovery_is_told_briefly: fails on d5 (reverted app.rs) and passes with the fix.
- a_notice_joined_to_the_save_warning_keeps_its_time_after_the_recovery: passes on d5 and with the fix. It guards against a fix that shortens a joined notice: it requires more than ERROR_TOAST_SECONDS - 1 s left after the recovery.
- library_saved_after_edit_ins_failed_save_is_told_briefly (real Edit In on a failing library): fails on d5 and passes with the fix.
Half-right fixes tried:
- Only dropping the warning's line, as the review proposed: the Edit In test fails.
- Only changing keep_after_save, with the warning still registering "Library saved": the plain test fails.
- Recovery toast given TOAST_SECONDS + 0.5: both brief tests fail.

## Checks
Run:
- cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved edit_in once_saved: 49 passed.
- cargo fmt --all --check: clean.
- git diff --check: clean.
- cargo xtask wasm: passed, after installing the wasm32 target, which this container lacked.
- cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: failed with 20 errors. All are drop_non_drop in widgets/tests_text_button.rs and widgets/icon_button_tests.rs, files the PR does not touch, from local rustc 1.98.1. None are in app.rs or local.rs. The branch is not clippy-clean under this toolchain.
Not run: cargo xtask ci --quick, the full ui-egui suite, MCP/e2e tests, a windowed run, clippy on main to confirm the 20 errors are on main too.

## Follow-ups
- Those drop_non_drop clippy errors in widgets/*tests* under rustc 1.98, if CI's toolchain moves there.
- app.rs:1113 and the Trash recovery entries, carried over from d5.

REVIEW: The plain save warning and Edit In's save-only toast no longer register a recovery pair, so a save that lands shows "Library saved" for the usual confirmation time, as on main. A notice joined to either still stays after "Library saved" for as long as a notice.

PR body: no change.

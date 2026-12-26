Reviewed: a60493b3fa119744f666061ad6e6526e2c04d8d3
Verdict: CLEAN

PR #7002 as a whole at claude/7002-d5 against merge base 2c204b43b; most care on a60493b3f (one rule for what a landed save keeps).

Neighbour list (mine, before the author's report)
- Cap detection: LocalExpandAdmitted::admit refusals in flatten, origin row visited after its children, measuring passes (no publish), MAX_ROW_DEPTH rows (no admit), exactly 256 folders (no refusal), rows opened by hand after the cap, overlapping places (Pictures under Home and as a place), automation folder.expand (set_branch_open re-stamp keeps the budget but is a new request), recursive close then re-expand.
- Notice dedup: told map per (place, path) and request, closed/reopened rows, a new request at the same row.
- Toast plumbing: tell join vs fresh toast, expiry, label colours, durations; listing error and cap in one draw and in consecutive draws.
- Save recovery: save_status first failure and recovery, Edit In (both branches: editor failed / opened), Trash toasts with notSaved (trash_run.rs, trash_files.rs), control.rs unsaved state, an expired or replaced save warning, a notice joining a non-save toast while saving fails, unsaved_seen false with a stale entry.
- Automation/docs: ui.inspect localExpansion.capped and errors, descendantLimit reply, docs/library-shortcuts.md.
The author's list covers all of these except Trash, which the author lists as a pre-existing follow-up (agreed).

Findings
None that block.

Nits
1. crates/ui-egui/src/panels/left/local.rs (test a_cap_joining_edit_ins_failed_save_toast_stays_after_the_save) does not pin the menus/files.rs change it is cited for in reply PRRT_kwDOU1ac_M7JKfMk. With only menus/files.rs reverted to 192636b3c (Edit In clears the entry again), the test still passes (run): the new unsaved_seen fallback in keep_notice_after_save (app.rs:1146) keeps the notice by itself. The user-visible result the thread asked for is proven; which line delivers it is not. If the Edit In entry matters, assert app.ui.toast_once_saved right after Edit In equals (shown, "Library saved"); otherwise say in the reply that the fallback carries it.
2. crates/ui-egui/src/app.rs:1111 and 1120-1122 change an ordinary case: after a plain failed save (no notice) the recovery now rewrites the warning in place and keeps its remaining time, so "Library saved" can stay up to about 6 s instead of the 1.4 s confirmation it had before; the same for Edit In's save-only warning (menus/files.rs:372). Harmless, but a one-line mention in the PR body would match it, or cap the in-place case at now + TOAST_SECONDS when the rest is exactly "Library saved".

Checked and fine
- keep_notice_after_save: matching entry extends its rest; stale or missing entry while saving fails yields "Library saved" + notice; with saving fine a stale entry is dropped (it can only be stale then: Edit In sets unsaved_seen with its entry, files.rs:314). Two notices in a row chain correctly (second matches the first's `after`).
- tell: join only while the toast is live (until >= now), label dropped, ERROR_TOAST_SECONDS floor; fresh branch registers the notice.
- Recovery in place: until = max(until, now + TOAST_SECONDS) never shortens a joined notice.
- Cap detection and dedup as in the neighbour list; inspect `capped` rows by place and path; docs sentence matches the code (exactly 256 opens all, no toast).
- Reply lines Mk, Mp, Mt are true in code (Mk see nit 1). Mt: both assertions use ERROR_TOAST_SECONDS - 1.0.
- Hygiene: no CRLF, no scratch files, no other vendors' names in new prose (the test's "PhotoCraft" editor name is a sibling project), fmt clean.

Out-of-scope follow-ups (pre-existing, agree with the author)
- Save warning replaces a Local notice already told: crates/ui-egui/src/app.rs:1113 on the PR (save_status first failure); a cap told a draw before the first failed save is lost and never told again.
- Trash toasts with notSaved set no recovery entry: crates/ui-egui/src/trash_run.rs:268, panels/trash_files.rs:290; recovery replaces their other text with "Library saved".

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib, RUST_TEST_THREADS=2, filters panels::left::local::tests (39 passed), tests::unsaved (1 passed), edit_in (7 passed).
- Half-right check: menus/files.rs alone reverted to 192636b3c -> a_cap_joining_edit_ins_failed_save_toast_stays_after_the_save still passes (nit 1).
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: 20 drop_non_drop errors, all in untouched test files (icon_button_tests.rs, tests_text_button.rs, interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs); none in changed files.
Not run: the full ui-egui suite (memory), the wasm check (only ui-egui changed; the author reports it passed), cargo xtask ci, the other halves of the newest commit reverted one at a time (the expired-warning test was not re-run with only the unsaved_seen branch removed).

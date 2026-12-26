# 7002-d5 report

Branch claude/7002-d5, head a60493b3f, base 192636b3c (PR #7002 head, fix/issue-6269). One commit, no merge of main.

## Root cause
What a save that lands keeps of the toast on screen (`toast_once_saved`) was set in three places with three rules:
save_status always set it, Edit In set it only when something besides the save failed, and the Local notice
(`tell`) only extended an entry that matched the toast on screen. So a notice shown while saving still failed was
kept only when it happened to join the app's own save warning while that was still up.

## What changed
- app.rs: `keep_after_save(shown, rest)` is the one place that sets the entry (`rest` None = "Library saved").
  `keep_notice_after_save(before, after, notice)` keeps a notice: after the matching entry's rest, or, while saving
  still fails (`unsaved_seen`) and the entry is stale or missing, after "Library saved". `join_notice` moved here.
- save_status and both Edit In branches (menus/files.rs) set the entry through `keep_after_save`; Edit In's
  save-only warning now gets "Library saved" as its rest, the same as the app's own warning.
- local.rs `tell`: both the join and the fresh-toast branch go through `keep_notice_after_save`.
- Same mistake elsewhere in the PR: a notice joining any other toast (not a save toast) while saving fails was also
  replaced whole by "Library saved"; the `unsaved_seen` branch covers it too.

## Tests
- a_cap_joining_edit_ins_failed_save_toast_stays_after_the_save (new, real Edit In on a failing library): fails on
  192636b3c production code, passes with the fix.
- a_cap_told_after_the_save_warning_expired_stays_after_the_save (new): fails on 192636b3c, passes with the fix.
- a_local_notice_stays_long_enough_to_read: now asserts ERROR_TOAST_SECONDS minus 1 s; fails with notice duration
  set to 3 s (the old assertion passed that), passes with the fix.

## Checks
Run: cargo test -p lightcraft-ui-egui --lib with filters panels::left::local::tests, tests::unsaved, edit_in, control::
(50 passed, RUST_TEST_THREADS=2); cargo fmt --check; cargo clippy -p lightcraft-ui-egui --lib -D warnings (clean);
clippy --lib --tests: only the known drop_non_drop errors in icon_button_tests.rs, tests_text_button.rs,
interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs (none in touched files).
cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui: passed (warnings only, none from this change).
Not run: the full ui-egui suite (out of memory here), cargo xtask ci.

## Replies
PRRT_kwDOU1ac_M7JKfMk: Valid. Edit In now records its save-only warning through the same helper as the app's warning (rest "Library saved"), and a joining notice is kept after it; test a_cap_joining_edit_ins_failed_save_toast_stays_after_the_save.
PRRT_kwDOU1ac_M7JKfMp: Valid. While saving still fails, a notice shown as a fresh toast (the warning expired or was replaced) is registered to stay after "Library saved"; the expired warning is not restored. Test a_cap_told_after_the_save_warning_expired_stays_after_the_save.
PRRT_kwDOU1ac_M7JKfMt: Valid. Both assertions now compare with ERROR_TOAST_SECONDS minus one second of test time; a 3-second notice fails them.
REVIEW: What a landed save keeps of the toast is now set in one place (LightcraftApp::keep_after_save / keep_notice_after_save) used by the save warning, Edit In and Local notices, so an Edit In warning, an expired warning and a joined notice follow the same rule.

## PR body: sentence to add
"While saving fails, a Local notice stays once a save lands, whether it joined the app's save warning, Edit In's
toast or another toast, or came after the warning expired: the save's error is replaced by "Library saved" and the
notice remains."

## Follow-ups
- crates/ui-egui/src/app.rs:1113 (save_status, first failure): the save warning replaces any toast on screen, so a
  Local notice already shown (and recorded as told) is lost when a save starts failing a moment later. Pre-existing
  on main.
- crates/ui-egui/src/trash_run.rs:268 and panels/trash_files.rs:290: Trash toasts that include notSaved set no
  recovery entry, so recovery replaces their other text with "Library saved". Pre-existing, outside this PR.

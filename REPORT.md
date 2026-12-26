# PR 7002, round d1

Branch claude/7002-d1, head 192636b3c69374b65e24099fa7dc7a3cc3e37987 (one commit on the PR head 80d42e68844dfa57e735637fa1b19c322122fd1b; not rebased).

## What changed per finding
1. Cap notice lost when the ordinary failed-save toast recovers (thread PRRT_kwDOU1ac_M7JHk6F, maintainer P3). Valid. Root cause: save_status (crates/ui-egui/src/app.rs) set the failed-save toast without a toast_once_saved entry, so tell had nothing to extend and the recovery replaced the whole toast. Now the failing branch records (save toast text, "Library saved"); tell appends the notice to both, and the recovery keeps "Library saved. <notice>". The recovered toast stays at least TOAST_SECONDS from now (it kept the old expiry before, which could be about to end). The Edit In entries keep working as before (they set unsaved_seen themselves, so the save branch does not overwrite them). New test a_cap_joining_the_failed_save_toast_stays_after_the_save_recovers drives the real save_status through Headless with the failing store from tests/unsaved.rs (made pub(crate) for this): first failure, cap publication, recovery. The listing-error notice goes through the same tell and is covered by the same change.
2. Notice gone after about 1.4 s (thread PRRT_kwDOU1ac_M7JIj9A). Valid. tell now uses ERROR_TOAST_SECONDS both when it starts a toast and when it joins one. Test a_local_notice_stays_long_enough_to_read (alone, and joining a short confirmation).
3. Notice drawn in a colour label's colours (thread PRRT_kwDOU1ac_M7JIj9F). Valid. tell drops the label when it joins (the earlier text stays, in neutral colours). Test a_local_notice_joining_a_label_toast_drops_the_label_colours.

## Checks
- All three new tests fail with the non-test changes reverted (at the intended asserts: local.rs:1425, 1437, 1454) and pass with them.
- cargo test -p lightcraft-ui-egui --lib with filters panels::left::local, tests::unsaved, control::, toast: 93 passed, 0 failed (RUST_TEST_THREADS=2).
- cargo fmt --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -D warnings: only the 20 known drop_non_drop errors in ui-egui test files on main; nothing from this change.
- Not run: wasm check (no wasm32 target in this container; the change is platform-neutral UI code), the full ui-egui suite, cargo xtask ci.

## Replies
PRRT_kwDOU1ac_M7JHk6F: The failed-save toast from save_status now records "Library saved" as what stays after recovery, so a joined cap or listing notice survives it (and stays at least the usual toast time); a new test drives a failed save, the cap and the recovery through the real save_status.
PRRT_kwDOU1ac_M7JIj9A: Local notices now stay ERROR_TOAST_SECONDS, both on their own and when they join a toast already on screen, with a test for each case.
PRRT_kwDOU1ac_M7JIj9F: A notice joining a toast now drops its colour label, so the joined text is drawn neutrally; covered by a test.
REVIEW: Fixed as suggested: the ordinary failed-save toast now keeps an appended cap notice through recovery, tested through the real save status handler with a first failure, the cap and the recovery.

## PR text
Title unchanged. Suggested addition to the body: "Local notices (the folder cap and failed listings) stay on screen as long as error toasts, keep any toast already showing, survive a failed-save toast's recovery, and are never drawn in a colour label's colours."

## Follow-ups
None found.

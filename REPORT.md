Report: storytold/lightcraft#6935 (Fixes #903), review findings

Branch: claude/6935-r1, one commit on the PR head
Head: 27642f4c78c68477829bcd98849802f4183414ae
Base: a2e51a42525cbf857458167c660a0a166f0efc49 (fix/issue-903, not rebased, nothing pushed to it)

What changed
- crates/engine/src/cmd/previews.rs, thumbs_location: both places now set thumbsDir, save with save_prefs_or_undo (which puts the old folder back on failure), and only then attach the new cache. An explicit existing=move/discard is no longer turned into Leave when the folder looked empty; only a request without existing defaults to Leave. settle_thumbs_job() runs before a new job can replace the last one. disk_alert.reset() runs after the folder changes. The job drops its activity row before it publishes its result. A test-only hold (Session::thumbs_job_hold, cfg(test)) lets a test start a job and act before it runs.
- crates/preview/src/disk.rs: scan_until is now a wrapper of scan_noting, which reports each folder it can't list (the cache folder itself unless it is missing, and each shard folder). move_all and remove_all count those as failures; progress counts only the listed thumbnails. New temp_of(): temp names for put() and move_one() carry the process id and the thread, so two app instances sharing a folder never use the same name (put() used only the thread id, which two processes can share; same cause, so fixed too).
- crates/ui-egui/src/dialogs/settings/performance.rs: the cached folder state and the Move/Leave/Delete choice are keyed by library_generation(). When every listed thumbnail was handled but a failure remains (a folder not listed), Settings shows "Some thumbnails were left in {folder}." instead of "0 thumbnail(s) were left".
- crates/preview/Cargo.toml (+ Cargo.lock): lightcraft-testkit as a dev-dependency, for skip!.

Tests
- New engine a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing (prefs.json.tmp blocked by a folder): with attach-before-save restored it fails at import.rs:4109 (run and seen).
- New engine a_free_space_read_of_the_old_thumbnail_folder_raises_no_alert (a reader that holds the old drive's low answer until after the change): without disk_alert.reset() it fails at import.rs:4151 (run and seen).
- New preview a_cache_folder_that_cannot_be_listed_is_a_failure (unix; a shard folder with mode 000). Root ignores folder permissions, so here it skips (skip! System) as root; run as the nobody user it passes, and with the shard read error ignored again it fails at tests.rs:350 (run and seen as nobody).
- Changed engine thumbnail_cache_move_runs_in_the_background: both interruption cases hold the job until the row is cancelled or the other library opened, and now assert that nothing was moved (and stopped is set for the row case). With the stop flag and the retire check ignored it fails at import.rs:4031; with only the retire check ignored it fails at import.rs:4046 (both run and seen). The "row goes with the job" check is exact now because the row is dropped first; that one was not checked by revert (the old order only fails by chance).
- Changed engine a_missing_chosen_thumbnail_folder_is_not_measured_nor_made_again: a bounded wait on disk_space_reading() instead of a 300 ms sleep.
- No test for findings 2, 3, 6 and 7 (see below).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -D warnings: lightcraft-preview and lightcraft-engine --all-targets clean; lightcraft-ui-egui --lib first failed (egui::Id::new is deprecated), fixed to Id::unique, rerun clean.
- cargo test --lib, RUST_TEST_THREADS=2: lightcraft-preview 49 passed; lightcraft-engine 4123 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to settings_dialog (1), notices (9), clear_cache (7), performance (18): all passed.
- cargo xtask layers, assets, parity, wasm: OK (wasm warnings not compared with the PR head this time).
Not run: full cargo xtask ci or ci --quick, the full ui-egui suite, ui-egui clippy --all-targets, Windows, macOS, the desktop app.

Replies per finding
1. previews.rs:2175/2230, attach before save: right. The setting is now saved first with save_prefs_or_undo, and the cache attached after, in both places; a failed save changes nothing and the same request works once saving does. Test added.
2. previews.rs:2220, explicit move/delete turned into Leave: right. An explicit choice is now kept; only a request without existing becomes Leave when the folder looked empty. The cost is a job over a nearly empty folder. No test: the window is between the check and the cache being retired, which a test can't hit without another hook, and the fix is removing one line.
3. previews.rs:2254, unsettled job replaced: right for automation, where no frame settles between commands. The command now settles the ended job before starting another. One line; no test, as the settled state is private to the job and the effect is only preparation sizes forgotten.
4. disk_space.rs:140, stale free-space answer: right. disk_alert.reset() after the folder changes marks a running read stale, drops its answer and reads the new folder's drive. Test added.
5. disk.rs:621, unlistable folders skipped: right for move and delete, which now report each folder they can't list as a failure, so the job counts as incomplete and Settings says thumbnails were left. Line 621 itself is in any(), the quick "holds thumbnails" check; it stays as it is: it only decides whether to ask Move/Leave/Delete, and a cache with nothing but unreadable shards is not worth more code. Test added.
6. disk.rs:757, shared .tmpmove name: right, and put() had the same problem across processes. Temp names now carry the process id and thread. No test: it is a race between two processes, and the change is a short naming helper.
7. performance.rs:424/479, state survives a library switch: right. Both are keyed by the library generation. No test: it is UI temp state and two id changes.
8. import.rs tests: 4022 is exact now because the job drops its row before publishing its result. 4032: the job is held until the cancel or the library switch, and the asserts require that nothing moved; both fail with the stop ignored. 4073: replaced by a bounded wait on disk_space_reading(). No test in the change depends on timing beyond bounded waits.

PR text in report-903-r4 that must change
- "Tests:" line: add a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing and a_free_space_read_of_the_old_thumbnail_folder_raises_no_alert (engine) and a_cache_folder_that_cannot_be_listed_is_a_failure (preview).
- After "What is not handled stays in the old folder.", add: "A folder in the old cache that can't be listed counts as not handled, and Settings says so."
- "Checks:" line: unchanged in what ran (cargo xtask roots did not run this time).

Review of claude/6935-r1 at 27642f4c78c68477829bcd98849802f4183414ae (one commit on a2e51a425, PR #6935, Fixes #903)

Verdict: CLEAN

Findings: none.

What was weighed
- Folder order. The prefs are now saved before attach_thumb_cache in both the "same folder" path and the main path (crates/engine/src/cmd/previews.rs:2175-2178, 2229-2232). A failed save puts thumbs_dir back and leaves the old cache attached, so the saved folder and the one in use stay the same. Before a new job replaces an ended one, settle_thumbs_job runs (previews.rs:2145), so an old incomplete move's forget_preview_sizes runs while the old folder is still current. When the job thread finishes, it only writes into its own ThumbsJob. A new job can start only after the old one has stopped running, and library.rs:1327 drops the job when another library opens, so an old job's end can't be applied to the new folder. The activity row is dropped before the result is published (previews.rs:2304-2305), so a job reported as ended has no row left.
- Free-space read. disk_alert.reset() (previews.rs:2235) marks a running read of the old drive stale, and the new drive is read once it answers. That reuses the library-open path, so it starts no extra workers.
- Temp files. temp_of (crates/preview/src/disk.rs:856-861) gives names like tmp<pid>x<ThreadIdN> and tmpmove<pid>x<ThreadIdN>. Both are ASCII alphanumeric after "tmp", so is_cache_file_in (disk.rs:904) still treats them as the cache's own files: a temp left by a crash is pruned and removed by Delete as before. is_thumbnail never counts them as thumbnails or moves them, and temps left under the earlier naming still match the same rule.
- Folders that can't be listed. Their errors are counted as failures, but progress leaves them out (disk.rs:740-772, 818-850). If the top folder can't be listed, total is 0 and Settings says "The thumbnails were left in X". If only a shard can't be listed and every listed thumbnail was handled, Settings says "Some thumbnails were left". The hint shows the last job's result only; nothing retries, so it can't repeat for ever. A NotFound top folder (unplugged drive) is not counted as a failure.
- Settings now keeps its state per library (performance.rs:424-427, 482). library_generation changes only when a library opens (library.rs:1222).
- Tests. The job hold is an mpsc Receiver: if the sender is dropped without sending, recv() returns at once, so a failed test can't hang on it. Each wait loop has a 20 s limit and polls; no assertion depends on timing. The test where the save fails blocks the write with a directory named prefs.json.tmp, which works for root and on Windows. The unlisted-folder test is unix-only and skips through testkit when run as root.

Nits
- crates/preview/src/tests.rs:329: as root (this container, and any root CI) a_cache_folder_that_cannot_be_listed_is_a_failure only records a skip. I ran it here as uid 65534.

Out-of-scope follow-ups: none.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok
- clippy -D warnings, -p lightcraft-preview -p lightcraft-engine --all-targets: ok
- clippy -D warnings, -p lightcraft-ui-egui --lib: ok
- lightcraft-preview lib tests: 49 passed. As root, the unlisted-folder test skipped; run again as uid 65534, it passed.
- lightcraft-engine lib tests: thumb 530 passed, preview 405 passed, disk_space 11 passed, import 52 passed
- lightcraft-ui-egui lib tests: performance ok, settings_dialog ok
- Revert checks, each test fails with its fix reverted:
  - disk_alert.reset() removed: a_free_space_read_of_the_old_thumbnail_folder_raises_no_alert fails (import.rs:4151)
  - old order (attach, then save_prefs): a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing fails (import.rs:4109)
  - errors from folders that can't be listed ignored: a_cache_folder_that_cannot_be_listed_is_a_failure fails (tests.rs:350, as uid 65534)
- Hygiene: no CRLF, no scratch files, no other vendors' names in the diff or the commit message.

Not run: the wasm check (only native code changed), the Windows leg, the full ui-egui suite (runs out of memory here), and the xtask layers/assets/parity checks (no manifest or asset changes apart from a dev-dependency).

Review of claude/6935-c1 at c6776caa5 (one commit on PR #6935's head 27642f4c7), for threads/6935.md and claude/report-6935-c1

Verdict: NOT CLEAN (three minor findings; nothing lost in the cases the threads named, all six threads are addressed)

Findings, most severe first

1. Minor. The new transfer gate binds only the library's own thumbs folder, not the folders the transfer was started on. crates/engine/src/cmd/previews.rs:2260-2261 sets a gate only when place == Library or custom is None.
   Scenario: the cache is on a chosen folder /media/u/Photos/cache (USB drive). Choose another folder with "Delete them" (existing = discard). While the background delete runs, the drive is unplugged and another drive with the same label is mounted at the same path, holding its own cache folder there. remove_all (crates/preview/src/disk.rs:858 onward) goes on deleting the cache files it listed by path, now on the other drive, a folder nobody chose. A Move takes them instead. It is the same fault as thread PRRT_kwDOU1ac_M7JDhKO, for the chosen-folder case this PR adds.
   Root-cause fix: bind every transfer to the folders it started on. Take OpenedFolder::at(from), and at(to) for a move, when the command runs, and use their check() as the gate whatever the place. The library gate can stay in addition. A held-worker test can swap a chosen folder for a copy, as a_thumbnail_move_stops_when_the_library_folder_was_replaced does.

2. Minor (cost). move_one fully decodes each copy already in the new folder before it drops the source. crates/preview/src/disk.rs:831: read_regular, then decode_jpeg.
   The disk cache also holds loupe previews, up to the loupe edge (about 3000 px). On this machine a full decode took 1.4 ms for a 512x341 thumbnail and 69 ms for a 3000x2000 preview (opt-level 2 dependencies, as in dev builds).
   Scenario: libraries that share a folder, or a "Leave them" followed later by a Move back. Most files collide, so a move with 10k loupe previews spends about 11 minutes of worker CPU on checks that used to be one unlink each. It also makes a 24 MB pixel buffer per check, and read_regular can read up to 2 GiB of a junk file.
   Fix: check the file's structure, not its pixels. A file that is not empty, starts with FFD8 and ends with FFD9 catches the empty and cut-short cases the thread names. A header-only probe of the size is another way. Keep the full decode out of the move loop. The existing test a_move_replaces_a_damaged_copy_in_the_new_folder covers either form.

3. Minor. The Settings probe answer is not tied to the folder it looked at. crates/ui-egui/src/dialogs/settings/performance.rs:459-462 and 540.
   Scenario: the cache is on a sleeping network share, so its probe hangs (running = true). Choose a local folder. asked_at is reset, but no new probe starts while the old one runs. found still holds the share's last answer, which with_thumbs_probe merges into the local folder's status. The new path then shows in red with "This folder is not available…", or the "Existing thumbnails" row is missing, until the share's probe returns, which can take minutes. Meanwhile Choose Folder sends no `existing`, and the engine refuses with "pass existing". The same refusal can happen before the first answer has landed.
   Fix: store the probed path (and chosen flag) with found. Show an answer only when its path is loc["path"], and let a probe of a new path start even while a probe of an old path runs (state keyed by path).

Nits
- crates/engine/src/library.rs:370: thumbs_gate is unused on wasm32, so the wasm check gets a new warning. It does not deny warnings. Add #[cfg(not(target_arch = "wasm32"))].
- crates/preview/src/disk.rs:747 (GATE_CLOSED): the gate also closes when the library's drive does not answer (OpenedFolder::check returns a non-NotFound error), but the reason given is always "is not the one it was opened from".
- crates/engine/src/cmd/previews.rs:2261: with custom None (back to the library's thumbs), "Delete them" for the old chosen folder is also stopped by the library gate, though only the chosen folder is touched. Nothing is lost, and finding 1's per-folder gate settles it.
- crates/engine/src/cmd/previews.rs:2412 (command doc): the `wait` answer now also carries unlistedCount, but the doc lists only {handled, failed, failedCount, stopped}.
- Thread PRRT_kwDOU1ac_M7JApkI (entry-level listing errors) has no test. The reason c1 gives holds for a local file system.

Out-of-scope follow-ups (already in claude/report-6935-c1)
- Choose Folder / Use Library Folder in Settings run library.thumbnailCacheLocation on the UI thread (crates/engine/src/cmd/previews.rs:2246 disk::any, and thumbs_location_json at the end). A sleeping share stalls that one click.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-preview -p lightcraft-engine --all-targets -- -D warnings: ok.
- lightcraft-preview lib tests: 52 passed.
- lightcraft-engine lib tests, filter "thumb": 54 passed (this commit's engine tests included); filters thumb, preview, import, disk_space: 949 passed, 2 ignored.
- Revert checks, each run on this commit with that part reverted:
  - settle's `h.done == 0` removed, and the gate forced open in previews.rs: a_thumbnail_move_that_carries_nothing_forgets_what_was_prepared and a_thumbnail_move_stops_when_the_library_folder_was_replaced both FAIL.
  - disk.rs destination decode check, `from.is_dir()` check and the gate checks removed: a_move_replaces_a_damaged_copy_in_the_new_folder, a_move_from_a_folder_that_is_gone_says_so and a_closed_gate_stops_a_move_or_a_delete all FAIL.
- Decode timing: a throwaway test, not committed.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the diff or the commit message. Tests assert relations; each makes its own temp folders, with no shared ids.

Not run: clippy on lightcraft-ui-egui, the wasm check, the engine lib suite outside those filters, the full ui-egui suite (it runs out of memory here), the unlisted-folder test as non-root (it skips as root), Windows and macOS, and xtask layers/assets/parity. A run still in progress at report time may be added below.

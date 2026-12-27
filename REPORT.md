Reviewed: 575bfcb7933027b3abd129cbe9b8362478954e62
Verdict: CLEAN

Review of pull request #7030 at claude/7030-d10 (FINISH NOW scope). d9 (ba8b491cd) was CLEAN; the Windows CI of 6e02eac2c then failed 10 import_move tests (threads/7030-windows.md). New here: 575bfcb79 only.

Do the causes explain every Windows failure (read from the code)?
- 8 tests kept every original with "another photo in the library uses it now" (removed, relinked, poisoned, new-reference, alias, change-under-way, only_changes, and later_batch, which never reached the unlink because both stayed). At 6e02eac2c FileId on non-Unix was size + modified only; write_png gives a.png and b.png one size and pins one time, so remove_compared's `c.original.contains(id)` matched another photo's report of the other file. In the removed test only a is reported, yet b is kept: only that identity match can do it, not the path spelling (RUNNER~1). Explained.
- files_that_change_after_the_comparison: the not(unix) Stamp held size, mtime, birth time; a same-length rewrite with mtime set back left it equal, so the changed original went. Explained.
- a_move_run_in_place: photo.trashFiles is refused where the system Trash is unavailable (trash_job works_here); test-only. Explained.

Are they fixed for Windows paths?
- import_move.rs OnDisk::at: one FILE_READ_ATTRIBUTES handle (std's shared open, backup semantics, reparse point opened itself unless followed) gives metadata, safe_file::open_file_id (full 128-bit ID, legacy index fallback for FAT) and the FILE_BASIC_INFO change time. FileId now carries Some((volume, id)), so two files of one size and time differ; c.original holds the original by both link and target, and the report is read followed, so a report of the original itself still matches.
- own copy: compare_move keeps FileId::followed(dst) only when not surely the original; remove_compared drops reports surely that file. A report of the original can't pass as own: it carries the original's number, which own was filtered against. The legacy-index fallback can't make a different file look like own in a losing direction for the same reason.
- Stamp: changed = ChangeTime (NTFS/ReFS move it on every write); where it is 0/None, changed_since compares each compared pair byte for byte again before the unlink. The NoChangeTime test proves the rewrite case keeps the original and the unchanged case still moves both.
- PlanOnlyBin: works_here defaults true, trash() never runs; the test no longer depends on the platform.

Root cause
The cause is that "which file is this, and has it changed" was answered from what Unix metadata happens to give, and on Windows that collapsed to size plus modification time, which a second file or a date-preserving rewrite can share. The commit removes it at that one place (OnDisk::at reads the file system's own number and change time on every system, with an explicit None meaning doubt), and the copy is now recognised by identity instead of path text. I found no other path to the same fault: Reported::look, compare_move and Stamp all read through OnDisk, and the remaining text rules (names, move_key) only add keeps.

Neighbour list (changed lines and their direct callers): FileId::of/followed/read (place made, Written/rollback is_made, Reported::look, compare_move), Stamp::of (Compared::around via verify_copy and backup_compared), Compared::changed_since (remove_source at commit.rs:2027, under the removal entry), safe_file re-export. Removed FileId::from_meta and size_and_time have no other users (grep, all cfgs). RestoreStamp in import/job.rs is untouched.

Regression pass vs 6e02eac2c: Windows reports of another file of equal size/time no longer keep (intended); Windows rewrites with dates set back now keep (intended); copy given to another photo under another spelling now lets the original go on all systems (intended); hard-link-placed copy given to another photo now keeps (safe); Unix unchanged except Stamp also holds birth time (stable per file).

Findings
None.

Notes
- Where no change time is recorded (FAT/exFAT on Windows, i.e. most cards), every Move re-reads the original and its copy (and backup) before the unlink, while the removal entry is held: slower Move from cards, and a rename naming that file name is refused for longer. Worker thread only; nothing lost.
- If a volume reports a change time that is just the write time (not verified for exFAT), a date-preserving rewrite between comparison and unlink stays invisible there, as before this commit.
- A reported file whose ID can't be read (None) no longer equals an original that has one; it is still kept by file name (same_name) and by path names. Small, and only for odd shares.
- The new tests prove the Windows branch only on Windows (Linux uses injected faults); the Windows CI is the real check.

Checks run: cargo fmt --check (clean); cargo clippy -p lightcraft-engine -p lightcraft-catalog --all-targets -D warnings with rustc 1.98.1 (clean; rustup update not run); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib import_move: 76 passed, 1 ignored.
Not run: Windows target clippy or tests, macOS, revert runs (the Linux path already had inodes, so the new tests pass there without the fix except through the injected faults), ui-egui, wasm.

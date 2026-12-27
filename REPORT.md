Reviewed: 5173f9b968d414bfdfe745dc2e2b4a243e0c0f00
Verdict: NOT CLEAN

Review of pull request #1425 (import review: say what a duplicate matches, Import Anyway) as a whole at claude/1425-d9, head 5173f9b, against its merge base with upstream main b51c8c56f. The newest commit (5173f9b) was read with care.

Merge with current main (d646a0da): conflicts in docs/whats-new.md only. The new What's New entry of 5173f9b and main's newest entries are both at the top. All code files merge cleanly. This is not a finding. The author's report says a trial merge with 076d19650 had no conflict, but main has moved since then.

Neighbour list (mine, made before reading the author's report)
- KnownFiles::find / same_file callers: the review scan (scan_files, also Synchronize Folder through sync.rs:342/348; "path" duplicates are left out of the relocation of missing photos, sync.rs:466); the job (job.rs:1635 for files whose content is known or ticked; job.rs:1351 for promoted browsed files); note_sources_in_use (Move, thorough).
- source_user after the save (commit.rs finish_moves, on the session's thread) through known::one_file.
- Main's other ways to tell one file: RestorePaths (Restore's relink refusal, now FileIdentity) and OriginalGuard / originals.rs (writes over originals; its own private FileIdentity type, which records directory-entry state, not "is this the same file").
- Ways one file is reached: `./`, `..`, symlinks to the file or its folder, letter case, hard links, and a second mount of the same volume (bind mount, container or sandbox path, a NAS share reached by host name and by address, macOS /System/Volumes/Data).
- Move: placement by hard link on the same volume, so the source has two links until removal. Run_plan runs part way through a batch (job.rs:1614, 1746) and at the end (1812). Later batches, failed and cancelled transfers, and a Move of both names of one file.
- Restore, Skip and Import as new over a trashed record whose file is a hard link of the import's file. Browsed (Local) records.
- Platforms: Unix (dev+inode); Windows (file id through an open, else the resolved path in lower case); has_multiple_links is true on error and on other targets; wasm (canonicalize fails).
- Cost: link-count stat per asked file; an identity sweep of every known file once per job (review and import, each); Windows opens.
- CLI, control channel, MCP texts (specs.rs, tools.rs), What's New, the PR text and the reply lines.
Compared with the author's list: same ground, except a second mount path of one single-link file. That case is finding 1.

Findings

1. (P2, NOT CLEAN) A file reached through another mount is still a second file. A ticked Import Anyway makes two records of one file, and a Move removes the library photo's own file.
   crates/engine/src/import/known.rs:197 (find reads identities only when the asked file has more than one link) and known.rs:50-58 (one_file: the same gate).
   Probe, run on this head (Linux, local test, not pushed): library photo /lib/a.png; /mnt is a bind mount of /lib, so /mnt/a.png is the same inode (same dev and ino, one link) under another resolved path.
   - The review lists /mnt/a.png as a tickable content duplicate of photo 1.
   - library.import {paths:[/mnt/a.png], importAnyway:[/mnt/a.png]} (Add) returns {"imported":[2],"importedAnyway":1}: two records of one file. They share one XMP sidecar, so edits written for one overwrite the other's.
   - The same with mode move returns {"imported":[2],"importedAnyway":1,"moved":[{from:/mnt/a.png,...}]}. Then /lib/a.png is gone: photo 1 is missing its file, and its edits sit on a record with no file. The PR's text and What's New say "a Move never removes a file a photo uses".
   Main can't do either: there, the file is an untickable content duplicate and is never moved. Real forms of this case: a NAS share mapped as a drive and also reached as \\host\share, or by name and by address (Windows canonicalize keeps them apart, while the file id the server gives is the same); Linux bind mounts, Docker, Flatpak or Snap paths; macOS /System/Volumes/Data/... next to /Users/....
   Root cause: the link-count gate assumes a file with one link has no path except its spellings. A second mount breaks that assumption. Main's RestorePaths, the type this commit shares, has no such gate. It reads the identity of every library path when it is built, and the asked file's identity on every contains() call (job.rs:162-167, 209-224). So it refuses this alias, while KnownFiles accepts it. The type is shared, but the rule is not.
   Fix at the cause: wherever a wrong "another file" answer makes a second record or removes a file, tell files by identity whatever the link count. That is a thorough find (ticked Import Anyway files and Move sources) and one_file in source_user. Keep the link gate only for the review's non-thorough labels. There a miss only shows "content" where "path" was meant, and the import then refuses the tick as a path duplicate. The cost falls only on Move jobs and ticked files: one identity sweep of the library per job, the same order as the folder listing the Move already does. Test: the bind-mount case where mount works, or the case through the without_identities-style stand-in inverted (an identity function that maps two paths to one identity with one link each).

Nits
- Cost on Windows: has_multiple_links opens each asked file (safe_file.rs:1305), and the identity sweep opens every library file, once per review and once per job, at the first multi-link file. The PR text says "one more stat per source". On Windows it is an open, and over a share it is a network round trip. Say so.
- Two types named FileIdentity in one crate (import/known.rs and originals.rs:42) answer different questions (which file vs. directory-entry state). A doc line on each, or a different name for the private one, would keep readers from mixing them up.
- The hard-link tests are cfg(unix) only. The Windows FileId branch moved whole from main, but no test exercises it on the Windows leg.

Out-of-scope follow-ups (main the same way, in code this PR doesn't touch)
- Undo of a Move with Import as new brings back the purged trashed record whose file the Move removed (commit.rs finish_moves; main the same for the exact path).
- A library photo with a stale digest, met under another path and not ticked, is added as a second record (job.rs:1631-1635, the lookup is gated on known content; main the same).
Not accepted as follow-ups, because they concern code this PR adds:
- The author's follow-up 1: a later batch of a Move job meets another name of a file an earlier batch moved, and KnownFiles knows only the source name. With a ticked importAnyway this can make a second record of the moved file. It is headless-only (the review sees both names and refuses the tick) and needs a split across batches. I count it as part of finding 1's area and did not probe it. Fix: note each committed Move destination in KnownFiles.

Root cause
- The newest commit's point (d8 finding 1, hard links): I found the cause before reading the author's account. KnownFiles keyed files by canonical path, while main's RestorePaths keys them by file identity. Moving RestoreIdentity to known.rs as FileIdentity and using it in KnownFiles::find and one_file removes the cause for hard links, in the review, the job, before and after the save, and in both orders (tests pass, and the author's revert run shows 4 failing without it). It is not a flag at one caller.
- Reached by another path: a second mount (finding 1). The commit shares main's type but not main's rule. RestorePaths compares identities always; KnownFiles only behind a link-count gate. So the rule is still one layer above "file identity" for exactly the cases where a wrong answer makes two records or removes a photo's file. A cost gate placed where safety depends on it is the symptom pattern: NOT CLEAN until thorough lookups and one_file compare identity without the gate.
- note_sources_in_use moved before run_transfers: right. After the transfers, a same-volume placement makes every source multi-linked, so the gate would start a sweep for every source. Before them, the records found are the same, because in_use keeps only library records, which are all listed at the first lookup.
- Arc instead of a clone of the catalog per review: removes the cost at its cause.

Earlier threads, each run on this head
- PRRT_kwDOU1ac_M7JMfnq / PRRT_kwDOU1ac_M7JQY8j (Move + Import as new keeps a purged record's source): settled. a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces, a_move_as_new_keeps_a_source_a_surviving_alias_uses and a_move_as_new_keeps_a_source_a_live_record_still_uses_when_it_replaces_a_trashed_one pass. A probe with a hard link of the trashed photo's file (Move + fresh) removed the source and purged the record; the content stays at the destination.
- PRRT_kwDOU1ac_M7JMfnr / PRRT_kwDOU1ac_M7JQY8m (Shift-click range): settled. dialogs::import::tests::a_range_passes_over_only_the_files_that_would_be_imported_anyway and leave_them_keeps_a_trashed_file_out_until_it_is_clicked pass.
- PRRT_kwDOU1ac_M7JMfnw / PRRT_kwDOU1ac_M7JQY8o (headless Import Anyway and a trashed Local record): settled. a_trashed_browsed_photo_makes_no_file_a_copy passes (no :dup, no importedAnyway).
- PRRT_kwDOU1ac_M7JMfnv / PRRT_kwDOU1ac_M7JQY8p (tooltip against badge): settled. match_line branches on the same deleted flag the badge reads (body.rs:735-753), and a_match_in_recently_deleted_is_named_as_such passes.
- Maintainer's stale-digest review: open. The author's reply line ("the last open form, a hard link, is closed by this commit") is not true: a second mount path is still open (finding 1).
- Restore over a hard link (probe): a trashed photo whose file has a hard link in the import is restored in place, both under Add and under Move, with no relink and the source kept. Ticked, it is a path duplicate. Right.

Regression pass (whole diff vs main b51c8c56f): inputs whose result differs from main
- A content duplicate that is the same file as a library photo or an earlier file under another spelling, symlink or hard link: reported "path" (was "content"); not tickable. Intended.
- The same with a trashed match under Restore: restored in place after verifying its own file (was the content route). Intended.
- Content duplicates ticked by hand (importAnyway): imported with a :dup hash and counted (new). Range clicks and Check All leave them unticked. Intended.
- Import as new: purges every trashed record with the content (was one per hash). Intended and stated.
- Ranking among photos with shared content: live before trashed, original before :dup (was last-wins). Intended.
- Catalog import recheck: browsed-only matches are no longer duplicates; duplicate records get :dup<id>. Intended.
- Reload, lens lookup, sync and merge reuse treat <digest>:dup<n> as the same content. Intended.
- Synchronize Folder: a new file that is a hard link of a library photo's file is now a "path" duplicate, so it is not used to relocate a missing photo with that content (main relinked the missing photo onto it, making two records of one inode). Intended by the issue's rule; not stated in the PR text.
- Move: a source a library record uses under another spelling, symlink or hard link is kept with a reason (was removed). Intended. Cost: every library folder listed once per Move job, plus one link-count stat per source (stated).
- Dialog: content duplicates tickable; importable cells are Tab stops toggled by Space/Enter. Intended.
- NOT intended: a ticked file that is a library photo's file through another mount is imported as a second record (Add), or moves the photo's file away (Move): finding 1.
Checked unchanged against main: new files under Add and Copy (no lookup, no stat); a file at a photo's own path; a trashed photo's own file; browsed photos; a failed or cancelled Move transfer (its in_use entry is never read).

Outside reader's pass: no new UI-thread work, except source_user (now up to two identity reads per in_use record; bounded). Success counts come from the engine's report of the batch. The kept reason is built from the record as it is after the commit. No fixed waits in the new tests. Test folders are per test and per process.

Checks run (Linux, RUST_TEST_THREADS=2, test build with rustc 1.98.1)
- cargo fmt --all --check: pass.
- lightcraft-engine lib tests filtered import (includes import::known::tests and tests::import), sync, missing: 637, 123 and 106 passed, 0 failed (1 ignored in import).
- lightcraft-mcp lib tests: 116 passed, 1 ignored. lightcraft-ui-egui lib tests dialogs::import: 51 passed.
- Probes (local, not pushed): bind mount of the library folder (finding 1, Add and Move); hard link of a trashed photo under Add/Move x Restore/Import as new, ticked and not.
- cargo +stable clippy (rustc 1.101.0, after rustup update stable) -p lightcraft-engine -p lightcraft-mcp -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings: pass.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-mcp -p lightcraft-ui-egui: pass (14 warnings in lightcraft-ui-egui, in code this PR does not change).
Not run: cargo xtask wasm with the web app, cargo xtask ci, the full engine and ui-egui suites, Windows and macOS (file ids over shares, firmlinks), a revert run of the newest commit's tests (the author reports 4 failing without it; by reading, they would).

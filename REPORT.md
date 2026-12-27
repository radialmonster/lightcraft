# 7030-d10 report

Branch claude/7030-d10, head 575bfcb7933027b3abd129cbe9b8362478954e62 (one commit on the pull request's head).
Base: 6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d (the pull request's head). Main not merged (no conflict asked for it).

## Root cause

### 1. Nine tests: every original stays on Windows with "another photo in the library uses it now"
Symptom: on Windows the worker keeps every original whenever the library reported any file since the commit.

Why, step by step (evidence):
- remove_compared (import/commit.rs, `others().any(... r.id ... c.original.contains(id) ...)`) keeps an original when a
  reported file's FileId equals one of the original's FileIds.
- FileId (import_move.rs, at 6e02eac2c lines 50-83) was `{ inode: (dev, ino) on unix only, size, modified }`. On Windows
  it is size + modification time and nothing else, so two different files of one size and time are equal.
- The tests' a.png and b.png are written by write_png with the same dimensions (one byte of data differs), so they
  compress to the same size, and write_png pins both to the same instant (CLOCK). The import's copies keep that time.
  So on Windows FileId(out/a.png) == FileId(card/b.png) == FileId(mount/a.png) and so on.
- Evidence in the messages, one per test, for the claim "spelling is not the cause": in
  a_photo_removed_before_the_move_worker_keeps_its_original only photo a is deleted, so the only report is
  (a, ...\out\a.png). b is kept with "another photo". That report is not b's own copy, so `r.path != c.own` (the
  spelling check the brief suspected) cannot be what let it through; key and names are a.png's, not b's; only the
  FileId comparison can match it, and it matches by size + time. Same pattern in the removed, relinked, poisoned,
  new-reference and only_changes tests (the other photo's report keeps b, or a, through the other one's size and time),
  and in a_file_named_like_..., where mount/a.png (time of card/a.png, which is also card/b.png's time) keeps b.
- The spelling path, written out for the paths in the messages: r.path = normalize_import_path(catalog path); the
  catalog path of a Move's photo is `stored`, made at import/commit.rs:190 as `pl.dst.to_string_lossy()`, and c.own was
  normalize_import_path(p.dst.to_string_lossy()) of the same `pl.dst`. Both are
  `c:/users/runner~1/appdata/local/temp/lc-move-.../out/a.png` (normalize lower-cases and turns `\` into `/` on
  Windows). They only differ for a photo relinked to the copy through another spelling (8.3 name, `..`, `\\?\`), and
  then the copy counted as "another photo" (a needless keep, never a removal).

The one decision: "which file is this" was answered by FileId, and FileId on Windows did not hold the file's identity
at all; derived equality then treated "size and time equal" as "same file".

Other symptoms of that cause: (a) the alias test and every report-driven keep on Windows; (b) Written/rollback
(`remove_ours` is_made, remove_orphan) took any same-size-same-time file at the copy's path for the one the import made
(the content compare there kept it safe); (c) Stamp's id half told nothing on Windows, so a replaced file of the same
size and times looked unchanged (finding 2 below shares this).

Fix: FileId carries the file system's number for the file on every system: (dev, ino) on Unix, (volume serial number,
128-bit file ID, falling back to the legacy index) on Windows, read through one handle opened for attributes only
(shared read/write/delete, like std's own opens), with the size and time from that same handle (import_move.rs
OnDisk::at). `None` only where no number can be read; then size + time stay as the fallback and equality keeps
"keep when in doubt". FileId::surely_same says "known to be the same file" (both numbered, same number).

"Is this the photo's own copy" is now answered by identity, not text: compare_move takes the copy's FileId (followed)
and keeps it as `own` only when it is known and not the original's own number (a hard link of one file, or an
unnumbered file, is not told apart: keep). remove_compared leaves out a report that is surely that file. Chosen over
"by record id" because reports from the photo's own id already keep it (heard.changed); the only reports that can name
the copy come from other records (another photo given the copy), and those are told apart only by which file they
lead to. Chosen over "one function makes both strings" because the user can give any spelling of the copy (relink).

Why the first version's Windows run passed: 759a19987 (the first commit) had no identity comparison with reported
files and no recheck stamp. a2f002391 brought FileId with `made: (len, modified)` on non-Unix (and the Stamp recheck);
19e1bd87f ("decide a waiting original's other users by file identity") started comparing reported files' FileIds with
the original's, which on Windows matched any same-size, same-time file. 3ee9980d2 added the same-name rule. (I could
not read the CI history: the GitHub API is not open to this session; this is from the code at each commit.)

### 2. files_that_change_after_the_comparison_keep_the_original: a changed original removed on Windows
Symptom: (1, 1) for (0, 2): card/a.png rewritten after the comparison was removed.

Why: the test rewrites card/a.png in place (std::fs::write truncates the same file) with a picture of the same size and
write_png sets the modification time back to CLOCK. Stamp on not(unix) was { FileId (size, time), len, modified,
created }: same file, same size, same time, same creation time. Nothing a writer can't set back was in it; on Unix
ctime is. So the dangerous direction is real, not the test's fault: any program that rewrites a file and keeps its
dates (a sync tool, a metadata writer that preserves times) passes the recheck on Windows. b was kept correctly (it was
compared after the change: "out/b.png is missing or changed").

Fix: Stamp = { FileId (with the real number), changed, created }, where `changed` is the status change time on Unix
(ctime, ns) and the NTFS/ReFS change time on Windows (FILE_BASIC_INFO.ChangeTime, 100 ns, read through the same handle;
lightcraft_wincolor::open_file_change_time already existed, now re-exported from lightcraft_catalog::safe_file). A write
moves it whatever dates are set afterwards. Where the file system records none (`None`, e.g. FAT-family volumes that
report 0), the stamp can't tell such a rewrite: Compared now keeps the pairs it compared byte for byte
(original/copy, copy/backup), and changed_since compares such a pair again, between two looks at the stamps, before the
unlink. Linux and macOS never re-read (ctime is always there). The duplicate len/modified fields of Stamp are gone (they
were FileId's).

Other symptoms of the same cause: the copy and the backup had the same blind spot (a copy rewritten with its dates kept
before the unlink); covered by the same pairs.

### 3. a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved
photo.trashFiles is refused where the system's Trash is not available (Windows today: trash_job.rs:396,
`!s.trash.works_here()`). The test only needs a Trash plan held on another thread. It now gives the session a Trash
that takes nothing (PlanOnlyBin, works_here true by default): the plan reserves the same names on every system and is
never run. No cfg.

### What the rounds had in common
The recurring shape of this pull request's findings: one question ("is this the same file / unchanged") answered from
what one system happens to give (inode, ctime) and assumed elsewhere. This change puts that answer in one place
(OnDisk::at) with the per-system reads behind it, and an explicit "unknown" (`None`) that every comparison treats as
doubt: FileId::surely_same for "known same", derived equality (size + time fallback) for "maybe same, keep", and
Stamp::tells_rewrites for "the stamp is blind, read again".

## Regression pass: inputs whose result now differs from 6e02eac2c
- Windows, any report of another photo's file of the same size and time as an original: was kept, now removed when
  the file numbers differ (the fix).
- Windows, an original, copy or backup rewritten in place with its dates set back after the comparison: was removed,
  now kept (NTFS/ReFS change time; elsewhere a second byte comparison).
- Windows, a file another program holds open: FileId/Stamp now open a handle for attributes only. Windows checks
  sharing modes only for data and delete access, so such a file still opens (as std's own metadata() opens one); if an
  open fails anyway, the original is kept ("could not be looked at again" / "changed while it was compared"). Safe
  direction.
- Windows, volumes that report no change time (0): the worker reads each original and its copy (and backup) once more
  right before the unlink. Slower there, never removes more.
- All systems, another photo given the copy under another spelling (`..`, a linked folder, an 8.3 name): was kept, now
  the original goes (the fix). Under the exact spelling: unchanged (removed).
- All systems, a Move placed by hard link (same volume) and another photo given the copy: was removed when the path
  text matched; now kept, because the copy and the original are one file and a report of it can't be told from one of
  the original by identity. A needless keep in a rare case; the alternative is the text rule.
- Unix/macOS otherwise: no change. Stamp now also holds the creation time (statx birth time where the kernel gives it;
  stable for one file), and its duplicate size/time fields are gone.
- wasm32 / other systems: FileId unnumbered as before on non-Unix; Move does not run there.

## Neighbour list (every place that uses FileId, Stamp, Compared or the path text this touches)
- import_move.rs place(): `made: FileId::of(&dst)` and sidecars' made. Changed (now numbered on Windows); consumers
  below.
- import_move.rs remove_ours is_made, remove_orphan, Written::made_from/placed, rollback_claimed, remove_written_claimed:
  changed in effect: on Windows a file at the copy's path is "made" only with the same file number (stricter, safe
  direction; content is still compared). Covered by the existing rollback/written tests (run).
- import_move.rs Compared::around / backup_compared / verify_copy / remove_source: changed (pairs, re-read when blind).
- import_move.rs HeldOriginal (RestoreStamp) and import/job.rs RestoreStamp/CopyOutput: not affected; RestoreStamp on
  Windows has no change time either, but every use there re-reads content or holds a read guard (check_file,
  with_verified_source). Noted as a follow-up, not this pull request's.
- import/commit.rs Reported::look: changed (FileId::read, one open; size/time from the FileId; NotFound still "missing").
- import/commit.rs compare_move: names (src + canonicalize, normalized), original (FileId::of + followed), key
  (move_key), look (now from FileId::followed), own (now a FileId). remove_compared: own by identity; same_name uses
  the reported FileId's size and time.
- Other text comparisons of this pull request, both sides and where each string is made:
  - c.names vs r.path: names from p.src (as written) and canonicalize(p.src) (`\\?\` form on Windows), both through
    normalize_import_path; r.path from the catalog path through normalize_import_path. A spelling mismatch only misses
    the name match; the identity match (now real on Windows) and same_name still keep. Not changed.
  - move_key (claim.removing(&c.from), reservations in Session::move_names, MoveWaiting.photos): file name lower-cased
    from either side's path. An 8.3 short file name (A~1.PNG) differs from the long one: a change naming the original by
    its short name is not refused during the unlink window, but the worker's identity check still sees it once
    reported. Follow-up (below).
  - MoveWaiting.placing / copies vs catalog paths (Session::move_names, track_cleanup_ownership): both from `stored` /
    `pl.dst` through normalize_import_path (same strings). A differing spelling only makes a change reserve or report
    more: safe direction. Not changed.
  - sidecars: finish_sidecars compares bytes, same_backup uses safe_file::same_file_identity (real Windows ids).
    Not affected.
  - backup: compared by bytes and identity; now also re-read when blind. Changed.
- CPU/GPU/web worker wire, caches, catalog format, presets, XMP: not involved (no stored data changes; FileId and Stamp
  live only in memory during an import).
- wasm32: OnDisk::at takes the not(windows), not(unix) branch (no number, no change time); Move never runs there
  (browser libraries have no Originals folder). Checked to compile.
- macOS: the unix branch (dev, ino, ctime), as before.
- Undo/redo, switch of library half way, stop part way: unchanged paths; a stamp that can't be read or a re-read that
  fails keeps the original.

Windows-only code read against the new forms (searched the whole repository for FileId, Stamp, from_meta,
Compared::around, size_and_time, open_file_change_time): import_move.rs OnDisk::at (cfg(windows) branch, new),
safe_file.rs re-export; no other cfg(windows)/macos/wasm32 caller of the changed items exists.

## Tests (crates/engine/src/tests/import_move.rs)
- two_files_of_one_size_and_time_are_told_apart (new): two files with one size and time have different FileIds and
  Stamps, and with Fault::NoFileIds they compare equal but not surely_same. Runs on every system; on Windows it fails
  against 6e02eac2c's FileId (size + time only).
- a_rewrite_that_sets_the_dates_back_keeps_the_original_where_no_change_time_is_recorded (new): with
  Fault::NoChangeTime (the file system records no change time), the original, and in a second run the backup, is
  rewritten in place with as many bytes and its dates set back while the worker waits after the comparison; the
  original stays ("after it was compared"), FileId unchanged; unchanged files with a backup still both go.
- another_photo_given_the_copy_under_another_spelling_lets_the_original_go (new): another photo relinked to the copy as
  out/sub/../a.png: both originals go; with Fault::NoFileIds a.png stays ("another photo": unknown identity is doubt).
- a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved: PlanOnlyBin instead of the system Trash.
- run_moves_holding and run_moves_elsewhere: the worker thread takes the calling thread's injected fault.
Reverted runs and half-right versions (each probe applied, the import_move tests run, then restored with git checkout):
  - No second byte comparison (changed_since never re-reads): a_rewrite_..._no_change_time_is_recorded fails (both
    originals removed).
  - Re-read only the original/copy pair, not the copy/backup pair: the same test fails on its backup run ("blind-backup:
    []": the original went).
  - The photo's own copy told by path text again (`r.path != normalize(dst)`): another_photo_given_the_copy_..._spelling
    fails, (1, 1) for (2, 0).
  - The own copy told by plain FileId equality (size + time where unnumbered), without the "not the original's own
    number" condition: the same test fails on its NoFileIds run, (2, 0) for (0, 2): both originals removed although the
    copy can't be told from them. This is the unsafe direction the surely_same rule exists for.
  - The old Windows identity on Linux (FileId never numbered, everything else as committed): 13 import_move tests fail,
    among them all eight Windows "another photo" failures of the CI log (a_change_under_way..., a_file_named_like...,
    a_later_batch..., a_photo_relinked..., a_photo_removed..., a_poisoned_claim..., a_waiting_original...,
    only_changes...), plus two_files_of_one_size_and_time_are_told_apart, another_photo_given_the_copy..., and three
    link/case tests that are Unix-only or need a case-sensitive disk. This reproduces the Windows failures on Linux
    from the one cause.
  - two_files_of_one_size_and_time_are_told_apart cannot fail on Linux against the old code (the inode was always
    there); it fails on Windows against 6e02eac2c by construction (FileId was size + time) and under the probe above.

## Checks
Run (RUST_TEST_THREADS=2, toolchain 1.98.1 unless said):
- cargo fmt --all --check: clean.
- lightcraft-engine lib tests: tests::import_move 76 passed 1 ignored (write_policy_timing, ignored on main too);
  tests::import 359 passed 1 ignored; import:: 389; tests::trash 126; trash 175; tests::sync 68; cmd::convert 22;
  rename 135; tests::rename 1. All passed.
- cargo +stable clippy (rustc 1.101.0, 2026-12-22, after rustup update stable) -p lightcraft-engine -p
  lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo clippy --target x86_64-pc-windows-gnu -p lightcraft-engine -p lightcraft-catalog --all-targets -- -D warnings
  (1.98.1; checks the cfg(windows) code: OnDisk::at, the safe_file re-export, the tests): clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-web: builds; warnings only, none new (the one in import_move.rs,
  with_temporary_original/placed unused on wasm32, is on main too).
Not run: running the tests on Windows (no machine: the Windows behaviour rests on the code and the probes above), the
full engine and ui-egui suites, engine integration tests, lightcraft-mcp tests, cargo xtask ci, the desktop app's
clippy (lightcraft-ui-egui / apps are not changed by this commit), macOS builds, real FAT/exFAT or network volumes.

## Follow-ups
- move_key compares file names as text: an 8.3 short name of an original is not reserved/refused under that name during
  the unlink window (import/commit.rs move_key; Session::move_names). The worker still keeps it by identity once the
  change is reported. A change that resolves names to long form (GetLongPathNameW) would close it.
- import/job.rs RestoreStamp on Windows has no change time (created + len + modified): its uses re-read content today,
  but a change-time field would make the stamp itself sound.
- FAT/exFAT volumes on Windows: if a driver reports the last write time as the change time instead of 0, a rewrite with
  the dates set back is still not seen there. Not verifiable without Windows hardware.

## Threads
- PRRT_kwDOU1ac_M7JGWez: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JGWe2: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JGWe4: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JGWe7: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JGWe-: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JHsoQ: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JHsoR: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JQZ4V: The identities and change metadata carried from the comparison now hold on Windows too: the file ID and the NTFS change time are read for the original, copy and backup, and where no change time is recorded the files are compared byte for byte again right before the unlink.
- PRRT_kwDOU1ac_M7JQZ4g: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JQZ4k: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JQZ4r: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JQZ4u: unchanged by this commit; the answer given in the earlier round stands.
- PRRT_kwDOU1ac_M7JQZ4w: unchanged by this commit; the answer given in the earlier round stands.
REVIEW: Windows failures fixed at their cause: a file's identity on Windows was only its size and time, so every original matched another photo's same-sized file, and the recheck could not see a rewrite that set the dates back. Files are now told apart by the file system's own ID on every system, a write is seen through the change time (with a second byte comparison where none is recorded), the photo's own copy is recognised by identity rather than path text, and the in-place test no longer needs the system Trash.

## Pull request text
Title: Compare moved originals on a worker, not the UI thread (#5353)

An import with Move compared each original with its copy (and its backup) on the UI thread before removing it, so large raws on a slow card or a network drive froze the window. The comparison and the removal now run on a background worker after each batch is committed and the library saved.

For each original, the worker:
- compares the copy, and the backup when one was requested, byte for byte, and stamps each file around the comparison: which file it is (device and inode on Unix, volume and file ID on Windows), its size and times, and its change time, which a write moves whatever dates are set afterwards;
- reads the changes the library reported since the commit and keeps the original if its photo was undone, removed, relinked, renamed or moved to the Trash, or if another photo now uses the same file (by file identity through links, or by a file of the same name that can't be told apart). The photo's own copy is recognised by which file it is, not by how its path is written;
- marks the original as being removed, reads the changes again, and right before the unlink checks the original, copy and backup against their stamps; any difference keeps it. Where the disk records no change time, the files are compared byte for byte once more instead. Removal is by path, so this narrows the window rather than closing it;
- stops before the next original on cancel, when the library is closed or another opened, or when the app quits. Every original that stays is listed in the import report with the reason.

How the worker and the library's changes meet without waiting for each other:
- They share two small sets, locked only for lookups in memory, never during file work: the file names (lower case) of the originals being removed right now, and the names that changes under way have reserved.
- A change reserves, before it touches any file and until it is committed (or undone) and reported to the worker, the names it might lead to: the original of a moved photo it removes, relinks, renames, restores or moves to the Trash, the file a photo has now and the one it is given, and the file of an added photo. This covers rename, move to folder, undo/redo of file moves, Convert to DNG, Move Files to Trash (including erasing on disks without a Trash and Empty Recently Deleted), relinks, restores, imports (also the import's own later batches) and Synchronize Folder.
- If one of those names is being removed at that moment, the change is refused at once ("try again in a moment") before anything is done. A refused import batch, like one whose commit failed, leaves what it wrote (a Move's placed files, a Copy's copies, backup copies) to the cleanup worker, which takes each back only while it is still the file written and no photo uses it.
- The worker skips an original whose name is reserved, does the others, and sleeps until that change ends, then sees it.
- Who runs the removals decides whether they may wait: the window's worker may; an import that removes its originals on the thread that owns the library (command line, automation, the web) never waits, because a change under way can only end on that same thread. There an original whose name is reserved stays, with the reason.
- Opening another library or closing this one never waits: originals not yet reached stay.

Not covered:
- A change that reaches an original through a link of another name, another mount or a short (8.3) name is not refused while that original is being removed; the worker still keeps it once the change is reported, and the stamp recheck still protects the copy.
- An original whose removal has already passed its checks when another library is opened still goes.
- Source sidecars are still compared and then removed without an identity recheck.
- Where a disk gives no file numbers, identity is size plus modification time, so some originals stay that could have gone. A Move placed by a hard link keeps the original when another photo was given the copy. On Linux, FAT/exFAT cards may get new inode numbers if a file is reloaded between comparison and recheck; the original is then kept.
- An import asked through the control channel still compares its originals on the window's thread, as before.

Tests (engine, crates/engine/src/tests/import_move.rs, plus sync and ui-egui import tests): the worker on every way out; undo, removal, relink and addition before the worker, including through a linked folder, a link of another name, another case and a same-named file; files changed or removed after the comparison (copy, hard-linked copy, backup, original), and rewritten with their dates set back on a disk without change times; two files of one size and time told apart; another photo given the copy under another spelling; later batches that restore, promote or copy while an original is removed; a cancel set between two originals. With a real worker held right before an unlink: rename, move to folder, undo/redo, imports, Convert to DNG and Move Files to Trash (also erase) go through at once unless they name that original, and those that do are refused with no file touched and nothing catalogued. The reverse order: a rename or a Trash under way when the worker reaches the photo's original is waited for, and the original is kept. An import with Move on the calling thread while a Trash holds its original's name comes back at once with that original kept. Each new test fails with its part of the change left out.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine and lightcraft-catalog on the newest stable and for the Windows target; the lightcraft-engine lib tests for import, import_move, trash, sync, convert and rename; the wasm32 check. Not run here: tests on Windows or macOS, the full ui-egui suite, engine integration tests, cargo xtask ci, real exFAT, network or slow drives.

Fixes #5353

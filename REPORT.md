# review-7030-d2: claude/7030-d2 last commit 19e1bd87f (PR #7030) against its parent a2f002391

Verdict: NOT CLEAN. Two low-severity findings: in each, an original that another photo was just pointed at can
still be removed. The bytes always survive in the verified copy (and the backup), so a person loses only the other
photo's link, not the picture. The rest of the commit holds up: identity through links, the `placing` exclusion,
close and switch.

## Findings

1. Low. A relink or rename to a waiting original under a DIFFERENT file name takes no claim and can land in the
   worker's held window. crates/engine/src/lib.rs:1599-1601 (Relink/SetFile claim only when `names(source)`),
   crates/engine/src/import/commit.rs:1424 (move_key = case-folded basename), worker drain/unlink at commit.rs:1514-1552.
   Scenario: the worker drains the feed under the claim for card/a.png, then runs remove_source. Meanwhile the person
   relinks a missing photo to ~/fav.png, a symlink to card/a.png. Its basename differs, so the op takes no claim,
   commits, and publishes after the drain. The unlink goes ahead and the relinked photo now points at a dangling
   link. A probe test confirmed that this relink commits while the claim is held: photo.relink to base/fav.png ->
   card/a.png returned Ok with the claim locked; the existing linked-folder test shows the same-name case is refused.
   The same gap applies to any alias with another basename: a Windows 8.3 short name (IMG_00~1.CR3 on a FAT card) or
   a name in another Unicode normalization on macOS. A hard link under another name does no harm: the unlink leaves
   the inode, and a new link changes ctime, so the Unix recheck keeps it anyway. An AddPhoto (Local/Add import of a
   renamed symlink) has the same window.
   Fix: while any original waits, every Relink/SetFile takes the claim unless its path is in `placing`. Import
   batches emit Relink only for restores to their own stored copy, which `placing` covers if the restore paths add
   their `ready.stored` to `fresh` too. Those ops are user actions (relink, rename, folder move, convert), so a rare
   "try again" costs little. Keep AddPhoto by name, and list a differently named link added by an import under
   "Not covered".

2. Low. "Another mount" is caught only when both paths report the same (st_dev, st_ino).
   crates/engine/src/import_move.rs:73-76 (FileId = dev+ino on Unix), commit.rs:1540.
   Scenario: the same SMB share is mounted twice (macOS /Volumes/photos and /Volumes/photos-1), or a FUSE mount
   (sshfs/rclone without use_ino) is mounted twice. A photo is relinked to /Volumes/photos-1/DCIM/a.png while
   /Volumes/photos/DCIM/a.png waits. The same basename takes the claim, so the order is right, but the worker sees a
   different dev (and with FUSE a different synthetic inode). It finds no identity match and no name match, and
   removes the file the relinked photo uses. The commit message, whats-new ("even through ... another mount") and the
   draft PR text say another mount is caught.
   Fix (worker, keep when in doubt): a reported file whose case-folded basename equals the original's counts as the
   same file unless it can be read and its size or modification time differs. Otherwise narrow the docs to "a linked
   folder or a bind mount".

## Nits
- Spurious keeps (safe direction). A virtual copy (photo.virtualCopy, organize.rs:181) of a just-moved photo made
  before the worker reaches it reports the copy's path. On Unix same-volume Moves the copy is a hard link
  (import_move.rs:613), so it has the original's inode. On Windows every copy keeps size and mtime
  (import_move.rs:653), so FileId is equal on any volume. Either way the original is kept as "another photo uses it
  now". Fix: skip reported paths equal to the photo's own placed dst (unlinking the source never harms that file).
- commit.rs:1212-1218: `placing` is set and cleared around s.commit with no drop guard, so a caught panic inside the
  commit leaves it set until the next batch. Harmless, because those paths are new copies, but a guard is cleaner.
- Windows identity is size plus mtime: two different same-size raws (uncompressed raws are constant-size) within one
  FAT 2 s mtime tick are "the same file". This only causes keeps, and the author's report lists it.

## Brief questions, answered
- Identity read with the claim released, used under it: the loop re-drains under the claim and re-resolves any new
  path, and remove_source rechecks the original, copy and backup stamps. A file swapped on disk with no catalog change
  is outside the catalog's reach. No finding.
- `placing`: it is set only for the committing batch's own written copies (stored != source). A Copy or Add batch in
  the same session: Copy copies are new files; Add (stored == path) is claimed by name and reported, and the worker
  keeps the original (checked). A destination on the card itself: stored != path, a new file. A copy beside an original
  never overwrites (hard_link/AlreadyExists), and a case-insensitive name collision is refused the same way. A batch
  that fails half way clears it before returning. A panic: see the nits.
- Feeds cleared on switch: the claim is retired under the lock before the clear, and a worker relocking sees it.
  The switch is refused while a worker holds the claim. On close with WouldBlock, the worker finishes only the
  original it already checked, and later upgrades fail. close_library runs only at exit (app.rs:1629, main.rs:305,
  mcp headless drop). No finding.
- Ordinary case (card to disk, several batches, duplicates): no hang, since the UI never blocks (try_lock). The
  import's own copies are neither claimed nor reported. Restores relink to the batch's stored copy (readable), and
  Keep-restores re-report an existing file. I found no ordinary path that reports an unreadable file and keeps every
  original.
- Reply lines and draft PR text: true, except "another mount" (finding 2). "Not covered" should list finding 1's
  window.

## Out-of-scope follow-ups (unchanged from d1)
- Trash worker does not take the claim (commit.rs MoveFiles::run).
- Source sidecars are compared then unlinked without an identity recheck (import_move.rs finish_sidecars).

## Checks
Ran on 19e1bd87f:
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-engine --lib tests::import_move: the branch's 48 passed, 1 ignored.
- A throwaway probe test (not committed) for finding 1: it failed as described.
Not run:
- the full engine lib suite, RUST_TEST_THREADS=2
- reverting the new tests
- the wasm check, ui-egui, cargo xtask ci
- Windows/macOS builds
- real FAT/exFAT/network/FUSE volumes (finding 2 is from reading).

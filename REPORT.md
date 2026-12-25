# PR #5593 (fix/issue-4252): virtual copy of an edit copy

Branch claude/5593-virtual-copy, head 9888e9592b42844a4d5a0a805d2f38a3e2f806a6, base 8cee03cbe (fast-forward, no main merge).

## The claim: confirmed
Reproduced with a new test before the fix: Edit TIFF made (id 2), virtual copy of it (id 3), Edit In again on the
unchanged original returned id 3 ("left: 3, right: 2").
Cause: the import's look-up by content hash keeps the newest photo for a hash (crates/engine/src/import/job.rs:426-431,
built in id order; scan.rs:55 library_hashes does the same, documented as "the later one"). A virtual copy keeps its
master's source path and content_hash (cmd/organize.rs:129-131), so it is the newest holder. prove_match
(convert.rs:621 at base) proved the file and name, both shared, and returned Proof::Copy(virtual copy); reused_copy then
restacked it, or restored it from Recently Deleted.

## What changed (crates/engine/src/cmd/convert.rs)
prove_match resolves the matched photo to its owner, the copy_of master, and only while the master's source equals the
matched photo's source (convert.rs:633). Only the owner can be Proof::Copy (convert.rs:660), and the owner's trashed
state decides between Gone and relinking (a live master with a trashed virtual copy and the file gone is Gone: the
render is added as its own photo). Stale/Gone proofs are unchanged (they already treat the whole file family).
Model notes: a virtual copy of a virtual copy is flattened (copy_of is always the root master, organize.rs:131).
Trashing a master does not trash its virtual copies; deleting it for good leaves them with a dangling copy_of.

## Behaviour by case (all in the test)
- master live, virtual copy live or trashed: master returned and kept on top; every virtual copy record unchanged.
- master in Recently Deleted, virtual copy live: the master is restored (as for any trashed edit copy); virtual copy unchanged.
- virtual copy of a virtual copy, one trashed: master returned; trashed one stays trashed.
- three virtual copies, two trashed: master returned; trashed ones stay trashed.
- master removed for good: no photo is proved the edit copy; Edit In fails with the existing "same content ... not an
  edit copy of this photo" error, no undo step, no render left on disk, virtual copies unchanged.
- undo: after the one Edit In step is undone, master and virtual copy records are exactly as before.

## Tests
New: tests::xmp::external_edit_again_reuses_the_master_never_its_virtual_copy (xmp.rs:3984), six cases.
Without the fix it fails (ran it: the first case returns the virtual copy's id; the loop stops at the first failure, so
the later cases were not run separately against the old code).

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 3306 passed, 11 ignored.
- cargo xtask wasm: passes (after installing the wasm32 target).
Not run: cargo xtask ci --quick / full ci, ui-egui tests (no ui-egui change), mcp/cli e2e, Windows leg.

## Follow-ups (shared look-up, not changed here)
- Import "restore from Recently Deleted" (onDeleted restore): commit.rs:358-365 restores the `existing` id from
  job.rs's newest-wins map. With a live master and a trashed virtual copy, importing the same bytes from another path
  restores the trashed virtual copy (and may relink it alone to the new path when the shared file is gone) instead of
  reporting the live master. Scenario: import a.jpg, virtual copy it, trash the copy, copy a.jpg to b.jpg, import b.jpg
  with restore.
- Duplicates reported on import name the virtual copy, not the master (job.rs:585), so "already in the library"
  points at a copy. The fallback index in commit.rs:346-352 uses or_insert (oldest wins): the two maps disagree.
  Fix: one helper that maps a hash to copy_of.unwrap_or(id), live photos first.
- Synchronize Folder does not use this map (cmd/sync.rs has no hash look-up); nothing to change there.
- The first import of the render (convert.rs:501 at base) uses `?`: if that import itself errors, the render stays on
  disk as an orphan (the retry import and restore commit do clean up; see below).

## Earlier bot points at 8cee03cbe (not changed)
- Toast wording for a trashed copy: fixed. crates/ui-egui/src/menus/files.rs:330 keeps the warning's reason and
  files.rs:343-344 says "... is in Recently Deleted; it was left as it was" (convert.rs:549-550 sets reason "trashed").
  Note: no locale file has that key yet (only the "could not be read again" one), so it shows in English.
- Warnings lost when a later photo fails: fixed. edit_external folds every earlier copy's warnings into the error
  (convert.rs:400-403, with_warnings at 422); a failing photo's own warnings ride on its error (convert.rs:448).
- Notes merged by file name: fixed. Deduplicated by whole path (files.rs:326-333); same-name files show their path
  (files.rs:341-342).
- Render left on disk when the retry import or the restore commit fails: fixed. Retry import error removes it
  (convert.rs:569-572); restore commit error removes it (convert.rs:674-677). Only the first import (convert.rs:501) does not.

## Reply for the reviewer's thread
Confirmed, thanks: import's hash look-up keeps the newest holder, so a virtual copy of the edit TIFF won the match and
Edit In reused, restacked or restored it. prove_match now resolves the match to its copy_of master and reuses it only
while the master still holds the matched file (convert.rs:633, 660); a virtual copy is never reused or restored, and
with the master removed for good Edit In changes nothing and leaves no render. The new test
external_edit_again_reuses_the_master_never_its_virtual_copy covers a live, trashed and removed master, a trashed
virtual copy, a copy of a copy, several copies and undo; it fails without the change. The same newest-wins look-up also
affects import's restore-from-Recently-Deleted and the duplicate it reports, which is shared import behaviour, so I'll
raise that as a separate issue rather than widen this PR.

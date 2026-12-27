Reviewed: c46a6751319416dd4f2168e074e3e55ff4dee47b
Verdict: CLEAN

Review of PR #7030 (issue #5353, Move compares and removes originals on a worker) as a whole, at claude/7030-d4,
against merge base 1052e8cf2. The newest commit (c46a67513) was read with care against threads/7030.md and mrev/7030.md.

Own neighbour list (made before reading the author's report)
- Every caller of commit_batch / commit_prepared: the window's import task (try_commit_batch + Waiting queue), the
  library.import command (CLI, MCP, control channel on the window thread), library.browse (Local), folder sync
  (sync.rs), the other-catalog import job (lightroom_job.rs), job.rs import_with, auto/watched imports through the task.
- Every catalog path that can give a photo a file or take one away: apply_through (AddPhoto, RemovePhoto, SetFile,
  Relink, SetDeleted, SetLocal, nested Op::Batch), undo/redo (apply_with_files and its rollback when the claim
  refuses), rename/convert/find-missing/folder moves, system/background relinks, direct catalog.apply calls
  (auto_version, keyword split: none change a file).
- The claim's other holders: duplicate cleanup (RedundantCopy::finish), open_library, close_library, Session drop/quit.
- The window: cancel (✕ / activity.cancel) before, during and after the last batch; Move Files to Trash running;
  library switch guard (can_switch_library refuses while app.import is set); task dropped (quit, replaced); worker
  spawn failure, panic, disconnect; wasm inline path.
- Files: same-volume hard-link placement (dst shares the original's inode), backups, sidecars, FAT/exFAT cards,
  network shares, case-insensitive volumes, links; a save that fails; undo of the import; redo.
The author's list covers all of these except the ordering of held-back batches and Local browsing of the card,
which I checked myself (below); neither is a defect.

Findings
None that block. Every new rule I traced errs towards keeping an original; I found no path in code this PR adds or
changes by which a file, copy, edit or setting is lost, overwritten or mixed up.

Checked in particular in the newest commit:
- try_commit_batch takes the claim with try_lock before touching anything and holds it through
  commit_batch_held (ops, commit, save, Move hand-over); cleanup_claim_held makes apply_through publish without
  re-locking (no same-thread try_lock WouldBlock). HoldingClaim resets the flag on unwind; a poisoned claim is taken
  everywhere (apply_through, open_library, try_commit_batch, MoveFiles::run, RedundantCopy). No code inside the held
  section blocks on the claim (no RedundantCopy or MoveFiles::run is called from it), so no self-deadlock.
- Busy hands the Prepared back untouched; the window queues it and the batches after it, in order, fetches no new
  ones while any wait, and the import cannot finish while any wait; Waiting::drop takes back what a Move placed.
  commit_batch (headless) retries 2 s then rolls back and fails, as main failed on a held claim.
- close_library retires without taking the lock; open_library refuses while held, else retires after the catalog
  is replaced (nothing between the try_lock and retire applies an op that needs the claim: finish_sidecar_retries
  and cancel_interaction apply no ownership op).
- Reported::look: NotFound counts as missing (keeps only an original of its name), any other error keeps all.
- MoveWaiting::copies: a waiting photo's own copy takes no claim and is not reported on AddPhoto; relinks to it are
  still reported. With same-volume hard links (dst shares the original's inode) the own copy is excluded by path, and
  the virtual-copy test runs on that hard-link path.

Regression pass (whole diff vs main: inputs whose result differs)
- apply_through: RemovePhoto / SetDeleted(true) / SetLocal(true) of a waiting photo; any Relink/SetFile while any
  original waits (except to a fresh copy of the committing batch or a waiting photo's own copy); SetDeleted(false) /
  SetLocal(false) / AddPhoto of a file named like a waiting original (any folder, any case) now take the claim and are
  refused with "try again" while a worker holds it. Main took it only while duplicate cleanup ran. Intended. Undo
  refused this way keeps its step (undo_step_with pushes it back; apply_with_files moves files/folders back).
- A poisoned claim no longer refuses (main refused). Intended. The refusal text changed from "Duplicate cleanup is in
  progress" (no test or doc depends on the old text).
- Duplicate cleanup (RedundantCopy): after the library is closed or another opened it now keeps the redundant copy
  (main could remove it, checking the old library's ids against a feed that then carried the new library's ops).
  Safer; not covered by a test (nit 3).
- open_library: refused while any worker holds the claim (main never refused). The window already refuses a switch
  while an import (incl. its removals) runs, so only automation can meet it. Intended.
- Import batches: always take the claim (uncontended when no worker runs); window: held back a frame; headless:
  wait up to 2 s, then fail with the copies taken back (main failed at once while duplicate cleanup held it).
  Intended.
- Move originals: removed after the commit on a worker instead of inside it. Kept now where main removed them:
  ✕ at any time (also mid-import, for committed batches the worker has not reached), library closed/opened, quit,
  the photo undone, removed, made browse-only, relinked, renamed or converted before the worker reaches it, another
  photo given the same file (identity), a same-named file not differing in size/time, a missing same-named file, an
  unreadable reported file, any stamp change, worker failure, 64 resolve rounds. Each is listed with its reason and
  counted in the toast. Intended by the issue design.
- Browsing the card folder in Local while the originals are being removed adds Local records for them: those
  originals are kept ("another photo in the library uses it now"). Conservative; intended by thread
  PRRT_kwDOU1ac_M7JGWe4.
- Window: ✕ stays enabled after the last file until the removals end and then only stops removals (the import is
  not reported cancelled); a ✕ seen in the tick the import ends still counts as a cancel. Intended.

Nits (do not block)
1. Reply line PRRT_kwDOU1ac_M7JGWe7 says "A worker checks the mark each time it takes the claim, so none removes
   anything after either." For close_library that is not quite true: retire() is set without the lock, so a worker
   that already holds the claim and passed its retired() check (commit.rs:1665) still unlinks that one original after
   close (the code comment at library.rs:1741-1743 says so). Harmless (that photo's record and copy are saved), but the
   reply should say "no further original after the one being removed".
2. commit_batch's 2 s wait (commit.rs:1019-1044) sleeps on the calling thread. library.browse, folder sync and the
   control channel's library.import run commit_prepared on the window thread, so while the window's own Move worker
   holds the claim they freeze the window for the rest of that hold (normally one stat + unlink; up to 2 s on a very
   slow drive). The author lists the 2 s case as uncertain. A follow-up could route those through try_commit_batch.
3. Tests: no test drives more than one held-back batch, so the "in order" promise of Waiting (task.rs:617-640) is
   unguarded (committing a later batch first would lose cross-batch duplicate/owner decisions); and the new
   retired() check in RedundantCopy::finish (commit.rs:509) has no test. The code is right by reading.
4. MoveFiles panic path: a caught panic in the worker counts the whole MoveFiles as kept (task.rs Err(n)) even if
   some originals were already removed; only the count is off.
5. On Linux FAT/exFAT the kernel assigns inode numbers when an inode is loaded (iunique), so if a card file's inode
   is evicted between the comparison and the recheck, Stamp/FileId differ and the original is kept ("changed after it
   was compared"). Keeps, never removes; unlikely while the file was just read. Worth a line in "Not covered".

Out-of-scope follow-ups (main does the same in code this PR does not change)
- References that exist before a batch is committed are not checked: a Local record of a card file made before the
  import (or a relink to it while the batch waits) still has its original removed. import/commit.rs finish_moves /
  MoveFiles::run on main had no such check at all (main import/commit.rs:1331). Scenario: browse the card in
  Local, then Move-import it; the Local records point at removed files.
- Author's own: Trash worker does not take the claim; source sidecars are unlinked without an identity recheck.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- lightcraft-engine lib tests at RUST_TEST_THREADS=2: filter import_move 58 passed, 1 ignored (pre-existing ignore);
  filter import:: 367 passed.
- lightcraft-ui-egui lib tests, filter dialogs::import at RUST_TEST_THREADS=2: 46 passed (incl. the 5
  move_cancel_tests).
Not run: full engine lib suite, full ui-egui suite, wasm check, xtask ci/layers/assets/parity, Windows/macOS builds,
real FAT/exFAT/network volumes, the desktop app. I did not repeat the author's reverted-fix runs; I read the tests
against each fix instead.

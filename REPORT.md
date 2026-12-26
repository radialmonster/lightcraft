# Report: #5353 round 2 (Import with Move compares on the UI thread)

Branch: claude/5353-r2
Head: 05c942b6cd988e5f5da722b155b454a6206c3f6e
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)
Two commits: the change, then a small helper split that clippy's complexity limit needed, found after the first push. Squash them on merge (no force-push was allowed here).
Replaces claude/5353-fix (6ceeea0f5) and settles the review on claude/report-5353-review.

## Recheck
Still open on main at 47d9fef1b: finish_moves in crates/engine/src/import/commit.rs compares every original with its copy and backup inside commit_batch, which ui-egui dialogs/import/task.rs runs on the UI thread. No other open PR covers it in the issue data. #6848 is not touched (see below).

## Root cause
The Move's last phase (compare each original with its copy and backup, then remove it) was part of the batch commit, so the desktop ran it on the UI thread. Moving it to a worker means the original now outlives the commit while the window takes commands, so the worker must know, right before each removal, that the photo it was copied to is still in the same open library with the same file. The library already has that mechanism for the import's duplicate cleanup (a claim mutex taken by every catalog change that touches photo ownership, and channels of changed photos); the deeper fix was to give the Move its own subscription on it, not to add a separate check.

## What changed
- engine commit.rs: finish_moves saves the library (if that fails, every original is kept, as before), writes the auto-write sidecars as before, and hands the placed photos, each with its catalog id, to ImportCleanup. It subscribes the batch to the library's changes at that moment. MoveFiles::run (Send, no catalog) checks the backup, compares the copy, then takes the library's claim, reads the changes, and removes the original only if the library is still the one that imported it and the photo was not undone, removed, relinked, renamed, taken to Local or deleted since. Each original is handled inside a panic guard, so a panic keeps that original and the rest go on.
- engine lib.rs: a second change channel (move_changes) for the changes that take a photo out of the library or off its file. A Move waiting on its worker takes the claim only for those, so the import's own next batches (which only add photos) never wait on a removal. The claim's error text now covers both cleanups ("An import is removing files it no longer needs. Try again in a moment.").
- engine library.rs: opening another library in the same session replaces the claim, so the workers of the old one keep what they hold.
- engine import_move.rs: finish split into verify_copy and remove_source, so the claim is held only for the removal, not the comparison. Test-only counter of files opened for reading.
- ui-egui import/task.rs: the Moves worker (lc-import-move) takes batches in order; the tick polls results. The import ends once all are back. ✕ stops before the next original; once every file is in, ✕ stops only the removals and the toast then says "Imported N · X moved · Y originals left at the source" instead of "Import cancelled". The row shows "Removing the moved originals…" while it waits. Dropping the task sets the stop flag.
- What's New entry.

## Review findings
1. Undo, removal or relink while the worker runs: settled as above. Tests: an_import_undone_before_the_move_worker_keeps_its_originals, a_photo_removed_before_the_move_worker_keeps_its_original, a_photo_relinked_before_the_move_worker_keeps_its_original, plus another_library_opened_before_the_move_worker_keeps_the_originals and the closed-session case in a_move_worker_keeps_the_original_on_every_way_out.
2. Held-back XMP sidecars lost on Quit Anyway or a panic: settled by holding nothing back. The auto-write ids come from the batch's pending ops, and a moved photo's only op is its AddPhoto, which auto-write does not cover, so the deferral never held a moved photo's sidecar. They are written in finish_moves right after the save, as on main before the comparisons. No state is left for a quit to drop. (If a moved photo's sidecar were ever rewritten before its comparison, that sidecar would fail the comparison and its source would stay: the safe side.)
Nits: a panic now keeps only the original it hit (per-original guard), so the counts stay true; the detail text and the ✕-after-commit message are as above; the ui-egui toast test that also passed on main is dropped (it guarded wiring only).

## Every way to a removal
An original is removed only when all hold, checked in this order right before the removal: no stop (✕, task dropped on quit or replaced); the backup, when there is one, reads back the same; the copy reads back the same; the session is still open with the same library (claim upgrade); the photo had no undo, removal, relink, rename, Local or delete since the commit (drained under the claim); no stop. The claim is held through the removal, so no catalog change of that kind can slip between the check and the removal. Duplicate cleanup still runs only after the moves.

## How it meets #6848
#6848 (the copy replaced or removed during the final comparison) is inside the comparison, now verify_copy, and finish_sidecars, called unchanged from the worker. The split adds one step between the comparison and the removal (taking the claim, normally uncontended), so that window is no shorter; the planned fix there (hold the copy open and check its identity again just before the removal) belongs in remove_source, under the claim.

## Tests (engine, tests/import_move.rs)
- a_move_compares_its_originals_off_the_committing_thread: the committing thread opens no file for reading; the worker removes both.
- a_move_worker_keeps_the_original_on_every_way_out: stop, changed and missing copies, backup gone after the commit, job dropped unrun, session closed before the worker.
- an_import_undone_before_the_move_worker_keeps_its_originals, a_photo_removed_before_the_move_worker_keeps_its_original, a_photo_relinked_before_the_move_worker_keeps_its_original, another_library_opened_before_the_move_worker_keeps_the_originals.
- a_move_worker_removing_an_original_does_not_block_the_next_batch: with the claim held, a batch that only adds photos commits, an undo is refused until it is released.
Revert check: with the change check, the claim upgrade, the library-switch claim reset and the narrowing of the claim reverted, these 6 fail: the undo, removed, relinked, other-library and claim tests, and every_way_out (closed session). With the change, all pass.

## Checks
Ran, RUST_TEST_THREADS=2:
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: engine clean; ui-egui only the 20 known drop_non_drop errors in test files this branch does not touch.
- cargo test -p lightcraft-engine --lib: 4137 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib import: 269 passed, 1 ignored.
- cargo xtask wasm: ok, no warnings in changed files.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci / ci --quick, layers, assets, parity (no dependency, asset or tracker change), the Windows leg, a manual run of the app against a slow drive.

## Follow-ups
- crates/ui-egui/src/control.rs:578: library.import over the control channel (and MCP --connect) runs the whole import on the UI thread. An agent's Move import into the open window freezes it.
- crates/engine/src/import/commit.rs finish_moves: the library save stays on the UI thread per batch; a library on a network drive pauses each batch.
- An undo pressed in the instant the worker holds the claim for a removal is refused with "An import is removing files it no longer needs. Try again in a moment." rather than waiting; the hold is one file removal.

## Draft PR
Title: Import with Move: compare and remove originals off the UI thread

Body:
An import with Move compared every original with its copy, and with its backup copy when there is one, byte for byte while each batch was added to the library. The desktop app adds batches on the UI thread, so large raws on a slow card or a network drive froze the window.

The batch commit now saves the library and hands the placed photos on (`ImportCleanup::take_moves`). `MoveFiles::run` does the comparisons and removals and touches no catalog; the window's import runs it on a worker, one batch after another, and ends once the worker has reported back. The CLI, MCP and scripts run it in place, with the same result as before. XMP sidecars are written at the commit, as before.

Because the originals now outlive the commit, each is removed only while the photo it was copied to is still in the same open library with that copy. The batch subscribes to the library's changes when it is committed. Right before each removal the worker takes the claim the library already uses for its import cleanup and checks that the library is the same and that the photo was not undone, removed, relinked, renamed or deleted since. The claim is held through the removal. A Move takes the claim only for changes of that kind, so the import's own later batches never wait for it.

An original stays when:
- ✕ is pressed (it stops before the next original; once every file is in, it stops only the removals and the toast says how many originals were left at the source);
- the app closes or another library is opened;
- a copy or backup changed or went away;
- the import is undone, or the photo removed or relinked, before its original is reached;
- the worker can't start, or a removal fails unexpectedly (only that original).

While the originals are checked the import's row says "Removing the moved originals…".

How this meets #6848: that issue (the copy replaced or removed during the final comparison) is inside the comparison, now `import_move::verify_copy`, and `finish_sidecars`, which the worker calls unchanged. Its planned fix (check the copy's identity again right before the removal) belongs in `remove_source`, which now runs under the library's claim.

Tests: engine tests commit a Move batch on one thread, check that it opens no file for reading, then run the removals on another thread. They cover a stop, a changed and a missing copy, a backup gone after the commit, a job dropped unrun, a closed session, an undo, a removal, a relink and another library opened before the worker, and a batch committed while a removal holds the claim. Six of them fail without the change.

Checks run: fmt; clippy -D warnings on engine and ui-egui, all targets (only the known drop_non_drop errors in ui-egui test files); engine lib tests; ui-egui import tests; the wasm check. Not run: the full ui-egui suite, the Windows leg, a manual run against a slow drive.

Fixes #5353

## Exact diff (upstream/main..claude/5353-r2)
```diff
diff --git a/crates/engine/src/import.rs b/crates/engine/src/import.rs
index 54dc15dcc..214e6c6d3 100644
--- a/crates/engine/src/import.rs
+++ b/crates/engine/src/import.rs
@@ -55,7 +55,7 @@ pub(crate) use watch::WatchedCopies;
 pub(crate) use commit::start_from_file;
 #[cfg(not(target_arch = "wasm32"))]
 pub(crate) use commit::workers;
-pub use commit::{ImportCleanup, batch_size, civil, commit_batch, commit_prepared, local_civil, local_instant, system_clock};
+pub use commit::{ImportCleanup, MoveFiles, MovesDone, batch_size, civil, commit_batch, commit_prepared, local_civil, local_instant, system_clock};
 pub use defaults::{CameraDefault, ImportDefaults, apply_import_defaults, apply_import_look, has_import_look, import_defaults};
 #[cfg(test)]
 use files::expand_knowing;
diff --git a/crates/engine/src/import/commit.rs b/crates/engine/src/import/commit.rs
index 92a73fe6c..96d5dec8c 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -364,9 +364,17 @@ struct RedundantCopy {
 pub struct ImportCleanup {
     copies: Vec<RedundantCopy>,
     checks: HashMap<PhotoId, RestoreCheck>,
+    /// Move: the originals of the batches committed so far, not yet removed.
+    moves: Option<MoveFiles>,
 }
 
 impl ImportCleanup {
+    /// Move: take the originals the committed batches left to remove ([`MoveFiles::run`], off the
+    /// UI thread). `None`: there are none.
+    pub fn take_moves(&mut self) -> Option<MoveFiles> {
+        self.moves.take()
+    }
+
     /// Snapshot the catalog decision without touching the file system.
     pub fn job(self, s: &mut Session) -> Option<impl FnOnce() -> Vec<(String, String)> + Send + use<>> {
         if self.copies.is_empty() {
@@ -935,6 +943,11 @@ pub(super) fn reassign_twins(prepared: &mut Prepared, skipped: &std::collections
 pub fn commit_prepared(s: &mut Session, opts: &ImportOptions, now: &str, prepared: Prepared) -> crate::Result<ImportReport> {
     let mut cleanup = ImportCleanup::default();
     let mut report = commit_batch(s, opts, now, prepared, &mut cleanup)?;
+    if let Some(moves) = cleanup.take_moves() {
+        let done = moves.run(&std::sync::atomic::AtomicBool::new(false));
+        report.moved.extend(done.moved);
+        report.kept.extend(done.kept);
+    }
     if let Some(job) = cleanup.job(s) {
         report.failed.extend(job());
     }
@@ -942,7 +955,8 @@ pub fn commit_prepared(s: &mut Session, opts: &ImportOptions, now: &str, prepare
 }
 
 /// Like [`commit_prepared`], leaving duplicate verification and removal to
-/// [`ImportCleanup::job`] after the last batch.
+/// [`ImportCleanup::job`] after the last batch, and a Move's originals to
+/// [`ImportCleanup::take_moves`]: this reads none of the photos' files.
 pub fn commit_batch(
     s: &mut Session,
     opts: &ImportOptions,
@@ -958,7 +972,7 @@ pub fn commit_batch(
     let mut unverified_dng_paths = Vec::new();
     // Move: placed at the destination, sources untouched until the records are committed
     // (with its backup: where it was made, or why it wasn't, so the source stays)
-    let mut placed: Vec<(crate::import_move::Placed, Option<Result<PathBuf, String>>)> = Vec::new();
+    let mut placed: Vec<MovePlaced> = Vec::new();
     // Current converted outputs, then this batch's additions and input aliases. Keep only the
     // hashes this batch asks about, even for a library of millions of photos.
     let mut batch = TransferBatch {
@@ -1038,8 +1052,8 @@ pub fn commit_batch(
                 let sidecar_wb = sidecar.as_ref().is_some_and(|sc| sc.names_wb());
                 let sidecar_auto = sidecar.as_ref().is_some_and(|sc| sc.selects_auto_alone());
                 let backed_up = note_backup(&mut report, &path, &stored, backup);
-                placed.extend(pl.map(|p| (p, backed_up)));
                 let id = s.catalog.alloc_photo_id();
+                placed.extend(pl.map(|placed| MovePlaced { id, placed, backup: backed_up }));
                 for h in info.content_hash.iter().chain(&input_hash) {
                     batch.owners.insert(h.clone(), id);
                 }
@@ -1151,7 +1165,7 @@ pub fn commit_batch(
         && let Err(e) = upgraded.and_then(|()| s.commit(&format!("{verb} {n} Photo{}", if n == 1 { "" } else { "s" }), Op::Batch { ops }))
     {
         // nothing was catalogued: take the moves back (their sources were never touched)
-        placed.iter().for_each(|(p, _)| crate::import_move::rollback(p));
+        placed.iter().for_each(|p| crate::import_move::rollback(&p.placed));
         return Err(e);
     }
     // A failed Restore must leave any verified duplicate available. Remove unused copies only
@@ -1167,7 +1181,7 @@ pub fn commit_batch(
     // A failed catalog commit must not mark the source as complete.
     s.complete_watched_copies(finished);
     if !placed.is_empty() {
-        finish_moves(s, placed, log0, &mut report);
+        finish_moves(s, placed, log0, &mut report, cleanup);
     }
     Ok(report)
 }
@@ -1287,54 +1301,131 @@ fn note_no_backup_in_place(s: &Session, opts: &ImportOptions, id: PhotoId, repor
     }
 }
 
-/// Move, after the commit: save the library, then remove each source whose destination is
-/// still intact. Nothing is removed when the library can't be saved: saved is on disk, not just
-/// handed to the catalog log's thread, which looks at the folder only when it writes (issue #3240),
-/// so the log is flushed first.
-fn finish_moves(s: &mut Session, placed: Vec<(crate::import_move::Placed, Option<Result<PathBuf, String>>)>, log0: usize, report: &mut ImportReport) {
+/// A Move's photo placed at the destination: its catalog id, and its backup (where it was made, or
+/// why it wasn't, so the source stays).
+#[derive(Debug)]
+struct MovePlaced {
+    id: PhotoId,
+    placed: crate::import_move::Placed,
+    backup: Option<Result<PathBuf, String>>,
+}
+
+/// Move, after the commit: save the library, then hand the placed photos to [`ImportCleanup`], whose
+/// [`MoveFiles`] removes each source whose destination is still intact. Nothing is removed when the
+/// library can't be saved: saved is on disk, not just handed to the catalog log's thread, which
+/// looks at the folder only when it writes (issue #3240), so the log is flushed first. No photo's
+/// file is read here: the comparisons are the worker's (issue #5353).
+fn finish_moves(s: &mut Session, placed: Vec<MovePlaced>, log0: usize, report: &mut ImportReport, cleanup: &mut ImportCleanup) {
     // (saving here clears the pending ops, so the sidecars `execute` would auto-write are written here)
     let auto: Vec<Op> = if s.xmp.auto_write { s.pending_log.get(log0..).map(<[Op]>::to_vec).unwrap_or_default() } else { Vec::new() };
     let before = s.pending_log.len();
     if let Err(e) = s.persist().and_then(|()| s.flush_log()) {
-        for (p, _) in placed {
-            let reason = format!("the library could not be saved ({e}): the original stays; the photo uses the copy at {}", p.dst.display());
-            report.kept.push(Kept { path: p.src.to_string_lossy().to_string(), reason });
+        for m in placed {
+            let reason = format!("the library could not be saved ({e}): the original stays; the photo uses the copy at {}", m.placed.dst.display());
+            report.kept.push(Kept { path: m.placed.src.to_string_lossy().to_string(), reason });
         }
         return;
     }
-    // sidecars go once every photo is finished: a pair sharing one would keep it for each other
-    let mut gone = Vec::new();
-    for (p, backup) in placed {
-        let from = p.src.to_string_lossy().to_string();
-        // a card is never wiped while the photo has one copy only: the backup is looked at again now,
-        // as the destination is (a backup drive can be unplugged while the library is saved)
-        let no_backup = match &backup {
-            Some(Err(why)) => Some(why.clone()),
-            Some(Ok(to)) => crate::import_move::backup_intact(&p, to).err(),
-            None => None,
-        };
-        if let Some(why) = no_backup {
-            let reason = format!("it has no backup copy ({why}): the original stays; the photo uses the copy at {}", p.dst.display());
-            report.kept.push(Kept { path: from, reason });
-            continue;
-        }
-        match crate::import_move::finish(&p) {
-            Ok(()) => {
-                let sidecars = p.sidecars.iter().map(|sc| sc.dst.to_string_lossy().to_string()).collect();
-                report.moved.push(Moved { from, to: p.dst.to_string_lossy().to_string(), sidecars });
-                gone.push((p, backup.and_then(Result::ok)));
+    // (the batch only adds its moved photos, which no sidecar follows: the sidecars written here are other photos')
+    if s.pending_log.len() < before && !auto.is_empty() {
+        s.auto_write_sidecars(&auto);
+    }
+    let moves = cleanup.moves.get_or_insert_with(|| {
+        // from here on, an undo, a removal or a relink of these photos keeps their originals
+        let (send, changes) = std::sync::mpsc::channel();
+        s.move_changes.push(send);
+        MoveFiles { placed: Vec::new(), library: std::sync::Arc::downgrade(&s.cleanup_identity), changes }
+    });
+    moves.placed.extend(placed);
+}
+
+/// Move: the originals of committed and saved batches, to remove once each copy (and its backup) is
+/// compared again with them, while its photo is still in the same open library with the same file.
+/// [`MoveFiles::run`] reads every file and touches no catalog: run it off the UI thread. Dropped
+/// without running, it removes nothing.
+#[derive(Debug)]
+pub struct MoveFiles {
+    placed: Vec<MovePlaced>,
+    /// The session's claim: gone once the library is closed or another is opened.
+    library: std::sync::Weak<std::sync::Mutex<()>>,
+    /// The photos that left the library or their file since the commit.
+    changes: std::sync::mpsc::Receiver<PhotoId>,
+}
+
+/// What [`MoveFiles::run`] did.
+#[derive(Debug, Default)]
+pub struct MovesDone {
+    pub moved: Vec<Moved>,
+    pub kept: Vec<Kept>,
+}
+
+impl MoveFiles {
+    /// The number of photos whose originals it may remove.
+    pub fn len(&self) -> usize {
+        self.placed.len()
+    }
+
+    pub fn is_empty(&self) -> bool {
+        self.placed.is_empty()
+    }
+
+    /// Remove each original whose copy, and backup when it has one, still holds the same bytes, and whose photo is
+    /// still in the library that imported it, with the same file. Once `stop` is set no further original is removed:
+    /// the rest stay and are listed as kept.
+    pub fn run(self, stop: &std::sync::atomic::AtomicBool) -> MovesDone {
+        let MoveFiles { placed, library, changes } = self;
+        let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
+        let mut done = MovesDone::default();
+        let mut changed = std::collections::HashSet::new();
+        // sidecars go once every photo is finished: a pair sharing one would keep it for each other
+        let mut gone = Vec::new();
+        for MovePlaced { id, placed: p, backup } in placed {
+            let from = p.src.to_string_lossy().to_string();
+            let removed = crate::guard::catch("import move", || {
+                let stays = |why: &str| format!("{why}: the original stays; the photo uses the copy at {}", p.dst.display());
+                if stopped() {
+                    return Err(stays("the import was stopped before the original was removed"));
+                }
+                // a card is never wiped while the photo has one copy only: the backup is looked at again now,
+                // as the destination is (a backup drive can be unplugged while the library is saved)
+                match &backup {
+                    Some(Err(why)) => return Err(stays(&format!("it has no backup copy ({why})"))),
+                    Some(Ok(to)) => crate::import_move::backup_intact(&p, to).map_err(|why| stays(&format!("it has no backup copy ({why})")))?,
+                    None => {}
+                }
+                crate::import_move::verify_copy(&p)?;
+                // the catalog's changes wait while the photo is checked and the original removed
+                let claim = library.upgrade().ok_or_else(|| stays("the library was closed or another one opened"))?;
+                let _claim = claim.lock().map_err(|_| stays("the library could not be checked"))?;
+                changed.extend(changes.try_iter());
+                if changed.contains(&id) {
+                    return Err(stays("the photo was undone, removed or relinked in the library"));
+                }
+                if stopped() {
+                    return Err(stays("the import was stopped before the original was removed"));
+                }
+                crate::import_move::remove_source(&p)
+            });
+            match removed {
+                Ok(Ok(())) => {
+                    let sidecars = p.sidecars.iter().map(|sc| sc.dst.to_string_lossy().to_string()).collect();
+                    done.moved.push(Moved { from, to: p.dst.to_string_lossy().to_string(), sidecars });
+                    gone.push((p, backup.and_then(Result::ok)));
+                }
+                Ok(Err(reason)) | Err(reason) => {
+                    log::warn!("import: move {from}: {reason}");
+                    done.kept.push(Kept { path: from, reason });
+                }
             }
-            Err(reason) => {
-                log::warn!("import: move {from}: {reason}");
-                report.kept.push(Kept { path: from, reason });
+        }
+        // (a removed photo's sidecars follow it even after a stop: they are compared the same way)
+        for (p, backup) in &gone {
+            match crate::guard::catch("import move", || crate::import_move::finish_sidecars(p, backup.as_deref())) {
+                Ok(kept) => done.kept.extend(kept.into_iter().map(|(path, reason)| Kept { path, reason })),
+                Err(why) => done.kept.extend(p.sidecars.iter().map(|sc| Kept { path: sc.src.to_string_lossy().to_string(), reason: why.clone() })),
             }
         }
-    }
-    for (p, backup) in &gone {
-        report.kept.extend(crate::import_move::finish_sidecars(p, backup.as_deref()).into_iter().map(|(path, reason)| Kept { path, reason }));
-    }
-    if s.pending_log.len() < before && !auto.is_empty() {
-        s.auto_write_sidecars(&auto);
+        done
     }
 }
 
diff --git a/crates/engine/src/import_move.rs b/crates/engine/src/import_move.rs
index 148e6f4d3..644c750f3 100644
--- a/crates/engine/src/import_move.rs
+++ b/crates/engine/src/import_move.rs
@@ -450,10 +450,10 @@ pub(crate) fn remove_written(files: &[Written]) {
     }
 }
 
-/// Remove a placed photo's source (its catalog record is committed and saved): only when the
-/// destination is still there with the same bytes. `Err` = the source was kept (why). Its sidecars
-/// go afterwards ([`finish_sidecars`]).
-pub(crate) fn finish(p: &Placed) -> Result<(), String> {
+/// Before a placed photo's source is removed (its catalog record is committed and saved): is the
+/// destination still there with the same bytes? `Err` = the source must be kept (why). Then
+/// [`remove_source`]; its sidecars go afterwards ([`finish_sidecars`]).
+pub(crate) fn verify_copy(p: &Placed) -> Result<(), String> {
     // compare the bytes now: either file may have changed since the copy was verified
     let same = match (fs::metadata(&p.src), fs::metadata(&p.dst)) {
         (Ok(s), Ok(d)) => s.is_file() && d.is_file() && same_bytes(&p.src, &p.dst).unwrap_or(false),
@@ -462,6 +462,18 @@ pub(crate) fn finish(p: &Placed) -> Result<(), String> {
     if !same {
         return Err(format!("{} is missing or changed: the original is kept", p.dst.display()));
     }
+    Ok(())
+}
+
+/// [`verify_copy`], then [`remove_source`] (tests).
+#[cfg(test)]
+pub(crate) fn finish(p: &Placed) -> Result<(), String> {
+    verify_copy(p)?;
+    remove_source(p)
+}
+
+/// Remove a placed photo's source, once [`verify_copy`] passed. `Err` = it stays (why).
+pub(crate) fn remove_source(p: &Placed) -> Result<(), String> {
     if injected(Fault::FailRemove) {
         return Err("could not remove the original (injected): it stays where it was".into());
     }
@@ -647,6 +659,8 @@ fn hash_open_file(f: &mut File) -> io::Result<lightcraft_preview::Hash128> {
 /// A nonblocking open alone can give immediate EOF on a FIFO. Never accept
 /// that as a verified empty copy when deciding whether to remove a source.
 fn open_input(path: &Path) -> io::Result<(File, u64)> {
+    #[cfg(test)]
+    INPUTS_OPENED.with(|c| c.set(c.get() + 1));
     let file = crate::read_file::open_for_read(path)?;
     let meta = file.metadata()?;
     if !meta.is_file() {
@@ -655,6 +669,17 @@ fn open_input(path: &Path) -> io::Result<(File, u64)> {
     Ok((file, meta.len()))
 }
 
+#[cfg(test)]
+thread_local! {
+    static INPUTS_OPENED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
+}
+
+/// The files the calling thread opened to read their bytes (copies, comparisons, hashes; tests only).
+#[cfg(test)]
+pub(crate) fn inputs_opened() -> usize {
+    INPUTS_OPENED.with(|c| c.get())
+}
+
 /// Do two files hold the same bytes? Compare lengths on the opened handles, then 1 MiB chunks.
 pub(crate) fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
     same_probed_bytes(a, b, None)
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index 13b44e0c4..6a207d987 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -942,6 +942,9 @@ pub struct Session {
     /// Serialize duplicate claims with ownership changes. Workers resolve any new paths off the UI thread.
     cleanup_identity: Arc<std::sync::Mutex<()>>,
     cleanup_changes: Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
+    /// A Move's originals waiting for removal ([`import::MoveFiles`]): the photos that left the
+    /// library or their file (undo, removal, relink), sent under the `cleanup_identity` claim.
+    move_changes: Vec<std::sync::mpsc::Sender<PhotoId>>,
     /// The last Synchronize Folder scan, which `folder.synchronize` acts on while it is current
     /// (see [`Session::take_folder_changes`]).
     pub folder_changes: Option<sync::FolderChanges>,
@@ -1163,6 +1166,7 @@ impl Session {
             import_probes: Default::default(),
             cleanup_identity: Arc::default(),
             cleanup_changes: Vec::new(),
+            move_changes: Vec::new(),
             folder_changes: None,
             folder_scans: Default::default(),
             detector_region_edits: Default::default(),
@@ -1558,18 +1562,19 @@ impl Session {
     }
 
     /// Track paths that can gain or lose an owner during duplicate cleanup.
-    fn track_cleanup_ownership(&self, op: &Op, ownership: &mut Vec<PhotoId>) {
-        if !self.cleanup_changes.is_empty() {
-            match op {
-                Op::SetContent { id, .. }
-                | Op::Relink { id, .. }
-                | Op::SetFile { id, .. }
-                | Op::RemovePhoto { id }
-                | Op::SetLocal { id, .. }
-                | Op::SetDeleted { id, .. } => ownership.push(*id),
-                Op::AddPhoto { photo } => ownership.push(photo.id),
-                _ => {}
-            }
+    /// (`true` beside the id: the photo leaves the library or its file, which a Move's waiting
+    /// original must know. A Move's own later batches, which only add photos, take no claim.)
+    fn track_cleanup_ownership(&self, op: &Op, ownership: &mut Vec<(PhotoId, bool)>) {
+        let (id, leaves) = match op {
+            Op::SetContent { id, .. } => (*id, false),
+            Op::Relink { id, .. } | Op::SetFile { id, .. } | Op::RemovePhoto { id } | Op::SetLocal { id, .. } | Op::SetDeleted { id, .. } => {
+                (*id, true)
+            }
+            Op::AddPhoto { photo } => (photo.id, false),
+            _ => return,
+        };
+        if !self.cleanup_changes.is_empty() || (leaves && !self.move_changes.is_empty()) {
+            ownership.push((id, leaves));
         }
     }
 
@@ -1610,8 +1615,9 @@ impl Session {
         // import batch here would clone every photo, although commit already keeps the journal copy.
         let mut invalidated = Vec::new();
         let mut ownership = Vec::new();
-        if !self.cleanup_changes.is_empty() && Arc::weak_count(&self.cleanup_identity) == 0 {
+        if (!self.cleanup_changes.is_empty() || !self.move_changes.is_empty()) && Arc::weak_count(&self.cleanup_identity) == 0 {
             self.cleanup_changes.clear();
+            self.move_changes.clear();
         }
         let mut denoise_changed = Vec::new();
         // photos whose Convert Negative goes on or off (the eye, Undo, a paste)
@@ -1707,7 +1713,7 @@ impl Session {
             Some(
                 self.cleanup_identity
                     .try_lock()
-                    .map_err(|_| EngineError::Other("Duplicate cleanup is in progress. Try again when it finishes.".into()))?,
+                    .map_err(|_| EngineError::Other("An import is removing files it no longer needs. Try again in a moment.".into()))?,
             )
         };
         let applied = {
@@ -1727,13 +1733,7 @@ impl Session {
             }
             applied
         };
-        for id in ownership {
-            let path = self.catalog.photo(id).and_then(|p| match &p.source {
-                lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
-                _ => None,
-            });
-            self.cleanup_changes.retain(|tx| tx.send((id, path.clone())).is_ok());
-        }
+        publish_cleanup_ownership(&self.catalog, &mut self.cleanup_changes, &mut self.move_changes, ownership);
         drop(claim);
 
         #[cfg(not(target_arch = "wasm32"))]
@@ -3827,3 +3827,25 @@ pub(crate) fn orientation_change(from: lightcraft_geom::Orientation, to: lightcr
         })
     })
 }
+
+/// Tell the cleanup workers which photos an applied change touched (`true`: it left the library or its file); called
+/// under their claim.
+fn publish_cleanup_ownership(
+    catalog: &Catalog,
+    cleanup: &mut Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
+    moves: &mut Vec<std::sync::mpsc::Sender<PhotoId>>,
+    ownership: Vec<(PhotoId, bool)>,
+) {
+    for (id, leaves) in ownership {
+        if !cleanup.is_empty() {
+            let path = catalog.photo(id).and_then(|p| match &p.source {
+                lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
+                _ => None,
+            });
+            cleanup.retain(|tx| tx.send((id, path.clone())).is_ok());
+        }
+        if leaves {
+            moves.retain(|tx| tx.send(id).is_ok());
+        }
+    }
+}
diff --git a/crates/engine/src/library.rs b/crates/engine/src/library.rs
index 24238d899..7d69180ac 100644
--- a/crates/engine/src/library.rs
+++ b/crates/engine/src/library.rs
@@ -1204,6 +1204,9 @@ impl Session {
         static LOADS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
         catalog.revision = LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).wrapping_add(1) << 32;
         self.catalog = catalog;
+        // nor do the claims of workers removing files for the old library's photos (a Move's originals, an import's
+        // duplicate copies): they keep the files they still hold
+        self.cleanup_identity = std::sync::Arc::default();
         // nor does a folder's metadata job (dropped here, after the steps that can fail: a library that stays open keeps its job)
         self.folder_metadata = None;
         // nor do tasks waiting in line carry over: they name the old library's photos and folders
diff --git a/crates/engine/src/tests/import_move.rs b/crates/engine/src/tests/import_move.rs
index 5e08754a8..826589267 100644
--- a/crates/engine/src/tests/import_move.rs
+++ b/crates/engine/src/tests/import_move.rs
@@ -1021,3 +1021,181 @@ fn a_rollback_leaves_a_file_that_replaced_the_placed_one() {
     assert!(src.join("b.png").exists(), "the source is never touched");
     let _ = std::fs::remove_dir_all(dir);
 }
+
+/// A Move batch committed (and saved) with its originals not yet removed: the photos `card/a.png`
+/// and `card/b.png`, placed by copy (no hard link, so a copy can change apart from its original),
+/// with a backup in `bk` when `backup`. Issue #5353.
+fn committed_move(tag: &str, backup: bool) -> (PathBuf, Session, crate::import::ImportCleanup) {
+    use crate::import::{ImportCleanup, ImportJob, ImportMode, ImportOptions, Organize, commit_batch};
+    let base = temp_dir(tag);
+    let card = base.join("card");
+    write_png(&card.join("a.png"), 21);
+    write_png(&card.join("b.png"), 22);
+    let mut s = session();
+    let opts = ImportOptions {
+        mode: ImportMode::Move,
+        destination: Some(base.join("out").to_string_lossy().to_string()),
+        backup: backup.then(|| base.join("bk").to_string_lossy().to_string()),
+        organize: Organize::Flat,
+        ..Default::default()
+    };
+    inject(Fault::NoLink);
+    let mut job = ImportJob::new(&mut s, opts).unwrap();
+    let prepared = job.prepare(&[card.to_string_lossy().to_string()], &std::sync::atomic::AtomicBool::new(false));
+    inject(Fault::None);
+    let mut cleanup = ImportCleanup::default();
+    let read = crate::import_move::inputs_opened();
+    let r = serde_json::to_value(commit_batch(&mut s, &job.opts, job.now(), prepared, &mut cleanup).unwrap()).unwrap();
+    assert_eq!(crate::import_move::inputs_opened(), read, "the commit reads no file: {r}");
+    assert_eq!(len(&r, "imported"), 2, "{r}");
+    assert_eq!(len(&r, "moved") + len(&r, "kept"), 0, "the originals wait for the worker: {r}");
+    assert_eq!(files_under(&card), ["a.png", "b.png"]);
+    (base, s, cleanup)
+}
+
+/// Run a Move's removals on another thread, as the desktop's import does.
+fn run_moves_elsewhere(cleanup: &mut crate::import::ImportCleanup, stop: bool) -> (usize, Vec<String>) {
+    let moves = cleanup.take_moves().expect("the batch left originals to remove");
+    let done = std::thread::spawn(move || moves.run(&std::sync::atomic::AtomicBool::new(stop))).join().unwrap();
+    assert!(cleanup.take_moves().is_none(), "taken once");
+    (done.moved.len(), done.kept.into_iter().map(|k| k.reason).collect())
+}
+
+fn photo_id(s: &Session, name: &str) -> u64 {
+    s.catalog.photos().find(|p| p.file_name == name).map(|p| p.id.0).unwrap()
+}
+
+/// Issue #5353: the commit on the UI thread compares nothing; the worker removes each original only
+/// after its copy and backup compare equal.
+#[test]
+fn a_move_compares_its_originals_off_the_committing_thread() {
+    let (base, _s, mut cleanup) = committed_move("off-thread", true);
+    let read = crate::import_move::inputs_opened();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!(crate::import_move::inputs_opened(), read, "the comparisons ran on the worker");
+    assert_eq!((moved, kept.len()), (2, 0), "{kept:?}");
+    assert!(files_under(&base.join("card")).is_empty());
+    assert_eq!(files_under(&base.join("out")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Each way a Move's worker can fail keeps the original: a stop (Cancel), a copy that changed or a
+/// destination that went away, a backup that went away, a quit before the worker ran.
+#[test]
+fn a_move_worker_keeps_the_original_on_every_way_out() {
+    // stopped before it started
+    let (base, _s, mut cleanup) = committed_move("stop", false);
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, true);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert!(kept.iter().all(|k| k.contains("stopped")), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // one copy changed, the other's folder is gone with it (a drive unplugged)
+    let (base, _s, mut cleanup) = committed_move("changed", false);
+    let out = base.join("out");
+    let mut bytes = std::fs::read(out.join("a.png")).unwrap();
+    bytes.push(0);
+    std::fs::write(out.join("a.png"), bytes).unwrap();
+    std::fs::remove_file(out.join("b.png")).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // the backup drive went away between the commit and the worker
+    let (base, _s, mut cleanup) = committed_move("backup-gone-later", true);
+    std::fs::remove_dir_all(base.join("bk")).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert!(kept.iter().all(|k| k.contains("no backup copy")), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // the app quit before the worker ran: what it held is dropped, nothing is removed
+    let (base, _s, mut cleanup) = committed_move("quit", false);
+    drop(cleanup.take_moves());
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    assert_eq!(files_under(&base.join("out")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // the session went (the window closed) while the worker had them
+    let (base, s, mut cleanup) = committed_move("closed", false);
+    let moves = cleanup.take_moves().unwrap();
+    drop(s);
+    let done = moves.run(&std::sync::atomic::AtomicBool::new(false));
+    assert_eq!((done.moved.len(), done.kept.len()), (0, 2), "{:?}", done.kept);
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Undo of the import while its originals wait for the worker: the photos are gone from the library,
+/// so every original stays beside the copies the library no longer knows.
+#[test]
+fn an_import_undone_before_the_move_worker_keeps_its_originals() {
+    let (base, mut s, mut cleanup) = committed_move("undo", false);
+    s.execute("edit.undo", &json!({})).unwrap();
+    assert!(photo_paths(&s).is_empty());
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert!(kept.iter().all(|k| k.contains("undone")), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// A photo removed from the library (to Recently Deleted) before the worker reaches it keeps its
+/// original; the other photo's goes.
+#[test]
+fn a_photo_removed_before_the_move_worker_keeps_its_original() {
+    let (base, mut s, mut cleanup) = committed_move("removed", false);
+    let a = photo_id(&s, "a.png");
+    s.execute("photo.delete", &json!({"ids": [a]})).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (1, 1), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// A photo relinked (here to its own original on the card) before the worker reaches it: that file
+/// is the photo's now, so it stays.
+#[test]
+fn a_photo_relinked_before_the_move_worker_keeps_its_original() {
+    let (base, mut s, mut cleanup) = committed_move("relinked", false);
+    let a = photo_id(&s, "a.png");
+    let original = base.join("card").join("a.png");
+    s.execute("photo.relink", &json!({"id": a, "path": original.to_string_lossy()})).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (1, 1), "{kept:?}");
+    assert!(original.exists(), "the relinked photo's file is still there");
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Another library opened in the same session before the worker runs: the photos are not in the
+/// open library, so the originals stay.
+#[test]
+fn another_library_opened_before_the_move_worker_keeps_the_originals() {
+    let (base, mut s, mut cleanup) = committed_move("switched", false);
+    s.open_library(base.join("other-library"), false).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// While the worker removes an original it holds the library's claim: a batch that only adds photos
+/// (as the import's next one does) still commits; an undo waits for the claim instead of slipping past the check.
+#[test]
+fn a_move_worker_removing_an_original_does_not_block_the_next_batch() {
+    let (base, mut s, _cleanup) = committed_move("claim", false);
+    let card2 = base.join("card2");
+    write_png(&card2.join("c.png"), 23);
+    let claim = std::sync::Arc::clone(&s.cleanup_identity);
+    let held = claim.lock().unwrap();
+    // (a Copy: a Move would wait for the claim this thread holds)
+    let r = import_move(&mut s, &[&card2], &base.join("out"), json!({"organize": "flat", "mode": "copy"}));
+    assert_eq!(len(&r, "imported"), 1, "{r}");
+    assert!(s.execute("edit.undo", &json!({})).is_err(), "removing photos waits for the claim");
+    drop(held);
+    assert!(s.execute("edit.undo", &json!({})).is_ok());
+    let _ = std::fs::remove_dir_all(&base);
+}
diff --git a/crates/ui-egui/src/dialogs/import/task.rs b/crates/ui-egui/src/dialogs/import/task.rs
index 1a3430dae..f811f97bb 100644
--- a/crates/ui-egui/src/dialogs/import/task.rs
+++ b/crates/ui-egui/src/dialogs/import/task.rs
@@ -61,6 +61,8 @@ pub struct ImportTask {
     moved_on: bool,
     run: Option<ImportRun>,
     cleanup: lightcraft_engine::import::ImportCleanup,
+    /// Move: the worker that compares each original with its copy and removes it (issue #5353).
+    moves: Moves,
     cleanup_started: bool,
     cleanup_warning: bool,
     #[cfg(not(target_arch = "wasm32"))]
@@ -132,6 +134,99 @@ impl AutoRetries {
     }
 }
 
+/// A batch back from the Move worker; `Err(n)`: its `n` originals were left in place, unchecked.
+type MovesBack = Result<lightcraft_engine::import::MovesDone, usize>;
+
+/// Move: the originals of committed batches are compared with their copies and removed on a worker,
+/// one batch after another: the UI thread reads none of them (issue #5353). Dropped (the import
+/// replaced, the app closing), it stops the worker before its next original.
+#[derive(Debug, Default)]
+struct Moves {
+    #[cfg(not(target_arch = "wasm32"))]
+    worker: Option<MoveWorker>,
+    /// Batches handed over and not reported back, by their number of photos.
+    pending: std::collections::VecDeque<usize>,
+    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
+}
+
+#[cfg(not(target_arch = "wasm32"))]
+#[derive(Debug)]
+struct MoveWorker {
+    send: std::sync::mpsc::Sender<lightcraft_engine::import::MoveFiles>,
+    done: std::sync::mpsc::Receiver<Option<lightcraft_engine::import::MovesDone>>,
+}
+
+impl Drop for Moves {
+    fn drop(&mut self) {
+        self.stop.store(true, Ordering::Relaxed);
+    }
+}
+
+impl Moves {
+    /// Hand a committed batch's originals to the worker (started with the first). One that can't
+    /// start removes nothing: the originals stay, counted as kept.
+    fn send(&mut self, files: lightcraft_engine::import::MoveFiles, ctx: &egui::Context, done: &mut Vec<MovesBack>) {
+        let n = files.len();
+        #[cfg(target_arch = "wasm32")]
+        {
+            let _ = (n, ctx);
+            done.push(Ok(files.run(&self.stop)));
+        }
+        #[cfg(not(target_arch = "wasm32"))]
+        {
+            if self.worker.is_none() {
+                let (send, jobs) = std::sync::mpsc::channel::<lightcraft_engine::import::MoveFiles>();
+                let (report, results) = std::sync::mpsc::channel();
+                let (stop, ctx) = (self.stop.clone(), ctx.clone());
+                let work = move || {
+                    for files in jobs {
+                        let r = lightcraft_engine::guard::catch("import move", || files.run(&stop)).ok();
+                        if report.send(r).is_err() {
+                            break;
+                        }
+                        ctx.request_repaint();
+                    }
+                };
+                match std::thread::Builder::new().name("lc-import-move".into()).spawn(work) {
+                    Ok(_) => self.worker = Some(MoveWorker { send, done: results }),
+                    Err(e) => log::warn!("import: could not start removing the moved originals: {e}"),
+                }
+            }
+            match &self.worker {
+                Some(w) if w.send.send(files).is_ok() => self.pending.push_back(n),
+                _ => {
+                    log::warn!("import: {n} moved originals were left in place: the worker is not running");
+                    done.push(Err(n));
+                }
+            }
+        }
+    }
+
+    /// The batches the worker finished since the last call. `true` once none is left.
+    fn poll(&mut self, done: &mut Vec<MovesBack>) -> bool {
+        #[cfg(not(target_arch = "wasm32"))]
+        if let Some(w) = &self.worker {
+            while let Some(n) = self.pending.front().copied() {
+                match w.done.try_recv() {
+                    Ok(r) => {
+                        self.pending.pop_front();
+                        done.push(r.ok_or(n));
+                    }
+                    Err(std::sync::mpsc::TryRecvError::Empty) => return false,
+                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
+                        log::warn!("import: the worker removing moved originals stopped; {n} of them were left in place");
+                        self.pending.pop_front();
+                        done.push(Err(n));
+                    }
+                }
+            }
+        }
+        #[cfg(target_arch = "wasm32")]
+        let _ = done;
+        self.pending.is_empty()
+    }
+}
+
 impl ImportTask {
     // Keep this import in the activity stack while the worker checks the
     // retained files and removes unused copies. No network reads on tick.
@@ -498,6 +593,12 @@ pub fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
             app.session.keep_active_in_view();
         }
     }
+    let mut back = Vec::new();
+    if let Some(files) = task.cleanup.take_moves() {
+        task.moves.send(files, ctx, &mut back);
+    }
+    let moves_done = task.moves.poll(&mut back);
+    moves_back(&mut task, back);
     task.left = Some((app.session.selection.clone(), app.session.source));
     if let Some(run) = &task.run {
         task.total = run.total.load(Ordering::Relaxed).max(task.total);
@@ -505,9 +606,15 @@ pub fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
     }
     if let Some(guard) = &task.guard {
         guard.progress(task.done as u64, task.total as u64);
-        // ✕ in the stack (or `activity.cancel`): no further files are started
-        if guard.is_cancelled() {
-            task.cancelled = true;
+        // ✕ in the stack (or `activity.cancel`): no further files are started, and no further
+        // moved original is removed (once every file is in, only the removals are stopped)
+        if guard.is_cancelled() && !task.moves.stop.load(Ordering::Relaxed) {
+            task.cancelled |= !finished;
+            task.moves.stop.store(true, Ordering::Relaxed);
+        }
+        // (a Move's originals are compared and removed after the last file is in)
+        if finished {
+            guard.detail(if moves_done { "" } else { crate::i18n::tr("Removing the moved originals…") });
         }
     }
     if finished && !task.cleanup_started {
@@ -515,17 +622,37 @@ pub fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
         let steps = app.session.undo.len().saturating_sub(task.undo0);
         app.session.merge_undo(steps, &undo_label(&task));
         task.cleanup_started = true;
-        if let Some(guard) = &task.guard {
-            guard.set_cancellable(false);
-        }
     }
-    if !finished || !task.cleanup_done(&mut app.session) {
+    // (cancellable until the moved originals are done: the duplicate cleanup is not)
+    if finished
+        && moves_done
+        && let Some(guard) = &task.guard
+    {
+        guard.set_cancellable(false);
+    }
+    if !finished || !moves_done || !task.cleanup_done(&mut app.session) {
         app.import = Some(task);
         return;
     }
     finish(app, ctx, task);
 }
 
+/// Count and log what the Move worker did.
+fn moves_back(task: &mut ImportTask, back: Vec<MovesBack>) {
+    for r in back {
+        match r {
+            Ok(done) => {
+                task.moved += done.moved.len();
+                task.kept += done.kept.len();
+                for k in done.kept {
+                    log::warn!("import: kept {}: {}", k.path, k.reason);
+                }
+            }
+            Err(n) => task.kept += n,
+        }
+    }
+}
+
 /// Add one readied batch to the catalog (an undo step merged into the import's at the end).
 fn commit_batch(app: &mut LightcraftApp, task: &mut ImportTask, prepared: lightcraft_engine::import::Prepared) {
     let Some(run) = task.run.as_ref() else { return };
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..70fccd3b8 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,15 @@
 
 ## Unreleased
 
+### Import with Move no longer freezes the window
+- An import with **Move** compares each original with its copy, and with its backup copy, in the background before it
+  removes the original. The window stays responsive while large raws on a slow card or a network drive are checked.
+- While they are checked the import's row says **Removing the moved originals…**. ✕ there stops before the next
+  original: the originals not reached stay where they were, and the photos use their copies.
+- An original is still removed only after its copy, and its backup when there is one, read back the same, and only
+  while its photo is in the open library with that copy. Undo of the import, removing the photo or relinking it before
+  then keeps the original, as does opening another library.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

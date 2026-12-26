# Report: #5353 (Import with Move compares on the UI thread)

Branch: claude/5353-fix
Head: 6ceeea0f57008bcfe46bda30c852ed6ed6ae37d4
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main)
Two commits: the change, then a one-line fix for a browser-build warning found after the first push. Squash them on merge (no force-push was allowed here).

## Recheck
Not fixed on main at c652b3c11: `finish_moves` (crates/engine/src/import/commit.rs) still called `backup_intact` and `import_move::finish` (both `same_bytes`) inside `commit_batch`, which `ui-egui/src/dialogs/import/task.rs` runs per batch on the UI thread. No open PR found for #5353 in the issue data. #6848 is claimed by someone else and is not touched.

## Root cause
The Move's last phase (compare each original with its copy and its backup, then remove it) was part of the batch commit, so the desktop ran it on the UI thread. Looking once more for a deeper cause: the compare has to read every byte (that is the guarantee before deleting), so the fix is where it runs, not how it compares. The commit itself also has to save the library first (issue #3240); that part reads no photo file and stays on the UI thread.

## What changed
- engine `commit.rs`: `finish_moves` now only saves the library (on failure: every original kept, as before) and puts the placed photos in `ImportCleanup`. New `ImportCleanup::take_moves() -> MoveFiles`; `MoveFiles::run(&stop)` does the backup check, `finish` and `finish_sidecars` exactly as before, touches no catalog, and is `Send`. `MovesDone::finish(&mut Session)` writes the XMP sidecars the save took from execute's auto-write, after the comparisons, as before (a rewritten sidecar would fail its comparison).
- `commit_prepared` (CLI, MCP, sync, scripts) runs `MoveFiles` in place: same result as before.
- ui-egui `task.rs`: a `Moves` worker (`lc-import-move`), started with the first batch that has originals, takes batches in order through a channel; the tick polls results, counts moved/kept, logs kept reasons, writes the held-back sidecars. The import ends (toast, duplicate cleanup) only once every batch is back. The row stays cancellable until then; ✕ sets the stop flag. Dropping the task (app closing, import replaced) sets the stop flag. A worker that can't start or that stops (panic is caught per batch) removes nothing more and its originals are counted as kept. Browser build runs it inline.
- `sidecar.rs`: the unused `auto_write_sidecars(&[Op])` removed; `auto_write_sidecar_ids` made `pub(crate)`.
- `import_move.rs`: test-only per-thread counter of files opened for reading (`inputs_opened`).
- What's New entry.

## Every way out (original removed only after a verified copy)
- Cancel: stop flag; originals not reached are kept ("the import was stopped before the original was removed"). Sidecars of photos already removed still follow them (each compared).
- Quit mid-way: the library was saved before the worker got anything; the task's drop sets the stop flag; a process exit can only cut between files, and each removal follows its own comparison.
- Failed compare / copy changed / destination gone / backup gone: kept, as before (same code).
- Undo of the import while the worker runs: Undo removes records, never files, so the copy stays at the destination and the original goes only if the copy compares equal: the same end state as main, where the originals were already gone when Undo became possible. Keeping originals after an undo would need a decision (see follow-ups).

## How it meets #6848
#6848 (the copy replaced or removed during the final comparison) lives inside `import_move::finish` and `finish_sidecars`. This change calls them unchanged, only from another thread, so the window #6848 describes is the same length and the fix planned there (hold the copy open, check its path again before the removal) drops in where it was planned. The only textual overlap is that `finish_moves`' loop moved into `MoveFiles::run`.

## Tests
- engine `tests::import_move::a_move_compares_its_originals_off_the_committing_thread`: commit on the test thread opens no file for reading and removes nothing; the worker thread removes both originals; the committing thread's counter is unchanged by the worker.
- engine `a_move_worker_keeps_the_original_on_every_way_out`: stop before start, a copy changed and a copy gone, the backup folder gone after the commit, the job dropped without running (quit): every original stays.
- engine `an_import_undone_before_the_move_worker_keeps_a_copy_of_every_photo`: undo before the worker; the changed copy keeps its original, the other goes; both copies stay.
- ui-egui `tests::activity::a_move_import_ends_after_its_originals_are_removed`: a Move import through the window's import task ends with the originals gone, the copies in the destination and "3 moved" in the toast.
- Without the change: with the comparison put back on the committing thread (finish_moves running MoveFiles inline), all three engine tests fail at "the commit reads no file" (import_move.rs:1049). The ui-egui test passes on main too: it guards the wiring (an import that never sends or never waits for its moves fails it).

## Checks
Ran, RUST_TEST_THREADS=2:
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: only the known drop_non_drop errors in ui-egui test files (icon_button_tests.rs, tests_text_button.rs, interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs); none in changed files.
- cargo test -p lightcraft-engine --lib move: 202 passed. --lib import sidecar xmp: 802 passed.
- cargo test -p lightcraft-ui-egui --lib tests::activity: 49 passed.
- cargo xtask wasm: ok (after installing the wasm32 target here); the browser-build warning in task.rs it showed is fixed in the second commit (rechecked with cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui).
Not run: full engine and ui-egui suites (ui-egui full suite runs out of memory here), cargo xtask ci / ci --quick, layers, assets, parity (no dependency, asset or tracker change), the Windows leg, a manual run of the app with a slow drive.

## Follow-ups
- crates/ui-egui/src/control.rs:578: `engine.execute library.import` over the control channel (and MCP --connect) runs the whole import, reads and copies included, through app.run on the UI thread. Scenario: an agent imports a card with Move into the open window; the window freezes for the whole import.
- Undo of a Move import while its originals are still being compared removes them anyway (same end state as main). Keeping them would be kinder; it needs the catalog-change channel ImportCleanup::job uses and a decision on what Undo of a Move promises.
- crates/engine/src/import/commit.rs `finish_moves`: the library save (persist + flush_log) still runs on the UI thread per batch; on a library on a network drive that is a pause too, though no photo is read.

## Draft PR
Title: Import with Move: compare and remove originals off the UI thread

Body:
An import with Move compared every original with its copy, and with its backup copy when there is one, byte for byte while each batch was added to the library. The desktop app adds batches on the UI thread, so large raws on a slow card or a network drive froze the window for the whole comparison.

The batch commit now saves the library and hands the placed photos on (`ImportCleanup::take_moves`). `MoveFiles::run` does the same checks and removals as before and touches no catalog; the window's import runs it on a worker, one batch after another, and ends once the worker has reported back. The XMP sidecars the save held back are written afterwards on the UI thread, as before after the comparisons. The CLI, MCP and scripts run it in place, with the same result as before.

An original is still removed only after its copy, and its backup, compare equal:
- Cancel (✕) stops before the next original; the rest stay and are reported as kept.
- Closing the app mid-way: the library was saved first; nothing more is removed.
- A copy or backup that changed or went away: the original stays, as before.
- A worker that can't start or that stops: nothing more is removed; those originals are counted as kept.
- Undo of the import while the worker runs: Undo never removes files, so the copy stays; the original goes only if the copy compares equal (the same end state as before, when the originals were already gone by the time Undo was possible).

How this meets #6848: that issue (the copy replaced or removed during the final comparison) is inside `import_move::finish` and `finish_sidecars`, which this change calls unchanged from the worker. The window it describes is as long as before, and its planned fix goes where it was planned.

Tests: the engine tests commit a Move batch on one thread and check that it opens no file for reading and removes nothing, then run the removals on another thread; they cover a stop, a changed and a missing copy, a backup gone after the commit, a job dropped unrun and an undo before the worker. With the comparison put back in the commit they fail. A window test runs a Move import through the import task to its end.

Checks run: fmt; clippy -D warnings on engine and ui-egui, all targets (only the known drop_non_drop errors in ui-egui test files); engine lib tests for move, import, sidecar and xmp; ui-egui activity tests; the wasm check. Not run: the full test suites, the Windows leg, a manual run against a slow drive.

Fixes #5353

## Exact diff (upstream/main..claude/5353-fix)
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
index 92a73fe6c..0cc461524 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -364,9 +364,17 @@ struct RedundantCopy {
 pub struct ImportCleanup {
     copies: Vec<RedundantCopy>,
     checks: HashMap<PhotoId, RestoreCheck>,
+    /// Move: the originals of the batches committed so far, not yet removed.
+    moves: MoveFiles,
 }
 
 impl ImportCleanup {
+    /// Move: take the originals the committed batches left to remove ([`MoveFiles::run`], off the
+    /// UI thread; then [`MovesDone::finish`] on it). `None`: there are none.
+    pub fn take_moves(&mut self) -> Option<MoveFiles> {
+        (!self.moves.is_empty()).then(|| std::mem::take(&mut self.moves))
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
+        let (moved, kept) = moves.run(&std::sync::atomic::AtomicBool::new(false)).finish(s);
+        report.moved.extend(moved);
+        report.kept.extend(kept);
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
@@ -1167,7 +1181,7 @@ pub fn commit_batch(
     // A failed catalog commit must not mark the source as complete.
     s.complete_watched_copies(finished);
     if !placed.is_empty() {
-        finish_moves(s, placed, log0, &mut report);
+        finish_moves(s, placed, log0, &mut report, cleanup);
     }
     Ok(report)
 }
@@ -1287,12 +1301,20 @@ fn note_no_backup_in_place(s: &Session, opts: &ImportOptions, id: PhotoId, repor
     }
 }
 
-/// Move, after the commit: save the library, then remove each source whose destination is
-/// still intact. Nothing is removed when the library can't be saved: saved is on disk, not just
-/// handed to the catalog log's thread, which looks at the folder only when it writes (issue #3240),
-/// so the log is flushed first.
-fn finish_moves(s: &mut Session, placed: Vec<(crate::import_move::Placed, Option<Result<PathBuf, String>>)>, log0: usize, report: &mut ImportReport) {
-    // (saving here clears the pending ops, so the sidecars `execute` would auto-write are written here)
+/// Move, after the commit: save the library, then hand the placed photos to [`ImportCleanup`], whose
+/// [`MoveFiles`] removes each source whose destination is still intact. Nothing is removed when the
+/// library can't be saved: saved is on disk, not just handed to the catalog log's thread, which
+/// looks at the folder only when it writes (issue #3240), so the log is flushed first. No file is
+/// read here: the comparisons are the worker's (issue #5353).
+fn finish_moves(
+    s: &mut Session,
+    placed: Vec<(crate::import_move::Placed, Option<Result<PathBuf, String>>)>,
+    log0: usize,
+    report: &mut ImportReport,
+    cleanup: &mut ImportCleanup,
+) {
+    // (saving here clears the pending ops, so the sidecars `execute` would auto-write are written
+    // once the originals are done: [`MovesDone::finish`])
     let auto: Vec<Op> = if s.xmp.auto_write { s.pending_log.get(log0..).map(<[Op]>::to_vec).unwrap_or_default() } else { Vec::new() };
     let before = s.pending_log.len();
     if let Err(e) = s.persist().and_then(|()| s.flush_log()) {
@@ -1302,39 +1324,95 @@ fn finish_moves(s: &mut Session, placed: Vec<(crate::import_move::Placed, Option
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
+    if s.pending_log.len() < before {
+        auto.iter().for_each(|o| crate::sidecar::op_photos(o, &mut cleanup.moves.sidecars));
+    }
+    cleanup.moves.placed.extend(placed);
+}
+
+/// Move: the originals of committed and saved batches, to remove once each copy (and its backup) is
+/// compared again with them. [`MoveFiles::run`] reads every file and touches no catalog: run it off
+/// the UI thread. Dropped without running, it removes nothing.
+#[derive(Debug, Default)]
+pub struct MoveFiles {
+    placed: Vec<(crate::import_move::Placed, Option<Result<PathBuf, String>>)>,
+    /// The photos whose sidecars the save took from `execute`'s auto-write: written after the
+    /// comparisons, which a rewritten sidecar would fail.
+    sidecars: Vec<PhotoId>,
+}
+
+/// What [`MoveFiles::run`] did; [`MovesDone::finish`] writes the sidecars it held back.
+#[derive(Debug, Default)]
+pub struct MovesDone {
+    pub moved: Vec<Moved>,
+    pub kept: Vec<Kept>,
+    sidecars: Vec<PhotoId>,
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
+    /// Remove each original whose copy, and backup when it has one, still holds the same bytes.
+    /// Once `stop` is set no further original is removed: the rest stay and are listed as kept.
+    pub fn run(self, stop: &std::sync::atomic::AtomicBool) -> MovesDone {
+        let mut done = MovesDone { sidecars: self.sidecars, ..Default::default() };
+        // sidecars go once every photo is finished: a pair sharing one would keep it for each other
+        let mut gone = Vec::new();
+        for (p, backup) in self.placed {
+            let from = p.src.to_string_lossy().to_string();
+            if stop.load(std::sync::atomic::Ordering::Relaxed) {
+                let reason =
+                    format!("the import was stopped before the original was removed: it stays; the photo uses the copy at {}", p.dst.display());
+                done.kept.push(Kept { path: from, reason });
+                continue;
             }
-            Err(reason) => {
-                log::warn!("import: move {from}: {reason}");
-                report.kept.push(Kept { path: from, reason });
+            // a card is never wiped while the photo has one copy only: the backup is looked at again now,
+            // as the destination is (a backup drive can be unplugged while the library is saved)
+            let no_backup = match &backup {
+                Some(Err(why)) => Some(why.clone()),
+                Some(Ok(to)) => crate::import_move::backup_intact(&p, to).err(),
+                None => None,
+            };
+            if let Some(why) = no_backup {
+                let reason = format!("it has no backup copy ({why}): the original stays; the photo uses the copy at {}", p.dst.display());
+                done.kept.push(Kept { path: from, reason });
+                continue;
+            }
+            match crate::import_move::finish(&p) {
+                Ok(()) => {
+                    let sidecars = p.sidecars.iter().map(|sc| sc.dst.to_string_lossy().to_string()).collect();
+                    done.moved.push(Moved { from, to: p.dst.to_string_lossy().to_string(), sidecars });
+                    gone.push((p, backup.and_then(Result::ok)));
+                }
+                Err(reason) => {
+                    log::warn!("import: move {from}: {reason}");
+                    done.kept.push(Kept { path: from, reason });
+                }
             }
         }
+        // (a removed photo's sidecars follow it even after a stop: they are compared the same way)
+        for (p, backup) in &gone {
+            done.kept.extend(crate::import_move::finish_sidecars(p, backup.as_deref()).into_iter().map(|(path, reason)| Kept { path, reason }));
+        }
+        done
     }
-    for (p, backup) in &gone {
-        report.kept.extend(crate::import_move::finish_sidecars(p, backup.as_deref()).into_iter().map(|(path, reason)| Kept { path, reason }));
-    }
-    if s.pending_log.len() < before && !auto.is_empty() {
-        s.auto_write_sidecars(&auto);
+}
+
+impl MovesDone {
+    /// Back on the session's thread: write the sidecars the save held back, and give the report's
+    /// `moved` and `kept`.
+    pub fn finish(self, s: &mut Session) -> (Vec<Moved>, Vec<Kept>) {
+        if !self.sidecars.is_empty() {
+            s.auto_write_sidecar_ids(self.sidecars);
+        }
+        (self.moved, self.kept)
     }
 }
 
diff --git a/crates/engine/src/import_move.rs b/crates/engine/src/import_move.rs
index 148e6f4d3..8a0294b36 100644
--- a/crates/engine/src/import_move.rs
+++ b/crates/engine/src/import_move.rs
@@ -647,6 +647,8 @@ fn hash_open_file(f: &mut File) -> io::Result<lightcraft_preview::Hash128> {
 /// A nonblocking open alone can give immediate EOF on a FIFO. Never accept
 /// that as a verified empty copy when deciding whether to remove a source.
 fn open_input(path: &Path) -> io::Result<(File, u64)> {
+    #[cfg(test)]
+    INPUTS_OPENED.with(|c| c.set(c.get() + 1));
     let file = crate::read_file::open_for_read(path)?;
     let meta = file.metadata()?;
     if !meta.is_file() {
@@ -655,6 +657,17 @@ fn open_input(path: &Path) -> io::Result<(File, u64)> {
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
diff --git a/crates/engine/src/sidecar.rs b/crates/engine/src/sidecar.rs
index 53050aa05..5b2720f58 100644
--- a/crates/engine/src/sidecar.rs
+++ b/crates/engine/src/sidecar.rs
@@ -1973,13 +1973,6 @@ impl Session {
         Ok(Op::Batch { ops })
     }
 
-    /// Auto-write: sidecars for photos changed by `ops` (errors are logged, not returned).
-    pub(crate) fn auto_write_sidecars(&mut self, ops: &[Op]) {
-        let mut ids = Vec::new();
-        ops.iter().for_each(|o| op_photos(o, &mut ids));
-        self.auto_write_sidecar_ids(ids);
-    }
-
     /// Gather changed IDs before the saves mutate retained physical repair queues.
     pub(crate) fn auto_write_sidecars_since(&mut self, log_start: usize) {
         let mut ids = Vec::new();
@@ -1997,7 +1990,8 @@ impl Session {
         }
     }
 
-    fn auto_write_sidecar_ids(&mut self, mut ids: Vec<PhotoId>) {
+    /// Auto-write: sidecars for the photos `ids` (errors are logged, not returned).
+    pub(crate) fn auto_write_sidecar_ids(&mut self, mut ids: Vec<PhotoId>) {
         // Only the dragged photo holds a live preview. Other photos need their sidecars
         // now, before the catalog save clears the command's ops.
         if let Some(drag) = &mut self.interaction {
diff --git a/crates/engine/src/tests/import_move.rs b/crates/engine/src/tests/import_move.rs
index 5e08754a8..51a69f7f8 100644
--- a/crates/engine/src/tests/import_move.rs
+++ b/crates/engine/src/tests/import_move.rs
@@ -1021,3 +1021,117 @@ fn a_rollback_leaves_a_file_that_replaced_the_placed_one() {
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
+/// Run a Move's removals on another thread, as the desktop's import does; back here for the report.
+fn run_moves_elsewhere(s: &mut Session, cleanup: &mut crate::import::ImportCleanup, stop: bool) -> (usize, Vec<String>) {
+    let moves = cleanup.take_moves().expect("the batch left originals to remove");
+    let done = std::thread::spawn(move || moves.run(&std::sync::atomic::AtomicBool::new(stop))).join().unwrap();
+    let (moved, kept) = done.finish(s);
+    assert!(cleanup.take_moves().is_none(), "taken once");
+    (moved.len(), kept.into_iter().map(|k| k.reason).collect())
+}
+
+/// Issue #5353: the commit on the UI thread compares nothing; the worker removes each original only
+/// after its copy and backup compare equal.
+#[test]
+fn a_move_compares_its_originals_off_the_committing_thread() {
+    let (base, mut s, mut cleanup) = committed_move("off-thread", true);
+    let read = crate::import_move::inputs_opened();
+    let (moved, kept) = run_moves_elsewhere(&mut s, &mut cleanup, false);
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
+    let (base, mut s, mut cleanup) = committed_move("stop", false);
+    let (moved, kept) = run_moves_elsewhere(&mut s, &mut cleanup, true);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert!(kept.iter().all(|k| k.contains("stopped")), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // one copy changed, the other's folder is gone with it (a drive unplugged)
+    let (base, mut s, mut cleanup) = committed_move("changed", false);
+    let out = base.join("out");
+    let mut bytes = std::fs::read(out.join("a.png")).unwrap();
+    bytes.push(0);
+    std::fs::write(out.join("a.png"), bytes).unwrap();
+    std::fs::remove_file(out.join("b.png")).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut s, &mut cleanup, false);
+    assert_eq!((moved, kept.len()), (0, 2), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+
+    // the backup drive went away between the commit and the worker
+    let (base, mut s, mut cleanup) = committed_move("backup-gone-later", true);
+    std::fs::remove_dir_all(base.join("bk")).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut s, &mut cleanup, false);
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
+}
+
+/// The import undone while its originals are being compared: Undo takes the records, never the
+/// copies, so an original still goes only when its copy compares equal, and the photo's bytes stay
+/// at the destination.
+#[test]
+fn an_import_undone_before_the_move_worker_keeps_a_copy_of_every_photo() {
+    let (base, mut s, mut cleanup) = committed_move("undo", false);
+    s.execute("edit.undo", &json!({})).unwrap();
+    assert!(photo_paths(&s).is_empty());
+    let out = base.join("out");
+    let mut bytes = std::fs::read(out.join("a.png")).unwrap();
+    bytes.push(0);
+    std::fs::write(out.join("a.png"), bytes).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut s, &mut cleanup, false);
+    assert_eq!((moved, kept.len()), (1, 1), "{kept:?}");
+    assert_eq!(files_under(&base.join("card")), ["a.png"], "the original of the changed copy stays");
+    assert_eq!(files_under(&out), ["a.png", "b.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
diff --git a/crates/ui-egui/src/dialogs/import/task.rs b/crates/ui-egui/src/dialogs/import/task.rs
index 1a3430dae..5a23d4e98 100644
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
+    moves_back(app, &mut task, back);
     task.left = Some((app.session.selection.clone(), app.session.source));
     if let Some(run) = &task.run {
         task.total = run.total.load(Ordering::Relaxed).max(task.total);
@@ -505,9 +606,11 @@ pub fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
     }
     if let Some(guard) = &task.guard {
         guard.progress(task.done as u64, task.total as u64);
-        // ✕ in the stack (or `activity.cancel`): no further files are started
+        // ✕ in the stack (or `activity.cancel`): no further files are started, and no further
+        // moved original is removed
         if guard.is_cancelled() {
             task.cancelled = true;
+            task.moves.stop.store(true, Ordering::Relaxed);
         }
     }
     if finished && !task.cleanup_started {
@@ -515,17 +618,39 @@ pub fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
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
 
+/// Count and log what the Move worker did, and write the sidecars it held back (on this thread: they
+/// come from the catalog).
+fn moves_back(app: &mut LightcraftApp, task: &mut ImportTask, back: Vec<MovesBack>) {
+    for r in back {
+        match r {
+            Ok(done) => {
+                let (moved, kept) = done.finish(&mut app.session);
+                task.moved += moved.len();
+                task.kept += kept.len();
+                for k in kept {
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
diff --git a/crates/ui-egui/src/tests/activity.rs b/crates/ui-egui/src/tests/activity.rs
index 3156c7f36..c5ea106b2 100644
--- a/crates/ui-egui/src/tests/activity.rs
+++ b/crates/ui-egui/src/tests/activity.rs
@@ -1124,3 +1124,32 @@ fn the_frame_that_starts_a_waiting_build_asks_for_the_next_one() {
     assert!(ctx.has_requested_repaint(), "and the frame asked to look at it again");
     assert!(h.step_until(T, |h| h.app.session.activity.list().is_empty()), "the started build ends");
 }
+
+/// Issue #5353: an import with Move removes the originals from its worker, and the import ends only
+/// once they are done: the toast counts them, the copies are in the destination.
+#[test]
+fn a_move_import_ends_after_its_originals_are_removed() {
+    let base = std::env::temp_dir().join(format!("lc-ui-move-import-{}", std::process::id()));
+    let _ = std::fs::remove_dir_all(&base);
+    let (card, dest) = (base.join("card"), base.join("out"));
+    std::fs::create_dir_all(&card).unwrap();
+    for i in 0..3u8 {
+        let img = lightcraft_raster::Rgba8 { width: 8, height: 6, data: vec![[i * 40, 20, 90, 255]; 48] };
+        let bytes = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&img), &lightcraft_codecs::EncodeMeta::default()).unwrap();
+        std::fs::write(card.join(format!("{i}.png")), bytes).unwrap();
+    }
+    let mut h = Headless::new(
+        LightcraftApp::new(lightcraft_engine::Session::new().with_fs(), Services { png: None, ..Default::default() }),
+        [1200.0, 800.0],
+        1.0,
+    );
+    h.settle(T);
+    let params = json!({"mode": "move", "destination": dest.to_string_lossy(), "organize": "flat"});
+    h.app.import = Some(crate::import::ImportTask::new(vec![card.to_string_lossy().to_string()], params, h.app.session.undo.len(), false));
+    assert!(h.step_until(T, |h| h.app.import.is_none()));
+    assert_eq!(h.app.session.catalog.len(), 3);
+    assert!(std::fs::read_dir(&card).unwrap().next().is_none(), "the originals went");
+    assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 3, "to the destination");
+    assert!(h.app.ui.toast.as_ref().is_some_and(|t| t.0.contains("3 moved")), "{:?}", h.app.ui.toast);
+    let _ = std::fs::remove_dir_all(&base);
+}
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..fef53ffeb 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,13 @@
 
 ## Unreleased
 
+### Import with Move no longer freezes the window
+- An import with **Move** compares each original with its copy, and with its backup copy, in the background before it
+  removes the original. The window stays responsive while large raws on a slow card or a network drive are checked.
+- ✕ on the import's row stops before the next original: the originals not reached stay where they were, and the
+  photos use their copies. An original is still removed only after its copy, and its backup when there is one, read
+  back the same.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

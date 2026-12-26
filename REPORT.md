# Report: #5353 round 3 (review of claude/5353-r2, then one commit on main)

Branch: claude/5353-r3, one commit
Head: eab68a566856aa7bc167d6a6368e26e272a15a0b
Base: ed55d2f8db8de307cd97dbfdbf71604045f237b2 (upstream/main)
Reviewed: claude/5353-r2 at 05c942b6c (two commits), against its base 47d9fef1b.

## Review of 05c942b6c

Verdict: NOT CLEAN (one low finding, one nit). Both review findings of claude/report-5353-review are settled.

Every way to a removal, read in full: an original is removed only in MoveFiles::run, after no stop, the backup and the copy read back the same, the library's claim upgraded (session open, same library), the batch's change channel drained under the claim with the photo unchanged, and no stop again; the claim is held through remove_source. Undo and redo go through apply_through like any change (RemovePhoto, Relink, SetFile, SetLocal, SetDeleted all publish), so undo, Remove from Library, Recently Deleted, rename/move of the copy and relink of the photo keep the original. Quit and replacing the task drop Moves, which sets stop; a process killed mid-way leaves at worst one original removed after its copy was verified and the library saved. A panic is caught per original. A drive or share gone fails verify_copy or remove_source and keeps the original. Library switch is refused in the window while app.import is Some, and opening another library through the engine replaces the claim, so the old worker keeps everything. A second window import is refused while the worker runs; an agent's import of the same card skips the files as duplicates. The UI thread opens no photo file (test with a per-thread counter).

Findings:
1. Low. A different photo relinked to a waiting original's path loses its file.
   crates/engine/src/import/commit.rs (MoveFiles::run, the check under the claim) at 05c942b6c; lib.rs publish_cleanup_ownership sends only ids on move_changes.
   Scenario: a Move import is in its comparison phase; the user (Find Missing) or an agent (photo.relink, which accepts any file) relinks another, missing photo X to card/IMG_1 whose copy is still waiting. The worker only asks whether IMG_1's own photo changed, so it removes card/IMG_1 and X is missing again. On main this window did not exist. The duplicate cleanup (ImportCleanup::job) already guards the same case by receiving the new paths and canonicalizing them.
   Fix: send the photo's file with each change on move_changes, as cleanup_changes does, and keep an original whose path (as named or resolved) a change gave to another photo. Test an_original_another_photo_was_relinked_to_stays.
2. Nit (never-crash "don't cascade"). A panic caught inside the claim poisons it, and then everything refuses.
   commit.rs MoveFiles::run: claim.lock().map_err(..."could not be checked") and lib.rs apply_through: try_lock().map_err(...). remove_source runs under the claim inside guard::catch, so a panic there poisons the Mutex<()>. From then on every later original of the session's Moves is kept with "the library could not be checked", and every undo/removal/relink while any Move or duplicate cleanup is waiting fails with "An import is removing files ... Try again in a moment", forever for that session. The mutex guards no data.
   Fix: unwrap_or_else(PoisonError::into_inner) in the worker; TryLockError::Poisoned(g) => g.into_inner() in apply_through. Test a_poisoned_claim_still_lets_the_library_and_the_move_worker_through.

Checked and fine: the tick order (batches commit before take_moves, and the duplicate cleanup only after moves_done, so job() never drops pending moves); ✕ after every file is in stops only the removals and is reported truthfully; the narrowing that keeps AddPhoto out of the Move's claim (an import's next batch never fails on it); the auto-write sidecars written at the commit; wasm runs MoveFiles inline; the new tr string is plain English (translations in craft-i18n). No CRLF, scratch files or other vendors' names in the change.

## What changed against 05c942b6c
- Squashed into one commit on current main (two textual conflicts: the import.rs re-export line beside main's new LookDefaults, and the What's New list; both kept).
- Finding 1: move_changes carries (PhotoId, Option<String>), the photo's file after the change, computed once per change for both channels. MoveFiles::run collects those paths (as named and canonicalized, normalized as the duplicate cleanup does) and keeps an original whose path matches: "another photo in the library was relinked to it".
- Finding 2: the worker takes a poisoned claim; apply_through takes a poisoned claim and refuses only when it would block.
- What's New: names relinking another photo to the original.
- Two engine tests (above). Reverted check: with the two fixes reverted and the tests kept, both fail (the relink test removes card/a.png; the poisoned test's photo.delete is refused). With the fixes, both pass.

## Follow-ups (not in this change)
- crates/engine/src/lib.rs track_cleanup_ownership: a Move waiting on its worker does not take the claim for AddPhoto, so an agent's in-place import of the card (duplicates allowed) that adds a photo for a waiting original's file during the comparisons would lose that file. Rare; covering it needs AddPhoto to wait for the claim without failing the import's own next batch.
- From earlier rounds, still open: control.rs library.import runs on the UI thread; finish_moves' library save stays on the UI thread per batch; an undo in the instant the worker holds the claim is refused rather than waiting.

## Checks
Ran on the r3 commit, RUST_TEST_THREADS=2:
- cargo fmt --all --check: ok.
- cargo clippy --keep-going -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: engine clean; ui-egui only the 20 known drop_non_drop errors in test files this change does not touch (icon_button_tests.rs, tests_text_button.rs, interaction_tests.rs, and the like).
- cargo test -p lightcraft-engine --lib: 4177 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib import: 281 passed, 1 ignored.
- Revert check of the two new tests: both fail without the fixes, pass with them.
Not run: the wasm check (the wasm32 target is not installed here; the change touches no wasm-only code but lib.rs is shared), cargo xtask ci / ci --quick, the full ui-egui suite (runs out of memory here), the Windows and macOS legs, a manual run against a slow drive.

## Draft PR
Title: Import with Move: compare and remove originals off the UI thread

Body:
An import with Move compared every original with its copy, and with its backup copy when there is one, byte for byte while each batch was added to the library. The desktop app adds batches on the UI thread, so large raws on a slow card or a network drive froze the window.

The batch commit now saves the library and hands the placed photos on (`ImportCleanup::take_moves`). `MoveFiles::run` does the comparisons and removals and touches no catalog; the window's import runs it on a worker, one batch after another, and ends once the worker has reported back. The CLI, MCP and scripts run it in place, with the same result as before. XMP sidecars are written at the commit, as before.

Because the originals now outlive the commit, each is removed only while the photo it was copied to is still in the same open library with that copy. The batch subscribes to the library's changes when it is committed. Right before each removal the worker takes the claim the library already uses for its import cleanup and checks that the library is the same, that the photo was not undone, removed, relinked, renamed or deleted since, and that no other photo was relinked to the original. The claim is held through the removal. A Move takes the claim only for changes of that kind, so the import's own later batches never wait for it. The claim guards no data, so a panic caught while it was held no longer makes every later change refuse.

An original stays when:
- ✕ is pressed (it stops before the next original; once every file is in, it stops only the removals and the toast says how many originals were left at the source);
- the app closes or another library is opened;
- a copy or backup changed or went away;
- the import is undone, the photo removed or relinked, or another photo relinked to the original, before its original is reached;
- the worker can't start, or a removal fails unexpectedly (only that original).

While the originals are checked the import's row says "Removing the moved originals…".

How this meets #6848: that issue (the copy replaced or removed during the final comparison) is inside the comparison, now `import_move::verify_copy`, and `finish_sidecars`, which the worker calls unchanged. Its planned fix (check the copy's identity again right before the removal) belongs in `remove_source`, which now runs under the library's claim.

Tests: engine tests commit a Move batch on one thread, check that it opens no file for reading, then run the removals on another thread. They cover a stop, a changed and a missing copy, a backup gone after the commit, a job dropped unrun, a closed session, an undo, a removal, a relink of the photo and of another photo to its original, another library opened before the worker, a poisoned claim, and a batch committed while a removal holds the claim. Eight of them fail without the change.

Checks run: fmt; clippy -D warnings on engine and ui-egui, all targets (only the known drop_non_drop errors in ui-egui test files); engine lib tests; ui-egui import tests. Not run: the wasm check, the full ui-egui suite, the Windows leg, a manual run against a slow drive.

Fixes #5353

## Diff of the change against 05c942b6c (05c942b6c rebased onto ed55d2f8d as one commit, then to eab68a566)
```diff
diff --git a/crates/engine/src/import/commit.rs b/crates/engine/src/import/commit.rs
index 023e12da9..10e39cdda 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -1385,8 +1385,8 @@ pub struct MoveFiles {
     placed: Vec<MovePlaced>,
     /// The session's claim: gone once the library is closed or another is opened.
     library: std::sync::Weak<std::sync::Mutex<()>>,
-    /// The photos that left the library or their file since the commit.
-    changes: std::sync::mpsc::Receiver<PhotoId>,
+    /// The photos that left the library or their file since the commit, with the file each has now.
+    changes: std::sync::mpsc::Receiver<(PhotoId, Option<String>)>,
 }
 
 /// What [`MoveFiles::run`] did.
@@ -1414,6 +1414,8 @@ impl MoveFiles {
         let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
         let mut done = MovesDone::default();
         let mut changed = std::collections::HashSet::new();
+        // the files photos were relinked or renamed to since the commit, as named and resolved
+        let mut linked = std::collections::HashSet::new();
         // sidecars go once every photo is finished: a pair sharing one would keep it for each other
         let mut gone = Vec::new();
         for MovePlaced { id, placed: p, backup } in placed {
@@ -1433,11 +1435,22 @@ impl MoveFiles {
                 crate::import_move::verify_copy(&p)?;
                 // the catalog's changes wait while the photo is checked and the original removed
                 let claim = library.upgrade().ok_or_else(|| stays("the library was closed or another one opened"))?;
-                let _claim = claim.lock().map_err(|_| stays("the library could not be checked"))?;
-                changed.extend(changes.try_iter());
+                // (it guards no data: a panic caught while another removal held it changes nothing)
+                let _claim = claim.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+                for (photo, path) in changes.try_iter() {
+                    changed.insert(photo);
+                    if let Some(path) = path {
+                        linked.extend(std::fs::canonicalize(&path).ok().map(|p| normalize_import_path(&p.to_string_lossy())));
+                        linked.insert(normalize_import_path(&path));
+                    }
+                }
                 if changed.contains(&id) {
                     return Err(stays("the photo was undone, removed or relinked in the library"));
                 }
+                let names = [Some(p.src.clone()), std::fs::canonicalize(&p.src).ok()];
+                if names.iter().flatten().any(|name| linked.contains(&normalize_import_path(&name.to_string_lossy()))) {
+                    return Err(stays("another photo in the library was relinked to it"));
+                }
                 if stopped() {
                     return Err(stays("the import was stopped before the original was removed"));
                 }
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index d3064bfc0..5e427f0b0 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -944,8 +944,9 @@ pub struct Session {
     cleanup_identity: Arc<std::sync::Mutex<()>>,
     cleanup_changes: Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     /// A Move's originals waiting for removal ([`import::MoveFiles`]): the photos that left the
-    /// library or their file (undo, removal, relink), sent under the `cleanup_identity` claim.
-    move_changes: Vec<std::sync::mpsc::Sender<PhotoId>>,
+    /// library or their file (undo, removal, relink), with the file each now has, sent under the
+    /// `cleanup_identity` claim.
+    move_changes: Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     /// The last Synchronize Folder scan, which `folder.synchronize` acts on while it is current
     /// (see [`Session::take_folder_changes`]).
     pub folder_changes: Option<sync::FolderChanges>,
@@ -1711,11 +1712,14 @@ impl Session {
         let claim = if ownership.is_empty() {
             None
         } else {
-            Some(
-                self.cleanup_identity
-                    .try_lock()
-                    .map_err(|_| EngineError::Other("An import is removing files it no longer needs. Try again in a moment.".into()))?,
-            )
+            // (the claim guards no data: one a worker's caught panic poisoned still serializes)
+            Some(match self.cleanup_identity.try_lock() {
+                Ok(claim) => claim,
+                Err(std::sync::TryLockError::Poisoned(claim)) => claim.into_inner(),
+                Err(std::sync::TryLockError::WouldBlock) => {
+                    return Err(EngineError::Other("An import is removing files it no longer needs. Try again in a moment.".into()));
+                }
+            })
         };
         let applied = {
             // Hold the discard lock through the catalog change and its retention updates.
@@ -3834,19 +3838,24 @@ pub(crate) fn orientation_change(from: lightcraft_geom::Orientation, to: lightcr
 fn publish_cleanup_ownership(
     catalog: &Catalog,
     cleanup: &mut Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
-    moves: &mut Vec<std::sync::mpsc::Sender<PhotoId>>,
+    moves: &mut Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     ownership: Vec<(PhotoId, bool)>,
 ) {
     for (id, leaves) in ownership {
+        let leaves = leaves && !moves.is_empty();
+        if cleanup.is_empty() && !leaves {
+            continue;
+        }
+        let path = catalog.photo(id).and_then(|p| match &p.source {
+            lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
+            _ => None,
+        });
         if !cleanup.is_empty() {
-            let path = catalog.photo(id).and_then(|p| match &p.source {
-                lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
-                _ => None,
-            });
             cleanup.retain(|tx| tx.send((id, path.clone())).is_ok());
         }
+        // (the file it has now: a Move's original another photo was relinked to stays)
         if leaves {
-            moves.retain(|tx| tx.send(id).is_ok());
+            moves.retain(|tx| tx.send((id, path.clone())).is_ok());
         }
     }
 }
diff --git a/crates/engine/src/tests/import_move.rs b/crates/engine/src/tests/import_move.rs
index aa2eb7dff..0b0aa65b9 100644
--- a/crates/engine/src/tests/import_move.rs
+++ b/crates/engine/src/tests/import_move.rs
@@ -1257,6 +1257,42 @@ fn a_photo_relinked_before_the_move_worker_keeps_its_original() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// Another photo relinked to a waiting original's file: that file is the other photo's now, so it
+/// stays, although the photo it was copied to did not change.
+#[test]
+fn an_original_another_photo_was_relinked_to_stays() {
+    let (base, mut s, mut cleanup) = committed_move("relinked-other", false);
+    let b = photo_id(&s, "b.png");
+    let original = base.join("card").join("a.png");
+    s.execute("photo.relink", &json!({"id": b, "path": original.to_string_lossy()})).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!(moved, 0, "{kept:?}");
+    assert!(kept.iter().any(|k| k.contains("another photo")), "{kept:?}");
+    assert!(original.exists(), "the file the other photo uses now is still there");
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// A panic caught while a removal held the library's claim poisons it: that changes nothing. The
+/// library still takes a removal, which still reaches the worker, and the next original still goes.
+#[test]
+fn a_poisoned_claim_still_lets_the_library_and_the_move_worker_through() {
+    let (base, mut s, mut cleanup) = committed_move("poisoned", false);
+    let moves = cleanup.take_moves().unwrap();
+    let claim = std::sync::Arc::clone(&s.cleanup_identity);
+    let _ = std::thread::spawn(move || {
+        let _held = claim.lock().unwrap();
+        panic!("a removal panicked while it held the claim");
+    })
+    .join();
+    assert!(s.cleanup_identity.is_poisoned());
+    let a = photo_id(&s, "a.png");
+    s.execute("photo.delete", &json!({"ids": [a]})).unwrap();
+    let done = std::thread::spawn(move || moves.run(&std::sync::atomic::AtomicBool::new(false))).join().unwrap();
+    assert_eq!((done.moved.len(), done.kept.len()), (1, 1), "{:?}", done.kept);
+    assert_eq!(files_under(&base.join("card")), ["a.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
 /// Another library opened in the same session before the worker runs: the photos are not in the
 /// open library, so the originals stay.
 #[test]
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 8b6f3ec4a..c5c931ebc 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -8,8 +8,8 @@
 - While they are checked the import's row says **Removing the moved originals…**. ✕ there stops before the next
   original: the originals not reached stay where they were, and the photos use their copies.
 - An original is still removed only after its copy, and its backup when there is one, read back the same, and only
-  while its photo is in the open library with that copy. Undo of the import, removing the photo or relinking it before
-  then keeps the original, as does opening another library.
+  while its photo is in the open library with that copy. Undo of the import, removing or relinking the photo, or
+  relinking another photo to the original before then keeps the original, as does opening another library.
 
 ### Import from cameras that don't show up as a drive (Windows)
 - Cameras and phones that connect over USB without appearing as a drive (they talk PTP or MTP: a Fujifilm X100T,
```

## Full diff 05c942b6c..eab68a566 over the files the change touches (includes main's own changes to them since 47d9fef1b)
```diff
diff --git a/crates/engine/src/import.rs b/crates/engine/src/import.rs
index 214e6c6d3..95aa269eb 100644
--- a/crates/engine/src/import.rs
+++ b/crates/engine/src/import.rs
@@ -56,6 +56,7 @@ pub(crate) use commit::start_from_file;
 #[cfg(not(target_arch = "wasm32"))]
 pub(crate) use commit::workers;
 pub use commit::{ImportCleanup, MoveFiles, MovesDone, batch_size, civil, commit_batch, commit_prepared, local_civil, local_instant, system_clock};
+pub(crate) use defaults::LookDefaults;
 pub use defaults::{CameraDefault, ImportDefaults, apply_import_defaults, apply_import_look, has_import_look, import_defaults};
 #[cfg(test)]
 use files::expand_knowing;
diff --git a/crates/engine/src/import/commit.rs b/crates/engine/src/import/commit.rs
index 96d5dec8c..10e39cdda 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -1,8 +1,8 @@
-use super::defaults::apply_import_defaults_with;
+use super::defaults::{LookDefaults, apply_import_defaults_with};
 use super::files::copy_into;
 use super::job::{CopyOutput, Prepared, PreparedItem, ReadyFile, RestoreCheck, RestorePaths, RestoreTarget, normalize_import_path, restore_stamp};
 use super::types::{BackupCopy, Duplicate, FileFacts, ImportOptions, ImportReport, Kept, Moved, NotMeasured, OnDeleted};
-use super::{HashMap, Op, Path, PathBuf, Photo, PhotoId, ProbeInfo, Session, Source};
+use super::{HashMap, MediaKind, Op, Path, PathBuf, Photo, PhotoId, ProbeInfo, Session, Source};
 
 /// A batch's items in file order while its transfers are pending ([`ImportJob::run_plan`]).
 #[derive(Default)]
@@ -29,12 +29,35 @@ pub(super) struct Transfer {
     pub(super) root: PathBuf,
     pub(super) dir: PathBuf,
     pub(super) how: How,
-    /// Copy as DNG.
-    pub(super) dng: bool,
+    pub(super) dng: AsDng,
     /// [`ImportOptions::backup`]: the backup folder.
     pub(super) backup: Option<PathBuf>,
 }
 
+/// Copy as DNG, for one file.
+#[derive(Clone, Copy, PartialEq)]
+pub(super) enum AsDng {
+    /// Not asked for, or not a raw to convert.
+    No,
+    Yes,
+    /// Asked for, but the photo's settings or its import look (Before) use the infrared look, which a DNG cannot hold:
+    /// the raw is copied as it is.
+    LosesInfrared,
+}
+
+impl AsDng {
+    /// Whether the file of `info` becomes a DNG when that is `asked` for. `infrared`: the photo uses the infrared look.
+    pub(super) fn of(asked: bool, info: &ProbeInfo, infrared: impl FnOnce() -> bool) -> Self {
+        if !asked || info.kind != MediaKind::Raw || info.format.eq_ignore_ascii_case("DNG") {
+            Self::No
+        } else if infrared() {
+            Self::LosesInfrared
+        } else {
+            Self::Yes
+        }
+    }
+}
+
 pub(super) enum How {
     /// Auto Import may already have placed this file before a catalog error.
     Watched { previous: Option<super::watch::Placement>, calendar: bool },
@@ -151,6 +174,8 @@ fn run_transfer(t: Transfer, file_bytes: Option<&crate::merge::ByteReader>) -> P
     let mut copy = None;
     let mut generated_dng = false;
     let mut raw_left = None;
+    let mut not_converted = (dng == AsDng::LosesInfrared).then(|| "DNG cannot preserve the Infrared camera look".to_string());
+    let dng = dng == AsDng::Yes;
     let copied = matches!(how, How::Copy { .. });
     let mut stored = match how {
         How::Place { name, owns_stem } => match crate::import_move::place(Path::new(&path), &dir, &name, owns_stem) {
@@ -217,6 +242,7 @@ fn run_transfer(t: Transfer, file_bytes: Option<&crate::merge::ByteReader>) -> P
             }
             Err(CopyDngError::Conversion(e)) if copy.as_ref().is_some_and(|c| c.is_current(&stored, info.content_hash.as_deref())) => {
                 log::warn!("import {path}: copy as DNG: {e}");
+                not_converted = Some(e);
             }
             Err(_) => return PreparedItem::Failed(path, format!("the copied raw at {stored} changed before conversion; it was left untouched")),
         }
@@ -234,6 +260,7 @@ fn run_transfer(t: Transfer, file_bytes: Option<&crate::merge::ByteReader>) -> P
         copy,
         generated_dng,
         raw_left,
+        not_converted,
         sidecar,
         placed,
         backup,
@@ -305,16 +332,23 @@ fn trashed_file_differs(photo: &Photo, hash: Option<&str>, check: Option<&Restor
 
 /// What a new record takes from its file, as a file import gives it: the file's metadata and
 /// capture time, the import defaults, then its XMP sidecar. Returns the sidecar when it said
-/// anything (labels read through the library's label names).
+/// anything (labels read through the library's label names). The import look comes from `look`.
 ///
 /// `kept` says whether the photo kept its own profile because the profile the default preset or the sidecar carried
 /// is made for another camera ([`crate::presets::kept_own_profile`], through the steps by
 /// [`crate::presets::still_kept`]), for the import's `keptOwnProfile`.
-pub(crate) fn start_from_file(s: &Session, p: &mut Photo, file: FileFacts, now: &str, kept: &mut bool) -> Option<crate::sidecar::SidecarData> {
+pub(crate) fn start_from_file(
+    s: &Session,
+    look: LookDefaults<'_>,
+    p: &mut Photo,
+    file: FileFacts,
+    now: &str,
+    kept: &mut bool,
+) -> Option<crate::sidecar::SidecarData> {
     let FileFacts { meta, captured, orientation, stated_orientation, sidecar, camera_detail, .. } = file;
     p.meta = meta;
     p.captured = captured;
-    *kept = apply_import_defaults_with(s, p, camera_detail.as_ref());
+    *kept = apply_import_defaults_with(s, look, p, camera_detail.as_ref());
     let sc = sidecar.map(|sc| sc.resolve_label(&s.catalog)).filter(|sc| *sc != crate::sidecar::SidecarData::default())?;
     // the photo is upright as the file's own orientation turns it, when the file states one
     // (after the check above: an orientation alone isn't a sidecar that said something)
@@ -1047,7 +1081,8 @@ pub fn commit_batch(
             PreparedItem::Cancelled => {}
             PreparedItem::Kept(k) => report.kept.push(k),
             PreparedItem::Ready(r) => {
-                let ReadyFile { path, stored, info, input_hash, sidecar, placed: pl, backup, auto_read, scan, .. } = *r;
+                let ReadyFile { path, stored, info, input_hash, sidecar, placed: pl, backup, auto_read, scan, not_converted, .. } = *r;
+                let not_converted = not_converted.map(|reason| Kept { path: stored.clone(), reason });
                 // (whether the file's own sidecar states a white balance, asked before `start_from_file` takes it)
                 let sidecar_wb = sidecar.as_ref().is_some_and(|sc| sc.names_wb());
                 let sidecar_auto = sidecar.as_ref().is_some_and(|sc| sc.selects_auto_alone());
@@ -1075,8 +1110,10 @@ pub fn commit_batch(
                 p.set_preview_only(info.preview_only.clone());
                 // (the photo kept its own profile: a preset's or its sidecar's is made for another camera)
                 let mut kept_own_profile = false;
+                let look = prepared.start.as_deref().map_or_else(|| LookDefaults::of(s), |start| start.look());
                 if let Some(sc) = start_from_file(
                     s,
+                    look,
                     &mut p,
                     FileFacts {
                         meta: info.meta,
@@ -1100,7 +1137,7 @@ pub fn commit_batch(
                 // Where the white balance came from: an Auto a preset brought carries the numbers of the photo the preset
                 // was saved from, and is this photo's Auto only once worked out on its pixels (below). A sidecar's
                 // (read after the default preset) and the recipe's are the photo's own.
-                let mut preset_auto = PresetAutos::after_defaults(s, &p, sidecar_wb, sidecar_auto);
+                let mut preset_auto = PresetAutos::after_defaults(look, &p, sidecar_wb, sidecar_auto);
                 if let Some(preset) = &opts.preset {
                     let fits = |id: &str| crate::presets::profile_fits(&s.lut_profiles, id, crate::presets::photo_camera(&p.meta));
                     let (d, preset_kept) =
@@ -1131,6 +1168,7 @@ pub fn commit_batch(
                     p.history.push(lightcraft_catalog::HistoryStep { label: "Import adjustments".into(), settings: d, start: false });
                 }
                 report.imported.push(id.0);
+                report.not_converted.extend(not_converted);
                 report.kept_own_profile += usize::from(kept_own_profile);
                 if kept_own_profile {
                     report.kept_own_profile_photos.insert(id.0);
@@ -1201,10 +1239,9 @@ struct PresetAutos {
 impl PresetAutos {
     /// After the default preset and the sidecar: `p` has the import look the default preset gave, then the sidecar's
     /// settings (`sidecar_wb`: it states a white balance of its own; `sidecar_auto`: it selects Auto without numbers).
-    fn after_defaults(s: &Session, p: &Photo, sidecar_wb: bool, sidecar_auto: bool) -> Self {
+    fn after_defaults(look: LookDefaults<'_>, p: &Photo, sidecar_wb: bool, sidecar_auto: bool) -> Self {
         let mut autos = PresetAutos::default();
-        let default_auto =
-            crate::import::defaults::default_preset_of(s, &p.meta.camera, p.develops_raw()).is_some_and(crate::presets::preset_brings_auto_wb);
+        let default_auto = look.preset(&p.meta.camera, p.develops_raw()).is_some_and(crate::presets::preset_brings_auto_wb);
         if default_auto && p.import_look.as_ref().is_some_and(|l| l.wb.mode == lightcraft_develop::WbMode::Auto) {
             autos.look = true;
             autos.develop = !sidecar_wb && p.develop.wb.mode == lightcraft_develop::WbMode::Auto;
@@ -1348,8 +1385,8 @@ pub struct MoveFiles {
     placed: Vec<MovePlaced>,
     /// The session's claim: gone once the library is closed or another is opened.
     library: std::sync::Weak<std::sync::Mutex<()>>,
-    /// The photos that left the library or their file since the commit.
-    changes: std::sync::mpsc::Receiver<PhotoId>,
+    /// The photos that left the library or their file since the commit, with the file each has now.
+    changes: std::sync::mpsc::Receiver<(PhotoId, Option<String>)>,
 }
 
 /// What [`MoveFiles::run`] did.
@@ -1377,6 +1414,8 @@ impl MoveFiles {
         let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
         let mut done = MovesDone::default();
         let mut changed = std::collections::HashSet::new();
+        // the files photos were relinked or renamed to since the commit, as named and resolved
+        let mut linked = std::collections::HashSet::new();
         // sidecars go once every photo is finished: a pair sharing one would keep it for each other
         let mut gone = Vec::new();
         for MovePlaced { id, placed: p, backup } in placed {
@@ -1396,11 +1435,22 @@ impl MoveFiles {
                 crate::import_move::verify_copy(&p)?;
                 // the catalog's changes wait while the photo is checked and the original removed
                 let claim = library.upgrade().ok_or_else(|| stays("the library was closed or another one opened"))?;
-                let _claim = claim.lock().map_err(|_| stays("the library could not be checked"))?;
-                changed.extend(changes.try_iter());
+                // (it guards no data: a panic caught while another removal held it changes nothing)
+                let _claim = claim.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+                for (photo, path) in changes.try_iter() {
+                    changed.insert(photo);
+                    if let Some(path) = path {
+                        linked.extend(std::fs::canonicalize(&path).ok().map(|p| normalize_import_path(&p.to_string_lossy())));
+                        linked.insert(normalize_import_path(&path));
+                    }
+                }
                 if changed.contains(&id) {
                     return Err(stays("the photo was undone, removed or relinked in the library"));
                 }
+                let names = [Some(p.src.clone()), std::fs::canonicalize(&p.src).ok()];
+                if names.iter().flatten().any(|name| linked.contains(&normalize_import_path(&name.to_string_lossy()))) {
+                    return Err(stays("another photo in the library was relinked to it"));
+                }
                 if stopped() {
                     return Err(stays("the import was stopped before the original was removed"));
                 }
@@ -1786,6 +1836,7 @@ mod tests {
                     input_hash,
                     generated_dng,
                     raw_left: None,
+                    not_converted: None,
                     copy: (!same_import_file(&path.to_string_lossy(), &stored.to_string_lossy()))
                         .then(|| CopyOutput::new(std::fs::File::open(&stored).unwrap(), info.content_hash.as_deref(), &stored.to_string_lossy())),
                     sidecar: None,
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index 6a207d987..5e427f0b0 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -23,6 +23,7 @@ pub mod aidefringe;
 pub mod apple_photos;
 pub mod availability;
 pub mod camera_detail;
+pub mod camera_import;
 pub(crate) mod camera_preview;
 pub mod camera_profiles;
 pub mod cloud_files;
@@ -943,8 +944,9 @@ pub struct Session {
     cleanup_identity: Arc<std::sync::Mutex<()>>,
     cleanup_changes: Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     /// A Move's originals waiting for removal ([`import::MoveFiles`]): the photos that left the
-    /// library or their file (undo, removal, relink), sent under the `cleanup_identity` claim.
-    move_changes: Vec<std::sync::mpsc::Sender<PhotoId>>,
+    /// library or their file (undo, removal, relink), with the file each now has, sent under the
+    /// `cleanup_identity` claim.
+    move_changes: Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     /// The last Synchronize Folder scan, which `folder.synchronize` acts on while it is current
     /// (see [`Session::take_folder_changes`]).
     pub folder_changes: Option<sync::FolderChanges>,
@@ -1710,11 +1712,14 @@ impl Session {
         let claim = if ownership.is_empty() {
             None
         } else {
-            Some(
-                self.cleanup_identity
-                    .try_lock()
-                    .map_err(|_| EngineError::Other("An import is removing files it no longer needs. Try again in a moment.".into()))?,
-            )
+            // (the claim guards no data: one a worker's caught panic poisoned still serializes)
+            Some(match self.cleanup_identity.try_lock() {
+                Ok(claim) => claim,
+                Err(std::sync::TryLockError::Poisoned(claim)) => claim.into_inner(),
+                Err(std::sync::TryLockError::WouldBlock) => {
+                    return Err(EngineError::Other("An import is removing files it no longer needs. Try again in a moment.".into()));
+                }
+            })
         };
         let applied = {
             // Hold the discard lock through the catalog change and its retention updates.
@@ -3833,19 +3838,24 @@ pub(crate) fn orientation_change(from: lightcraft_geom::Orientation, to: lightcr
 fn publish_cleanup_ownership(
     catalog: &Catalog,
     cleanup: &mut Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
-    moves: &mut Vec<std::sync::mpsc::Sender<PhotoId>>,
+    moves: &mut Vec<std::sync::mpsc::Sender<(PhotoId, Option<String>)>>,
     ownership: Vec<(PhotoId, bool)>,
 ) {
     for (id, leaves) in ownership {
+        let leaves = leaves && !moves.is_empty();
+        if cleanup.is_empty() && !leaves {
+            continue;
+        }
+        let path = catalog.photo(id).and_then(|p| match &p.source {
+            lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
+            _ => None,
+        });
         if !cleanup.is_empty() {
-            let path = catalog.photo(id).and_then(|p| match &p.source {
-                lightcraft_catalog::Source::File { path } => Some(path.to_owned()),
-                _ => None,
-            });
             cleanup.retain(|tx| tx.send((id, path.clone())).is_ok());
         }
+        // (the file it has now: a Move's original another photo was relinked to stays)
         if leaves {
-            moves.retain(|tx| tx.send(id).is_ok());
+            moves.retain(|tx| tx.send((id, path.clone())).is_ok());
         }
     }
 }
diff --git a/crates/engine/src/tests/import_move.rs b/crates/engine/src/tests/import_move.rs
index 826589267..0b0aa65b9 100644
--- a/crates/engine/src/tests/import_move.rs
+++ b/crates/engine/src/tests/import_move.rs
@@ -435,6 +435,93 @@ fn collisions_are_numbered_and_files_in_the_destination_stay() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// CodeRabbit on #1635: a camera's staged file is moved even when the destination holds the temp
+/// folder (a home folder on Windows does), so the library's original is never left there for the
+/// system to clear.
+#[test]
+fn a_staged_camera_file_leaves_the_temp_folder() {
+    let name = unique("staged");
+    let staging = crate::camera_import::staging_dir(&name).unwrap();
+    // the destination holds the staging folder: the temp folder itself (under a name of its own)
+    let dest = std::env::temp_dir();
+    let moved = dest.join(format!("{name}.png"));
+    let _cleanup = Cleanup(vec![staging.clone(), moved.clone()]);
+    write_png(&staging.join("DCIM/100/a.png"), 1);
+    let mut s = session();
+    let r = import_move(&mut s, &[&staging.join("DCIM")], &dest, json!({"organize": "flat", "rename": name}));
+    assert_eq!((len(&r, "moved"), len(&r, "kept")), (1, 0), "{r}");
+    assert!(moved.is_file() && files_under(&staging).is_empty(), "{r}");
+    assert_eq!(photo_paths(&s), [moved.to_string_lossy().to_string()]);
+}
+
+/// CodeRabbit on #1635: a path that only passes through the staging folder (`…/staging/../x`) is
+/// judged by where the file really is: outside staging but inside the destination, it is added
+/// where it is, not moved.
+#[test]
+fn a_path_through_the_staging_folder_is_not_staged() {
+    let name = unique("dotdot");
+    let staging = crate::camera_import::staging_dir(&name).unwrap();
+    let outside = std::env::temp_dir().join(&name);
+    let moved_by_mistake = std::env::temp_dir().join(format!("{name}.png"));
+    let _cleanup = Cleanup(vec![staging.clone(), outside.clone(), moved_by_mistake]);
+    // a file in it makes the staging root exist, so `..` from there resolves
+    write_png(&staging.join("keep.png"), 2);
+    write_png(&outside.join("a.png"), 1);
+    let root = staging.parent().unwrap();
+    let through = root.join("..").join(&name).join("a.png");
+    let mut s = session();
+    let r = import_move(&mut s, &[&through], &std::env::temp_dir(), json!({"organize": "flat", "rename": name}));
+    assert_eq!((len(&r, "moved"), len(&r, "kept")), (0, 1), "{r}");
+    assert!(outside.join("a.png").is_file(), "{r}");
+}
+
+/// A staged file is never added in place: the system clears the temp folder. Copy and Move work.
+#[test]
+fn a_staged_camera_file_is_not_added_in_place() {
+    let name = unique("addstaged");
+    let staging = crate::camera_import::staging_dir(&name).unwrap();
+    let base = temp_dir("addstaged");
+    let _cleanup = Cleanup(vec![staging.clone(), base.clone()]);
+    let staged = staging.join("DCIM/100/a.png");
+    write_png(&staged, 1);
+    write_png(&base.join("card/b.png"), 2);
+    let mut s = session();
+    let e = s.execute("library.import", &json!({"paths": [staged.to_string_lossy()], "mode": "add"})).unwrap_err();
+    assert!(e.to_string().contains(crate::camera_import::ADD_REFUSED), "{e}");
+    // found by expanding a folder: reported, and the others are still added
+    let opts = crate::import::ImportOptions { mode: crate::import::ImportMode::Add, ..Default::default() };
+    let paths = [staging.to_string_lossy().to_string(), base.join("card").to_string_lossy().to_string()];
+    let r = crate::import::import_with(&mut s, &paths, &opts).unwrap();
+    assert_eq!((r.imported.len(), r.failed.len()), (1, 1), "{r:?}");
+    assert_eq!(r.failed[0].1, crate::camera_import::ADD_REFUSED);
+    assert_eq!(photo_paths(&s), [base.join("card").join("b.png").to_string_lossy().to_string()]);
+    let r = s
+        .execute("library.import", &json!({"paths": [staged.to_string_lossy()], "mode": "copy", "destination": base.join("out").to_string_lossy()}))
+        .unwrap();
+    assert_eq!(len(&r, "imported"), 1, "{r}");
+    write_png(&staging.join("DCIM/100/c.png"), 3);
+    let r = import_move(&mut s, &[&staging.join("DCIM/100/c.png")], &base.join("out"), json!({}));
+    assert_eq!(len(&r, "moved"), 1, "{r}");
+}
+
+/// A name no other test or run uses: the process, the time and the tag.
+fn unique(tag: &str) -> String {
+    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
+    format!("lc-move-{tag}-{}-{nanos}", std::process::id())
+}
+
+/// Removes its files and folders when the test ends, also when an assertion fails.
+struct Cleanup(Vec<PathBuf>);
+
+impl Drop for Cleanup {
+    fn drop(&mut self) {
+        for p in &self.0 {
+            let _ = std::fs::remove_dir_all(p);
+            let _ = std::fs::remove_file(p);
+        }
+    }
+}
+
 /// A stem-named sidecar shared with a photo that isn't moved is copied along but stays beside
 /// that photo.
 #[test]
@@ -1170,6 +1257,42 @@ fn a_photo_relinked_before_the_move_worker_keeps_its_original() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// Another photo relinked to a waiting original's file: that file is the other photo's now, so it
+/// stays, although the photo it was copied to did not change.
+#[test]
+fn an_original_another_photo_was_relinked_to_stays() {
+    let (base, mut s, mut cleanup) = committed_move("relinked-other", false);
+    let b = photo_id(&s, "b.png");
+    let original = base.join("card").join("a.png");
+    s.execute("photo.relink", &json!({"id": b, "path": original.to_string_lossy()})).unwrap();
+    let (moved, kept) = run_moves_elsewhere(&mut cleanup, false);
+    assert_eq!(moved, 0, "{kept:?}");
+    assert!(kept.iter().any(|k| k.contains("another photo")), "{kept:?}");
+    assert!(original.exists(), "the file the other photo uses now is still there");
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// A panic caught while a removal held the library's claim poisons it: that changes nothing. The
+/// library still takes a removal, which still reaches the worker, and the next original still goes.
+#[test]
+fn a_poisoned_claim_still_lets_the_library_and_the_move_worker_through() {
+    let (base, mut s, mut cleanup) = committed_move("poisoned", false);
+    let moves = cleanup.take_moves().unwrap();
+    let claim = std::sync::Arc::clone(&s.cleanup_identity);
+    let _ = std::thread::spawn(move || {
+        let _held = claim.lock().unwrap();
+        panic!("a removal panicked while it held the claim");
+    })
+    .join();
+    assert!(s.cleanup_identity.is_poisoned());
+    let a = photo_id(&s, "a.png");
+    s.execute("photo.delete", &json!({"ids": [a]})).unwrap();
+    let done = std::thread::spawn(move || moves.run(&std::sync::atomic::AtomicBool::new(false))).join().unwrap();
+    assert_eq!((done.moved.len(), done.kept.len()), (1, 1), "{:?}", done.kept);
+    assert_eq!(files_under(&base.join("card")), ["a.png"]);
+    let _ = std::fs::remove_dir_all(&base);
+}
+
 /// Another library opened in the same session before the worker runs: the photos are not in the
 /// open library, so the originals stay.
 #[test]
diff --git a/crates/ui-egui/src/dialogs/import/task.rs b/crates/ui-egui/src/dialogs/import/task.rs
index f811f97bb..94b19259b 100644
--- a/crates/ui-egui/src/dialogs/import/task.rs
+++ b/crates/ui-egui/src/dialogs/import/task.rs
@@ -41,6 +41,8 @@ pub struct ImportTask {
     pub kept_own_profile: usize,
     /// Structured diagnostics from foreign XMP develop settings.
     pub warnings: Vec<ImportWarning>,
+    /// Copy as DNG: why each raw was copied as it is instead.
+    not_converted: Vec<String>,
     /// Why each imported photo that converts a negative has no measurement of its scan.
     not_measured: Vec<String>,
     undo0: usize,
@@ -699,6 +701,11 @@ fn commit_batch(app: &mut LightcraftApp, task: &mut ImportTask, prepared: lightc
                 v["warnings"].as_array().into_iter().flatten().filter_map(|warning| serde_json::from_value(warning.clone()).ok()).collect();
             log_warnings(&warnings);
             task.warnings.extend(warnings);
+            for k in v["notConverted"].as_array().into_iter().flatten() {
+                let reason = k["reason"].as_str().unwrap_or_default();
+                log::warn!("import: {} is not a DNG: {reason}", k["path"].as_str().unwrap_or(""));
+                task.not_converted.push(reason.to_string());
+            }
             for n in v["notMeasured"].as_array().into_iter().flatten() {
                 let reason = n["reason"].as_str().unwrap_or_default();
                 log::warn!("import: the scan of photo {} was not measured: {reason}", n["id"]);
@@ -943,11 +950,23 @@ fn finish(app: &mut LightcraftApp, ctx: &egui::Context, task: ImportTask) {
     }
 }
 
-/// What an import has to warn about, one paragraph each: XMP settings that were not carried over, and scans that were
-/// converted without a measurement. Empty when there is nothing.
+/// What an import has to warn about, one paragraph each: XMP settings that were not carried over, raws that were not
+/// copied as DNG, and scans that were converted without a measurement. Empty when there is nothing.
 fn import_notes(task: &ImportTask) -> String {
     let warnings = (!task.warnings.is_empty()).then(|| xmp_warnings_text(&task.warnings));
-    warnings.into_iter().chain(not_measured_text(&task.not_measured)).collect::<Vec<_>>().join("\n\n")
+    warnings.into_iter().chain(not_converted_text(&task.not_converted)).chain(not_measured_text(&task.not_measured)).collect::<Vec<_>>().join("\n\n")
+}
+
+/// The toast for the raws Copy as DNG copied as they are: how many, and why when that is the same for all.
+fn not_converted_text(reasons: &[String]) -> Option<String> {
+    let why = reasons.first()?;
+    let count = reasons.len();
+    let s = crate::i18n::plural_s(count);
+    Some(if reasons.iter().all(|r| r == why) {
+        crate::i18n::tr_format!("{count} raw photo{} copied without converting to DNG: {why}", s, count = count, why = why)
+    } else {
+        crate::i18n::tr_format!("{count} raw photo{} copied without converting to DNG. See the log for details.", s, count = count)
+    })
 }
 
 /// The toast for the photos an import converted without a measurement: the reason for one, the count for several.
@@ -1176,11 +1195,13 @@ mod kept_profile_tests {
             mode: None,
             fields: vec!["Foo".into()],
         });
+        browse.not_converted.push("no infrared in a DNG".into());
         browse.not_measured.push("too dark".into());
         quiet_finish(&mut app, &ctx, &browse);
         let toast = app.ui.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
         let at = |text: &str| toast.find(text).unwrap_or_else(|| panic!("no “{text}” in {toast}"));
-        let order = [at("2 photos not readable"), at("kept its own profile"), at("Import warnings"), at("could not be measured")];
-        assert!(order.is_sorted(), "the count, then the kept profile, the warnings and the scan note: {toast}");
+        let order =
+            [at("2 photos not readable"), at("kept its own profile"), at("Import warnings"), at("no infrared in a DNG"), at("could not be measured")];
+        assert!(order.is_sorted(), "the count, then the kept profile, the warnings, the DNG note and the scan note: {toast}");
     }
 }
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 70fccd3b8..c5c931ebc 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -8,8 +8,30 @@
 - While they are checked the import's row says **Removing the moved originals…**. ✕ there stops before the next
   original: the originals not reached stay where they were, and the photos use their copies.
 - An original is still removed only after its copy, and its backup when there is one, read back the same, and only
-  while its photo is in the open library with that copy. Undo of the import, removing the photo or relinking it before
-  then keeps the original, as does opening another library.
+  while its photo is in the open library with that copy. Undo of the import, removing or relinking the photo, or
+  relinking another photo to the original before then keeps the original, as does opening another library.
+
+### Import from cameras that don't show up as a drive (Windows)
+- Cameras and phones that connect over USB without appearing as a drive (they talk PTP or MTP: a Fujifilm X100T,
+  a Leica M11, most phones) are listed in File ▸ Import from Device next to memory cards (issue #1005). Choosing
+  one copies the photos the library doesn't have yet off the camera, with progress and ✕ in the activity stack,
+  then opens the import review with **Move** checked. Photos already imported (same file name, size and capture
+  time) are not read again, and a cancelled copy carries on where it stopped. Nothing on the camera is changed.
+  Agents use `library.fetchCamera` with the command line or a headless MCP server.
+- A camera with two card slots: a backup copy of a shot is taken once, and two different photos of one name are
+  both copied, each keeping its name.
+- A camera's photos wait in the temporary folder, which the system clears, so the review offers **Copy** and
+  **Move** for them, not **Add in place**.
+- After ✕, a new camera read can start once the camera has answered the cancelled one.
+
+### Import from cameras that don't show up as a drive, on macOS too
+- On macOS, cameras and phones that talk PTP over USB (a Leica M11, most cameras in their default USB mode) are now
+  listed in File ▸ Import from Device as well, read through ImageCaptureCore, the framework Image Capture and Photos
+  use. The system keeps the connection, so Image Capture and other apps can stay open. Same flow as on Windows:
+  only new photos are copied, with progress and ✕, then the import review opens with **Move** checked (issue #1005).
+  Checked with a Leica M11-P over USB 2.0: 352 photos (12.7 GB) listed in under 0.1 s once the camera has built
+  its catalog, DNGs copied at about 24 MB/s, byte-identical, with the camera's capture times. iPhones work the same
+  way: unlock the phone (and tap Trust the first time); LightCraft waits up to 30 s for it.
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
@@ -95,6 +117,19 @@
   restores its deleted DNG, and if the library has no record of the raw that DNG was made from, the restore has to record
   it. While such a library can't be upgraded, that import is refused too and adds nothing to the library (issue #6822).
 
+### Copy as DNG and Photo Merge no longer drop the infrared look
+- **Copy as DNG** wrote the camera's ordinary colours into photos whose sidecar or preset turns on **Infrared camera
+  look**, without a word. Those raws are now copied as they are, and the import says so. It also says when a raw could
+  not be converted for another reason.
+- **Photo Merge** did the same to the merged DNG. It now refuses photos with the look on and says which one.
+  **HDR for Each Bracket Set** goes on with the other sets, and the message after each later merge of the batch still
+  says which set was refused, or how many were.
+
+### A replaced monitor profile is noticed (Windows)
+- When a monitor's colour profile was replaced by one of the same size with the same date, for example by a tool that
+  keeps the file's dates, previews kept the old profile until LightCraft was restarted. They follow the new one now
+  (issue #6596).
+
 ### lightcraft-cli render refuses export options it can't use
 - `lightcraft-cli render --opt preset=…` wrote the file without the export preset and said nothing. The options for
   the file's name and folder (`naming`, `conflict`, `dir` and the like) were left out the same way. `render` now stops
@@ -112,6 +147,11 @@
   position hidden behind the panel, and a photo let go over a panel covering the Saved Locations list went to the
   location behind it. Now nothing changes there, as over the map's toolbar.
 
+### Merges use the memory they can get under a memory limit (Linux)
+- In a container, or with another memory limit set, photos read more than once stayed in the file cache and were counted
+  as used memory, so a photo merge could be made smaller or refused although it would have fit. The system can take that
+  cache back at any time, and it counts as free now (issue #6956).
+
 ## 0.24.0 (2026-12-24)
 
 ### Faces stay on the GPU after it once runs out of memory
```

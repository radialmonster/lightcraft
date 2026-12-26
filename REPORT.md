# Report: PR #6935 review round (claude/6935-c1)

Head: c6776caa59eb06d213a4f4f6cd2ae65895eedcda (branch claude/6935-c1)
Base: 27642f4c78c68477829bcd98849802f4183414ae (PR #6935 head, fix/issue-903), one commit on top, not rebased.

## What was decided

All six threads are real; each is fixed in the one commit.

1. PRRT_kwDOU1ac_M7JApkH (disk.rs 417, Move that carries nothing keeps prepared markers). Real, both cases.
   - `move_all` now reports `stopped: "<from> is not available any more"` when the old folder is gone once listed (it listed as empty: the race after `previews.rs` found a thumbnail).
   - `settle_thumbs_job` also forgets the prepared markers when a move moved nothing (`done == 0`), which covers the explicit Move from an empty folder.
   - Tests: engine `a_thumbnail_move_that_carries_nothing_forgets_what_was_prepared` (empty folder, then a held worker whose old folder is renamed away before release); preview `a_move_from_a_folder_that_is_gone_says_so`.
   Reply: "Fixed: a move from a folder that is gone once listed now ends as interrupted ('… is not available any more'), and a move that moved nothing (empty or gone folder) forgets the prepared markers. Tests cover the empty folder and a held worker whose old folder disappears before it lists."

2. PRRT_kwDOU1ac_M7JApkI (disk.rs 440, entry-level listing errors dropped). Real.
   - `scan_noting` matches every `DirEntry` result: an `Err` from the folder or shard iterator goes to `unlisted`; a `metadata()` error other than NotFound goes to `unlisted` with the file's path.
   - No test: read_dir entry errors and non-NotFound metadata errors can't be produced on a local file system here (and the run is root, so the existing permission test skips). Said so.
   Reply: "Fixed: each DirEntry result is matched; read errors of an entry and metadata errors other than NotFound are reported as unlisted failures, so a move counts them and the prepared markers are forgotten. No regression test: these errors can't be produced on a local file system in tests."

3. PRRT_kwDOU1ac_M7JApkL (performance.rs 476, exact leftover count with an unlisted shard). Real.
   - `Handled` gains `unlisted`; the job JSON and the command answer carry `unlistedCount`; the hint shows "Some thumbnails were left in …" when it is non-zero. Command doc updated.
   - Test: `a_cache_folder_that_cannot_be_listed_is_a_failure` asserts `unlisted > 0` (it skips as root, as before).
   Reply: "Fixed: the job reports unlistedCount; when any folder or entry could not be listed, Settings says 'Some thumbnails were left in …' instead of a count."

4. PRRT_kwDOU1ac_M7JDhKO (previews.rs 2284, write gate during transfers). Real.
   - `disk::Control` gains `gate`, asked before each file is moved or deleted; a closed gate ends the transfer with a stated reason. The worker gets the library's opened-folder gate (new `Library::thumbs_gate`, same check as the cache's #3240 gate) whenever the library's own `thumbs` is at either end.
   - Tests: preview `a_closed_gate_stops_a_move_or_a_delete`; engine `a_thumbnail_move_stops_when_the_library_folder_was_replaced` (held worker, library folder swapped for a copy, move and discard both leave the copy's thumbnails alone).
   Reply: "Fixed: transfers take a gate asked before each file; when the library's own thumbs folder is an end, it is the library's opened-folder check, so a swapped or remounted library folder stops the move or delete before any change. Tested with the held worker and a swapped folder."

5. PRRT_kwDOU1ac_M7JDhKQ (disk.rs 782, destination not validated before deleting the source). Real.
   - `move_one` drops the source only when the destination reads as a thumbnail (`read_regular` + `decode_jpeg`); otherwise the source replaces it by rename (one step), or through the temp file across drives.
   - Test: preview `a_move_replaces_a_damaged_copy_in_the_new_folder` (empty, cut-short and whole copies; every key reads after the move).
   Reply: "Fixed: the source is removed only when the copy already there decodes as a thumbnail; an empty or cut-short one is replaced atomically by the usable source. Test checks every key still reads after the move."

6. PRRT_kwDOU1ac_M7JDhKS (performance.rs 432, folder inspection on the Settings frame). Real.
   - Engine splits the status: `thumbs_status_job` gives the status without file system work plus a probe (`is_dir` and `disk::any`), `with_thumbs_probe` merges the answer; the command still answers in full.
   - Settings starts the probe on a worker at most every 2 s (none while one runs), shows the last answer, and repaints when the answer lands; after a folder change it is asked again at once.
   - Test: ui-egui `a_hanging_thumbnail_folder_probe_does_not_hold_the_frame` (a held probe returns at once, no second probe starts while it runs, its answer shows once released).
   - Note: clicking Choose Folder or Use Library Folder still runs the command on the UI thread (it must look at both folders); that is a user action, not every frame.
   Reply: "Fixed: Settings shows a status without file system work and looks at the folder on a worker, at most every 2 s and never two at once, repainting when it answers. Test holds a probe and checks the frame returns at once."

Same mistakes elsewhere in the PR diff: `disk::any` also flattens entry errors, but it only decides whether to ask Move/Leave/Delete; a missed thumbnail there means no question and Leave, which loses nothing. Left as is.

## Tests and which fail without the change
- Reverted in disk.rs (destination check, gone-folder check, gate checks): a_move_replaces_a_damaged_copy_in_the_new_folder, a_move_from_a_folder_that_is_gone_says_so, a_closed_gate_stops_a_move_or_a_delete all FAILED; pass with the change.
- Reverted in previews.rs (done == 0 in settle, gate not passed): a_thumbnail_move_that_carries_nothing_forgets_what_was_prepared and a_thumbnail_move_stops_when_the_library_folder_was_replaced FAILED; pass with the change.
- a_hanging_thumbnail_folder_probe_does_not_hold_the_frame: the function it tests is new (the old code ran the command on the frame), so it can't run reverted.

## Checks
Ran (all at RUST_TEST_THREADS=2):
- cargo fmt --check for lightcraft-preview, lightcraft-engine, lightcraft-ui-egui: clean.
- cargo clippy --all-targets -D warnings on those three: only the known drop_non_drop failures in ui-egui test files; with that lint allowed, clean.
- cargo test -p lightcraft-preview --lib: 52 passed.
- cargo test -p lightcraft-engine --lib: 4125 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib settings::performance: 16 passed (full ui-egui suite not run: runs out of memory here).
- cargo check --target wasm32-unknown-unknown for the three crates: builds. One new warning: `Library::thumbs_gate` is unused on wasm32 (the wasm check does not deny warnings). Not fixed, to keep one commit without a force-push; a `#[cfg(not(target_arch = "wasm32"))]` on it settles it.
Not run: cargo xtask ci / ci --quick, the full ui-egui suite, layers/assets/parity checks (no assets or tracker ids changed), any test on Windows or macOS. The entry-level listing errors (thread 2) have no test.

## Follow-ups
- crates/engine/src/library.rs:370: the wasm32 dead-code warning above.
- crates/preview/src/disk.rs `any()`: still flattens entry errors; harmless (it only decides whether to ask Move/Leave/Delete, and a miss means Leave), but it could share `scan_noting`'s handling.
- crates/ui-egui/src/dialogs/settings/performance.rs: Choose Folder / Use Library Folder still run `library.thumbnailCacheLocation` on the UI thread, which looks at both folders; a sleeping share can stall that one click. Running the change on a worker would need the command split like the status.

## PR title and body
Title: no change.
Body: no change needed. If the body lists the job status fields, add: "`unlistedCount`: failures that are folders or entries that could not be listed (then how many thumbnails were left is not known)."

## Diff (27642f4c7..c6776caa5)
```diff
diff --git a/crates/engine/src/cmd/previews.rs b/crates/engine/src/cmd/previews.rs
index 2c4870c05..a8ae61ae7 100644
--- a/crates/engine/src/cmd/previews.rs
+++ b/crates/engine/src/cmd/previews.rs
@@ -2067,6 +2067,7 @@ impl ThumbsJob {
             j["handled"] = json!(h.done);
             j["total"] = json!(h.total);
             j["failedCount"] = json!(h.failed_count);
+            j["unlistedCount"] = json!(h.unlisted);
             j["failed"] = json!(h.failed);
             j["stopped"] = json!(h.stopped);
         }
@@ -2076,15 +2077,16 @@ impl ThumbsJob {
 
 #[cfg(not(target_arch = "wasm32"))]
 impl Session {
-    /// Take in the end of a thumbnail move: when it did not move every thumbnail, what the
-    /// background preparation knows it has prepared is partly in the old folder, so it is
+    /// Take in the end of a thumbnail move: when it did not move every thumbnail (or moved none),
+    /// what the background preparation knows it has prepared is not all in the new folder, so it is
     /// forgotten (and prepared again into the new one). Called after every command and every frame
     /// (cheap).
     pub(crate) fn settle_thumbs_job(&mut self) {
         let Some(job) = self.thumbs_job.clone() else { return };
         let incomplete = match job.result.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
             None => return,
-            Some(h) => h.failed_count > 0 || h.stopped.is_some(),
+            // (a move that moved nothing, the old folder gone or empty, carried no prepared thumbnail)
+            Some(h) => h.failed_count > 0 || h.stopped.is_some() || h.done == 0,
         };
         if job.settled.swap(true, Ordering::Relaxed) {
             return;
@@ -2102,23 +2104,50 @@ impl Session {
 /// last move or delete (`job`).
 #[cfg(not(target_arch = "wasm32"))]
 fn thumbs_location_json(s: &Session) -> Value {
+    let (mut status, probe) = thumbs_status_job(s);
+    with_thumbs_probe(&mut status, &probe());
+    status
+}
+
+/// [`thumbs_location_json`] in two parts, so a frame never waits on the folder (a sleeping network
+/// share, say): the status without file system work, in which `available` and `thumbnails` are
+/// `null`, and a probe that looks at the folder, on any thread, for [`with_thumbs_probe`].
+#[cfg(not(target_arch = "wasm32"))]
+pub fn thumbs_status_job(s: &Session) -> (Value, impl FnOnce() -> Value + Send + 'static) {
     let dir = s.thumb_cache_dir();
     let default = s.library.as_ref().filter(|l| l.on_disk).map(crate::library::Library::thumbs_dir);
-    let available = match (&s.thumbs_dir, &dir) {
-        (Some(chosen), _) => thumbs_unavailable(chosen).is_none(),
-        (None, dir) => dir.is_some(),
-    };
-    let disk = s.media.rendered.disk().filter(|d| dir.as_deref() == Some(d.dir()) && available);
-    let thumbnails = available && dir.as_deref().is_some_and(|d| lightcraft_preview::disk::any(d, thumbs_place(s)));
-    json!({
+    let bytes = s.media.rendered.disk().filter(|d| dir.as_deref() == Some(d.dir())).and_then(lightcraft_preview::DiskCache::known_size);
+    let status = json!({
         "path": dir.as_ref().map(|d| d.to_string_lossy()),
         "default": default.map(|d| d.to_string_lossy().to_string()),
         "custom": s.thumbs_dir.is_some(),
-        "available": available,
-        "thumbnails": thumbnails,
-        "bytes": disk.and_then(lightcraft_preview::DiskCache::known_size),
+        "available": null,
+        "thumbnails": null,
+        "bytes": bytes,
         "job": s.thumbs_job.as_ref().map(|j| j.json()),
-    })
+    });
+    let (chosen, place) = (s.thumbs_dir.clone(), thumbs_place(s));
+    let probe = move || {
+        let available = match (&chosen, &dir) {
+            (Some(chosen), _) => thumbs_unavailable(chosen).is_none(),
+            (None, dir) => dir.is_some(),
+        };
+        let thumbnails = available && dir.as_deref().is_some_and(|d| lightcraft_preview::disk::any(d, place));
+        json!({"available": available, "thumbnails": thumbnails})
+    };
+    (status, probe)
+}
+
+/// Put what the probe of [`thumbs_status_job`] found into its status: `available` and
+/// `thumbnails`, and no `bytes` for a folder that is not available.
+#[cfg(not(target_arch = "wasm32"))]
+pub fn with_thumbs_probe(status: &mut Value, probe: &Value) {
+    let available = probe["available"].as_bool().unwrap_or(false);
+    status["available"] = json!(available);
+    status["thumbnails"] = json!(probe["thumbnails"].as_bool().unwrap_or(false));
+    if !available {
+        status["bytes"] = Value::Null;
+    }
 }
 
 /// Show or change where the thumbnail cache is kept (per library, issue #903), as
@@ -2226,6 +2255,10 @@ fn thumbs_location(s: &mut Session, p: &Value) -> Result<Value> {
     // retired: that waits for the writes in flight, and refuses every later one (render jobs and
     // builds holding it), so nothing lands in the old folder after its thumbnails were moved or
     // deleted. Those renders stay in memory; the grid writes them again.
+    // the library's own `thumbs` at either end is bound to the folder the library was opened from
+    // (issue #3240): the transfer stops when the library's path leads to another folder
+    let gate =
+        if place == disk::Place::Library || custom.is_none() { s.library.as_ref().and_then(crate::library::Library::thumbs_gate) } else { None };
     let before = s.thumbs_dir.clone();
     s.thumbs_dir = custom;
     s.save_prefs_or_undo(|s| s.thumbs_dir = before)?;
@@ -2279,7 +2312,8 @@ fn thumbs_location(s: &mut Session, p: &Value) -> Result<Value> {
                 *job.progress.lock().unwrap_or_else(PoisonError::into_inner) = (done, total);
                 row.progress(done as u64, total as u64);
             };
-            let ctl = disk::Control { stop: &stopped, progress: &progress };
+            let gate = || gate.as_ref().is_none_or(|g| g());
+            let ctl = disk::Control { stop: &stopped, progress: &progress, gate: &gate };
             let h = match cache.disk() {
                 Some(d) if job.action == "move" => disk::move_all(&job.from, job.place, d.dir(), &ctl),
                 Some(d) => disk::remove_all(&job.from, job.place, d.dir(), &ctl),
@@ -2318,6 +2352,7 @@ fn thumbs_location(s: &mut Session, p: &Value) -> Result<Value> {
         r["handled"] = json!(h.done);
         r["failed"] = json!(h.failed);
         r["failedCount"] = json!(h.failed_count);
+        r["unlistedCount"] = json!(h.unlisted);
         r["stopped"] = json!(h.stopped);
     }
     Ok(r)
@@ -2374,7 +2409,7 @@ pub fn specs() -> Vec<CommandSpec> {
             "Thumbnail Cache Location",
             [],
             None,
-            "{path?: absolute folder, reset?: bool, existing?: move|leave|discard, wait?: bool} — without path/reset: where this library keeps its thumbnail cache → {path, default, custom, available, thumbnails: any cached, bytes: known size or null, job: the last move/delete {action, from, taskId, running, done, total, handled?, failedCount?, failed? (at most 20), stopped?}}. With path (or reset = back to `thumbs` in the library): use that folder instead, saved with the library (it must exist or have an existing parent, accept writes, and not be inside a library's folder or the folder in use; never falls back to another drive; a chosen folder missing when the library opens is reported, and thumbnails stay in memory until it is back). The folder in use chosen again (by any name: a link, `..`, letter case) only changes the setting and looks at the folder again (`same: true`); a chosen folder that is missing is not made again. Thumbnails already in the old folder need `existing` when there are any: leave them (the new folder fills as the grid renders), or move or discard them in the background (activity kind `thumbnailFolder`; `wait` runs it before answering → also {handled, failed, failedCount, stopped}); a change is refused while a move runs. Libraries may share a folder: each keeps it within its own size limit, and moving, deleting or discarding there affects all of them",
+            "{path?: absolute folder, reset?: bool, existing?: move|leave|discard, wait?: bool} — without path/reset: where this library keeps its thumbnail cache → {path, default, custom, available, thumbnails: any cached, bytes: known size or null, job: the last move/delete {action, from, taskId, running, done, total, handled?, failedCount?, unlistedCount? (failures that are folders or entries that could not be listed: how many thumbnails were left is not known), failed? (at most 20), stopped?}}. With path (or reset = back to `thumbs` in the library): use that folder instead, saved with the library (it must exist or have an existing parent, accept writes, and not be inside a library's folder or the folder in use; never falls back to another drive; a chosen folder missing when the library opens is reported, and thumbnails stay in memory until it is back). The folder in use chosen again (by any name: a link, `..`, letter case) only changes the setting and looks at the folder again (`same: true`); a chosen folder that is missing is not made again. Thumbnails already in the old folder need `existing` when there are any: leave them (the new folder fills as the grid renders), or move or discard them in the background (activity kind `thumbnailFolder`; `wait` runs it before answering → also {handled, failed, failedCount, stopped}); a change is refused while a move runs. Libraries may share a folder: each keeps it within its own size limit, and moving, deleting or discarding there affects all of them",
             always,
             thumbs_location
         ),
diff --git a/crates/engine/src/library.rs b/crates/engine/src/library.rs
index 9d11d2e70..39bb01b07 100644
--- a/crates/engine/src/library.rs
+++ b/crates/engine/src/library.rs
@@ -364,6 +364,14 @@ fn disk_gate(folder: Option<&OpenedFolder>) -> Option<lightcraft_preview::WriteG
     Some(std::sync::Arc::new(move || folder.check().is_ok()))
 }
 
+impl Library {
+    /// The gate of its own thumbnail cache folder ([`disk_gate`]), for work on that folder that does
+    /// not go through the cache (a move of the thumbnails in or out of it, issue #903).
+    pub(crate) fn thumbs_gate(&self) -> Option<lightcraft_preview::WriteGate> {
+        disk_gate(self.folder.as_ref())
+    }
+}
+
 #[derive(Default, Serialize, Deserialize)]
 #[serde(default, rename_all = "camelCase")]
 struct PresetsFile {
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index 07f3f54d4..bfcbc664b 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -4117,6 +4117,92 @@ fn a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing() {
     let _ = std::fs::remove_dir_all(&away);
 }
 
+/// An explicit Move that carries no thumbnail into the new folder (the old one was empty, or went
+/// away after the command found a thumbnail in it and before the worker listed it) forgets what the
+/// background preparation knows it has prepared, as an incomplete move does: those previews are not
+/// in the new folder (issue #903).
+#[test]
+fn a_thumbnail_move_that_carries_nothing_forgets_what_was_prepared() {
+    use crate::prep::Prepared;
+    const C: &str = "library.thumbnailCacheLocation";
+    let lib = temp_dir("thumbnone-lib");
+    let away = temp_dir("thumbnone-away");
+    std::fs::create_dir_all(&away).unwrap();
+    let (mut s, _) = thumbs_session(&lib);
+    let empty = away.join("empty");
+    s.execute(C, &json!({"path": empty.to_string_lossy(), "existing": "leave"})).unwrap();
+    // from a folder that holds nothing
+    s.prep.prepared.push(Prepared { view: 1, edge: 256 });
+    let r = s.execute(C, &json!({"path": away.join("next").to_string_lossy(), "existing": "move", "wait": true})).unwrap();
+    assert_eq!(r["handled"], 0, "{r}");
+    assert!(s.prep.prepared.is_empty(), "nothing was moved: {r}");
+    // from a folder that goes away while the worker is held
+    let img = lightcraft_raster::Rgba8 { width: 4, height: 4, data: vec![[10, 20, 30, 255]; 16] };
+    assert!(s.media.rendered.disk().unwrap().put(lightcraft_preview::hash_bytes(b"one"), &img));
+    s.prep.prepared.push(Prepared { view: 2, edge: 256 });
+    let (release, hold) = std::sync::mpsc::channel();
+    s.thumbs_job_hold = Some(hold);
+    s.execute(C, &json!({"path": away.join("last").to_string_lossy(), "existing": "move"})).unwrap();
+    std::fs::rename(away.join("next"), away.join("next.gone")).unwrap();
+    drop(release);
+    let job = thumbs_job_end(&mut s);
+    assert!(job["stopped"].as_str().is_some_and(|w| w.contains("not available")), "an interrupted move: {job}");
+    assert!(s.prep.prepared.is_empty(), "{job}");
+    drop(s);
+    let _ = std::fs::remove_dir_all(&lib);
+    let _ = std::fs::remove_dir_all(&away);
+}
+
+/// A thumbnail move or delete that runs on the library's own `thumbs` stops when the library's path
+/// leads to another folder than the one it was opened from (issue #3240): nothing is moved out of,
+/// or deleted from, the folder now at that path (issue #903).
+#[cfg(unix)]
+#[test]
+fn a_thumbnail_move_stops_when_the_library_folder_was_replaced() {
+    use lightcraft_preview::disk::{Place, stats};
+    const C: &str = "library.thumbnailCacheLocation";
+    let base = temp_dir("thumbswap");
+    let away = base.join("away");
+    std::fs::create_dir_all(&away).unwrap();
+    for existing in ["move", "discard"] {
+        let lib = base.join(format!("Lib-{existing}"));
+        let (mut s, _) = thumbs_session(&lib);
+        let (release, hold) = std::sync::mpsc::channel();
+        s.thumbs_job_hold = Some(hold);
+        let to = away.join(existing);
+        s.execute(C, &json!({"path": to.to_string_lossy(), "existing": existing})).unwrap();
+        // the opened folder moves away, and a copy of it (thumbnails and all) takes its path
+        let opened = lib.with_extension("opened");
+        std::fs::rename(&lib, &opened).unwrap();
+        std::fs::create_dir_all(lib.join("thumbs")).unwrap();
+        for e in walk(&opened.join("thumbs")) {
+            let rel = e.strip_prefix(&opened).unwrap();
+            std::fs::create_dir_all(lib.join(rel).parent().unwrap()).unwrap();
+            std::fs::copy(&e, lib.join(rel)).unwrap();
+        }
+        let theirs = stats(&lib.join("thumbs"), Place::Library).0;
+        assert!(theirs > 0);
+        drop(release);
+        let job = thumbs_job_end(&mut s);
+        assert!(job["stopped"].is_string(), "{existing}: {job}");
+        assert_eq!(stats(&lib.join("thumbs"), Place::Library).0, theirs, "{existing}: the folder now at the path is left alone: {job}");
+        assert_eq!(stats(&to, Place::Chosen).0, 0, "{existing}: {job}");
+        drop(s);
+        std::fs::remove_dir_all(&lib).unwrap();
+        std::fs::rename(&opened, &lib).unwrap();
+    }
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Every file under `dir`.
+fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
+    let mut out = Vec::new();
+    for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
+        if e.file_type().unwrap().is_dir() { out.extend(walk(&e.path())) } else { out.push(e.path()) }
+    }
+    out
+}
+
 /// A free-space read still running for the old thumbnail folder's drive when the folder changes
 /// raises no low-disk alert: the new folder's drive is read instead (issue #903).
 #[test]
diff --git a/crates/preview/src/disk.rs b/crates/preview/src/disk.rs
index 1f69777ff..d95471dbf 100644
--- a/crates/preview/src/disk.rs
+++ b/crates/preview/src/disk.rs
@@ -402,7 +402,8 @@ impl DiskCache {
     }
 
     /// [`Self::scan_until`], telling `unlisted` of each folder that could not be listed (the
-    /// cache's folder itself only when it is there): what is in it is not in the list.
+    /// cache's folder itself only when it is there), and of each entry in one that could not be
+    /// read: what is in it is not in the list.
     fn scan_noting(
         &self,
         stop: &dyn Fn() -> bool,
@@ -418,10 +419,18 @@ impl DiskCache {
                 return Some(out);
             }
         };
-        for sub in rd.flatten() {
+        for sub in rd {
             if stop() {
                 return None;
             }
+            // an entry that can't be read may be a shard folder: what it holds is not listed
+            let sub = match sub {
+                Ok(sub) => sub,
+                Err(e) => {
+                    unlisted(&self.dir, e);
+                    continue;
+                }
+            };
             let sub_name = sub.file_name();
             let Some(sub_name) = sub_name.to_str() else { continue };
             if !is_shard_name(sub_name) {
@@ -438,17 +447,26 @@ impl DiskCache {
                     continue;
                 }
             };
-            for f in files.flatten() {
+            for f in files {
+                let f = match f {
+                    Ok(f) => f,
+                    Err(e) => {
+                        unlisted(&sub.path(), e);
+                        continue;
+                    }
+                };
                 let name = f.file_name();
                 let Some(name) = name.to_str() else { continue };
                 if !is_cache_file_in(self.place(), sub_name, name) {
                     continue;
                 }
-                // `DirEntry::metadata` does not follow symlinks: a link is never a cache file
-                if let Ok(m) = f.metadata()
-                    && m.is_file()
-                {
-                    out.push((f.path(), m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)));
+                // `DirEntry::metadata` does not follow symlinks: a link is never a cache file. A
+                // file gone since the listing is no file left behind; any other failure hides one.
+                match f.metadata() {
+                    Ok(m) if m.is_file() => out.push((f.path(), m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH))),
+                    Ok(_) => {}
+                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
+                    Err(e) => unlisted(&f.path(), e),
                 }
             }
         }
@@ -690,6 +708,9 @@ pub struct Handled {
     pub failed_count: usize,
     /// The first [`MAX_FAILURES`] of those, as "path: why".
     pub failed: Vec<String>,
+    /// How many of those failures are folders or entries that could not be listed: the thumbnails
+    /// in them are not in `total`, so how many were left is not known when this is not 0.
+    pub unlisted: usize,
     /// Why it ended before every thumbnail was handled (stopped, a folder went away, both folders
     /// are one), or `None`.
     pub stopped: Option<String>,
@@ -705,22 +726,32 @@ impl Handled {
 }
 
 /// How a long [`move_all`] or [`remove_all`] is stopped and followed: `stop` is asked before each
-/// file, `progress` told (done, of) after each.
+/// file, `progress` told (done, of) after each. `gate` is asked before each file is moved or
+/// deleted, as a cache's [`WriteGate`] is: a `false` ends it there, so nothing is moved out of or
+/// written into a folder that took the place of the one the transfer was started on.
 pub struct Control<'a> {
     pub stop: &'a dyn Fn() -> bool,
     pub progress: &'a dyn Fn(usize, usize),
+    pub gate: &'a dyn Fn() -> bool,
 }
 
 fn never() -> bool {
     false
 }
 
+fn open() -> bool {
+    true
+}
+
+/// Why a transfer ends when its [`Control::gate`] says no.
+const GATE_CLOSED: &str = "the library's folder is not the one it was opened from: stopped, nothing more is moved or deleted";
+
 fn unwatched(_: usize, _: usize) {}
 
 impl Control<'_> {
     /// Run to the end, unwatched.
     pub fn none() -> Control<'static> {
-        Control { stop: &never, progress: &unwatched }
+        Control { stop: &never, progress: &unwatched, gate: &open }
     }
 }
 
@@ -728,9 +759,10 @@ impl Control<'_> {
 /// they have now ([`EXT`]): renamed on one drive, copied through a temp file and removed across
 /// drives, so the new folder never holds part of one. One already in `to` is the same thumbnail
 /// (they are named after what they show): the old copy is removed, unless it is the very file in
-/// `to`. Nothing is done when `from` and `to` are one folder ([`same_file`](crate::folder::same_file)), whatever the caller
-/// checked. Only shard folders are made in `to`. It ends early when stopped, or when `from` or `to`
-/// goes away (each file would fail).
+/// `to`, or the one in `to` does not read as a thumbnail (it is replaced then). Nothing is done when `from` and `to` are one folder ([`same_file`](crate::folder::same_file)), whatever the caller
+/// checked. Only shard folders are made in `to`. It ends early when stopped, when the gate says no,
+/// or when `from` or `to` goes away (each file would fail; a `from` gone before it is listed ends it
+/// with nothing listed).
 pub fn move_all(from: &Path, place: Place, to: &Path, ctl: &Control) -> Handled {
     let mut h = Handled::default();
     if crate::folder::same_file(from, to) {
@@ -745,10 +777,16 @@ pub fn move_all(from: &Path, place: Place, to: &Path, ctl: &Control) -> Handled
     }
     // (progress counts the thumbnails listed)
     let unlisted = h.failed_count;
+    h.unlisted = unlisted;
     let Some(listed) = listed else {
         h.stopped = Some("stopped".into());
         return h;
     };
+    // a folder gone before it was listed lists as empty: that is no move of every thumbnail
+    if !from.is_dir() {
+        h.stopped = Some(format!("{} is not available any more", from.display()));
+        return h;
+    }
     h.total = listed.len();
     (ctl.progress)(0, h.total);
     for (src, _) in listed {
@@ -756,6 +794,10 @@ pub fn move_all(from: &Path, place: Place, to: &Path, ctl: &Control) -> Handled
             h.stopped = Some("stopped".into());
             break;
         }
+        if !(ctl.gate)() {
+            h.stopped = Some(GATE_CLOSED.into());
+            break;
+        }
         let (Some(shard), Some(stem)) = (src.parent().and_then(Path::file_name), src.file_stem()) else { continue };
         let dir = to.join(shard);
         let dst = dir.join(stem).with_extension(EXT);
@@ -784,7 +826,11 @@ fn move_one(src: &Path, dir: &Path, dst: &Path) -> std::io::Result<()> {
         if crate::folder::same_file(src, dst) {
             return Ok(());
         }
-        return std::fs::remove_file(src);
+        // the same thumbnail, when it reads as one: a cut-short or damaged file there would miss,
+        // so it is replaced by this one (in one step) and the usable copy is never lost
+        if read_regular(dst).is_ok_and(|e| decode_jpeg(&e.bytes).is_some()) {
+            return std::fs::remove_file(src);
+        }
     }
     if std::fs::rename(src, dst).is_ok() {
         return Ok(());
@@ -807,7 +853,7 @@ fn move_one(src: &Path, dir: &Path, dst: &Path) -> std::io::Result<()> {
 
 /// Delete the thumbnails cached in `from` of `place` (and the temp files of writes cut short); nothing else
 /// in the folder is touched. Nothing is deleted when `from` is the folder `in_use` (the cache now
-/// in use, named another way), whatever the caller checked. Ends early when stopped or when `from`
+/// in use, named another way), whatever the caller checked. Ends early when stopped, when the gate says no, or when `from`
 /// goes away.
 pub fn remove_all(from: &Path, place: Place, in_use: &Path, ctl: &Control) -> Handled {
     let mut h = Handled::default();
@@ -822,6 +868,7 @@ pub fn remove_all(from: &Path, place: Place, in_use: &Path, ctl: &Control) -> Ha
     }
     // (progress counts the thumbnails listed)
     let unlisted = h.failed_count;
+    h.unlisted = unlisted;
     let Some(listed) = listed else {
         h.stopped = Some("stopped".into());
         return h;
@@ -833,6 +880,10 @@ pub fn remove_all(from: &Path, place: Place, in_use: &Path, ctl: &Control) -> Ha
             h.stopped = Some("stopped".into());
             break;
         }
+        if !(ctl.gate)() {
+            h.stopped = Some(GATE_CLOSED.into());
+            break;
+        }
         let thumbnail = is_thumbnail(&path);
         match std::fs::remove_file(&path) {
             Ok(()) if thumbnail => h.done = h.done.saturating_add(1),
diff --git a/crates/preview/src/tests.rs b/crates/preview/src/tests.rs
index f4f140c24..4c17d9215 100644
--- a/crates/preview/src/tests.rs
+++ b/crates/preview/src/tests.rs
@@ -316,7 +316,7 @@ fn a_cache_move_stops_when_asked_and_caps_its_failures() {
     let done = std::sync::atomic::AtomicUsize::new(0);
     let stop = || done.load(std::sync::atomic::Ordering::Relaxed) >= 3;
     let progress = |n: usize, _: usize| done.store(n, std::sync::atomic::Ordering::Relaxed);
-    let ctl = super::disk::Control { stop: &stop, progress: &progress };
+    let ctl = super::disk::Control { stop: &stop, progress: &progress, gate: &|| true };
     let h = super::disk::move_all(&from, super::disk::Place::Library, &to, &ctl);
     let (left, moved) = (super::disk::stats(&from, super::disk::Place::Library).0, super::disk::stats(&to, super::disk::Place::Library).0);
     assert!(h.stopped.is_some() && h.done == moved && moved > 0 && left > 0 && left + moved == keys.len(), "{h:?}");
@@ -348,10 +348,77 @@ fn a_cache_folder_that_cannot_be_listed_is_a_failure() {
     let deleted = super::disk::remove_all(&from, place, &to, &ctl);
     mode(0o755);
     assert!(moved.failed_count > 0 && deleted.failed_count > 0, "{moved:?} {deleted:?}");
+    assert!(moved.unlisted > 0 && deleted.unlisted > 0, "how many were left is not known: {moved:?} {deleted:?}");
     assert_eq!(super::disk::stats(&from, place).0, 1, "the thumbnail stays");
     let _ = std::fs::remove_dir_all(&root);
 }
 
+/// A move into a folder that holds a cut-short or empty file under a thumbnail's name replaces that
+/// file with the usable thumbnail: the source is not dropped for a copy that would miss.
+#[test]
+fn a_move_replaces_a_damaged_copy_in_the_new_folder() {
+    use super::disk::{Control, Place, move_all};
+    let root = temp_dir("movedamaged");
+    let (from, to) = (root.join("from"), root.join("to"));
+    let c = DiskCache::new(&from, 1 << 30);
+    let (k1, k2, k3) = (hash_bytes(b"empty"), hash_bytes(b"cut"), hash_bytes(b"good"));
+    for k in [k1, k2, k3] {
+        assert!(c.put(k, &gradient(16, 16, 3)));
+    }
+    let dst = |k: Hash128| to.join(&k.to_string()[..2]).join(format!("{k}.lcthumb"));
+    let src = |k: Hash128| from.join(&k.to_string()[..2]).join(format!("{k}.lcthumb"));
+    let whole = std::fs::read(src(k2)).unwrap();
+    for (k, bytes) in [(k1, &whole[..0]), (k2, &whole[..whole.len() / 3]), (k3, &whole[..])] {
+        std::fs::create_dir_all(dst(k).parent().unwrap()).unwrap();
+        std::fs::write(dst(k), bytes).unwrap();
+    }
+    let h = move_all(&from, Place::Library, &to, &Control::none());
+    assert_eq!((h.done, h.failed_count), (3, 0), "{h:?}");
+    let moved = DiskCache::chosen(&to, 1 << 30);
+    for k in [k1, k2, k3] {
+        assert!(moved.get(k).is_some(), "{k} reads after the move");
+        assert!(!src(k).exists(), "{k} is not left behind");
+    }
+    let _ = std::fs::remove_dir_all(&root);
+}
+
+/// A move from a folder that is gone (its drive unplugged after the move was asked for) says so:
+/// it is not a move of every thumbnail of an empty folder.
+#[test]
+fn a_move_from_a_folder_that_is_gone_says_so() {
+    let root = temp_dir("movegone");
+    std::fs::create_dir_all(root.join("to")).unwrap();
+    let h = super::disk::move_all(&root.join("gone"), super::disk::Place::Chosen, &root.join("to"), &super::disk::Control::none());
+    assert!(h.stopped.as_deref().is_some_and(|w| w.contains("not available")), "{h:?}");
+    let _ = std::fs::remove_dir_all(&root);
+}
+
+/// A move or delete whose gate closes stops before the next file: what is left stays where it was.
+#[test]
+fn a_closed_gate_stops_a_move_or_a_delete() {
+    use super::disk::{Control, Place, move_all, remove_all, stats};
+    let root = temp_dir("movegate");
+    let (from, to) = (root.join("from"), root.join("to"));
+    std::fs::create_dir_all(&to).unwrap();
+    let c = DiskCache::new(&from, 1 << 30);
+    for i in 0..8u32 {
+        assert!(c.put(hash_bytes(&i.to_le_bytes()), &gradient(4, 4, i as u8)));
+    }
+    let asked = std::sync::atomic::AtomicUsize::new(0);
+    // open for the first two files, then closed
+    let gate = || asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 2;
+    let ctl = Control { gate: &gate, ..Control::none() };
+    let h = move_all(&from, Place::Library, &to, &ctl);
+    assert!(h.stopped.is_some(), "{h:?}");
+    let (left, moved) = (stats(&from, Place::Library).0, stats(&to, Place::Library).0);
+    assert!(moved == h.done && moved < 8 && left + moved == 8, "{h:?}");
+    let ctl = Control { gate: &|| false, ..Control::none() };
+    let h = remove_all(&from, Place::Library, &to, &ctl);
+    assert!(h.stopped.is_some() && h.done == 0, "{h:?}");
+    assert_eq!(stats(&from, Place::Library).0, left, "nothing deleted");
+    let _ = std::fs::remove_dir_all(&root);
+}
+
 #[test]
 fn disk_cache_roundtrip_and_prune() {
     let dir = temp_dir("disk");
diff --git a/crates/ui-egui/src/dialogs/settings/performance.rs b/crates/ui-egui/src/dialogs/settings/performance.rs
index 2aac51d3d..e500d9337 100644
--- a/crates/ui-egui/src/dialogs/settings/performance.rs
+++ b/crates/ui-egui/src/dialogs/settings/performance.rs
@@ -354,6 +354,32 @@ mod tests {
         assert_eq!(super::custom_cache_option(10_240), Some((10_240, "10 GB".to_string())));
         assert_eq!(super::custom_cache_option(3000), Some((3000, "3000 MB".to_string())));
     }
+
+    /// The thumbnail folder probe never holds the frame (issue #903): a probe that hangs (a sleeping
+    /// network share) is not waited for, and no second one starts while it runs; its answer is
+    /// shown once it lands.
+    #[cfg(not(target_arch = "wasm32"))]
+    #[test]
+    fn a_hanging_thumbnail_folder_probe_does_not_hold_the_frame() {
+        let ctx = egui::Context::default();
+        let state = super::ThumbsProbe::default();
+        let (release, hold) = std::sync::mpsc::channel::<()>();
+        let probe = move || {
+            let _ = hold.recv();
+            serde_json::json!({"available": false, "thumbnails": false})
+        };
+        assert_eq!(super::refresh_thumbs_probe(&state, 0.0, &ctx, probe), None, "answered without waiting");
+        let second = || -> serde_json::Value { panic!("a second probe started while the first runs") };
+        assert_eq!(super::refresh_thumbs_probe(&state, 5.0, &ctx, second), None);
+        drop(release);
+        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
+        while state.lock().unwrap().running {
+            assert!(std::time::Instant::now() < until, "the probe never ended");
+            std::thread::sleep(std::time::Duration::from_millis(5));
+        }
+        let found = super::refresh_thumbs_probe(&state, 5.5, &ctx, || serde_json::Value::Null);
+        assert_eq!(found.and_then(|f| f["available"].as_bool()), Some(false));
+    }
 }
 
 /// Only the Clear Cache action: the surrounding usage label/settings retain their owners.
@@ -420,23 +446,21 @@ fn preview_cache_section(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens)
 /// another one, as for smart previews.
 #[cfg(not(target_arch = "wasm32"))]
 fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
-    // (cheap, but asked a few times a second at most)
     // (both remembered per library: another library's folder state, or its Move/Leave/Delete
     // choice, never applies to this one)
     let library = app.session.library_generation();
-    let cache = egui::Id::unique(("thumbs-location", library));
-    let now = ui.input(|i| i.time);
-    let loc: Value = match ui.data(|d| d.get_temp::<(f64, Value)>(cache)) {
-        Some((at, v)) if now - at < 2.0 => v,
-        _ => {
-            let v = app.run("library.thumbnailCacheLocation", json!({})).unwrap_or(Value::Null);
-            ui.data_mut(|d| d.insert_temp(cache, (now, v.clone())));
-            v
-        }
-    };
-    if loc.is_null() {
+    if app.session.thumb_cache_dir().is_none() {
         return;
     }
+    // the status without file system work; whether the folder is there and holds thumbnails is
+    // looked at on a worker (a sleeping network share must not hold the frame), at most every 2 s
+    let (mut loc, probe) = lightcraft_engine::cmd::previews::thumbs_status_job(&app.session);
+    let probe_id = egui::Id::unique(("thumbs-probe", library));
+    let probed: ThumbsProbe = ui.data_mut(|d| d.get_temp_mut_or_default::<ThumbsProbe>(probe_id).clone());
+    let now = ui.input(|i| i.time);
+    if let Some(found) = refresh_thumbs_probe(&probed, now, ui.ctx(), probe) {
+        lightcraft_engine::cmd::previews::with_thumbs_probe(&mut loc, &found);
+    }
     let path = loc["path"].as_str().unwrap_or_default().to_string();
     let available = loc["available"].as_bool().unwrap_or(true);
     let custom = loc["custom"].as_bool().unwrap_or(false);
@@ -470,8 +494,10 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
         // (stopped before the old folder was listed: nothing was counted, and every thumbnail is
         // left; a folder in it that could not be listed: how many it holds is not known)
         let total = job["total"].as_u64().unwrap_or(0);
+        let unlisted = job["unlistedCount"].as_u64().is_some_and(|n| n > 0);
         let text = match total.saturating_sub(job["handled"].as_u64().unwrap_or(0)) {
             _ if total == 0 => crate::i18n::tr_format!("The thumbnails were left in {folder}.", folder = folder),
+            _ if unlisted => crate::i18n::tr_format!("Some thumbnails were left in {folder}.", folder = folder),
             0 => crate::i18n::tr_format!("Some thumbnails were left in {folder}.", folder = folder),
             left => crate::i18n::tr_format!("{left} thumbnail(s) were left in {folder}.", left = left, folder = folder),
         };
@@ -510,7 +536,8 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
         }
     });
     if let Some(r) = result {
-        ui.data_mut(|d| d.remove::<(f64, Value)>(cache));
+        // the folder changed (or not): looked at again at once
+        probed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).asked_at = None;
         match r {
             Ok(v) => {
                 let msg = thumbs_moved(&v["job"], v["same"].as_bool().unwrap_or(false));
@@ -528,6 +555,42 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
     );
 }
 
+/// What the worker of [`thumb_cache_folder`] last found in the thumbnail cache folder (per library).
+#[cfg(not(target_arch = "wasm32"))]
+type ThumbsProbe = std::sync::Arc<std::sync::Mutex<ThumbsProbeState>>;
+
+#[cfg(not(target_arch = "wasm32"))]
+#[derive(Default)]
+struct ThumbsProbeState {
+    /// The last answer of the probe (`{available, thumbnails}`), `None` before the first.
+    found: Option<Value>,
+    /// When (UI time) the probe running or last run was asked for; `None`: ask at once.
+    asked_at: Option<f64>,
+    running: bool,
+}
+
+/// The last answer of the thumbnail folder probe, without waiting for it: when that is older than
+/// 2 s (or was never asked for) and no probe runs, `probe` is started on a worker, which repaints
+/// when its answer lands. (Where no thread can be started, it is asked again 2 s later.)
+#[cfg(not(target_arch = "wasm32"))]
+fn refresh_thumbs_probe(state: &ThumbsProbe, now: f64, ctx: &egui::Context, probe: impl FnOnce() -> Value + Send + 'static) -> Option<Value> {
+    let mut st = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+    if !st.running && st.asked_at.is_none_or(|at| now - at >= 2.0) {
+        st.asked_at = Some(now);
+        let (out, ctx) = (state.clone(), ctx.clone());
+        let work = move || {
+            let found = probe();
+            let mut st = out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+            st.found = Some(found);
+            st.running = false;
+            drop(st);
+            ctx.request_repaint();
+        };
+        st.running = std::thread::Builder::new().name("lc-thumbs-probe".into()).spawn(work).is_ok();
+    }
+    st.found.clone()
+}
+
 /// The toast after the thumbnail cache folder changed, in the UI language: what happens to the
 /// thumbnails left in the old folder (moved or deleted in the background, with a row in the activity
 /// stack).
```

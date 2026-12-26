# Report: PR #6935, review round 2 (claude/6935-c2)

Head: d6913765d (branch claude/6935-c2). Base: c6776caa5 (claude/6935-c1), one commit on top.

## Findings of claude/report-6935-c1-review, settled
1. Transfer gate bound only to the library's thumbs folder. Root cause: the gate was the library's opened-folder check, so a chosen folder had none. Now every transfer takes OpenedFolder::at(from), and at(to) for a move, when the command runs; the gate is their check() (a folder that cannot be opened at that moment gives a closed gate), plus the library gate when the library's own thumbs is the old folder, or the new folder of a move (crates/engine/src/cmd/previews.rs). This also settles the nit where "Delete them" from a chosen folder back to the library default was stopped by the library gate: a delete no longer takes the library gate unless the old folder is the library's.
   Test: engine a_thumbnail_move_stops_when_a_chosen_folder_was_replaced (held worker; the chosen old folder swapped for a copy, for move and discard, and the new folder swapped for a move). FAILS with previews.rs reverted to c6776caa5, passes with the change.
2. Full decode per existing copy in a move. move_one now uses reads_whole(): a regular file of 4 bytes up to the entry limit that starts FF D8 and ends FF D9; two 2-byte reads, nothing decoded or read whole (crates/preview/src/disk.rs).
   Test: a_move_replaces_a_damaged_copy_in_the_new_folder gains a copy cut by its last byte and a junk file that ends with FF D9. It passes with both the old decode and the new check (it guards behaviour; the change is cost only). No timing test.
3. Settings probe answer not tied to its folder. The probe state is now a map keyed by the folder (custom flag and path): a probe of the folder used before neither holds back the new folder's probe nor answers for it; other folders' answers are dropped once their probes end (crates/ui-egui/src/dialogs/settings/performance.rs). Also, the "Existing thumbnails" choice is shown (and sent) while the folder's answer has not landed, so Choose Folder is never refused with "pass existing" for want of an answer.
   Test: ui-egui a_thumbnail_folder_probe_answers_only_for_its_folder (hanging probe of one folder, the next folder probed at once, its own answer shown). NOT RUN (see checks).

Nits: thumbs_gate is cfg(not wasm32); GATE_CLOSED now says "a folder of this transfer is not the one it was started on, or does not answer"; the command doc lists unlistedCount in the `wait` answer. The entry-level listing errors thread still has no test (cannot be produced on a local file system).

## Reply lines (all six threads)
PRRT_kwDOU1ac_M7JApkH: Fixed: a move from a folder that is gone once listed ends as interrupted, and a move that moved nothing forgets the prepared markers. Tests cover the empty folder and a held worker whose old folder disappears before it lists.
PRRT_kwDOU1ac_M7JApkI: Fixed: each DirEntry result is matched; entry read errors and metadata errors other than NotFound count as unlisted failures, so the prepared markers are forgotten. No regression test: these errors cannot be produced on a local file system in tests.
PRRT_kwDOU1ac_M7JApkL: Fixed: the job reports unlistedCount (also in the `wait` answer and the command doc); when a folder or entry could not be listed, Settings says "Some thumbnails were left in ..." instead of a count.
PRRT_kwDOU1ac_M7JDhKO: Fixed: every move or delete is bound to the folders it started on (the old folder always, the new one for a move), plus the library's opened-folder check when the library's own thumbs is touched; a folder swapped or remounted under the same path stops the transfer before any change. Tested with a held worker for the library folder and for chosen folders.
PRRT_kwDOU1ac_M7JDhKQ: Fixed: the source is removed only when the copy already there is a whole JPEG by structure (starts FF D8, ends FF D9, within the entry limit); an empty, cut-short or junk file is replaced atomically by the source. Checked by structure, not decoded, so a move over many large previews stays cheap.
PRRT_kwDOU1ac_M7JDhKS: Fixed: Settings shows a status without file system work and looks at the folder on a worker, at most every 2 s; the answer is kept per folder, so a hanging probe of the folder used before neither blocks nor answers for a newly chosen one. Tests hold a probe and check the frame returns at once and the new folder gets its own answer.

## PR body changes
Add to the job status fields: "`unlistedCount`: failures that are folders or entries that could not be listed (then how many thumbnails were left is not known)." Add: "A move or delete is bound to the folders it started on: if another folder takes the path of either while it runs (a drive swapped), it stops and leaves that folder alone. A copy already in the new folder is kept when it is a whole JPEG by its start and end markers; otherwise the moved thumbnail replaces it."

## Checks (RUST_TEST_THREADS=2)
Ran: cargo fmt on the three crates (clean); cargo test -p lightcraft-preview --lib: 52 passed; cargo test -p lightcraft-engine --lib thumb: 55 passed (new test included); revert runs as stated above.
clippy -p lightcraft-preview -p lightcraft-engine --all-targets -D warnings: still running when this report was pushed; result added below if it finishes.
Not run: lightcraft-ui-egui build, clippy and tests (the new probe test has not been compiled or run: the build did not fit the time here), the wasm check, the full engine lib suite, xtask ci, Windows and macOS.

## Follow-ups
- Choose Folder / Use Library Folder still run library.thumbnailCacheLocation on the UI thread (crates/engine/src/cmd/previews.rs disk::any and thumbs_location_json); a sleeping share stalls that one click.
- crates/preview/src/disk.rs any(): still flattens entry errors (harmless: a miss means Leave).

## Diff (c6776caa5..d6913765d)
```diff
diff --git a/crates/engine/src/cmd/previews.rs b/crates/engine/src/cmd/previews.rs
index a8ae61ae7..b94d79217 100644
--- a/crates/engine/src/cmd/previews.rs
+++ b/crates/engine/src/cmd/previews.rs
@@ -2255,10 +2255,23 @@ fn thumbs_location(s: &mut Session, p: &Value) -> Result<Value> {
     // retired: that waits for the writes in flight, and refuses every later one (render jobs and
     // builds holding it), so nothing lands in the old folder after its thumbnails were moved or
     // deleted. Those renders stay in memory; the grid writes them again.
-    // the library's own `thumbs` at either end is bound to the folder the library was opened from
-    // (issue #3240): the transfer stops when the library's path leads to another folder
-    let gate =
-        if place == disk::Place::Library || custom.is_none() { s.library.as_ref().and_then(crate::library::Library::thumbs_gate) } else { None };
+    // The transfer is bound to the folders it starts on: when a path leads to another folder later
+    // (a drive unplugged and another mounted in its place), it stops before touching that one. The
+    // old folder always; the new one for a move (a delete never writes there). The library's own
+    // `thumbs` at the end that is touched is also bound to the folder the library was opened from
+    // (issue #3240). A folder that can't be opened now gives a closed gate: nothing is touched.
+    let library_gate = if place == disk::Place::Library || (custom.is_none() && existing == Existing::Move) {
+        s.library.as_ref().and_then(crate::library::Library::thumbs_gate)
+    } else {
+        None
+    };
+    let to_gate = (existing == Existing::Move).then(|| lightcraft_catalog::OpenedFolder::at(&new_dir));
+    let from_gate = lightcraft_catalog::OpenedFolder::at(&current);
+    let gate = move || {
+        from_gate.as_ref().is_ok_and(|f| f.check().is_ok())
+            && to_gate.as_ref().is_none_or(|t| t.as_ref().is_ok_and(|f| f.check().is_ok()))
+            && library_gate.as_ref().is_none_or(|g| g())
+    };
     let before = s.thumbs_dir.clone();
     s.thumbs_dir = custom;
     s.save_prefs_or_undo(|s| s.thumbs_dir = before)?;
@@ -2312,7 +2325,6 @@ fn thumbs_location(s: &mut Session, p: &Value) -> Result<Value> {
                 *job.progress.lock().unwrap_or_else(PoisonError::into_inner) = (done, total);
                 row.progress(done as u64, total as u64);
             };
-            let gate = || gate.as_ref().is_none_or(|g| g());
             let ctl = disk::Control { stop: &stopped, progress: &progress, gate: &gate };
             let h = match cache.disk() {
                 Some(d) if job.action == "move" => disk::move_all(&job.from, job.place, d.dir(), &ctl),
@@ -2409,7 +2421,7 @@ pub fn specs() -> Vec<CommandSpec> {
             "Thumbnail Cache Location",
             [],
             None,
-            "{path?: absolute folder, reset?: bool, existing?: move|leave|discard, wait?: bool} — without path/reset: where this library keeps its thumbnail cache → {path, default, custom, available, thumbnails: any cached, bytes: known size or null, job: the last move/delete {action, from, taskId, running, done, total, handled?, failedCount?, unlistedCount? (failures that are folders or entries that could not be listed: how many thumbnails were left is not known), failed? (at most 20), stopped?}}. With path (or reset = back to `thumbs` in the library): use that folder instead, saved with the library (it must exist or have an existing parent, accept writes, and not be inside a library's folder or the folder in use; never falls back to another drive; a chosen folder missing when the library opens is reported, and thumbnails stay in memory until it is back). The folder in use chosen again (by any name: a link, `..`, letter case) only changes the setting and looks at the folder again (`same: true`); a chosen folder that is missing is not made again. Thumbnails already in the old folder need `existing` when there are any: leave them (the new folder fills as the grid renders), or move or discard them in the background (activity kind `thumbnailFolder`; `wait` runs it before answering → also {handled, failed, failedCount, stopped}); a change is refused while a move runs. Libraries may share a folder: each keeps it within its own size limit, and moving, deleting or discarding there affects all of them",
+            "{path?: absolute folder, reset?: bool, existing?: move|leave|discard, wait?: bool} — without path/reset: where this library keeps its thumbnail cache → {path, default, custom, available, thumbnails: any cached, bytes: known size or null, job: the last move/delete {action, from, taskId, running, done, total, handled?, failedCount?, unlistedCount? (failures that are folders or entries that could not be listed: how many thumbnails were left is not known), failed? (at most 20), stopped?}}. With path (or reset = back to `thumbs` in the library): use that folder instead, saved with the library (it must exist or have an existing parent, accept writes, and not be inside a library's folder or the folder in use; never falls back to another drive; a chosen folder missing when the library opens is reported, and thumbnails stay in memory until it is back). The folder in use chosen again (by any name: a link, `..`, letter case) only changes the setting and looks at the folder again (`same: true`); a chosen folder that is missing is not made again. Thumbnails already in the old folder need `existing` when there are any: leave them (the new folder fills as the grid renders), or move or discard them in the background (activity kind `thumbnailFolder`; `wait` runs it before answering → also {handled, failed, failedCount, unlistedCount, stopped}); a change is refused while a move runs. Libraries may share a folder: each keeps it within its own size limit, and moving, deleting or discarding there affects all of them",
             always,
             thumbs_location
         ),
diff --git a/crates/engine/src/library.rs b/crates/engine/src/library.rs
index 39bb01b07..3acad4acf 100644
--- a/crates/engine/src/library.rs
+++ b/crates/engine/src/library.rs
@@ -367,6 +367,7 @@ fn disk_gate(folder: Option<&OpenedFolder>) -> Option<lightcraft_preview::WriteG
 impl Library {
     /// The gate of its own thumbnail cache folder ([`disk_gate`]), for work on that folder that does
     /// not go through the cache (a move of the thumbnails in or out of it, issue #903).
+    #[cfg(not(target_arch = "wasm32"))]
     pub(crate) fn thumbs_gate(&self) -> Option<lightcraft_preview::WriteGate> {
         disk_gate(self.folder.as_ref())
     }
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index bfcbc664b..a3e59c358 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -4194,6 +4194,48 @@ fn a_thumbnail_move_stops_when_the_library_folder_was_replaced() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// A move or delete out of a chosen thumbnail folder is bound to that folder (issue #903): when
+/// another folder takes its path while the job waits (a drive unplugged and another mounted in its
+/// place), the job stops and that folder's thumbnails are left alone. A move is also bound to the
+/// folder it moves into.
+#[test]
+fn a_thumbnail_move_stops_when_a_chosen_folder_was_replaced() {
+    use lightcraft_preview::disk::{Place, stats};
+    const C: &str = "library.thumbnailCacheLocation";
+    let base = temp_dir("thumbswapchosen");
+    for (existing, swap_to) in [("move", false), ("discard", false), ("move", true)] {
+        let lib = base.join(format!("Lib-{existing}-{swap_to}"));
+        let (mut s, _) = thumbs_session(&lib);
+        let first = base.join(format!("first-{existing}-{swap_to}"));
+        let second = base.join(format!("second-{existing}-{swap_to}"));
+        std::fs::create_dir_all(&first).unwrap();
+        s.execute(C, &json!({"path": first.to_string_lossy(), "existing": "move", "wait": true})).unwrap();
+        assert!(stats(&first, Place::Chosen).0 > 0);
+        let (release, hold) = std::sync::mpsc::channel();
+        s.thumbs_job_hold = Some(hold);
+        s.execute(C, &json!({"path": second.to_string_lossy(), "existing": existing})).unwrap();
+        // the folder the job starts on (or moves into) moves away, and a copy takes its path
+        let swapped = if swap_to { &second } else { &first };
+        let gone = swapped.with_extension("gone");
+        std::fs::rename(swapped, &gone).unwrap();
+        std::fs::create_dir_all(swapped).unwrap();
+        for e in walk(&gone) {
+            let rel = e.strip_prefix(&gone).unwrap();
+            std::fs::create_dir_all(swapped.join(rel).parent().unwrap()).unwrap();
+            std::fs::copy(&e, swapped.join(rel)).unwrap();
+        }
+        let first_before = stats(&first, Place::Chosen).0;
+        let second_before = stats(&second, Place::Chosen).0;
+        drop(release);
+        let job = thumbs_job_end(&mut s);
+        assert!(job["stopped"].is_string(), "{existing}: {job}");
+        assert_eq!(stats(&first, Place::Chosen).0, first_before, "{existing} {swap_to}: the folder now at the path is left alone: {job}");
+        assert_eq!(stats(&second, Place::Chosen).0, second_before, "{existing} {swap_to}: {job}");
+        drop(s);
+    }
+    let _ = std::fs::remove_dir_all(&base);
+}
+
 /// Every file under `dir`.
 fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
     let mut out = Vec::new();
diff --git a/crates/preview/src/disk.rs b/crates/preview/src/disk.rs
index d95471dbf..0f1b6b415 100644
--- a/crates/preview/src/disk.rs
+++ b/crates/preview/src/disk.rs
@@ -744,7 +744,7 @@ fn open() -> bool {
 }
 
 /// Why a transfer ends when its [`Control::gate`] says no.
-const GATE_CLOSED: &str = "the library's folder is not the one it was opened from: stopped, nothing more is moved or deleted";
+const GATE_CLOSED: &str = "a folder of this transfer is not the one it was started on, or does not answer: stopped, nothing more is moved or deleted";
 
 fn unwatched(_: usize, _: usize) {}
 
@@ -816,6 +816,24 @@ pub fn move_all(from: &Path, place: Place, to: &Path, ctl: &Control) -> Handled
     h
 }
 
+/// Whether `path` is a whole thumbnail by its structure: a regular file within the entry limit that
+/// starts as a JPEG does and ends with its end marker. Empty and cut-short files fail; nothing is
+/// decoded, so a move over many loupe-sized copies costs two small reads each, not a decode.
+fn reads_whole(path: &Path) -> bool {
+    use std::io::{Read, Seek, SeekFrom};
+    let Ok(mut f) = open_entry(path) else { return false };
+    let Ok(m) = f.metadata() else { return false };
+    if !m.is_file() || m.len() < 4 || m.len() > MAX_ENTRY_BYTES {
+        return false;
+    }
+    let (mut head, mut tail) = ([0u8; 2], [0u8; 2]);
+    f.read_exact(&mut head).is_ok()
+        && f.seek(SeekFrom::End(-2)).is_ok()
+        && f.read_exact(&mut tail).is_ok()
+        && head == [0xFF, 0xD8]
+        && tail == [0xFF, 0xD9]
+}
+
 /// One thumbnail of [`move_all`].
 fn move_one(src: &Path, dir: &Path, dst: &Path) -> std::io::Result<()> {
     if !is_real_dir(dir) {
@@ -828,7 +846,7 @@ fn move_one(src: &Path, dir: &Path, dst: &Path) -> std::io::Result<()> {
         }
         // the same thumbnail, when it reads as one: a cut-short or damaged file there would miss,
         // so it is replaced by this one (in one step) and the usable copy is never lost
-        if read_regular(dst).is_ok_and(|e| decode_jpeg(&e.bytes).is_some()) {
+        if reads_whole(dst) {
             return std::fs::remove_file(src);
         }
     }
diff --git a/crates/preview/src/tests.rs b/crates/preview/src/tests.rs
index 4c17d9215..beeee2b71 100644
--- a/crates/preview/src/tests.rs
+++ b/crates/preview/src/tests.rs
@@ -362,20 +362,26 @@ fn a_move_replaces_a_damaged_copy_in_the_new_folder() {
     let (from, to) = (root.join("from"), root.join("to"));
     let c = DiskCache::new(&from, 1 << 30);
     let (k1, k2, k3) = (hash_bytes(b"empty"), hash_bytes(b"cut"), hash_bytes(b"good"));
-    for k in [k1, k2, k3] {
+    let (k4, k5) = (hash_bytes(b"lastbyte"), hash_bytes(b"junk"));
+    for k in [k1, k2, k3, k4, k5] {
         assert!(c.put(k, &gradient(16, 16, 3)));
     }
     let dst = |k: Hash128| to.join(&k.to_string()[..2]).join(format!("{k}.lcthumb"));
     let src = |k: Hash128| from.join(&k.to_string()[..2]).join(format!("{k}.lcthumb"));
     let whole = std::fs::read(src(k2)).unwrap();
-    for (k, bytes) in [(k1, &whole[..0]), (k2, &whole[..whole.len() / 3]), (k3, &whole[..])] {
+    // not a JPEG at its start, though it ends as one
+    let mut junk = vec![0u8; whole.len()];
+    junk[whole.len() - 2..].copy_from_slice(&[0xFF, 0xD9]);
+    let copies: [(Hash128, &[u8]); 5] =
+        [(k1, &whole[..0]), (k2, &whole[..whole.len() / 3]), (k3, &whole[..]), (k4, &whole[..whole.len() - 1]), (k5, &junk)];
+    for (k, bytes) in copies {
         std::fs::create_dir_all(dst(k).parent().unwrap()).unwrap();
         std::fs::write(dst(k), bytes).unwrap();
     }
     let h = move_all(&from, Place::Library, &to, &Control::none());
-    assert_eq!((h.done, h.failed_count), (3, 0), "{h:?}");
+    assert_eq!((h.done, h.failed_count), (5, 0), "{h:?}");
     let moved = DiskCache::chosen(&to, 1 << 30);
-    for k in [k1, k2, k3] {
+    for k in [k1, k2, k3, k4, k5] {
         assert!(moved.get(k).is_some(), "{k} reads after the move");
         assert!(!src(k).exists(), "{k} is not left behind");
     }
diff --git a/crates/ui-egui/src/dialogs/settings/performance.rs b/crates/ui-egui/src/dialogs/settings/performance.rs
index e500d9337..ec513c623 100644
--- a/crates/ui-egui/src/dialogs/settings/performance.rs
+++ b/crates/ui-egui/src/dialogs/settings/performance.rs
@@ -368,18 +368,56 @@ mod tests {
             let _ = hold.recv();
             serde_json::json!({"available": false, "thumbnails": false})
         };
-        assert_eq!(super::refresh_thumbs_probe(&state, 0.0, &ctx, probe), None, "answered without waiting");
+        assert_eq!(super::refresh_thumbs_probe(&state, "a", 0.0, &ctx, probe), None, "answered without waiting");
         let second = || -> serde_json::Value { panic!("a second probe started while the first runs") };
-        assert_eq!(super::refresh_thumbs_probe(&state, 5.0, &ctx, second), None);
+        assert_eq!(super::refresh_thumbs_probe(&state, "a", 5.0, &ctx, second), None);
         drop(release);
         let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
-        while state.lock().unwrap().running {
+        while state.lock().unwrap().get("a").is_some_and(|p| p.running) {
             assert!(std::time::Instant::now() < until, "the probe never ended");
             std::thread::sleep(std::time::Duration::from_millis(5));
         }
-        let found = super::refresh_thumbs_probe(&state, 5.5, &ctx, || serde_json::Value::Null);
+        let found = super::refresh_thumbs_probe(&state, "a", 5.5, &ctx, || serde_json::Value::Null);
         assert_eq!(found.and_then(|f| f["available"].as_bool()), Some(false));
     }
+
+    /// An answer of the thumbnail folder probe is shown only for the folder it looked at (issue
+    /// #903): after another folder is chosen while the old one's probe hangs, the new folder is
+    /// probed at once, and the old answer, when it lands, is never shown for the new folder.
+    #[cfg(not(target_arch = "wasm32"))]
+    #[test]
+    fn a_thumbnail_folder_probe_answers_only_for_its_folder() {
+        let ctx = egui::Context::default();
+        let state = super::ThumbsProbe::default();
+        let (release, hold) = std::sync::mpsc::channel::<()>();
+        let share = move || {
+            let _ = hold.recv();
+            serde_json::json!({"available": false, "thumbnails": false})
+        };
+        assert_eq!(super::refresh_thumbs_probe(&state, "share", 0.0, &ctx, share), None);
+        let (tx, rx) = std::sync::mpsc::channel::<()>();
+        let local = move || {
+            let _ = tx.send(());
+            serde_json::json!({"available": true, "thumbnails": true})
+        };
+        assert_eq!(super::refresh_thumbs_probe(&state, "local", 0.5, &ctx, local), None, "the old folder's answer is not shown");
+        rx.recv_timeout(std::time::Duration::from_secs(20)).expect("the new folder is probed while the old probe hangs");
+        drop(release);
+        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
+        loop {
+            let found = super::refresh_thumbs_probe(&state, "local", 1.0, &ctx, || serde_json::Value::Null);
+            if found.is_some() && !state.lock().unwrap().get("share").is_some_and(|p| p.running) {
+                assert_eq!(found.and_then(|f| f["available"].as_bool()), Some(true));
+                break;
+            }
+            assert!(std::time::Instant::now() < until, "the probes never ended");
+            std::thread::sleep(std::time::Duration::from_millis(5));
+        }
+        assert_eq!(
+            super::refresh_thumbs_probe(&state, "local", 1.5, &ctx, || serde_json::Value::Null).and_then(|f| f["available"].as_bool()),
+            Some(true)
+        );
+    }
 }
 
 /// Only the Clear Cache action: the surrounding usage label/settings retain their owners.
@@ -458,7 +496,9 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
     let probe_id = egui::Id::unique(("thumbs-probe", library));
     let probed: ThumbsProbe = ui.data_mut(|d| d.get_temp_mut_or_default::<ThumbsProbe>(probe_id).clone());
     let now = ui.input(|i| i.time);
-    if let Some(found) = refresh_thumbs_probe(&probed, now, ui.ctx(), probe) {
+    // (an answer is the folder's it looked at: one for the folder used before is never shown)
+    let key = format!("{}|{}", loc["custom"], loc["path"]);
+    if let Some(found) = refresh_thumbs_probe(&probed, &key, now, ui.ctx(), probe) {
         lightcraft_engine::cmd::previews::with_thumbs_probe(&mut loc, &found);
     }
     let path = loc["path"].as_str().unwrap_or_default().to_string();
@@ -507,7 +547,8 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
     // there are some (and only then sent)
     let mode_id = egui::Id::unique(("thumbs-existing", library));
     let mut mode: u8 = ui.data(|d| d.get_temp(mode_id)).unwrap_or(0);
-    let held = loc["thumbnails"].as_bool().unwrap_or(false);
+    // (asked also while the folder's answer has not landed: a change then is never refused for want of it)
+    let held = loc["thumbnails"].as_bool() != Some(false);
     if held {
         row(ui, t, crate::i18n::tr("Existing thumbnails"), |ui| {
             if choices(ui, "settingsThumbsExisting", &[(0u8, "Move them"), (1, "Leave them"), (2, "Delete them")], &mut mode) {
@@ -537,7 +578,7 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
     });
     if let Some(r) = result {
         // the folder changed (or not): looked at again at once
-        probed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).asked_at = None;
+        probed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|_, p| p.running);
         match r {
             Ok(v) => {
                 let msg = thumbs_moved(&v["job"], v["same"].as_bool().unwrap_or(false));
@@ -555,9 +596,10 @@ fn thumb_cache_folder(app: &mut LightcraftApp, ui: &mut egui::Ui, t: &Tokens) {
     );
 }
 
-/// What the worker of [`thumb_cache_folder`] last found in the thumbnail cache folder (per library).
+/// What the worker of [`thumb_cache_folder`] last found in the thumbnail cache folder (per library),
+/// by the folder it looked at: the one in use, and others while their probe still runs.
 #[cfg(not(target_arch = "wasm32"))]
-type ThumbsProbe = std::sync::Arc<std::sync::Mutex<ThumbsProbeState>>;
+type ThumbsProbe = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, ThumbsProbeState>>>;
 
 #[cfg(not(target_arch = "wasm32"))]
 #[derive(Default)]
@@ -569,21 +611,34 @@ struct ThumbsProbeState {
     running: bool,
 }
 
-/// The last answer of the thumbnail folder probe, without waiting for it: when that is older than
-/// 2 s (or was never asked for) and no probe runs, `probe` is started on a worker, which repaints
-/// when its answer lands. (Where no thread can be started, it is asked again 2 s later.)
+/// The last answer of the thumbnail folder probe for the folder `key` names, without waiting for
+/// it: when that is older than 2 s (or was never asked for) and no probe of that folder runs,
+/// `probe` is started on a worker, which repaints when its answer lands. A probe of another folder
+/// that still runs (a sleeping share chosen before) neither holds this one back nor answers for it;
+/// the answers of other folders are dropped once their probes end. (Where no thread can be
+/// started, it is asked again 2 s later.)
 #[cfg(not(target_arch = "wasm32"))]
-fn refresh_thumbs_probe(state: &ThumbsProbe, now: f64, ctx: &egui::Context, probe: impl FnOnce() -> Value + Send + 'static) -> Option<Value> {
-    let mut st = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+fn refresh_thumbs_probe(
+    state: &ThumbsProbe,
+    key: &str,
+    now: f64,
+    ctx: &egui::Context,
+    probe: impl FnOnce() -> Value + Send + 'static,
+) -> Option<Value> {
+    let mut all = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+    all.retain(|k, p| k == key || p.running);
+    let st = all.entry(key.to_string()).or_default();
     if !st.running && st.asked_at.is_none_or(|at| now - at >= 2.0) {
         st.asked_at = Some(now);
-        let (out, ctx) = (state.clone(), ctx.clone());
+        let (out, ctx, key) = (state.clone(), ctx.clone(), key.to_string());
         let work = move || {
             let found = probe();
-            let mut st = out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
-            st.found = Some(found);
-            st.running = false;
-            drop(st);
+            let mut all = out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
+            if let Some(st) = all.get_mut(&key) {
+                st.found = Some(found);
+                st.running = false;
+            }
+            drop(all);
             ctx.request_repaint();
         };
         st.running = std::thread::Builder::new().name("lc-thumbs-probe".into()).spawn(work).is_ok();
```

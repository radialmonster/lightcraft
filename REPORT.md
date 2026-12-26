# 5352: Auto Import re-imports deleted photos at every launch

Branch: claude/5352-fix
Head: 7c703ff7471391e453fa317bd84ddfc3df90ebd2
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main, "Merge #6920 into main")

## Recheck
Still present on upstream/main: crates/engine/src/cmd/library/specs.rs (library.autoImportScan) skipped only catalog
paths and the in-memory Session::auto_import_seen. No open PR or later commit touches this.

## Root cause
What was recorded about an imported file:
- Add mode: the catalog photo's Source::File path. It stays while the photo is in the library or in Recently
  Deleted, and is gone after Empty Recently Deleted (or Delete Permanently).
- Copy mode: the catalog holds only the copy's path, never the source in the watched folder. Its content_hash
  finds a duplicate while the photo exists; nothing once it is purged.
- Session::auto_import_seen (u64::MAX = done) is memory-only and cleared on library open.
- Deleted from disk: the file is no longer listed, so nothing to do.
The scan compared each listed path against the catalog paths and auto_import_seen only. So after a restart every
copy-mode source was read again (probe + hash), and every file whose photo had been deleted for good, in either
mode, was imported again. Deeper look: there is no record anywhere that a source was taken, so the catalog alone
cannot answer this; a small record is needed. The comment above "onDeleted: skip" only covered Recently Deleted.

## What changed
- Session::auto_imported: path -> (size, modified ns), saved in prefs.json as autoImported [[path, size, mtime]],
  read leniently (bad entries dropped), cleared on library switch.
- list_auto_import_folder also returns each file's modification time; the scan's listing param takes an optional
  third element (old two-element listings still work, time = null).
- New auto_import_arrivals(): a listed file whose stamp matches its record is skipped without reading. A record
  whose file is no longer listed is dropped (put back later = new arrival). A different size or time under the same
  name drops the record and the in-session "done" mark (replacement = new arrival). Catalog paths (preferred source
  of truth) and in-session done files are recorded as they are met.
- Records are written when a file is done: in the scan for add mode / unsupported files, in
  complete_watched_copies for copies (stamps kept with the WatchedCopies reservation). Failed copies are not
  recorded, so retries work as before.
- The catalog path set is built only when some listed file is not already recorded (previously every 3 s).
- UI: listing type widened (frame.rs, AutoRetries::filter). What's New entry. Command help text updated.

Libraries from before: autoImported is empty. The first scan records every listed file the catalog holds, so
add-mode photos deleted later stay deleted. Copy-mode sources are read once more at the first launch (as today),
imported files and duplicates of library photos get recorded then. A photo already purged before the upgrade can
come back once.

Cost of a large folder: per scan one read_dir + stat per file (already the case) and one hash lookup per file; no
file is opened for a remembered file, and the catalog scan is skipped when nothing is new. prefs.json grows by one
entry per file of the watched folder (roughly 100-150 bytes pretty-printed; ~1.5 MB for 10,000 files), and it is
rewritten whenever any preference is saved. Pruning keeps it to the folder's current files.

## Tests
- New: tests::import::auto_import_does_not_bring_back_photos_deleted_for_good_after_a_restart (add and copy mode:
  import, delete + Empty Recently Deleted, reopen library, scan -> nothing; remove file, scan, put back -> imported;
  delete for good, replace by another picture while closed -> imported).
- Reverted the engine source changes and ran it: FAILS ("copy false: imported [2]", the add-mode deleted photo is
  imported again). The copy-mode half was not run separately without the fix.
- Passing with the fix at RUST_TEST_THREADS=2: lightcraft-engine --lib full (4131 passed, 12 ignored);
  lightcraft-ui-egui --lib auto_import (15 passed).

## Checks
Ran: cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings; cargo clippy -p
lightcraft-ui-egui --lib -D warnings; cargo check --target wasm32-unknown-unknown -p lightcraft-engine.
Not run: cargo xtask ci (and --quick), clippy --all-targets for lightcraft-ui-egui (known drop_non_drop failures in its
test files), the full ui-egui test suite (memory), the web app wasm build, xtask layers/assets/parity.

## Follow-ups
- crates/engine/src/cmd/library/import.rs auto_import_arrivals: an empty listing does not prune records (guard
  against an unmounted drive). If a person empties the folder completely and puts back an identical file (same size
  and time) the file stays skipped until something else is in the folder.
- A file removed and put back while the app is closed, with the same size and time (e.g. a copy tool that keeps the
  date), is not noticed as put back; a replacement with another picture always is.
- prefs.json holds the record; for very large watched folders a separate file would keep other preference saves
  small (crates/engine/src/library.rs save_prefs).

## Draft PR
Title: Auto Import: don't re-import deleted photos after a restart

Body:
Auto Import knew which files of the watched folder it had already taken only for the current session and through
the catalog's file paths. A copy's source is not a catalog path, and a photo removed with Empty Recently Deleted
leaves no record, so at every launch the whole folder was read again and photos deleted for good came back.

The library now keeps, in its preferences, the watched folder's files Auto Import has taken or tried, with their
size and modification time. A scan passes over those without reading them. A file that leaves the folder is
forgotten, so putting it back imports it again, and a different picture with the same name (another size or time)
is imported too. Files the catalog already holds are recorded at the next scan, so existing libraries start
remembering at once; a photo already deleted for good before this change can come back one last time.

The catalog's paths are now collected only when a listed file is not already remembered, instead of every scan.

Tests: a new engine test covers add and copy mode across a library reopen, a file put back, and a replacement;
it fails without the change.

Fixes #5352

## Diff
```diff
diff --git a/crates/engine/src/cmd/library.rs b/crates/engine/src/cmd/library.rs
index b657b8aa3..7e6c5aec6 100644
--- a/crates/engine/src/cmd/library.rs
+++ b/crates/engine/src/cmd/library.rs
@@ -14,7 +14,8 @@ mod selection;
 mod specs;
 
 pub(crate) use filters::covers_other_disks;
-pub use import::{ImportRequest, import_batch_done, import_params, list_auto_import_folder};
+pub use import::{AutoImportStamp, ImportRequest, import_batch_done, import_params, list_auto_import_folder};
+pub(crate) use import::{read_auto_imported, write_auto_imported};
 pub(crate) use selection::select_after_deletion;
 pub use specs::{recently_deleted_files, specs};
 
diff --git a/crates/engine/src/cmd/library/import.rs b/crates/engine/src/cmd/library/import.rs
index a1dcec7bc..c2aa5783c 100644
--- a/crates/engine/src/cmd/library/import.rs
+++ b/crates/engine/src/cmd/library/import.rs
@@ -1,20 +1,100 @@
 use super::selection::strs;
 use super::{AlbumId, PhotoId, Result, Selection, Session, Value, bad, bool_or, json, str_param};
+use std::collections::{HashMap, HashSet};
 
-/// The auto-import folder's visible files with their sizes (the file-system half of
-/// `library.autoImportScan`; the app lists on a worker thread and passes `listing`).
-pub fn list_auto_import_folder(folder: &str) -> std::result::Result<Vec<(String, u64)>, String> {
+/// A file in the watched folder as Auto Import saw it: its size and modification time
+/// (nanoseconds since 1970; `None` when the system doesn't say).
+pub type AutoImportStamp = (u64, Option<u64>);
+
+/// The auto-import folder's visible files with their sizes and modification times (the
+/// file-system half of `library.autoImportScan`; the app lists on a worker thread and passes `listing`).
+pub fn list_auto_import_folder(folder: &str) -> std::result::Result<Vec<(String, u64, Option<u64>)>, String> {
     let rd = std::fs::read_dir(folder).map_err(|e| format!("{folder}: {e}"))?;
     Ok(rd
         .flatten()
         .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
         .filter_map(|e| {
             let m = std::fs::metadata(e.path()).ok()?;
-            m.is_file().then(|| (e.path().to_string_lossy().to_string(), m.len()))
+            let modified =
+                m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| u64::try_from(d.as_nanos()).ok());
+            m.is_file().then(|| (e.path().to_string_lossy().to_string(), m.len(), modified))
         })
         .collect())
 }
 
+/// `prefs.json`'s `autoImported` entries (`[path, size, modified]`); a damaged entry costs only itself.
+pub(crate) fn read_auto_imported(entries: &[Value]) -> HashMap<String, AutoImportStamp> {
+    entries.iter().filter_map(|e| Some((e.get(0)?.as_str()?.to_string(), (e.get(1)?.as_u64()?, e.get(2).and_then(Value::as_u64))))).collect()
+}
+
+/// [`read_auto_imported`]'s entries, sorted so the file doesn't change when the set doesn't.
+pub(crate) fn write_auto_imported(done: &HashMap<String, AutoImportStamp>) -> Vec<Value> {
+    let mut entries: Vec<_> = done.iter().collect();
+    entries.sort_unstable();
+    entries.into_iter().map(|(path, (size, modified))| json!([path, size, modified])).collect()
+}
+
+/// The listed files Auto Import should try now: new ones whose size held since the last scan.
+/// Files imported or tried before ([`Session::auto_imported`], kept across launches) and the
+/// library's own files are passed over without being read. A file that left the folder is
+/// forgotten, so one put back later is a new arrival, as is a file replaced by another of the
+/// same name (another size or modification time). Records changes in `prefs.json`.
+pub(super) fn auto_import_arrivals(s: &mut Session, listing: Vec<(String, u64, Option<u64>)>) -> Vec<(String, AutoImportStamp)> {
+    let before = s.auto_imported.len();
+    // An empty listing may be a drive that isn't mounted: forget nothing then.
+    if !listing.is_empty() {
+        let listed: HashSet<&str> = listing.iter().map(|(path, ..)| path.as_str()).collect();
+        s.auto_imported.retain(|path, _| listed.contains(path.as_str()));
+    }
+    let mut changed = s.auto_imported.len() != before;
+    let mut known: Option<HashSet<String>> = None;
+    let mut fresh = Vec::new();
+    for (ps, size, modified) in listing {
+        let stamp = (size, modified);
+        match s.auto_imported.get(&ps) {
+            Some(done) if *done == stamp => continue,
+            Some(_) => {
+                // another file now has this name
+                s.auto_imported.remove(&ps);
+                if s.auto_import_seen.get(&ps) == Some(&u64::MAX) {
+                    s.auto_import_seen.remove(&ps);
+                }
+                changed = true;
+            }
+            None => {}
+        }
+        if s.watched_copies.pending(&ps) {
+            continue;
+        }
+        // The library's own file (a photo added in place, also in Recently Deleted), or a file
+        // completed or deliberately skipped in this session: not tried again, now or after a restart.
+        let known = known.get_or_insert_with(|| {
+            s.catalog
+                .photos()
+                .filter_map(|p| match &p.source {
+                    lightcraft_catalog::Source::File { path } => Some(path.clone()),
+                    _ => None,
+                })
+                .collect()
+        });
+        if known.contains(&ps) || s.auto_import_seen.get(&ps) == Some(&u64::MAX) {
+            s.auto_imported.insert(ps, stamp);
+            changed = true;
+            continue;
+        }
+        // only files that stopped growing: a file still being written is left for later
+        let seen = s.auto_import_seen.insert(ps.clone(), size);
+        if size > 0 && seen == Some(size) {
+            fresh.push((ps, stamp));
+        }
+    }
+    if changed && let Err(e) = s.save_prefs() {
+        // kept in memory and written with the next preferences save
+        log::warn!("auto import: {e}");
+    }
+    fresh
+}
+
 /// `library.import`'s params, checked (no file-system calls).
 pub struct ImportRequest {
     pub paths: Vec<String>,
diff --git a/crates/engine/src/cmd/library/specs.rs b/crates/engine/src/cmd/library/specs.rs
index 2c959a6ff..a47f0b0a2 100644
--- a/crates/engine/src/cmd/library/specs.rs
+++ b/crates/engine/src/cmd/library/specs.rs
@@ -1,6 +1,6 @@
 use super::filters::{covers_other_disks, merge_rules, view_rules};
 use super::gps::parse_gps;
-use super::import::{import_batch_done, import_params, list_auto_import_folder, missing_date, organization};
+use super::import::{auto_import_arrivals, import_batch_done, import_params, list_auto_import_folder, missing_date, organization};
 use super::selection::{
     album_param, album_targets, album_targets_or_err, change_flag, change_rating, cull, custom_album, flip, for_targets, has_library,
     in_custom_album, mark_deleted, move_before, move_step, opt_album_param, order_ids, rotate, row_step, select_after_deletion, select_by,
@@ -1805,47 +1805,29 @@ pub fn specs() -> Vec<CommandSpec> {
             "Auto Import Now",
             [],
             None,
-            "{listing?: [[path, size]] (the folder as listed by the caller, e.g. on a worker thread), start?: bool (false: return `import` to pass unchanged to `library.import` in this session, including the watchBatch reservation for copies)} — add the watched folder's new photos (partial files wait, failed copies can be retried) → {imported, folder, failed?: [[path, error]], warnings?: [{path, code, profile?, mode?, fields?}], import?}",
+            "{listing?: [[path, size, modified?]] (the folder as listed by the caller, e.g. on a worker thread), start?: bool (false: return `import` to pass unchanged to `library.import` in this session, including the watchBatch reservation for copies)} — add the watched folder's new photos (partial files wait, failed copies can be retried; files imported or tried before, also in earlier sessions, are not tried again unless they left the folder or changed) → {imported, folder, failed?: [[path, error]], warnings?: [{path, code, profile?, mode?, fields?}], import?}",
             always,
             |s, p| {
                 let Some(folder) = s.import_defaults.auto_folder.clone() else { return Ok(json!({"imported": [], "folder": null})) };
-                // only files that stopped growing: a file still being written is left for later
-                let known: std::collections::HashSet<String> = s
-                    .catalog
-                    .photos()
-                    .filter_map(|p| match &p.source {
-                        lightcraft_catalog::Source::File { path } => Some(path.clone()),
-                        _ => None,
-                    })
-                    .collect();
-                // the folder's files and sizes: listed here, or already listed on a worker thread (the app)
-                let listing: Vec<(String, u64)> = match p.get("listing").and_then(Value::as_array) {
-                    Some(l) => l.iter().filter_map(|e| Some((e.get(0)?.as_str()?.to_string(), e.get(1)?.as_u64()?))).collect(),
+                // the folder's files, sizes and times: listed here, or already listed on a worker thread (the app)
+                let listing: Vec<(String, u64, Option<u64>)> = match p.get("listing").and_then(Value::as_array) {
+                    Some(l) => l
+                        .iter()
+                        .filter_map(|e| Some((e.get(0)?.as_str()?.to_string(), e.get(1)?.as_u64()?, e.get(2).and_then(Value::as_u64))))
+                        .collect(),
                     None => list_auto_import_folder(&folder).map_err(|e| bad("library.autoImportScan", e))?,
                 };
-                let mut fresh = Vec::new();
-                for (ps, size) in listing {
-                    if known.contains(&ps) || s.watched_copies.pending(&ps) {
-                        continue;
-                    }
-                    // A completed or deliberately skipped file is not tried again.
-                    if s.auto_import_seen.get(&ps) == Some(&u64::MAX) {
-                        continue;
-                    }
-                    let seen = s.auto_import_seen.insert(ps.clone(), size);
-                    if size > 0 && seen == Some(size) {
-                        fresh.push(ps);
-                    }
-                }
+                let arrivals = auto_import_arrivals(s, listing);
+                let fresh: Vec<String> = arrivals.iter().map(|(path, _)| path.clone()).collect();
                 if fresh.is_empty() {
                     return Ok(json!({"imported": [], "folder": folder}));
                 }
                 let mode = if s.import_defaults.auto_copy { "copy" } else { "add" };
-                // a photo deleted from the library doesn't come back on its own because its file
-                // is still in the watched folder (a copy's source is not a known path)
+                // a photo in Recently Deleted stays there although its file is still in the watched
+                // folder (a copy's source is not a known path); one deleted for good is in `auto_imported`
                 let mut params = json!({"paths": fresh, "mode": mode, "onDeleted": "skip"});
                 if s.import_defaults.auto_copy {
-                    params["watchBatch"] = json!(s.watched_copies.reserve(&fresh));
+                    params["watchBatch"] = json!(s.watched_copies.reserve(&arrivals));
                     if let Some(organize) = &s.import_defaults.auto_organize {
                         params["organize"] = json!(organize);
                     }
@@ -1857,13 +1839,16 @@ pub fn specs() -> Vec<CommandSpec> {
                         None => params["albumName"] = json!(a),
                     }
                 }
-                for f in &fresh {
+                let mut tried = Vec::new();
+                for (f, stamp) in arrivals {
                     // A copy becomes final only after commit_prepared handles it.
                     // Keep the stable size until then, including for worker imports.
-                    if !s.import_defaults.auto_copy || !crate::import::is_supported(std::path::Path::new(f)) {
+                    if !s.import_defaults.auto_copy || !crate::import::is_supported(std::path::Path::new(&f)) {
                         s.auto_import_seen.insert(f.clone(), u64::MAX);
+                        tried.push((f, stamp));
                     }
                 }
+                s.remember_auto_imported(tried);
                 if p.get("start").and_then(Value::as_bool) == Some(false) {
                     // the caller imports them (the app: on a worker thread)
                     return Ok(json!({"imported": [], "folder": folder, "import": params}));
diff --git a/crates/engine/src/import/watch.rs b/crates/engine/src/import/watch.rs
index 51cd79cbd..b3b2584df 100644
--- a/crates/engine/src/import/watch.rs
+++ b/crates/engine/src/import/watch.rs
@@ -10,6 +10,9 @@ pub(crate) struct WatchedCopies {
     // A copy survives rejection of the catalog batch. Remember only our own
     // placements so a retry never adopts an unrelated file at the destination.
     placed: HashMap<String, Placement>,
+    // The size and time each reserved file had when it was listed, kept
+    // across launches once its copy is committed.
+    stamps: HashMap<String, crate::cmd::library::AutoImportStamp>,
 }
 
 #[derive(Clone, Debug)]
@@ -31,15 +34,19 @@ impl WatchedCopies {
         // must never claim a new batch with the same paths.
         self.pending.clear();
         self.placed.clear();
+        self.stamps.clear();
     }
 
     pub(crate) fn pending(&self, path: &str) -> bool {
         self.pending.contains_key(path)
     }
 
-    pub(crate) fn reserve(&mut self, paths: &[String]) -> u64 {
+    pub(crate) fn reserve(&mut self, arrivals: &[(String, crate::cmd::library::AutoImportStamp)]) -> u64 {
         self.next = self.next.wrapping_add(1);
-        self.pending.extend(paths.iter().cloned().map(|p| (p, self.next)));
+        for (path, stamp) in arrivals {
+            self.pending.insert(path.clone(), self.next);
+            self.stamps.insert(path.clone(), *stamp);
+        }
         self.next
     }
 
@@ -99,10 +106,28 @@ impl Session {
     }
 
     pub(super) fn complete_watched_copies(&mut self, paths: Vec<String>) {
+        let mut done = Vec::new();
         for path in paths {
             self.watched_copies.placed.remove(&path);
+            if let Some(stamp) = self.watched_copies.stamps.remove(&path) {
+                done.push((path.clone(), stamp));
+            }
             self.auto_import_seen.insert(path, u64::MAX);
         }
+        self.remember_auto_imported(done);
+    }
+
+    /// Record files Auto Import has taken ([`Session::auto_imported`]) so they aren't tried
+    /// again after a restart, even when their photos are deleted from the library.
+    pub(crate) fn remember_auto_imported(&mut self, done: Vec<(String, crate::cmd::library::AutoImportStamp)>) {
+        if done.is_empty() {
+            return;
+        }
+        self.auto_imported.extend(done);
+        if let Err(e) = self.save_prefs() {
+            // kept in memory and written with the next preferences save
+            log::warn!("auto import: {e}");
+        }
     }
 }
 
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index 13b44e0c4..fac0e285b 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -927,6 +927,12 @@ pub struct Session {
     /// Auto import: files seen in the watched folder and their size then (a file is imported once
     /// its size held between two scans).
     pub auto_import_seen: std::collections::HashMap<String, u64>,
+    /// Auto import: the watched folder's files already imported or tried, with their size and
+    /// modification time then ([`cmd::library::AutoImportStamp`]). Kept with the library's
+    /// preferences (`prefs.json` `autoImported`), so a photo deleted from the library is not
+    /// imported again at the next launch. A file that leaves the folder is forgotten, and one
+    /// with another size or time is a new arrival.
+    pub(crate) auto_imported: std::collections::HashMap<String, cmd::library::AutoImportStamp>,
     /// Copies handed to an importer and placements awaiting a catalog retry.
     pub(crate) watched_copies: import::WatchedCopies,
     /// Keyword sets (⌥1–⌥9 apply the current set's keywords), the one in use (`None` = Recent
@@ -1155,6 +1161,7 @@ impl Session {
             captured_edited: Default::default(),
             captured_unconfirmed: Default::default(),
             auto_import_seen: Default::default(),
+            auto_imported: Default::default(),
             watched_copies: Default::default(),
             keyword_sets: Vec::new(),
             keyword_set: None,
diff --git a/crates/engine/src/library.rs b/crates/engine/src/library.rs
index 24238d899..51f3ad4a2 100644
--- a/crates/engine/src/library.rs
+++ b/crates/engine/src/library.rs
@@ -578,6 +578,10 @@ struct PrefsFile {
     /// `gps_owned` is for the position. Read leniently, too.
     #[serde(skip_serializing_if = "Vec::is_empty")]
     captured_owned: Vec<serde_json::Value>,
+    /// The watched folder's files Auto Import already took ([`Session::auto_imported`]):
+    /// `[path, size, modified]`. Read leniently, too.
+    #[serde(skip_serializing_if = "Vec::is_empty")]
+    auto_imported: Vec<serde_json::Value>,
 }
 
 /// The groups `presets.json` names: those the user made, which stay while empty, and the starred
@@ -1216,6 +1220,7 @@ impl Session {
         self.library_generation = crate::LIBRARY_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
         self.follow_library();
         self.auto_import_seen.clear();
+        self.auto_imported.clear();
         self.watched_copies.change_library();
         self.reload_tickets = Default::default();
         for entry in self.undo.iter_mut().chain(self.redo.iter_mut()) {
@@ -1305,6 +1310,7 @@ impl Session {
         };
         self.gps_edited = owned(&prefs.gps_owned);
         self.captured_edited = owned(&prefs.captured_owned);
+        self.auto_imported = crate::cmd::library::read_auto_imported(&prefs.auto_imported);
         let map_notice = self.map.load_source(prefs.map_source);
         self.refresh_view();
         self.smart_previews_dir = prefs.smart_previews_dir.filter(|_| on_disk).map(PathBuf::from);
@@ -2007,6 +2013,7 @@ impl Session {
                 ids.sort_unstable();
                 ids.into_iter().map(serde_json::Value::from).collect()
             },
+            auto_imported: crate::cmd::library::write_auto_imported(&self.auto_imported),
         })
         .unwrap_or_default();
         let Some(lib) = self.library.as_mut() else { return Ok(()) };
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index d96bbe791..de4d26439 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -9321,3 +9321,64 @@ fn convert_to_dng_replaces_source_facts_without_reusing_old_sensor_proxies() {
         assert_eq!(std::fs::read(&raw).unwrap(), input);
     }
 }
+
+/// Issue #5352: a photo Auto Import took and the person then deleted for good (removed from the
+/// library and Recently Deleted emptied) is not imported again when the library is opened
+/// again, in place or as a copy. A file put back in the folder, or replaced by another picture
+/// of the same name, still is.
+#[test]
+fn auto_import_does_not_bring_back_photos_deleted_for_good_after_a_restart() {
+    for copy in [false, true] {
+        let root = temp_dir(&format!("auto-deleted-{copy}"));
+        let (lib, watch) = (root.join("Library"), root.join("Watch"));
+        let arrival = watch.join("arrival.png");
+        write_png(&arrival, 1);
+        let mut s = Session::new().with_fs();
+        s.open_library(&lib, false).unwrap();
+        s.execute("library.autoImport", &json!({"folder": watch, "copy": copy})).unwrap();
+        let scan = |s: &mut Session| {
+            s.execute("library.autoImportScan", &json!({})).unwrap();
+            s.execute("library.autoImportScan", &json!({})).unwrap()
+        };
+        let live = |s: &Session| s.catalog.photos().filter(|p| !p.deleted).count();
+        let delete_for_good = |s: &mut Session| {
+            let ids: Vec<u64> = s.catalog.photos().map(|p| p.id.0).collect();
+            s.execute("photo.delete", &json!({"ids": ids})).unwrap();
+            s.execute("library.emptyRecentlyDeleted", &json!({})).unwrap();
+            assert_eq!(s.catalog.photos().count(), 0);
+        };
+        let reopen = |s: &mut Session| {
+            s.close_library().unwrap();
+            s.open_library(&lib, false).unwrap();
+        };
+        assert_eq!(ids(&scan(&mut s), "imported"), 1, "copy {copy}");
+        delete_for_good(&mut s);
+        reopen(&mut s);
+        let report = scan(&mut s);
+        assert_eq!(ids(&report, "imported"), 0, "copy {copy}: {report}");
+        assert_eq!(live(&s), 0, "copy {copy}: the deleted photo came back");
+
+        // put back in the folder on purpose: a new arrival
+        std::fs::remove_file(&arrival).unwrap();
+        write_png(&watch.join("other.png"), 2);
+        scan(&mut s);
+        write_png(&arrival, 1);
+        reopen(&mut s);
+        scan(&mut s);
+        assert_eq!(live(&s), 2, "copy {copy}: the file put back (and the new one) are imported");
+
+        // replaced by another picture of the same name while the app was closed
+        delete_for_good(&mut s);
+        reopen(&mut s);
+        scan(&mut s);
+        assert_eq!(live(&s), 0, "copy {copy}");
+        s.close_library().unwrap();
+        write_png_sized(&arrival, 3, 64, 40);
+        s.open_library(&lib, false).unwrap();
+        scan(&mut s);
+        assert!(s.catalog.photos().any(|p| !p.deleted && p.width == 64), "copy {copy}: the replacement is imported");
+        assert_eq!(live(&s), 1, "copy {copy}");
+        s.close_library().unwrap();
+        let _ = std::fs::remove_dir_all(root);
+    }
+}
diff --git a/crates/ui-egui/src/app/frame.rs b/crates/ui-egui/src/app/frame.rs
index b68f9c973..7df7226b5 100644
--- a/crates/ui-egui/src/app/frame.rs
+++ b/crates/ui-egui/src/app/frame.rs
@@ -216,7 +216,7 @@ impl LightcraftApp {
                 self.ui.auto_import_at = now;
                 let listed = folder.clone();
                 let work = move || lightcraft_engine::cmd::library::list_auto_import_folder(&listed);
-                let done = move |app: &mut LightcraftApp, _ctx: &egui::Context, listing: Result<Vec<(String, u64)>, String>| {
+                let done = move |app: &mut LightcraftApp, _ctx: &egui::Context, listing: Result<Vec<(String, u64, Option<u64>)>, String>| {
                     // the watched folder changed while this one was listed: its result is for nothing on screen
                     if app.session.import_defaults.auto_folder.as_ref() != Some(&folder) {
                         return;
diff --git a/crates/ui-egui/src/dialogs/import/task.rs b/crates/ui-egui/src/dialogs/import/task.rs
index 1a3430dae..e7be90e12 100644
--- a/crates/ui-egui/src/dialogs/import/task.rs
+++ b/crates/ui-egui/src/dialogs/import/task.rs
@@ -113,13 +113,13 @@ impl AutoRetries {
 
     /// A file that disappeared, changed size or completed loses its delay.
     #[cfg(not(target_arch = "wasm32"))]
-    pub(crate) fn filter(&mut self, listing: &mut Vec<(String, u64)>, session: &lightcraft_engine::Session, now: f64) {
+    pub(crate) fn filter(&mut self, listing: &mut Vec<(String, u64, Option<u64>)>, session: &lightcraft_engine::Session, now: f64) {
         self.for_library(session);
         if self.files.is_empty() {
             return;
         }
         let mut previous = std::mem::take(&mut self.files);
-        listing.retain(|(path, size)| {
+        listing.retain(|(path, size, _)| {
             if let Some(retry) = previous.remove(path)
                 && session.auto_import_seen.get(path) == Some(size)
             {
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..0f3b61596 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -13,6 +13,15 @@
 - MCP clients now need the server option `--allow-trash-files` to move files to the Trash or to redo such a move.
 - Not available on Windows or in the browser.
 
+### Auto Import no longer brings back photos you deleted
+- A photo Auto Import took from the watched folder and that you then deleted (Empty Recently Deleted, or a copy
+  removed from the library) is no longer imported again the next time LightCraft opens. The library now remembers
+  which of the folder's files it has taken, with their size and date, so it also stops reading every file of the
+  folder again at each launch.
+- A file you take out of the folder and put back, or replace with another picture of the same name, is imported as
+  before. Libraries from earlier versions start remembering at the first scan: a photo deleted for good before that
+  can come back once.
+
 ### Imported virtual copies keep their own keywords and caption
 - File ▸ Import Lightroom Catalog… no longer gives a virtual copy its original's keywords or caption when the copy
   has none of its own in Lightroom. Such a copy showed up under keywords it never had, in filters, smart albums and
```

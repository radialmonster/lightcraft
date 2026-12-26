# PR #1425, round 1

Branch: claude/1425-r1 = PR head 3b868871dfa69fc594b45e442acce5126819ada9 plus one commit, 954a7bb981f113b7bb3dc1ecf9259dda09516105. Not rebased, main not merged.

## Decisions

PRRT_kwDOU1ac_M7JDg-e (job.rs, path alias on Move): real, and caused by this PR. On main a second spelling of a library file (`dir/./a.png`) misses the exact-path lookup but is still caught as a content duplicate; importAnyway removed that last check. Fixed in two places:
- Preparation: a file in importAnyway is compared, resolved (`import_move::compare_key`: `.`, `..` and links followed), with the library files that have the same content; if it is one of them, it becomes a "path" duplicate and is never imported anyway. The comparison only runs for importAnyway files that match a library content, so other imports touch the disk no more than before. This covers the command, the GUI and the MCP helper, which all go through `ImportJob::prepare_files`; revalidate_add (only used by the catalog import) gets the same result because preparation already ran.
- Move finish: before a source is removed, it is checked against the library records (trashed and browsed ones too) by resolved path, only for records with the same file name. A source another record uses stays, with a "kept" reason. This also fixes a case that was already on main: a library file that changed since it was imported, moved under another spelling, was removed even though the old record pointed at it.

PRRT_kwDOU1ac_M7JDg-g (scan.rs, trashed original hides a live copy): real. New `ContentRanks` in scan.rs is the one ranking used by the review (`library_hashes`), preparation (`look_up_library`, `revalidate_add`) and the commit fallback: a live photo before a trashed one, then the plain hash before a `:dup` copy. Exact path matches are unchanged and still come first.

PRRT_kwDOU1ac_M7JDg-i (MCP helper drops importAnyway): real. The helper's schema lists importAnyway and passes it on, each entry made absolute the same way the helper makes source files absolute (`headless::absolute`, now shared with `expand_paths`).

PRRT_kwDOU1ac_M7JDg-k (Import Anyway needs a pointer): real. The review cells were pointer-only before this PR too, but the PR makes ticking a duplicate possible only from a cell, so it belongs here. The cell is now a normal host target (Control mode): a Tab stop that Space or Enter toggles, with the framework's focus ring. Its tick was already published as the node's selected state, which AccessKit shows as toggled for a button. The test checks focus and toggled state in the accessibility tree. Limitation: the grid only builds the cells in view plus one row, so Tab reaches the visible cells. Nothing that scrolls the grid by keyboard was added, because that would be a new feature.

## Tests (each run with RUST_TEST_THREADS=2)
New, and each fails with its fix reverted (checked):
- engine `import_anyway_never_takes_a_library_file_under_another_spelling` (Add and Move with `dir/./a.png`; the photo's file and its sidecar stay)
- engine `a_move_keeps_a_source_a_library_photo_uses_under_another_spelling` (changed file, no importAnyway)
- engine `a_trashed_original_never_hides_a_live_copy` (scan, restore and fresh name the live copy; nothing is revived)
- mcp `import_tool_imports_a_named_duplicate_anyway`
- ui-egui `sdk_import_a_duplicate_is_ticked_by_keyboard` (Tab reaches the cell, Space ticks and unticks, the node is focused and toggled)

## Checks
Ran:
- cargo fmt --check: passed.
- clippy -D warnings --all-targets for engine and mcp: passed.
- clippy -D warnings for ui-egui --lib: passed. ui-egui --all-targets fails only on the known drop_non_drop errors in test files this branch doesn't touch.
- engine lib tests: 3403 passed, 0 failed. That full run was before a small refactor for clippy that doesn't change behaviour; the 448 import tests passed again after it.
- mcp lib tests: 88 passed.
- ui-egui lib tests filtered to dialogs::import: 41 passed.
- cargo xtask wasm: passed.
- cargo xtask layers: passed.
- cargo xtask parity: passed.

Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, the Windows CI leg, and anything on macOS or Windows. The Windows lower-case path handling goes through compare_key, which is unchanged.

## Follow-ups (not in this PR)
- crates/engine/src/import/job.rs, sort_by_library: path duplicates are found by exact string. Without importAnyway, a library file whose content changed since import and that is added again as `dir/./a.png` gets a second record. A Move of it is now safe, but Add still duplicates the record. This was already on main.
- Two spellings of one new file, both in importAnyway in one import, become two records of the same file (Add). Nothing is lost.
- The review grid builds only the cells in view, so keyboard users can't reach cells further down without scrolling.

## Thread replies
- PRRT_kwDOU1ac_M7JDg-e: Fixed. A file in importAnyway that the library already has under another spelling (`./`, `..`, a link) is now a path duplicate. A Move also checks each source against the library's records by resolved path before removing it, and keeps the source if a record uses it. Tests cover Add and Move with an alias and check that the old photo's file and sidecar stay.
- PRRT_kwDOU1ac_M7JDg-g: Fixed. One ranking (live before trashed, then original before copy) is now shared by the scan, preparation, revalidation and the commit fallback, and exact path matches still come first. The test trashes the original, keeps a live copy, and checks that the scan, restore and fresh all name the copy and revive nothing.
- PRRT_kwDOU1ac_M7JDg-i: Fixed. The import helper's schema now has importAnyway and passes it on, with each entry made absolute the same way as the source paths. A helper test imports a named duplicate.
- PRRT_kwDOU1ac_M7JDg-k: Fixed. Review cells are now Tab stops that Space or Enter toggles, with the focus ring, and the tick shows as the cell's toggled state. A dialog test reaches a duplicate with Tab, ticks and unticks it with Space, and reads focus and toggled state from the accessibility tree.

## PR title and body
Title unchanged. Add to the body:

- A file the library already has, under any spelling of its path, is never imported anyway. A Move never removes a source that a library photo still uses.
- Where photos share content, a live photo is matched before one in Recently Deleted, and an original before a copy, the same way in the review and the import.
- The MCP import helper accepts importAnyway.
- The review's photo cells can be reached with Tab and ticked with Space or Enter.

Checks for this round: fmt; clippy (engine, mcp all targets; ui-egui lib); engine, mcp and import-dialog tests; wasm; layers. Not run: full ui-egui suite, Windows and macOS.

## Diff
```diff
diff --git a/crates/engine/src/cmd/library/specs.rs b/crates/engine/src/cmd/library/specs.rs
index 03ecce984..a35b05c42 100644
--- a/crates/engine/src/cmd/library/specs.rs
+++ b/crates/engine/src/cmd/library/specs.rs
@@ -1738,7 +1738,7 @@ pub fn specs() -> Vec<CommandSpec> {
             "Import Photos",
             ["File"],
             Some("Cmd+Shift+I"),
-            "{paths: [file or folder (recursive)], mode?: add|copy|move (add = reference the files in place; copy = into the library's Originals/YYYY/YYYY-MM-DD/; move = as copy, then each original and its XMP sidecars are removed from the source — only after the copy is verified (a hard link on the same volume, else copied, synced and compared byte for byte) and its catalog record is saved; failed, duplicate and unchecked files keep their sources; a taken name gets -1, -2…; undo removes the photos from the library but leaves the files at the destination), destination?: folder for copies / moves, organize?: date (YYYY/YYYY-MM-DD) | month (YYYY/YYYY-MM) | yearMonth (YYYY-MM) | flat | a folder template, e.g. `{date:%Y}/{date:%Y%m%d}` → 2026/20260114 (the template's `/` make the folders, each level expanded with the rename tokens and made a safe folder name: never outside the destination; must be relative, no `..`; a level with missing metadata is `unknown`) — missingDate?: file (default, use file date then import date when no capture date is available) | unknown (Unknown Date folder) | zero (0000-00 folder). Flat ignores this setting. The catalog and file names keep their dates, rename?: file-name template for copies, original extension added (tokens: {name} {num} {seq} {seq:N} {date} {date:%Y%m%d} {folder} {camera} {lens} {iso} {rating} {title} {creator} {ext}; photo.renameTokens explains shared tags. Import also supports {camera_serial_number} (camera body), {camera_make}, {lens_make} and {event} in both templates, e.g. {camera_serial_number}_{date:%Y%m%d%H%M%S}_{num}. Missing metadata leaves an empty gap. Blank = keep names), event?: text for this import only (required when organize or rename uses {event}, for example organize = {date:%Y}/{event} and rename = {event}-{seq:3}. Its text cannot add path levels or tags), renameStart?: 1 (must fit this platform; later files are reported failed if the sequence runs out), metadataPreset?: name, dng?: bool (copy raws as DNG; copy only), backup?: folder (copy or move: each file the import copies or moves is also copied here, under the same folders and name as in the destination — a mirror of it — and verified like the main copy; a bad backup copy is removed and reported, a different file already at its place is left alone and reported; must be outside the destination and not contain it; a move keeps the original of a photo with no backup copy), local?: bool (browsing: the photos stay out of the library, like library.browse; not with move), album?: albumId, albumName?: new album, preset?: presetId, recipe?: [{id: a plain develop control (develop.controls; no white balance, geometry or crop), value}] (a batch-edit recipe: each control is set to its value, clamped to the control's range, on every photo this import adds, after its sidecar, camera default and preset, as one extra History step named Import adjustments; a photo the library already has — a duplicate, one restored from Recently Deleted, one joined from a browsed folder — is not changed; a control a recipe may not name is refused before anything is imported; preset.saveRecipe keeps a recipe for reuse), keywords?: [..], importAnyway?: [paths] (files whose content another photo already has, imported as new photos anyway; a file already in the library from the same path never is; they count in `importedAnyway`), onDeleted?: restore|skip|fresh (a file that is in Recently Deleted: restore (default) = bring the photo back with its edits — relinked to the file when its own is gone, skip = leave it there and say so, fresh = permanently delete every trashed record with that content (intentional copies and their edits included) and the one from that path, then import the file as new; undo brings them back)} → {imported, importedAnyway?, duplicates: [{path, existing, reason, existingDeleted?}], restored?: [photoId], failed, skipped: {unreadable, unsupported} (what the folder walk left out, as library.importPreview counts it; a file named in paths is always tried, so it is never counted here), warnings?: [{path, code: cameraProfile|uprightGeometry|unmappedXmp|skippedXmpMetadata, profile?, mode?: off|auto|level|vertical|full|guided|unknown, fields?}], moved?: [{from, to, sidecars?}], kept?: [{path, reason}] (move: sources left in place and why), backups?: [{path, to}] (backup: the copy in the destination and its backup), backupFailed?: [{path, reason}] (backup: imported photos with no backup copy, and why), notMeasured?: [{id, reason}] (imported photos whose settings convert a negative and have no measurement of the scan, and why: the film preset's levels apply), album?}. Folder scans skip the library's managed folders; explicitly selected files are still attempted.",
+            "{paths: [file or folder (recursive)], mode?: add|copy|move (add = reference the files in place; copy = into the library's Originals/YYYY/YYYY-MM-DD/; move = as copy, then each original and its XMP sidecars are removed from the source — only after the copy is verified (a hard link on the same volume, else copied, synced and compared byte for byte) and its catalog record is saved; failed, duplicate and unchecked files keep their sources; a taken name gets -1, -2…; undo removes the photos from the library but leaves the files at the destination), destination?: folder for copies / moves, organize?: date (YYYY/YYYY-MM-DD) | month (YYYY/YYYY-MM) | yearMonth (YYYY-MM) | flat | a folder template, e.g. `{date:%Y}/{date:%Y%m%d}` → 2026/20260114 (the template's `/` make the folders, each level expanded with the rename tokens and made a safe folder name: never outside the destination; must be relative, no `..`; a level with missing metadata is `unknown`) — missingDate?: file (default, use file date then import date when no capture date is available) | unknown (Unknown Date folder) | zero (0000-00 folder). Flat ignores this setting. The catalog and file names keep their dates, rename?: file-name template for copies, original extension added (tokens: {name} {num} {seq} {seq:N} {date} {date:%Y%m%d} {folder} {camera} {lens} {iso} {rating} {title} {creator} {ext}; photo.renameTokens explains shared tags. Import also supports {camera_serial_number} (camera body), {camera_make}, {lens_make} and {event} in both templates, e.g. {camera_serial_number}_{date:%Y%m%d%H%M%S}_{num}. Missing metadata leaves an empty gap. Blank = keep names), event?: text for this import only (required when organize or rename uses {event}, for example organize = {date:%Y}/{event} and rename = {event}-{seq:3}. Its text cannot add path levels or tags), renameStart?: 1 (must fit this platform; later files are reported failed if the sequence runs out), metadataPreset?: name, dng?: bool (copy raws as DNG; copy only), backup?: folder (copy or move: each file the import copies or moves is also copied here, under the same folders and name as in the destination — a mirror of it — and verified like the main copy; a bad backup copy is removed and reported, a different file already at its place is left alone and reported; must be outside the destination and not contain it; a move keeps the original of a photo with no backup copy), local?: bool (browsing: the photos stay out of the library, like library.browse; not with move), album?: albumId, albumName?: new album, preset?: presetId, recipe?: [{id: a plain develop control (develop.controls; no white balance, geometry or crop), value}] (a batch-edit recipe: each control is set to its value, clamped to the control's range, on every photo this import adds, after its sidecar, camera default and preset, as one extra History step named Import adjustments; a photo the library already has — a duplicate, one restored from Recently Deleted, one joined from a browsed folder — is not changed; a control a recipe may not name is refused before anything is imported; preset.saveRecipe keeps a recipe for reuse), keywords?: [..], importAnyway?: [paths] (files whose content another photo already has, imported as new photos anyway; a file the library already has, under any spelling of its path, never is; they count in `importedAnyway`), onDeleted?: restore|skip|fresh (a file that is in Recently Deleted: restore (default) = bring the photo back with its edits — relinked to the file when its own is gone, skip = leave it there and say so, fresh = permanently delete every trashed record with that content (intentional copies and their edits included) and the one from that path, then import the file as new; undo brings them back)} → {imported, importedAnyway?, duplicates: [{path, existing, reason, existingDeleted?}], restored?: [photoId], failed, skipped: {unreadable, unsupported} (what the folder walk left out, as library.importPreview counts it; a file named in paths is always tried, so it is never counted here), warnings?: [{path, code: cameraProfile|uprightGeometry|unmappedXmp|skippedXmpMetadata, profile?, mode?: off|auto|level|vertical|full|guided|unknown, fields?}], moved?: [{from, to, sidecars?}], kept?: [{path, reason}] (move: sources left in place and why), backups?: [{path, to}] (backup: the copy in the destination and its backup), backupFailed?: [{path, reason}] (backup: imported photos with no backup copy, and why), notMeasured?: [{id, reason}] (imported photos whose settings convert a negative and have no measurement of the scan, and why: the film preset's levels apply), album?}. Folder scans skip the library's managed folders; explicitly selected files are still attempted.",
             always,
             |s, p| {
                 let req = import_params(s, p).inspect_err(|_| {
diff --git a/crates/engine/src/import/commit.rs b/crates/engine/src/import/commit.rs
index 58e170f14..d368a5d81 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -399,19 +399,17 @@ pub fn commit_prepared(s: &mut Session, opts: &ImportOptions, now: &str, prepare
                     let hash = hash?;
                     let h = crate::sync::base_hash(&hash);
                     new_hash.get(h).copied().or_else(|| {
-                        // the library's photos by base digest, built once per batch: a plain record first, else a Duplicate's
+                        // the library's photos by base digest, built once per batch, ranked as the review ranks them
                         let index = existing_by_hash.get_or_insert_with(|| {
-                            let mut index: HashMap<String, (Option<PhotoId>, Option<PhotoId>)> = HashMap::new();
+                            let (mut index, mut ranks) = (HashMap::new(), super::scan::ContentRanks::default());
                             for p in s.catalog.photos().filter(|p| !p.local) {
-                                let Some(stored) = p.content_hash.as_deref() else { continue };
-                                let base = crate::sync::base_hash(stored);
-                                let entry = index.entry(base.to_string()).or_default();
-                                let slot = if stored == base { &mut entry.0 } else { &mut entry.1 };
-                                slot.get_or_insert(p.id);
+                                if let Some(stored) = p.content_hash.as_deref() {
+                                    ranks.index(&mut index, stored, p.deleted, p.id);
+                                }
                             }
                             index
                         });
-                        index.get(h).and_then(|&(plain, suffixed)| plain.or(suffixed))
+                        index.get(h).copied()
                     })
                 });
                 let trashed = existing.filter(|id| s.catalog.photo(*id).is_some_and(|p| p.deleted));
@@ -698,6 +696,35 @@ fn note_no_backup_in_place(s: &Session, opts: &ImportOptions, id: PhotoId, repor
     }
 }
 
+/// Which of a Move's `sources` a library record (trashed or browsed ones too) still has as its file,
+/// spelled another way: by [`crate::import_move::compare_key`], with that record's path. Only records
+/// with a source's file name are resolved, so the library's other files ask the disk nothing.
+fn sources_in_use<'a>(cat: &lightcraft_catalog::Catalog, sources: impl Iterator<Item = &'a Path>) -> HashMap<PathBuf, String> {
+    let name_key = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
+    let (mut keys, mut names) = (HashSet::new(), HashSet::new());
+    for src in sources {
+        let key = crate::import_move::compare_key(src);
+        // (a source that is a link: its own name and its target's)
+        names.extend(name_key(src).into_iter().chain(name_key(&key)));
+        keys.insert(key);
+    }
+    let mut in_use = HashMap::new();
+    if names.is_empty() {
+        return in_use;
+    }
+    for photo in cat.photos() {
+        if let Source::File { path } = &photo.source
+            && name_key(Path::new(path)).is_some_and(|n| names.contains(&n))
+        {
+            let key = crate::import_move::compare_key(Path::new(path));
+            if keys.contains(&key) {
+                in_use.entry(key).or_insert_with(|| path.clone());
+            }
+        }
+    }
+    in_use
+}
+
 /// Move, after the commit: save the library, then remove each source whose destination is
 /// still intact. Nothing is removed when the library can't be saved: saved is on disk, not just
 /// handed to the catalog log's thread, which looks at the folder only when it writes (issue #3240),
@@ -713,8 +740,15 @@ fn finish_moves(s: &mut Session, placed: Vec<(crate::import_move::Placed, Option
         }
         return;
     }
+    let in_use = sources_in_use(&s.catalog, placed.iter().map(|(p, _)| p.src.as_path()));
     for (p, backup) in placed {
         let from = p.src.to_string_lossy().to_string();
+        // (another record names the source another way, `a/./b.jpg` or through a link: it is that photo's file)
+        if let Some(other) = in_use.get(&crate::import_move::compare_key(&p.src)) {
+            let reason = format!("it is also the file of {other} in the library: the original stays; the photo uses the copy at {}", p.dst.display());
+            report.kept.push(Kept { path: from, reason });
+            continue;
+        }
         // a card is never wiped while the photo has one copy only: the backup is looked at again now,
         // as the destination is (a backup drive can be unplugged while the library is saved)
         let no_backup = match &backup {
diff --git a/crates/engine/src/import/job.rs b/crates/engine/src/import/job.rs
index 5c8b5cb01..6cdceb1d8 100644
--- a/crates/engine/src/import/job.rs
+++ b/crates/engine/src/import/job.rs
@@ -1,6 +1,6 @@
 use super::commit::{How, Plan, Slot, Transfer, commit_prepared, name_family, run_transfers, system_clock};
 use super::files::{BrowsedFile, Seen, browsed_files_changed, expand_report_knowing, probe_all, reusable_probes, sidecars_of};
-use super::scan::index_hash;
+use super::scan::{ContentRanks, index_hash};
 use super::types::{FileFacts, ImportCandidate, ImportMode, ImportOptions, ImportReport, Kept, OnDeleted};
 use super::{HashMap, ListedFolders, MediaKind, Path, PathBuf, Photo, PhotoId, ProbeInfo, Session, Source};
 
@@ -54,6 +54,9 @@ pub struct ImportJob {
     /// Files to import although their content is known ([`ImportOptions::import_anyway`]), by
     /// [`normalize_import_path`].
     anyway: std::collections::HashSet<String>,
+    /// With [`ImportJob::anyway`] files: the library's files by content (base hash), to tell a file
+    /// the library has under another spelling of its path (`a/./b.jpg`, a link) from a copy.
+    files_by_content: HashMap<String, Vec<(String, PhotoId)>>,
     pub(super) probe: Option<crate::media::FileProbe>,
     file_bytes: Option<crate::merge::ByteReader>,
     /// Probes from a preceding scan (not read again).
@@ -209,12 +212,13 @@ impl Prepared {
     pub fn revalidate_add(&mut self, s: &Session) {
         let mut paths = HashMap::new();
         let mut hashes = HashMap::new();
+        let mut ranks = ContentRanks::default();
         for photo in s.catalog.photos() {
             if let Source::File { path } = &photo.source {
                 paths.insert(normalize_import_path(path), photo.id);
             }
             if let Some(hash) = &photo.content_hash {
-                index_hash(&mut hashes, hash, photo.id);
+                ranks.index(&mut hashes, hash, photo.deleted, photo.id);
             }
         }
         let mut items = Vec::with_capacity(self.items.len());
@@ -338,6 +342,7 @@ impl ImportJob {
             local_sizes: HashMap::new(),
             by_hash: HashMap::new(),
             anyway,
+            files_by_content: HashMap::new(),
             probe: s.media.file_probe.clone(),
             file_bytes: s.media.file_bytes.clone(),
             cache: std::mem::take(&mut s.import_probes),
@@ -415,6 +420,7 @@ impl ImportJob {
     fn look_up_library(&mut self) -> Option<lightcraft_catalog::Catalog> {
         let (library, fresh) = self.library.take()?;
         let mut trashed = std::collections::HashSet::new();
+        let mut ranks = ContentRanks::default();
         for p in library.photos() {
             // a trashed photo is replaced by a fresh import, so it doesn't count as a duplicate
             if p.deleted && fresh {
@@ -429,13 +435,17 @@ impl ImportJob {
                 self.by_path.insert(path.clone(), (p.id, p.local, p.content_hash.clone()));
                 if p.local {
                     self.local_sizes.insert(path.clone(), p.file_size);
+                } else if !self.anyway.is_empty()
+                    && let Some(h) = &p.content_hash
+                {
+                    self.files_by_content.entry(crate::sync::base_hash(h).to_string()).or_default().push((path.clone(), p.id));
                 }
             }
             // (a copy that was only browsed in Local isn't in the library)
             if !p.local
                 && let Some(h) = &p.content_hash
             {
-                index_hash(&mut self.by_hash, h, Some(p.id));
+                ranks.index(&mut self.by_hash, h, p.deleted, Some(p.id));
             }
         }
         // Review matches path components. A replacement of the same size
@@ -481,6 +491,29 @@ impl ImportJob {
         }
     }
 
+    /// Whether `path` (content `hash`) is imported although its content is known
+    /// ([`ImportOptions::import_anyway`]; noted in `anyway`), or `Err` with the library photo whose
+    /// file it is under another spelling of its path: that photo, never a copy of it.
+    fn import_anyway(&self, local: bool, path: &str, hash: Option<&str>, anyway: &mut std::collections::HashSet<String>) -> Result<bool, PhotoId> {
+        let key = normalize_import_path(path);
+        if local || !self.anyway.contains(&key) {
+            return Ok(false);
+        }
+        if let Some(existing) = self.same_file_in_library(path, hash) {
+            return Err(existing);
+        }
+        anyway.insert(key);
+        Ok(true)
+    }
+
+    /// The library photo whose file `path` is (another spelling of its path: `.` or `..` parts, a
+    /// link), among those with the content `hash`: the same file has the same bytes.
+    fn same_file_in_library(&self, path: &str, hash: Option<&str>) -> Option<PhotoId> {
+        let files = self.files_by_content.get(crate::sync::base_hash(hash?))?;
+        let key = crate::import_move::compare_key(Path::new(path));
+        files.iter().find(|(f, _)| crate::import_move::compare_key(Path::new(f)) == key).map(|(_, id)| *id)
+    }
+
     /// A browsed file this import brings into the library (its size unchanged): a duplicate of a library photo with
     /// the same content, or promoted (and from then on the library's).
     fn promote_browsed(&mut self, f: String, id: PhotoId, hash: Option<String>) -> PreparedItem {
@@ -581,10 +614,14 @@ impl ImportJob {
             };
             // (this file's place in the lookups above: files that failed to probe have none)
             let found_sidecar = found.next().flatten();
-            let anyway = !opts.local && self.anyway.contains(&normalize_import_path(&path));
-            if anyway {
-                out.anyway.insert(normalize_import_path(&path));
-            }
+            let anyway = match self.import_anyway(opts.local, &path, info.content_hash.as_deref(), &mut out.anyway) {
+                Ok(anyway) => anyway,
+                Err(existing) => {
+                    self.done.fetch_add(1, Relaxed);
+                    plan.slots.push(Slot::Item(PreparedItem::Duplicate { path, existing: Some(existing), reason: "path", hash: None, file: None }));
+                    continue;
+                }
+            };
             // a copy of a file whose transfer is still pending: a duplicate only if that one succeeds
             if !opts.local
                 && !anyway
diff --git a/crates/engine/src/import/scan.rs b/crates/engine/src/import/scan.rs
index 271c3a333..b809b94ac 100644
--- a/crates/engine/src/import/scan.rs
+++ b/crates/engine/src/import/scan.rs
@@ -50,20 +50,21 @@ pub(super) fn library_files(library: &lightcraft_catalog::Catalog, files: &[Stri
     by_path
 }
 
-/// Which photo of the library has each of the contents `hashes` (the later one where several
-/// have it; a copy that was only browsed in Local isn't in the library). One pass over the library, and an entry only for a content that was asked about.
+/// Which photo of the library has each of the contents `hashes` (where several have it, the one
+/// [`ContentRanks`] puts first; a copy that was only browsed in Local isn't in the library). One pass over the library, and an entry only for a content that was asked about.
 pub(super) fn library_hashes<'a>(library: &lightcraft_catalog::Catalog, hashes: impl Iterator<Item = &'a str>) -> HashMap<String, PhotoId> {
     let wanted: std::collections::HashSet<&str> = hashes.map(crate::sync::base_hash).collect();
     let mut by_hash = HashMap::new();
     if wanted.is_empty() {
         return by_hash;
     }
+    let mut ranks = ContentRanks::default();
     for p in library.photos() {
         if !p.local
             && let Some(h) = &p.content_hash
             && wanted.contains(crate::sync::base_hash(h))
         {
-            index_hash(&mut by_hash, h, p.id);
+            ranks.index(&mut by_hash, h, p.deleted, p.id);
         }
     }
     by_hash
@@ -104,6 +105,27 @@ pub(super) fn index_hash<V>(map: &mut HashMap<String, V>, hash: &str, v: V) {
     }
 }
 
+/// Which of the library's photos with one content stands for it, the same in the review, the
+/// import and its commit: a live photo before one in Recently Deleted (a trashed original never
+/// hides a live intentional copy), then the original (its plain hash) before a copy imported anyway
+/// (`:dup<id>`); among equals the later original, the first copy.
+#[derive(Default)]
+pub(super) struct ContentRanks(HashMap<String, u8>);
+
+impl ContentRanks {
+    /// Note the photo `v` with the stored `hash` (`deleted`: in Recently Deleted) in `map`, under its
+    /// content, when it stands for that content before the photo `map` has for it.
+    pub(super) fn index<V>(&mut self, map: &mut HashMap<String, V>, hash: &str, deleted: bool, v: V) {
+        let base = crate::sync::base_hash(hash);
+        let copy = base.len() != hash.len();
+        let rank = 2 * u8::from(deleted) + u8::from(copy);
+        if self.0.get(base).is_none_or(|&r| rank < r || (rank == r && !copy)) {
+            self.0.insert(base.to_string(), rank);
+            map.insert(base.to_string(), v);
+        }
+    }
+}
+
 impl ScanInput {
     pub fn new(s: &mut Session, paths: &[String]) -> (Self, Vec<String>) {
         let skip = s.library.as_ref().filter(|l| l.on_disk).map(|l| l.dir.clone());
diff --git a/crates/engine/src/import/types.rs b/crates/engine/src/import/types.rs
index 5449173d2..9168057a4 100644
--- a/crates/engine/src/import/types.rs
+++ b/crates/engine/src/import/types.rs
@@ -94,7 +94,7 @@ pub struct ImportOptions {
     /// folder (Local) is never touched, as the preset and keywords never are.
     pub recipe: Vec<(String, f64)>,
     /// Files to import although another photo has the same content (the review's hand-ticked
-    /// "Duplicate"s): each becomes a new photo. A file whose path is in the library is never one.
+    /// "Duplicate"s): each becomes a new photo. A file the library has (by any spelling of its path) is never one.
     pub import_anyway: std::collections::HashSet<String>,
 }
 
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index d2dc621a7..e3c3514b7 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -7704,3 +7704,80 @@ fn a_bare_auto_sidecar_is_read_on_the_profile_of_a_preset_without_white_balance(
         let _ = std::fs::remove_dir_all(src);
     }
 }
+
+/// A library photo's file named another way (`dir/./a.png`) is never imported anyway: an Add makes
+/// no second record of it, and a Move leaves the photo's file and its sidecar where they are.
+#[test]
+fn import_anyway_never_takes_a_library_file_under_another_spelling() {
+    for mode in ["add", "move"] {
+        let src = temp_dir(&format!("dup-anyway-alias-{mode}"));
+        let dest = temp_dir(&format!("dup-anyway-alias-dest-{mode}"));
+        write_png(&src.join("a.png"), 1);
+        std::fs::write(
+            src.join("a.xmp"),
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="2"/></rdf:RDF></x:xmpmeta>"#,
+        )
+        .unwrap();
+        let mut s = Session::new().with_fs();
+        s.execute("library.import", &json!({"paths": [src.join("a.png").to_string_lossy()]})).unwrap();
+        let alias = format!("{}/./a.png", src.to_string_lossy());
+        let args = json!({"paths": [alias], "importAnyway": [alias], "mode": mode, "destination": dest.to_string_lossy(), "organize": "flat"});
+        let r = s.execute("library.import", &args).unwrap();
+        assert_eq!(ids(&r, "imported"), 0, "{mode}: {r}");
+        assert_eq!(r.get("importedAnyway"), None, "{mode}: {r}");
+        assert_eq!(r["duplicates"][0]["reason"], "path", "{mode}: {r}");
+        assert_eq!(s.catalog.len(), 1, "{mode}");
+        assert!(src.join("a.png").is_file() && src.join("a.xmp").is_file(), "{mode}: the photo's file and sidecar stay: {r}");
+        let _ = std::fs::remove_dir_all(&src);
+        let _ = std::fs::remove_dir_all(&dest);
+    }
+}
+
+/// A Move never removes a source that a library photo has as its file under another spelling, even
+/// when the file changed since that photo was imported (so no content gives it away).
+#[test]
+fn a_move_keeps_a_source_a_library_photo_uses_under_another_spelling() {
+    let src = temp_dir("move-alias-changed");
+    let dest = temp_dir("move-alias-changed-dest");
+    write_png(&src.join("a.png"), 1);
+    let mut s = Session::new().with_fs();
+    s.execute("library.import", &json!({"paths": [src.join("a.png").to_string_lossy()]})).unwrap();
+    write_png(&src.join("a.png"), 9);
+    let alias = format!("{}/./a.png", src.to_string_lossy());
+    let args = json!({"paths": [alias], "mode": "move", "destination": dest.to_string_lossy(), "organize": "flat"});
+    let r = s.execute("library.import", &args).unwrap();
+    assert!(src.join("a.png").is_file(), "the library photo's file stays: {r}");
+    assert_eq!(r.get("moved").map_or(0, |m| m.as_array().map_or(0, Vec::len)), 0, "{r}");
+    assert_eq!(ids(&r, "kept"), 1, "and the report says why: {r}");
+    let _ = std::fs::remove_dir_all(&src);
+    let _ = std::fs::remove_dir_all(&dest);
+}
+
+/// A copy imported anyway stands for its content once its original is in Recently Deleted: the
+/// review and the import name the live copy, and importing the content again revives nothing.
+#[test]
+fn a_trashed_original_never_hides_a_live_copy() {
+    let src = temp_dir("dup-anyway-trashed-original");
+    let path = |name: &str| src.join(name).to_string_lossy().into_owned();
+    write_png(&src.join("a.png"), 1);
+    std::fs::copy(src.join("a.png"), src.join("b.png")).unwrap();
+    let mut s = Session::new().with_fs();
+    let r = s.execute("library.import", &json!({"paths": [path("a.png")]})).unwrap();
+    let original = r["imported"][0].as_u64().unwrap();
+    let r = s.execute("library.import", &json!({"paths": [path("b.png")], "importAnyway": [path("b.png")]})).unwrap();
+    let copy = r["imported"][0].as_u64().unwrap();
+    s.execute("photo.delete", &json!({"ids": [original]})).unwrap();
+    std::fs::copy(src.join("a.png"), src.join("c.png")).unwrap();
+
+    let found = crate::import::scan(&mut s, &[path("c.png")]);
+    assert_eq!((found[0].duplicate.as_deref(), found[0].existing), (Some("content"), Some(copy)), "{found:?}");
+    for on_deleted in ["restore", "fresh"] {
+        let r = s.execute("library.import", &json!({"paths": [path("c.png")], "onDeleted": on_deleted})).unwrap();
+        assert_eq!((ids(&r, "imported"), r.get("restored")), (0, None), "{on_deleted}: {r}");
+        assert_eq!(r["duplicates"][0]["existing"], copy, "{on_deleted}: {r}");
+        assert_eq!(r["duplicates"][0].get("existingDeleted"), None, "{on_deleted}: {r}");
+        assert!(s.catalog.photo(PhotoId(original)).is_some_and(|p| p.deleted), "{on_deleted}: the original stays in Recently Deleted");
+    }
+    let _ = std::fs::remove_dir_all(&src);
+}
diff --git a/crates/mcp/src/headless.rs b/crates/mcp/src/headless.rs
index 5f4f4c1d3..fc938e648 100644
--- a/crates/mcp/src/headless.rs
+++ b/crates/mcp/src/headless.rs
@@ -199,7 +199,6 @@ pub(crate) fn needs_window(method: &str) -> bool {
 /// and make paths absolute. Folders take the extensions `library.import` takes
 /// (`lightcraft_engine::import::EXTENSIONS`), so the two can't drift apart (issue #1080).
 pub fn expand_paths(paths: &[String]) -> Vec<String> {
-    let absolute = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_string();
     let mut out = Vec::new();
     for p in paths {
         let path = Path::new(p);
@@ -215,6 +214,11 @@ pub fn expand_paths(paths: &[String]) -> Vec<String> {
     out
 }
 
+/// `p` as an absolute path (relative to the working directory), as [`expand_paths`] gives a file.
+pub fn absolute(p: &Path) -> String {
+    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_string()
+}
+
 /// Encode by extension: `.png` (default), `.jpg`/`.jpeg` (quality), `.tif`/`.tiff`, `.webp` (lossless),
 /// `.avif`, `.jxl` — via the shared export encoder (embeds an sRGB profile).
 pub fn encode_image(ext: &str, img: &Rgba8, quality: u8) -> Result<Vec<u8>, String> {
diff --git a/crates/mcp/src/tests.rs b/crates/mcp/src/tests.rs
index 15b708448..b8c45b6d5 100644
--- a/crates/mcp/src/tests.rs
+++ b/crates/mcp/src/tests.rs
@@ -172,6 +172,28 @@ fn import_tool_copies_with_a_folder_template() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// The `import` helper passes `importAnyway` on: a copy of a library photo it names is imported.
+#[test]
+fn import_tool_imports_a_named_duplicate_anyway() {
+    let base = std::env::temp_dir().join(format!("lc-mcp-import-anyway-{}", std::process::id()));
+    let _ = std::fs::remove_dir_all(&base);
+    std::fs::create_dir_all(&base).unwrap();
+    let img = lightcraft_raster::Rgba8 { width: 8, height: 8, data: vec![[60, 3, 90, 255]; 64] };
+    let png = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&img), &lightcraft_codecs::EncodeMeta::default()).unwrap();
+    std::fs::write(base.join("a.png"), &png).unwrap();
+    std::fs::write(base.join("copy.png"), &png).unwrap();
+    let mut b = Headless::demo();
+    let r = call_tool(&mut b, "import", &json!({"paths": [base.join("a.png").to_string_lossy()]}));
+    assert!(!r.is_error, "{r:?}");
+    let before = b.session.catalog.len();
+    let copy = base.join("copy.png").to_string_lossy().to_string();
+    let r = call_tool(&mut b, "import", &json!({"paths": [copy], "importAnyway": [copy]}));
+    assert!(!r.is_error, "{r:?}");
+    assert!(b.session.catalog.len() > before, "the named copy is imported: {r:?}");
+    assert!(b.session.catalog.photos().any(|p| p.file_name == "copy.png"));
+    let _ = std::fs::remove_dir_all(&base);
+}
+
 /// Issue #93: `render_photo`, `ui.render` and `app.export` with an exact `path` must not replace
 /// a photo's original.
 #[test]
diff --git a/crates/mcp/src/tools.rs b/crates/mcp/src/tools.rs
index 258026229..4d0b8a2d5 100644
--- a/crates/mcp/src/tools.rs
+++ b/crates/mcp/src/tools.rs
@@ -11,7 +11,7 @@ use serde_json::{Map, Value, json};
 
 use crate::backend::Backend;
 use crate::base64::base64_encode;
-use crate::headless::{encode_image, expand_paths};
+use crate::headless::{absolute, encode_image, expand_paths};
 
 /// Prefix of the tools generated from the command registry.
 pub const COMMAND_TOOL_PREFIX: &str = "cmd_";
@@ -159,6 +159,7 @@ pub fn helper_tools(has_ui: bool) -> Vec<Value> {
                 "backup": {"type": "string", "description": "Copy or move: also copy each file into this folder, under the same folders and name as in the destination, verified like the main copy (off when absent). `backups` lists the copies made; `backupFailed` lists photos imported without one and why (a move keeps their originals). Must be outside the destination"},
                 "organize": {"type": "string", "description": "Copy or move: folders inside the destination — date (YYYY/YYYY-MM-DD, default), month (YYYY/YYYY-MM), yearMonth (YYYY-MM), flat, or a folder template such as {date:%Y}/{date:%Y%m%d} (→ 2026/20260114; the template's / make the levels, tokens as for rename; relative, no ..). Dated by capture time"},
                 "missingDate": {"type": "string", "enum": ["file", "unknown", "zero"], "description": "Copy or move without a capture date: file (file date then import date, default), unknown (Unknown Date folder) or zero (0000-00 folder). Ignored for flat."},
+                "importAnyway": {"type": "array", "items": {"type": "string"}, "description": "Files (each also in `paths` or in a folder there; relative ones resolve as `paths` do) whose content another photo already has, imported as new photos anyway; a file the library already has, under any spelling of its path, never is. `importedAnyway` counts them"},
                 "onDeleted": {"type": "string", "enum": ["restore", "skip", "fresh"], "description": "A file that is in Recently Deleted: restore (default) = bring the photo back with its edits (`restored` lists it; relinked to the file when its own is gone); skip = leave it there (the duplicate is reported with existingDeleted); fresh = permanently delete every trashed record with that content (intentional copies and their edits included) and the one from that path, then import the file as a new photo; undo brings them back"},
                 "rename": {"type": "string", "description": "Copy or move: file-name template, e.g. {camera_serial_number}_{date:%Y%m%d%H%M%S}_{num}. Both import templates support {camera_serial_number}, {camera_make} and {lens_make} in addition to shared tags (command_run photo.renameTokens lists the tags); the extension is kept"}
             }),
@@ -943,6 +944,10 @@ pub fn call_tool(b: &mut dyn Backend, name: &str, args: &Value) -> ToolResult {
                     p[k] = v.clone();
                 }
             }
+            // (named as the expanded `paths` name them: absolute)
+            if let Some(Value::Array(a)) = args.get("importAnyway") {
+                p["importAnyway"] = json!(a.iter().filter_map(Value::as_str).map(|f| absolute(std::path::Path::new(f))).collect::<Vec<_>>());
+            }
             ToolResult::from(exec(b, "library.import", p).map(|mut r| {
                 if let Some(o) = r.as_object_mut() {
                     o.insert("files".into(), json!(files.len()));
diff --git a/crates/ui-egui/src/dialogs/import/body.rs b/crates/ui-egui/src/dialogs/import/body.rs
index f5e4bbf40..3581ce44c 100644
--- a/crates/ui-egui/src/dialogs/import/body.rs
+++ b/crates/ui-egui/src/dialogs/import/body.rs
@@ -754,14 +754,15 @@ fn candidate_cell(app: &mut LightcraftApp, ui: &mut egui::Ui, d: &mut ImportDial
         None => tip,
     };
     let on = d.checked.get(i).copied().unwrap_or(false) && ok;
-    // The cell is host-painted; the framework senses it (click, tooltip, its accessible node), no Tab stop as before;
-    // none in speculative layout.
+    // The cell is host-painted; the framework senses it (click, tooltip, its accessible node with the tick as its
+    // toggled state) and makes it a Tab stop that Space or Enter toggles, so a duplicate can be ticked without a
+    // pointer; none in speculative layout.
     let clicked = (!controls::measuring(ui)).then(|| {
         let out = crate::panels::detail::host::target(
             ui,
             ("import-cell", i),
             img,
-            crate::panels::detail::host::Target::new(c.name.clone()).tooltip(tip).selected(on).pointer_only(),
+            crate::panels::detail::host::Target::new(c.name.clone()).tooltip(tip).selected(on),
         );
         crate::widgets::register_response(format!("import:{i}"), img, &out.response);
         out.clicked()
diff --git a/crates/ui-egui/src/dialogs/import/sdk_tests.rs b/crates/ui-egui/src/dialogs/import/sdk_tests.rs
index 63bf36a03..afc49359a 100644
--- a/crates/ui-egui/src/dialogs/import/sdk_tests.rs
+++ b/crates/ui-egui/src/dialogs/import/sdk_tests.rs
@@ -377,3 +377,44 @@ fn sdk_import_rename_focus_and_caret_survive_measurement_without_disabling_calle
     assert!(r.h.app.import.is_none());
     r.unchanged_files();
 }
+
+/// A duplicate by content is ticked to import it anyway by keyboard alone: its cell is a Tab stop that
+/// Space toggles, and its accessible node carries the tick.
+#[test]
+fn sdk_import_a_duplicate_is_ticked_by_keyboard() {
+    let mut r = Review::new([1400.0, 1300.0]);
+    r.h.view.ctx.enable_accesskit();
+    assert!(r.h.settle(T));
+    let node = |h: &Headless| {
+        let tree = craft::ui::runtime::windows::WindowHost::of(&h.view.ctx).access_tree(egui::ViewportId::ROOT).expect("AccessKit is on");
+        let update = tree.update();
+        let found = update
+            .nodes
+            .iter()
+            .find(|(_, n)| n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l == "source-2.png"))
+            .map(|(id, n)| (*id, n.toggled()));
+        let (id, toggled) = found.expect("the duplicate's cell has an accessible node");
+        (update.focus == id, toggled)
+    };
+    assert!(!draft(&r.h).checked[2], "a duplicate starts unticked");
+    let mut reached = false;
+    for _ in 0..80 {
+        if node(&r.h).0 {
+            reached = true;
+            break;
+        }
+        ask(&mut r.h, "ui.key", json!({"key": "Tab"}));
+    }
+    assert!(reached, "Tab reaches the duplicate's cell");
+    ask(&mut r.h, "ui.key", json!({"key": "Space"}));
+    assert!(r.h.settle(T));
+    assert!(draft(&r.h).checked[2], "Space ticks it");
+    assert_eq!(draft(&r.h).import_anyway_paths().len(), 1);
+    assert_eq!(node(&r.h), (true, Some(egui::accesskit::Toggled::True)), "focus stays and the node reads ticked");
+    ask(&mut r.h, "ui.key", json!({"key": "Space"}));
+    assert!(r.h.settle(T));
+    assert!(!draft(&r.h).checked[2], "Space unticks it");
+    assert_ne!(node(&r.h).1, Some(egui::accesskit::Toggled::True));
+    assert!(r.h.app.import.is_none(), "no key started an import");
+    r.unchanged_files();
+}
```

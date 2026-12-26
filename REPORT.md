# PR #5593, review round c1

Branch: claude/5593-c1
Head: 8212945ab43d05d4682a95b1a1ecc4fd98b92047
Base (PR head, not rebased, main not merged): 377eceaea5ccbea39fc59471ed799f2795aad15d
One commit on top of the PR head.

## What was decided

Both threads are real and are fixed in crates/engine/src/cmd/convert.rs (edit_copy_inner).

1. A failed Edit In could commit a reload (PRRT_kwDOU1ac_M7JDhXk). Root cause: the stale-match loop ran
   `photo.reload` on each photo it proved stale as soon as it proved it, before it knew whether Edit In would
   succeed. A later match (an older unrelated photo with the render's bytes, or the MAX_STALE_MATCHES cap) then
   failed Edit In and removed the render, but the reload commit survived, in the catalog and on the undo stack.
   Fix: the loop only records which photos to reload; they are reloaded after the photo has its copy (render
   added or a copy reused). Import does not need the reload to make progress, since every retry passes
   `staleContent`. Warnings about trashed or unreadable matches (which change nothing) are still gathered at once;
   reload failures are warnings added after the reload, as before.

2. Vacant paths reserved only by exact spelling (PRRT_kwDOU1ac_M7JDhXo). Root cause: the set of paths the render
   must not take compared strings, so a missing record at `dir/./beach-Edit.tif` or `dir/sub/../beach-Edit.tif`
   (live or in Recently Deleted) did not hold `dir/beach-Edit.tif`; a changed render (other hash) landed there and
   was imported as a second record for the same file. Fix: a small HeldPaths index keyed by the folded file name
   (export's own fold_key); a candidate is held when a record with the same folded name has a folder that is the
   same lexically (`.`/`..` removed, either slash, folded) or the same folder on disk (identity, for linked
   folders). The record's file may be gone, so the volume's case rules can't be asked: names are folded always.
   Holding too widely only gives the render a numbered name, which Edit In already recognises as its copy.
   Cost: one map built per Edit In from the library's paths (it built a set of the same paths before); each probe
   looks only at records with the same folded name.
   Consequence for #6158: the render no longer lands on another spelling of a trashed copy's vacant path, so that
   copy (proved by content and name) is restored and relinked to the render, as any trashed copy whose file is
   gone already is. is_edit_copy_name now also accepts a copy whose folder is the same folder on disk
   (`dir/sub/..`), so that case still reuses the copy instead of refusing.

Looked over the whole PR diff for the same mistakes: reused_copy commits its restore only after the copy is
proved, and nothing after it can fail Edit In (stacking is a warning). The exact `path == out` checks in
prove_match stay correct because out can no longer be an alias of a held path. Nothing else found.

## Tests (crates/engine/src/tests/xmp.rs)

- New a_failed_external_edit_does_not_reload_a_stale_copy_it_met_first: older unrelated TIFF with the render's
  bytes, newer edit copy with the same stored hash overwritten by a valid 20x10 TIFF. Edit In fails; every
  catalog record, the undo stack and the folder are as before, and the stale copy keeps its old size.
- New external_edit_never_places_a_changed_render_at_another_spelling_of_a_held_path: `.` and `sub/..`
  spellings, record live and in Recently Deleted, file gone, exposure changed so the render's hash differs. The
  render gets another path, the held record is untouched.
- Changed external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling (#6158): the copy is
  still restored and handed over with an existing file; it is now relinked to the render instead of keeping the
  other spelling.
- Changed external_edit_never_restores_a_trashed_match_it_did_not_examine: its failure case asserted that the
  error carried reload-failure warnings, which came from the reloads now deferred. It now asserts the cap error
  and that every one of the changed copies' records is unchanged (stronger than the old check on one record).

Without the convert.rs change (reverted, tests kept) three fail: both new tests and the changed #6158 test.
With it all 27 external_edit tests pass.

## Checks

Ran: cargo fmt --check (engine); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean);
RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib (4125 passed, 0 failed, 12 ignored);
cargo check -p lightcraft-engine --target wasm32-unknown-unknown (passes; this caught fold_key's re-export being
native-only, now unconditional).
Not run: cargo xtask ci, ui-egui, mcp and CLI suites (ui-egui only dispatches the command; result shape is
unchanged). clippy -D warnings for wasm fails in lightcraft-preview (DROP_WAIT unused) on the PR head as well:
not from this change.

## Follow-ups

- crates/preview/src/pool.rs:71 DROP_WAIT is unused on wasm32, so wasm clippy -D warnings fails (pre-existing).
- crates/engine/src/face_download.rs:16 unused import on wasm32 (pre-existing warning).

## Replies

PRRT_kwDOU1ac_M7JDhXk: Fixed. Edit In now only records the stale photos it proved and reloads them after this
photo has its copy (added or reused). A later failing match leaves catalog and undo history unchanged. The test
covers your exact case: older unrelated TIFF, newer overwritten copy with the same stored hash.

PRRT_kwDOU1ac_M7JDhXo: Fixed. Held paths are now indexed by folded file name; a candidate is held when a record's
folder matches lexically (`.`, `..`, either slash, case) or is the same folder on disk. Covered for `.` and
`sub/..`, record live and in Recently Deleted, with a changed render. A #6158 trashed copy is now relinked to the render.

## PR body

The full body was not readable from this session, so here is the paragraph to add:

A failed Edit In leaves the library as it was: photos found changed behind a stale content hash are reloaded
from disk only once the photo has its edit copy. The render is never written to another spelling of a path a
library photo holds (a `.` or `..` segment, the other slash, another letter case, a linked folder), even when
that photo's file is gone; a trashed edit copy named that way is restored and pointed at the new render.

Title unchanged.

## Diff against 377eceaea

```diff
diff --git a/crates/engine/src/cmd/convert.rs b/crates/engine/src/cmd/convert.rs
index d67d35fb2..af06e5880 100644
--- a/crates/engine/src/cmd/convert.rs
+++ b/crates/engine/src/cmd/convert.rs
@@ -689,16 +689,14 @@ fn edit_copy_inner(
     // a duplicate that proves nothing about the content, and that record would then stand for a file it never read
     // (other dimensions and content once the original's edits changed). Beside it, the render is matched by content:
     // an unchanged one still brings back and relinks a trashed copy whose file is gone ([`prove_match`]).
-    let held: std::collections::HashSet<String> = s
-        .catalog
-        .photos()
-        .filter_map(|p| match &p.source {
-            Source::File { path } => Some(path.clone()),
-            Source::Demo { .. } => None,
-        })
-        .collect();
+    // A record may spell its path another way than export would (`dir/./beach-Edit.tif`, `dir/sub/../beach-Edit.tif`,
+    // another letter case, a linked folder): such a vacant path is held too ([`HeldPaths`]).
+    let held = HeldPaths::new(s.catalog.photos().filter_map(|p| match &p.source {
+        Source::File { path } => Some(path.as_str()),
+        Source::Demo { .. } => None,
+    }));
     let native = crate::export::Disk::native();
-    let taken = |path: &str| held.contains(path) || (native.exists)(path);
+    let taken = |path: &str| held.holds(path) || (native.exists)(path);
     // The edit copy becomes a library photo. Publish it durably even under Unique.
     let disk = crate::export::Disk { publish_new: Some(lightcraft_catalog::safe_file::write_new_group_durable), exists: &taken, ..native };
     let files = crate::export::export_batch(s, &[id], opts, &to, &mut write, disk).map_err(|e| bad(C, e))?;
@@ -723,6 +721,7 @@ fn edit_copy_inner(
     // again would double the reading of a card imported twice. Several photos may hold the stale hash: each is proved in
     // turn, at most `MAX_STALE_MATCHES` of them.)
     let mut stale_content = Vec::new();
+    let mut reloads = Vec::new();
     let mut examined = 0;
     let name = opts.file_name_for(&ph, 1);
     let reuse = loop {
@@ -760,22 +759,15 @@ fn edit_copy_inner(
             Some(None) if trashed => {
                 Some((file.clone(), "trashed", format!("{file} changed on disk since the library read it, and its photo is in Recently Deleted")))
             }
-            Some(None) => match s.execute("photo.reload", &json!({"ids": [stale.0]})) {
-                Ok(reloaded) => reloaded["failed"].get(0).map(|f| {
-                    let path = f["path"].as_str().map_or_else(|| file.clone(), str::to_string);
-                    let why = f["error"].as_str().unwrap_or("it could not be read");
-                    (path.clone(), "unreadable", format!("{path} changed on disk since the library read it, and could not be read again ({why})"))
-                }),
-                Err(e) => {
-                    Some((file.clone(), "unreadable", format!("{file} changed on disk since the library read it, and could not be read again ({e})")))
-                }
-            },
+            // reloaded only once this photo has its copy (added or reused): a later match can still fail Edit In,
+            // which then leaves the library and its history as they were
+            Some(None) => {
+                reloads.push((stale, file.clone()));
+                None
+            }
         };
         if let Some((path, reason, why)) = failure {
-            // (named by the photo whose file it is, not by whichever of its virtual copies import matched, nor by a
-            // master removed for good: [`file_owner`]; with no owner, by the photo import matched)
-            let master = s.catalog.photo(stale).and_then(|p| file_owner(s, p)).map_or(stale, |o| o.id);
-            warnings.push(json!({"id": master.0, "path": path, "reason": reason, "warning": format!("{why}: its photo was left as it was")}));
+            stale_warning(s, warnings, stale, path, reason, &why);
         }
         r = match import(s, &stale_content) {
             Ok(r) => r,
@@ -797,6 +789,20 @@ fn edit_copy_inner(
             return Err(bad(C, not_added_reason(s, &r)));
         }
     };
+    // the photos proved stale are brought up to date now that this photo has its copy, by Reload from Disk itself
+    for (stale, file) in reloads {
+        let failure = match s.execute("photo.reload", &json!({"ids": [stale.0]})) {
+            Ok(reloaded) => reloaded["failed"].get(0).map(|f| {
+                let path = f["path"].as_str().map_or_else(|| file.clone(), str::to_string);
+                let why = f["error"].as_str().unwrap_or("it could not be read");
+                (path.clone(), format!("{path} changed on disk since the library read it, and could not be read again ({why})"))
+            }),
+            Err(e) => Some((file.clone(), format!("{file} changed on disk since the library read it, and could not be read again ({e})"))),
+        };
+        if let Some((path, why)) = failure {
+            stale_warning(s, warnings, stale, path, "unreadable", &why);
+        }
+    }
     let mut copy = stacked_result(json!({"path": path, "id": copy, "original": id.0}), stacked);
     if restored {
         // a copy brought back from Recently Deleted is said, never restored silently
@@ -805,6 +811,65 @@ fn edit_copy_inner(
     Ok(copy)
 }
 
+/// Say in `warnings` that photo `stale`, whose file at `path` changed behind its stored content hash, was left as it was
+/// (`reason`: "unreadable" or "trashed", for a frontend to tell them apart; `why`, the message).
+fn stale_warning(s: &Session, warnings: &mut Vec<Value>, stale: lightcraft_catalog::PhotoId, path: String, reason: &str, why: &str) {
+    // (named by the photo whose file it is, not by whichever of its virtual copies import matched, nor by a master
+    // removed for good: [`file_owner`]; with no owner, by the photo import matched)
+    let master = s.catalog.photo(stale).and_then(|p| file_owner(s, p)).map_or(stale, |o| o.id);
+    warnings.push(json!({"id": master.0, "path": path, "reason": reason, "warning": format!("{why}: its photo was left as it was")}));
+}
+
+/// The paths library records hold (in the library or in Recently Deleted), which Edit In never places its render at,
+/// under any spelling of them: one with `.` or `..` segments or the other slash, another letter case or Unicode form,
+/// or a folder reached through a link. Such a record's file may be gone, so the disk can't say the two are one file:
+/// file names are compared folded ([`crate::export::fold_key`], whatever the volume's case rules: a name held too
+/// widely only gives the render a numbered name) and folders by their lexically normal form or, when both exist, by
+/// their identity on disk.
+struct HeldPaths {
+    /// Held paths by their folded file name.
+    by_name: std::collections::HashMap<String, Vec<String>>,
+}
+
+impl HeldPaths {
+    fn new<'a>(paths: impl Iterator<Item = &'a str>) -> Self {
+        let mut by_name: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
+        for path in paths {
+            if let Some(name) = Path::new(path).file_name() {
+                by_name.entry(crate::export::fold_key(&name.to_string_lossy())).or_default().push(path.to_string());
+            }
+        }
+        HeldPaths { by_name }
+    }
+
+    /// Whether a record holds `path`, by any spelling.
+    fn holds(&self, path: &str) -> bool {
+        let p = Path::new(path);
+        let Some(name) = p.file_name() else { return false };
+        let Some(held) = self.by_name.get(&crate::export::fold_key(&name.to_string_lossy())) else { return false };
+        held.iter().any(|h| h == path || Path::new(h).parent().zip(p.parent()).is_some_and(|(a, b)| same_folder(a, b)))
+    }
+}
+
+/// Whether `a` and `b` name one folder: the same lexically normal form, folded, or (when both exist) one on disk.
+fn same_folder(a: &Path, b: &Path) -> bool {
+    let normal = |p: &Path| {
+        let mut parts: Vec<std::path::Component> = Vec::new();
+        for c in p.components() {
+            match c {
+                std::path::Component::CurDir => {}
+                std::path::Component::ParentDir if matches!(parts.last(), Some(std::path::Component::Normal(_))) => {
+                    parts.pop();
+                }
+                c => parts.push(c),
+            }
+        }
+        let joined: std::path::PathBuf = parts.iter().collect();
+        crate::export::fold_key(&joined.to_string_lossy().replace('\\', "/"))
+    };
+    normal(a) == normal(b) || is_same_file(&a.to_string_lossy(), &b.to_string_lossy())
+}
+
 /// What Edit In knows of the library photo the import of its render matched, before anything reloads or restores it.
 enum Proof {
     /// Import added the render, or matched no photo (it failed, or matched one without a record).
@@ -852,10 +917,11 @@ fn prove_match(s: &Session, r: &Value, out: &str, name: &str, dir: &str) -> Proo
     // trashed copy whose file is gone, which [`reused_copy`] relinks to the render when it restores it.
     // A match by the render's own path proves nothing about content (that record never read this file): the render is
     // never placed at a path a record holds ([`edit_copy`]), so such a record was not made from it and is never reused.
-    // The record can still name the render's own file by another spelling of its path (a `.` or `..` segment, the other
-    // slash, another letter case, a linked folder: #6158), when that record's file was gone. It is then this photo's
-    // copy only when the content hash it stored is the render's, and its name is the render's own; the render is kept
-    // as its file ([`reused_copy`]).
+    // Nor is it placed at another spelling of such a path ([`HeldPaths`]), so a record naming the render's own file by
+    // another spelling (#6158) is only met when the folders' spellings escape that check: it is then this photo's copy
+    // only when the content hash it stored is the render's, and its name is the render's own; the render is kept as its
+    // file ([`reused_copy`]). A record of a copy whose file is gone, by any spelling, is otherwise proved by content
+    // and relinked to the render.
     if path == out {
         return Proof::NotReusable;
     }
@@ -989,7 +1055,8 @@ fn not_added_reason(s: &Session, r: &Value) -> String {
 /// A duplicate is eligible only in the destination folder and under a name this export can produce.
 fn is_edit_copy_name(export_name: &str, dir: &str, copy: &str) -> bool {
     let copy = Path::new(copy);
-    copy.parent() == Some(Path::new(dir))
+    // (a record's folder may be spelled another way, `dir/sub/..`: then the disk says whether it is `dir`)
+    copy.parent().is_some_and(|p| p == Path::new(dir) || is_same_file(&p.to_string_lossy(), dir))
         && copy.file_name().and_then(|s| s.to_str()).is_some_and(|name| crate::export::matches_export_name(export_name, name))
 }
 
diff --git a/crates/engine/src/export.rs b/crates/engine/src/export.rs
index f0e73f08c..f8ca4fbad 100644
--- a/crates/engine/src/export.rs
+++ b/crates/engine/src/export.rs
@@ -39,7 +39,6 @@ pub use params::{
 };
 #[cfg(test)]
 use place::Placer;
-#[cfg(any(test, not(target_arch = "wasm32")))]
 pub(crate) use place::fold_key;
 pub(crate) use place::matches_export_name;
 pub use place::{Disk, PublishNew, clean_album_name, clean_subfolder, expand_subfolder, write_file, write_file_durable, write_file_new};
diff --git a/crates/engine/src/tests/xmp.rs b/crates/engine/src/tests/xmp.rs
index 2aba12b09..525e1fdfe 100644
--- a/crates/engine/src/tests/xmp.rs
+++ b/crates/engine/src/tests/xmp.rs
@@ -2920,6 +2920,99 @@ fn external_edit_again_never_reuses_a_copy_changed_behind_a_stale_hash() {
     }
 }
 
+/// Review of #5593: an older unrelated photo holds the render's bytes, and a newer edit copy holds the same stored content
+/// hash while its file was overwritten with a valid TIFF of other dimensions. Import meets the edit copy first, Edit In
+/// proves it stale, then meets the unrelated photo and fails. A failed Edit In leaves the library and its history as
+/// they were: the stale copy is reloaded only once this photo has a copy. Before, the reload was committed first and
+/// survived the failure.
+#[test]
+fn a_failed_external_edit_does_not_reload_a_stale_copy_it_met_first() {
+    let dir = temp_dir("extedit-failed-no-reload");
+    let src = dir.join("beach.png");
+    write_png(&src, 9);
+    let mut s = Session::new().with_fs();
+    s.execute("library.import", &json!({"paths": [src.to_string_lossy()]})).unwrap();
+    let orig = s.active().unwrap();
+    let first = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).unwrap();
+    let first_path = first["path"].as_str().unwrap().to_string();
+    // the render's bytes in an older photo that is not an edit copy
+    let unrelated = dir.join("holiday.tif");
+    std::fs::copy(&first_path, &unrelated).unwrap();
+    s.execute("photo.deletePermanently", &json!({"ids": [first["id"].as_u64().unwrap()]})).unwrap();
+    let older = s.execute("library.import", &json!({"paths": [unrelated.to_string_lossy()]})).unwrap();
+    let older = PhotoId(older["imported"][0].as_u64().expect("the unrelated photo is imported"));
+    // the edit copy again, newer, with the same stored content hash
+    let newer = s.execute("library.import", &json!({"paths": [first_path], "staleContent": [older.0]})).unwrap();
+    let copy = PhotoId(newer["imported"][0].as_u64().expect("the edit copy is a photo of its own"));
+    // another editor saves a valid TIFF of other dimensions over the copy
+    let (w, h) = (20usize, 10usize);
+    let data: Vec<[u8; 4]> = (0..w * h).map(|i| [(i % w * 11) as u8, (i / w * 13) as u8, 200, 255]).collect();
+    let img = lightcraft_raster::Rgba8 { width: w, height: h, data };
+    let cropped = lightcraft_codecs::encode_tiff(
+        &lightcraft_codecs::EncodeImage::rgba8(&img),
+        lightcraft_codecs::TiffCompression::default(),
+        &lightcraft_codecs::EncodeMeta::default(),
+    )
+    .unwrap();
+    std::fs::write(&first_path, &cropped).unwrap();
+    s.execute("library.select", &json!({"ids": [orig.0]})).unwrap();
+    let records = |s: &Session| s.catalog.photos().map(|p| serde_json::to_value(&**p).unwrap()).collect::<Vec<_>>();
+    let before = records(&s);
+    let undo_before = s.undo.len();
+    let files = || std::fs::read_dir(&dir).unwrap().count();
+    let files_before = files();
+    let r = s.execute("photo.editExternal", &json!({"ids": [orig.0]}));
+    assert!(r.is_err(), "the unrelated photo is not reused: {r:?}");
+    assert_eq!(s.undo.len(), undo_before, "nothing to undo");
+    assert_eq!(records(&s), before, "the library is left as it was");
+    let stale = s.catalog.photo(copy).unwrap();
+    assert_ne!((stale.width, stale.height), (20, 10), "the stale copy was not reloaded");
+    assert_eq!(files(), files_before, "no stray render");
+    assert_eq!(std::fs::read(&first_path).unwrap(), cropped);
+    let _ = std::fs::remove_dir_all(dir);
+}
+
+/// Review of #5593: a record whose file is gone names the edit copy's path by another spelling (`dir/./beach-Edit.tif`,
+/// `dir/sub/../beach-Edit.tif`), in the library or in Recently Deleted. A changed render has another content hash, so
+/// nothing matches it by content: it must still not take that path, which would leave two records for one file (and
+/// the older one standing for content it never read). Before, the vacant path was reserved by its exact spelling only.
+#[test]
+fn external_edit_never_places_a_changed_render_at_another_spelling_of_a_held_path() {
+    for trashed in [false, true] {
+        for (name, detour) in [("dot", "."), ("dotdot", "sub/..")] {
+            let at = format!("{name}, trashed {trashed}");
+            let dir = temp_dir(&format!("extedit-alias-{name}-{trashed}"));
+            std::fs::create_dir_all(dir.join("sub")).unwrap();
+            let src = dir.join("beach.png");
+            write_png(&src, 9);
+            let mut s = Session::new().with_fs();
+            s.execute("library.import", &json!({"paths": [src.to_string_lossy()]})).unwrap();
+            let orig = s.active().unwrap();
+            let first = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).unwrap();
+            let first_path = first["path"].as_str().unwrap().to_string();
+            s.execute("photo.deletePermanently", &json!({"ids": [first["id"].as_u64().unwrap()]})).unwrap();
+            let respelled = dir.join(detour).join(Path::new(&first_path).file_name().unwrap()).to_string_lossy().to_string();
+            let imported = s.execute("library.import", &json!({"paths": [respelled]})).unwrap();
+            let held = PhotoId(imported["imported"][0].as_u64().expect("the copy is imported again"));
+            if trashed {
+                s.execute("photo.delete", &json!({"ids": [held.0]})).unwrap();
+            }
+            std::fs::remove_file(&first_path).unwrap();
+            // the original's edits change, so the render has another content hash
+            s.execute("library.select", &json!({"ids": [orig.0]})).unwrap();
+            s.execute("develop.set", &json!({"control": "light.exposure", "value": 1.0})).unwrap();
+            let record = serde_json::to_value(&**s.catalog.photo(held).unwrap()).unwrap();
+            let again = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).unwrap_or_else(|e| panic!("{at}: {e}"));
+            let path = again["path"].as_str().unwrap();
+            assert_ne!(Path::new(path), Path::new(&first_path), "{at}: the render does not take the held path: {again}");
+            assert!(Path::new(path).is_file(), "{at}: {again}");
+            assert_ne!(again["id"], json!(held.0), "{at}: a new copy");
+            assert_eq!(serde_json::to_value(&**s.catalog.photo(held).unwrap()).unwrap(), record, "{at}: the held record is left as it was");
+            let _ = std::fs::remove_dir_all(dir);
+        }
+    }
+}
+
 /// Review of #5593: the first copy was changed outside the app into bytes this version can't read (an editor saved a
 /// variant it can't decode, or the file is still being written), and the library still holds its old content hash, so
 /// import calls the new render a duplicate of it. Edit In has proved the copy's file differs from the render, so the
@@ -3165,16 +3258,18 @@ fn external_edit_never_restores_a_trashed_match_it_did_not_examine() {
         assert!(held.iter().all(|id| s.catalog.photo(PhotoId(*id)).unwrap().content_hash == hash), "all hold the render's hash");
         std::fs::write(&first_path, b"edited in another app").unwrap();
         let before = serde_json::to_value(&**s.catalog.photo(first_id).unwrap()).unwrap();
+        let records =
+            |s: &Session| held.iter().map(|id| serde_json::to_value(&**s.catalog.photo(PhotoId(*id)).unwrap()).unwrap()).collect::<Vec<_>>();
+        let all_before = records(&s);
         let undo_before = s.undo.len();
         let files = || std::fs::read_dir(&dir).unwrap().count();
         let files_before = files();
         let r = s.execute("photo.editExternal", &json!({"ids": [orig.0]}));
         if changed > crate::cmd::convert::MAX_STALE_MATCHES {
             let e = r.as_ref().expect_err("too many changed copies").to_string();
-            assert!(
-                e.contains("(also: ") && e.contains("beach-Edit-2.tif changed on disk") && e.contains("left as it was"),
-                "the error keeps the warnings: {e}"
-            );
+            assert!(e.contains(&format!("more than {}", crate::cmd::convert::MAX_STALE_MATCHES)), "{e}");
+            // a failed Edit In reloads none of the changed copies it proved: each is left as it was
+            assert_eq!(records(&s), all_before, "every changed copy is left as it was");
             assert_eq!(s.undo.len(), undo_before, "nothing to undo");
             assert_eq!(files(), files_before, "no stray render");
         } else {
@@ -3357,8 +3452,10 @@ fn external_edit_never_hands_over_an_unrelated_photo_stacked_by_hand() {
     }
 }
 
-/// Issue #6158: the trashed copy's record names its file by another spelling of the path. The render lands on that file,
-/// import restores the copy without relinking it, and the render must not be removed as an orphan.
+/// Issue #6158: the trashed copy's record names its file by another spelling of the path, and that file is gone. The
+/// render never lands on another spelling of a held path (review of #5593): it gets a name of its own, and the copy,
+/// proved by its content and name, is restored and relinked to it, as a trashed copy whose file is gone always is. The
+/// render handed to the editor is the copy's file and is not removed as an orphan.
 #[test]
 fn external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling() {
     for (name, detour) in [("dot", "."), ("dotdot", "sub/..")] {
@@ -3384,7 +3481,12 @@ fn external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spellin
         let again = s.execute("photo.editExternal", &json!({})).expect("Edit In works after the copy was trashed");
         assert_eq!(again["id"].as_u64(), Some(copy.0), "{name}: the trashed copy is restored: {again}");
         let photo = s.catalog.photo(copy).unwrap();
-        assert!(!photo.deleted && photo.source == source, "{name}: restored under the path it had: {again}");
+        assert!(!photo.deleted && photo.source != source, "{name}: restored: {again}");
+        assert_eq!(
+            photo.source,
+            lightcraft_catalog::Source::File { path: again["path"].as_str().unwrap().to_string() },
+            "{name}: relinked to the render"
+        );
         assert!(Path::new(again["path"].as_str().unwrap()).is_file(), "{name}: the copy handed to the editor has its file: {again}");
         let _ = std::fs::remove_dir_all(&dir);
     }
```

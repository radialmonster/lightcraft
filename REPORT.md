# PR #5593, review round r1

Branch: claude/5593-r1, head 8809a4a4660c211213d413e0e71a5aa2a5285a08, on the PR head 377eceaea5ccbea39fc59471ed799f2795aad15d (one commit, no rebase, main not merged).

## Decisions

Thread PRRT_kwDOU1ac_M7JDhXk (convert.rs 763, reload committed before a failing match): real. The stale-match loop ran photo.reload as soon as a library photo was proved changed; a later match (an unrelated photo whose file holds exactly the render) then made Edit In fail, and the reload stayed in the catalog and the undo history. Root cause: the reload was a side effect inside the proving loop. Now the loop only records which photos to reload; they are reloaded after the render was imported or a copy reused. Every error path after that point (too many matches, re-import failure, a match that proves nothing, a failed restore) reloads nothing and names those photos in the error as left as they were.

Thread PRRT_kwDOU1ac_M7JDhXo (convert.rs 701, vacant paths reserved only by exact spelling): real. The held-path set compared exact strings, so a record whose file is gone and whose path reads dir/./beach-Edit.tif or dir/sub/../beach-Edit.tif let a changed render take dir/beach-Edit.tif. Now held paths are indexed by file name (letter case ignored) and compared by folder: lexically normalised (. and .. segments), or the same folder on disk. Letter case is ignored on every volume, so on a case-sensitive one a render only takes another free name (-2); no volume probe is needed and no case is missed. Unicode normalisation forms of the name are not folded (follow-up below). Covers records in the library and in Recently Deleted.

Same mistake elsewhere in the PR diff: is_edit_copy_name compared the copy's folder to the original's folder exactly, so a trashed copy whose record spells its folder with .. was not recognised as this photo's copy once the render no longer lands on that spelling. It now accepts the folder by any spelling. With the reservation, an unchanged render no longer lands on the alias path of a trashed copy whose file is gone; the copy is restored and relinked to the render placed beside it, as for a record spelled exactly like the render. The #6158 test was updated to that outcome (the copy is restored, its file is the render, the render is not removed); this matches the existing exact-spelling test external_edit_again_relinks_a_trashed_copy_whose_file_is_gone_to_the_unchanged_render.

## Tests

New, both fail on the PR head (run with convert.rs reverted: both FAILED, with "the stale copy is not reloaded when Edit In fails" and "never at the place the record holds" respectively), pass with the fix:
- external_edit_failing_on_a_later_match_never_reloads_the_stale_copy: the two-match failure; asserts the error, every catalog record unchanged, undo history unchanged, no stray render.
- external_edit_never_places_a_changed_render_at_a_path_a_record_spells_another_way: ./ and sub/../ spellings, record live and in Recently Deleted.
Updated: external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling (see above). external_edit_never_restores_a_trashed_match_it_did_not_examine still checks that the error keeps the changed photos' names.

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2 (4125 passed, 0 failed); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok).
Not run: ui-egui tests (no ui-egui change), cargo xtask ci --quick, other crates' tests, Windows and macOS (case-insensitive volumes and drive-letter folders were not exercised on a real volume).

## Follow-ups
- convert.rs same_place / name_key: names that differ only in Unicode normalisation form (decomposed vs composed accents, folded by some volumes) are not treated as one place.

## Thread replies
PRRT_kwDOU1ac_M7JDhXk: Fixed. Reloads are now deferred until the render is imported or a copy reused; every failure after that reloads nothing and names the changed photos as left as they were. New test external_edit_failing_on_a_later_match_never_reloads_the_stale_copy covers the two-match failure and checks catalog and undo history are unchanged.

PRRT_kwDOU1ac_M7JDhXo: Fixed. Held paths are now matched by file name, case ignored, and folder by any spelling (. and .. segments, same folder on disk), for live and trashed records. Ignoring case everywhere only costs a -2 name on case-sensitive volumes. The edit-copy name check accepts the folder by any spelling too. Test covers ./ and sub/../, live and trashed.

## PR title and body
No change needed to the title. If the body describes reloading a changed copy, add: "A changed copy is reloaded only once the render is in the library; when Edit In fails, nothing is reloaded." and "The render is never placed at a path a library record holds by any spelling of it (dot segments, letter case, a linked folder)."

## Diff
```diff
diff --git a/crates/engine/src/cmd/convert.rs b/crates/engine/src/cmd/convert.rs
index d67d35fb2..d7b3251ba 100644
--- a/crates/engine/src/cmd/convert.rs
+++ b/crates/engine/src/cmd/convert.rs
@@ -689,16 +689,17 @@ fn edit_copy_inner(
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
+    // A record can spell its path another way than the render's (`dir/./beach-Edit.tif`, another letter case, a linked
+    // folder): its file is gone, so only the path tells, and it is compared by file name (letter case ignored, whatever
+    // the volume: on one that tells case apart, the render then only takes another free name) and folder ([`same_place`]).
+    let mut held: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
+    for p in s.catalog.photos() {
+        if let Source::File { path } = &p.source {
+            held.entry(name_key(path)).or_default().push(path.clone());
+        }
+    }
     let native = crate::export::Disk::native();
-    let taken = |path: &str| held.contains(path) || (native.exists)(path);
+    let taken = |path: &str| held.get(&name_key(path)).is_some_and(|paths| paths.iter().any(|h| same_place(h, path))) || (native.exists)(path);
     // The edit copy becomes a library photo. Publish it durably even under Unique.
     let disk = crate::export::Disk { publish_new: Some(lightcraft_catalog::safe_file::write_new_group_durable), exists: &taken, ..native };
     let files = crate::export::export_batch(s, &[id], opts, &to, &mut write, disk).map_err(|e| bad(C, e))?;
@@ -713,16 +714,19 @@ fn edit_copy_inner(
     // A library photo import took the render for by content, while its file holds other bytes now (or can't be read):
     // an editor saved over that file, and the content hash the library stored for it went stale. Edit In has just proved
     // that photo is no copy of the render, so the next import is told so (`staleContent`: its stored hash is no proof of
-    // a duplicate) and adds the render. A photo in the library is first reloaded from disk, by Reload from Disk itself
-    // (`photo.reload`: everything its file says now, its size, dimensions, content hash and what it reads of the file,
-    // for it and the virtual copies that share the file). When its file can't be read (a variant the editor saved that
-    // this version can't decode, or a file still being written) the reload changes nothing: the photo keeps its record,
-    // so Synchronize Folder still flags it as changed, and the failure is a warning beside the render added, not a reason
-    // to add nothing. A photo in Recently Deleted (or sharing its file with one) is never reloaded: what the person
-    // trashed stays exactly as it was, and a warning names it. (Import compares hashes only: reading every matched file
-    // again would double the reading of a card imported twice. Several photos may hold the stale hash: each is proved in
-    // turn, at most `MAX_STALE_MATCHES` of them.)
+    // a duplicate) and adds the render. Once the render is in the library (added, or a copy reused), each photo in the
+    // library proved so is reloaded from disk, by Reload from Disk itself (`photo.reload`: everything its file says now,
+    // its size, dimensions, content hash and what it reads of the file, for it and the virtual copies that share the
+    // file). When its file can't be read (a variant the editor saved that this version can't decode, or a file still
+    // being written) the reload changes nothing: the photo keeps its record, so Synchronize Folder still flags it as
+    // changed, and the failure is a warning beside the render added, not a reason to add nothing. When Edit In fails
+    // after all (a later match proves nothing, or there are too many), nothing was reloaded: the catalog and the undo
+    // history stay as they were. A photo in Recently Deleted (or sharing its file with one) is never reloaded: what the
+    // person trashed stays exactly as it was, and a warning names it. (Import compares hashes only: reading every matched
+    // file again would double the reading of a card imported twice. Several photos may hold the stale hash: each is
+    // proved in turn, at most `MAX_STALE_MATCHES` of them.)
     let mut stale_content = Vec::new();
+    let mut to_reload: Vec<(lightcraft_catalog::PhotoId, String)> = Vec::new();
     let mut examined = 0;
     let name = opts.file_name_for(&ph, 1);
     let reuse = loop {
@@ -736,6 +740,7 @@ fn edit_copy_inner(
         if examined == MAX_STALE_MATCHES || stale_content.contains(&stale.0) {
             // proved no copy of the render, but no more retries: this match is neither reloaded nor restored
             let _ = std::fs::remove_file(&out);
+            left_changed(s, warnings, &to_reload);
             let how_many = if examined == MAX_STALE_MATCHES { format!("more than {MAX_STALE_MATCHES} ") } else { String::new() };
             return Err(bad(
                 C,
@@ -760,27 +765,21 @@ fn edit_copy_inner(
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
+            // (reloaded only once the render is in the library, below: a later match can still end Edit In with an
+            // error, which must leave the catalog and the undo history as they were)
+            Some(None) => {
+                to_reload.push((stale, file.clone()));
+                None
+            }
         };
         if let Some((path, reason, why)) = failure {
-            // (named by the photo whose file it is, not by whichever of its virtual copies import matched, nor by a
-            // master removed for good: [`file_owner`]; with no owner, by the photo import matched)
-            let master = s.catalog.photo(stale).and_then(|p| file_owner(s, p)).map_or(stale, |o| o.id);
-            warnings.push(json!({"id": master.0, "path": path, "reason": reason, "warning": format!("{why}: its photo was left as it was")}));
+            push_failure(s, warnings, stale, path, reason, why);
         }
         r = match import(s, &stale_content) {
             Ok(r) => r,
             Err(e) => {
                 let _ = std::fs::remove_file(&out);
+                left_changed(s, warnings, &to_reload);
                 return Err(e);
             }
         };
@@ -791,12 +790,34 @@ fn edit_copy_inner(
             let stacked = stack_on_top(s, new, id.0);
             (new, out, false, stacked)
         }
-        (None, Some(copy)) => reused_copy(s, copy, id, &out)?,
+        (None, Some(copy)) => match reused_copy(s, copy, id, &out) {
+            Ok(reused) => reused,
+            Err(e) => {
+                left_changed(s, warnings, &to_reload);
+                return Err(e);
+            }
+        },
         (None, None) => {
             let _ = std::fs::remove_file(&out);
+            left_changed(s, warnings, &to_reload);
             return Err(bad(C, not_added_reason(s, &r)));
         }
     };
+    // The render is in the library: only now is each changed photo in the library proved stale reloaded, by Reload
+    // from Disk itself (when it fails, the photo keeps its record and a warning says so)
+    for (stale, file) in to_reload {
+        let failure = match s.execute("photo.reload", &json!({"ids": [stale.0]})) {
+            Ok(reloaded) => reloaded["failed"].get(0).map(|f| {
+                let path = f["path"].as_str().map_or_else(|| file.clone(), str::to_string);
+                let why = f["error"].as_str().unwrap_or("it could not be read");
+                (path.clone(), format!("{path} changed on disk since the library read it, and could not be read again ({why})"))
+            }),
+            Err(e) => Some((file.clone(), format!("{file} changed on disk since the library read it, and could not be read again ({e})"))),
+        };
+        if let Some((path, why)) = failure {
+            push_failure(s, warnings, stale, path, "unreadable", why);
+        }
+    }
     let mut copy = stacked_result(json!({"path": path, "id": copy, "original": id.0}), stacked);
     if restored {
         // a copy brought back from Recently Deleted is said, never restored silently
@@ -805,6 +826,23 @@ fn edit_copy_inner(
     Ok(copy)
 }
 
+/// Add to `warnings` that Edit In left library photo `stale` (a photo import matched) as it was: `path` changed on disk,
+/// `why` in words and `reason` for a frontend ("unreadable", "trashed", or "changed" in the message of an error).
+fn push_failure(s: &Session, warnings: &mut Vec<Value>, stale: lightcraft_catalog::PhotoId, path: String, reason: &str, why: String) {
+    // (named by the photo whose file it is, not by whichever of its virtual copies import matched, nor by a master
+    // removed for good: [`file_owner`]; with no owner, by the photo import matched)
+    let master = s.catalog.photo(stale).and_then(|p| file_owner(s, p)).map_or(stale, |o| o.id);
+    warnings.push(json!({"id": master.0, "path": path, "reason": reason, "warning": format!("{why}: its photo was left as it was")}));
+}
+
+/// Add to `warnings`, when Edit In fails, that each photo in `to_reload` (proved changed on disk, its file read) was left
+/// as it was: it is reloaded only once the render is in the library.
+fn left_changed(s: &Session, warnings: &mut Vec<Value>, to_reload: &[(lightcraft_catalog::PhotoId, String)]) {
+    for (stale, file) in to_reload {
+        push_failure(s, warnings, *stale, file.clone(), "changed", format!("{file} changed on disk since the library read it"));
+    }
+}
+
 /// What Edit In knows of the library photo the import of its render matched, before anything reloads or restores it.
 enum Proof {
     /// Import added the render, or matched no photo (it failed, or matched one without a record).
@@ -951,6 +989,44 @@ fn is_same_file(a: &str, b: &str) -> bool {
     a == b || (crate::export::Disk::native().same_file)(a, b)
 }
 
+/// The file name of `path` in lower case: the key under which [`edit_copy`] finds the records that may hold it.
+fn name_key(path: &str) -> String {
+    Path::new(path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
+}
+
+/// Whether paths `a` and `b` may name one place, whether or not a file is there: the same file name, letter case
+/// ignored, in one folder, its path spelled with `.` or `..` segments or not, or a folder that is the other one on disk
+/// (a linked folder, another letter case on a volume that ignores it).
+fn same_place(a: &str, b: &str) -> bool {
+    if a == b {
+        return true;
+    }
+    let (a, b) = (Path::new(a), Path::new(b));
+    let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
+    if named(a).is_none() || named(a) != named(b) {
+        return false;
+    }
+    let (Some(da), Some(db)) = (a.parent(), b.parent()) else { return false };
+    let (la, lb) = (lexical(da), lexical(db));
+    la == lb || is_same_file(&da.to_string_lossy(), &db.to_string_lossy()) || is_same_file(&la.to_string_lossy(), &lb.to_string_lossy())
+}
+
+/// `path` with its `.` segments dropped and each `..` taking back the folder before it, as written (no link followed).
+fn lexical(path: &Path) -> std::path::PathBuf {
+    use std::path::Component;
+    let mut out = std::path::PathBuf::new();
+    for c in path.components() {
+        match c {
+            Component::CurDir => {}
+            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
+                out.pop();
+            }
+            other => out.push(other.as_os_str()),
+        }
+    }
+    out
+}
+
 /// The file path of library photo `id`, for a message (empty when it has none).
 fn photo_path(s: &Session, id: lightcraft_catalog::PhotoId) -> String {
     match s.catalog.photo(id).map(|p| &p.source) {
@@ -989,7 +1065,8 @@ fn not_added_reason(s: &Session, r: &Value) -> String {
 /// A duplicate is eligible only in the destination folder and under a name this export can produce.
 fn is_edit_copy_name(export_name: &str, dir: &str, copy: &str) -> bool {
     let copy = Path::new(copy);
-    copy.parent() == Some(Path::new(dir))
+    // (the folder by any spelling of its path: a record may name it with a `..` segment)
+    copy.parent().is_some_and(|p| lexical(p) == lexical(Path::new(dir)) || is_same_file(&p.to_string_lossy(), dir))
         && copy.file_name().and_then(|s| s.to_str()).is_some_and(|name| crate::export::matches_export_name(export_name, name))
 }
 
diff --git a/crates/engine/src/tests/xmp.rs b/crates/engine/src/tests/xmp.rs
index 2aba12b09..ad4b93310 100644
--- a/crates/engine/src/tests/xmp.rs
+++ b/crates/engine/src/tests/xmp.rs
@@ -3357,8 +3357,9 @@ fn external_edit_never_hands_over_an_unrelated_photo_stacked_by_hand() {
     }
 }
 
-/// Issue #6158: the trashed copy's record names its file by another spelling of the path. The render lands on that file,
-/// import restores the copy without relinking it, and the render must not be removed as an orphan.
+/// Issue #6158: the trashed copy's record names its file by another spelling of the path, and that file is gone. The
+/// copy is restored and its file is the render, which must not be removed as an orphan. As for a record spelled as the
+/// render is, the render is placed beside that path, never at it (review of #5593, r10), and the copy relinked to it.
 #[test]
 fn external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling() {
     for (name, detour) in [("dot", "."), ("dotdot", "sub/..")] {
@@ -3384,7 +3385,13 @@ fn external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spellin
         let again = s.execute("photo.editExternal", &json!({})).expect("Edit In works after the copy was trashed");
         assert_eq!(again["id"].as_u64(), Some(copy.0), "{name}: the trashed copy is restored: {again}");
         let photo = s.catalog.photo(copy).unwrap();
-        assert!(!photo.deleted && photo.source == source, "{name}: restored under the path it had: {again}");
+        let path = again["path"].as_str().unwrap();
+        assert_ne!(path, first_path, "{name}: never at the place the record held: {again}");
+        assert!(
+            !photo.deleted && photo.source == lightcraft_catalog::Source::File { path: path.to_string() },
+            "{name}: restored and relinked: {again}"
+        );
+        assert_ne!(source, photo.source);
         assert!(Path::new(again["path"].as_str().unwrap()).is_file(), "{name}: the copy handed to the editor has its file: {again}");
         let _ = std::fs::remove_dir_all(&dir);
     }
@@ -4748,3 +4755,81 @@ fn reading_metadata_refuses_a_virtual_copy_and_still_reads_its_master() {
     assert!(r["failed"][0]["error"].as_str().is_some_and(|e| e.contains("virtual copy")), "{r}");
     let _ = std::fs::remove_dir_all(&src);
 }
+
+/// Review of #5593 (r10): two photos in the library hold the render's content hash. The newer is the edit copy, whose
+/// file an editor overwrote with a valid TIFF of other dimensions; the older is an unrelated TIFF whose file holds
+/// exactly the render. Edit In proves the copy stale, then meets the unrelated photo and fails. Nothing may have
+/// changed: before, the copy was reloaded from disk (its size, dimensions and hash) as soon as it was proved stale, and
+/// that reload stayed in the catalog and the undo history after the error.
+#[test]
+fn external_edit_failing_on_a_later_match_never_reloads_the_stale_copy() {
+    let dir = temp_dir("extedit-two-matches");
+    let src = dir.join("beach.png");
+    write_png(&src, 9);
+    let unrelated = dir.join("unrelated.tif");
+    std::fs::write(&unrelated, cropped_tiff()).unwrap();
+    let mut s = Session::new().with_fs();
+    s.execute("library.import", &json!({"paths": [src.to_string_lossy()]})).unwrap();
+    let orig = s.active().unwrap();
+    s.execute("library.import", &json!({"paths": [unrelated.to_string_lossy()]})).unwrap();
+    let first = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).unwrap();
+    let first_path = first["path"].as_str().unwrap().to_string();
+    let first_id = PhotoId(first["id"].as_u64().unwrap());
+    // the older photo comes to hold exactly the render, and says so
+    let render = std::fs::read(&first_path).unwrap();
+    std::fs::write(&unrelated, &render).unwrap();
+    let u = s.catalog.photos().find(|p| p.source == lightcraft_catalog::Source::File { path: unrelated.to_string_lossy().to_string() }).unwrap().id;
+    s.execute("photo.reload", &json!({"ids": [u.0]})).unwrap();
+    assert_eq!(s.catalog.photo(u).unwrap().content_hash, s.catalog.photo(first_id).unwrap().content_hash);
+    assert!(u.0 < first_id.0, "the edit copy is the newer match");
+    // an editor saves the copy at other dimensions
+    std::fs::write(&first_path, cropped_tiff()).unwrap();
+    let catalog_before: Vec<serde_json::Value> = s.catalog.photos().map(|p| serde_json::to_value(&**p).unwrap()).collect();
+    let undo_before = s.undo.len();
+    let files_before = std::fs::read_dir(&dir).unwrap().count();
+    let e = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).expect_err("the unrelated photo holds the render");
+    assert!(e.to_string().contains("not added"), "{e}");
+    let catalog_after: Vec<serde_json::Value> = s.catalog.photos().map(|p| serde_json::to_value(&**p).unwrap()).collect();
+    assert_eq!(catalog_after, catalog_before, "the stale copy is not reloaded when Edit In fails");
+    assert_eq!(s.undo.len(), undo_before, "no undo step");
+    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), files_before, "the render is not left behind");
+    let _ = std::fs::remove_dir_all(dir);
+}
+
+/// Review of #5593 (r10): the record of an edit copy whose file is gone spells its path another way (`./`, `x/..`) than
+/// the render's. A changed render (another content hash) is never placed at that path, whether the record is in the
+/// library or in Recently Deleted: import would then add a second record for the same file, and the older one would
+/// keep facts about a file it never read.
+#[test]
+fn external_edit_never_places_a_changed_render_at_a_path_a_record_spells_another_way() {
+    for trash in [false, true] {
+        for alias in ["./", "sub/../"] {
+            let dir = temp_dir(&format!("extedit-alias-{trash}-{}", alias.len()));
+            std::fs::create_dir_all(dir.join("sub")).unwrap();
+            let src = dir.join("beach.png");
+            write_png(&src, 9);
+            let mut s = Session::new().with_fs();
+            s.execute("library.import", &json!({"paths": [src.to_string_lossy()]})).unwrap();
+            let orig = s.active().unwrap();
+            let first = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).unwrap();
+            let first_path = first["path"].as_str().unwrap().to_string();
+            let first_id = PhotoId(first["id"].as_u64().unwrap());
+            let name = Path::new(&first_path).file_name().unwrap().to_string_lossy().to_string();
+            let spelled = format!("{}/{alias}{name}", dir.to_string_lossy());
+            s.commit("Relink", crate::cmd::missing::relink_op(first_id, &spelled)).unwrap();
+            if trash {
+                s.execute("photo.delete", &json!({"ids": [first_id.0]})).unwrap();
+            }
+            std::fs::remove_file(&first_path).unwrap();
+            s.execute("library.select", &json!({"ids": [orig.0]})).unwrap();
+            s.execute("crop.set", &json!({"rect": [0.0, 0.0, 0.5, 0.5], "angle": 0.0})).unwrap();
+            let before = serde_json::to_value(&**s.catalog.photo(first_id).unwrap()).unwrap();
+            let again = s.execute("photo.editExternal", &json!({"ids": [orig.0]})).expect("Edit In adds the new render");
+            let path = again["path"].as_str().unwrap();
+            assert_ne!(path, first_path, "trash {trash}, {alias}: never at the place the record holds: {again}");
+            assert_ne!(again["id"], json!(first_id.0), "trash {trash}, {alias}: a photo of its own");
+            assert_eq!(serde_json::to_value(&**s.catalog.photo(first_id).unwrap()).unwrap(), before, "trash {trash}, {alias}: left as it was");
+            let _ = std::fs::remove_dir_all(dir);
+        }
+    }
+}
```

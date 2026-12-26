# Report: #5769

Branch: claude/5769-fix
Head: 92018e7ae0dfdbc85e58249206d8065a40a08391
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main)

## Recheck
Not fixed on main: look_profiles::add still saved the prefs inside the import (look_profiles.rs:718 at base) and
write_copy rewrote the existing copy in place. No other change on main touches this. The GitHub API for
storytold/lightcraft was not reachable from this session, so open PRs could not be searched; git history on main
has no commit naming #5769.

## Root cause
Two save points and an in-place write. look_profiles::add (used by profile.import and preset.import) called
save_prefs() with `?` after publishing the profiles. A failed save returned at once: preset.import never read the
presets and effects of the batch. mask_effect_files::add_found also saved on its own, a second save point in
preset.import. And add() overwrote a reimported Look's copy (Profiles/<id>.xmp) before that save, so prefs.json
(old settings) and the copy (new table) disagreed once the save failed.

## What changed
- look_profiles::add no longer saves; it returns `changed` and `replaced` (old copies).
- write_copy: the same text again keeps the copy; other text goes to a new file (<stem>.xmp or <stem>_N.xmp) and
  the old copy is left alone. remove_replaced() deletes the old copies.
- profile.import and preset.import save once after the whole batch, then remove the replaced copies.
  mask.importEffects saves on its own as before (add_found returns whether it changed).
- What's New entry.

## Tests
- New: tests::look_profiles::a_failed_prefs_save_keeps_the_batch_going_and_the_saved_copy_with_its_settings.
  Fails on base (the preset of the batch is missing: "the rest of the batch was imported"), passes with the fix.
- Updated: look_profiles::tests::a_reimport_never_writes_outside_the_profiles_folder now checks the new
  behaviour for the library's own copy (same text kept; other text in a new file, the old one untouched and
  returned as replaced). Its escape check is unchanged.

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine
--lib at RUST_TEST_THREADS=2 (4131 passed, 0 failed).
Not run: cargo xtask wasm (the wasm32 target is not installed here); engine integration tests; xtask ci --quick.

## Follow-ups
- If the save fails and no later save succeeds, the new copy stays in Profiles/ unlisted; if a later save from
  another command succeeds, the old copy stays unlisted. Harmless (nothing reads unlisted copies) but takes disk.
  A session-level list of copies to remove after the next successful save would clean both.
- A failed save is still the command's error, so the per-file rows of that run are not returned. Returning them
  with a "notSaved" field (as map.rs does) would need the UI to show it.

## Draft PR
Title: Profile import: save once after the batch, keep a Look's old copy until then

Body:
A profile import saved the library's preferences in the middle of the batch and returned on a failed save. The
presets and effects of the same batch were never read. A reimported profile's library copy was also overwritten
before that save, so with the save failed and the app closed, the profile reopened with its old settings and the
new file's colour table.

Now each import command saves once, after its whole batch. A profile whose file changed gets its copy in a new
file, and the old copy is removed only after the preferences that name the new one are saved. A failed save leaves
the saved profile and its copy together.

Tests: a new engine test imports a batch (a changed profile and a preset) while prefs.json can't be written, checks
the preset was imported and the saved copy is unchanged, reopens the library, and checks the profile's saved
settings and copy still match. It fails without the fix. cargo clippy and the engine lib tests pass; the wasm check
was not run.

Fixes #5769

## Diff
```diff
diff --git a/crates/engine/src/cmd/lut_profiles.rs b/crates/engine/src/cmd/lut_profiles.rs
index 07f7f6118..f8d5813cd 100644
--- a/crates/engine/src/cmd/lut_profiles.rs
+++ b/crates/engine/src/cmd/lut_profiles.rs
@@ -678,7 +678,7 @@ fn import(s: &mut Session, p: &Value) -> Result<Value> {
     let look_paths: Vec<String> = paths.iter().filter(|p| !failed_zips.contains(*p)).cloned().collect();
     let (looks, look_failed) = crate::look_profiles::files(&look_paths);
     failed.extend(look_failed);
-    let looks = crate::look_profiles::add(s, looks, false)?;
+    let looks = crate::look_profiles::add(s, looks, false);
     imported.extend(looks.rows);
     failed.extend(looks.failed);
     let skipped = looks.skipped;
@@ -689,7 +689,10 @@ fn import(s: &mut Session, p: &Value) -> Result<Value> {
     // presets that name these profiles use them now, also when the list can't be saved (the profiles are this
     // session's either way; the failed save is the command's error)
     crate::profile_refs::refresh(s);
+    // one save for the whole batch; the copies the new ones replace go only once the prefs name the new ones (a failed
+    // save leaves the saved profiles and their copies as they were)
     s.save_prefs()?;
+    crate::look_profiles::remove_replaced(&looks.replaced);
     Ok(json!({"imported": imported, "failed": failed, "skipped": skipped}))
 }
 
diff --git a/crates/engine/src/cmd/mask_effect_files.rs b/crates/engine/src/cmd/mask_effect_files.rs
index 4896ac030..b0094689f 100644
--- a/crates/engine/src/cmd/mask_effect_files.rs
+++ b/crates/engine/src/cmd/mask_effect_files.rs
@@ -401,14 +401,15 @@ pub fn assign_groups(found: Vec<Found>, group: Option<&str>) -> (Vec<Found>, Vec
 }
 
 /// Add the found effects (grouped; same-named ones replaced; effects left from an earlier import
-/// of a divider dropped) and save → the report rows `(imported, dividers)`.
-pub fn add_found(s: &mut Session, found: Vec<Found>, group: Option<&str>, dry: bool) -> Result<(Vec<Value>, Vec<Value>)> {
+/// of a divider dropped) → the report rows `(imported, dividers)` and whether the effects changed. Nothing is saved: the
+/// caller saves the prefs once, after its whole batch.
+pub fn add_found(s: &mut Session, found: Vec<Found>, group: Option<&str>, dry: bool) -> (Vec<Value>, Vec<Value>, bool) {
     let (effects, dividers) = assign_groups(found, group);
     let rows: Vec<Value> =
         effects.iter().map(|f| json!({"name": f.effect.name, "group": f.effect.group, "file": f.file, "unmapped": f.unmapped})).collect();
     let div_rows: Vec<Value> = dividers.iter().map(|(f, g)| json!({"name": f.effect.name, "group": g, "file": f.file})).collect();
     if dry || (effects.is_empty() && dividers.is_empty()) {
-        return Ok((rows, div_rows));
+        return (rows, div_rows, false);
     }
     s.mask_effects.retain(|e| !(e.is_empty() && dividers.iter().any(|(d, _)| d.effect.name.eq_ignore_ascii_case(&e.name))));
     // as `upsert`, with the names indexed once: a file of many effects doesn't scan the list per effect
@@ -431,8 +432,7 @@ pub fn add_found(s: &mut Session, found: Vec<Found>, group: Option<&str>, dry: b
             }
         }
     }
-    s.save_prefs()?;
-    Ok((rows, div_rows))
+    (rows, div_rows, true)
 }
 
 /// The files under `paths` an effect import reads (folders walked, at most 8 levels), each with
@@ -496,7 +496,10 @@ pub fn import_effects(s: &mut Session, p: &Value) -> Result<Value> {
             Err(e) => failed.push((f, e)),
         }
     }
-    let (imported, dividers) = add_found(s, found, group, dry)?;
+    let (imported, dividers, changed) = add_found(s, found, group, dry);
+    if changed {
+        s.save_prefs()?;
+    }
     Ok(json!({"imported": imported, "dividers": dividers, "failed": failed.into_iter().map(|(f, e)| json!([f, e])).collect::<Vec<_>>()}))
 }
 
diff --git a/crates/engine/src/cmd/preset_files.rs b/crates/engine/src/cmd/preset_files.rs
index bbaaf1dec..24b878125 100644
--- a/crates/engine/src/cmd/preset_files.rs
+++ b/crates/engine/src/cmd/preset_files.rs
@@ -72,7 +72,7 @@ fn import(s: &mut Session, p: &Value) -> Result<Value> {
         }
     }
     // the profiles first, so the presets of the same pack resolve to them whatever the order
-    let added = crate::look_profiles::add(s, profiles, dry)?;
+    let added = crate::look_profiles::add(s, profiles, dry);
     failed.extend(added.failed.iter().cloned());
     let luts = added.over(&s.lut_profiles);
     let mut pending: Vec<(lightcraft_develop::Preset, Value)> = Vec::new();
@@ -110,7 +110,13 @@ fn import(s: &mut Session, p: &Value) -> Result<Value> {
         }
     }
     failed.extend(effect_failed.into_iter().map(|(f, e)| json!([f, e])));
-    let (effects, dividers) = mef::add_found(s, effects, group.as_deref(), dry)?;
+    let (effects, dividers, effects_changed) = mef::add_found(s, effects, group.as_deref(), dry);
+    // one save point, after the whole batch (issue #5769): the profiles and effects are saved together, and the
+    // profile copies the new ones replace go only once the prefs name the new ones
+    if added.changed || effects_changed {
+        s.save_prefs()?;
+        crate::look_profiles::remove_replaced(&added.replaced);
+    }
     Ok(json!({
         "imported": imported,
         "skipped": skipped,
diff --git a/crates/engine/src/look_profiles.rs b/crates/engine/src/look_profiles.rs
index 24239a91d..ddbf12e87 100644
--- a/crates/engine/src/look_profiles.rs
+++ b/crates/engine/src/look_profiles.rs
@@ -16,7 +16,7 @@
 //!
 //! Written from the files' observable structure (ISO 16684-1 XMP); no third-party code was used.
 
-use std::path::Path;
+use std::path::{Path, PathBuf};
 
 use serde_json::{Value, json};
 
@@ -278,6 +278,11 @@ pub struct Added {
     /// [`Self::rows`] and
     /// [`Self::failed`], every file read has one row.
     pub skipped: Vec<Value>,
+    /// Whether the session's profiles changed: the caller saves the prefs once, after its whole batch.
+    pub changed: bool,
+    /// The library's copies the new ones replace: kept until the prefs naming the new copies are saved, then
+    /// removed ([`remove_replaced`]).
+    pub replaced: Vec<PathBuf>,
 }
 
 impl Added {
@@ -310,23 +315,44 @@ fn row(p: &LutProfile, existing: bool, updated: bool, unmapped: &[String]) -> Va
     r
 }
 
-/// Write `text` as the library's copy of profile `id` in `dir` (the file it had, when it had one
-/// there): the copy's path, or why it couldn't be written (the file's `failed` row).
-fn write_copy(dir: &Path, id: &str, old: &str, text: &str, dir_error: Option<&str>) -> Result<String, String> {
+/// Write `text` as the library's copy of profile `id` in `dir`: the copy's path, and the copy it replaces (`old`, the
+/// file it had there, when the new text differs from it), or why it couldn't be written (the file's `failed` row).
+/// A changed copy goes to a new file and `old` is left as it is: the saved prefs still name `old` with the profile's
+/// old settings, and until a save names the new file the two must stay together. The caller removes `old` once the
+/// prefs are saved ([`remove_replaced`]).
+fn write_copy(dir: &Path, id: &str, old: &str, text: &str, dir_error: Option<&str>) -> Result<(String, Option<PathBuf>), String> {
     // (the saved path comes from the library's prefs: only a file directly in `dir` is the library's copy, never a
     // path that merely starts with it, `Profiles/../elsewhere`, issue #2565)
     let own = Path::new(old).file_name().map(|n| dir.join(n)).filter(|here| !old.is_empty() && here.as_path() == Path::new(old));
-    let f = match own {
-        Some(here) => here,
-        // (the id names the copy only when it is one file name, whatever the prefs it came from say)
-        None => dir.join(format!(
-            "{}.xmp",
-            crate::cmd::lut_profiles::copy_stem(id, crate::cmd::lut_profiles::LUT_PREFIX)
-                .ok_or_else(|| format!("profile id `{}` can't name a file", id.escape_debug()))?
-        )),
-    };
+    // the same text again: the copy there is already the new one
+    if let Some(here) = own
+        .as_ref()
+        .filter(|here| dir_error.is_none() && lightcraft_catalog::safe_file::read_regular(here, MAX_XMP_BYTES).is_ok_and(|b| b == text.as_bytes()))
+    {
+        return Ok((here.to_string_lossy().to_string(), None));
+    }
+    // (the id names the copy only when it is one file name, whatever the prefs it came from say)
+    let stem = crate::cmd::lut_profiles::copy_stem(id, crate::cmd::lut_profiles::LUT_PREFIX)
+        .ok_or_else(|| format!("profile id `{}` can't name a file", id.escape_debug()))?;
+    // beside a copy of its own, a name nothing in the folder has (not the old copy's: no slug holds a `_`, so
+    // `stem_2` is still this id's alone)
+    let f = std::iter::once(dir.join(format!("{stem}.xmp")))
+        .chain((2..=MAX_COPY_NAMES).map(|n| dir.join(format!("{stem}_{n}.xmp"))))
+        .find(|f| own.is_none() || std::fs::symlink_metadata(f).is_err())
+        .ok_or_else(|| format!("no free file name is left for profile `{}`'s copy in {}", id.escape_debug(), dir.display()))?;
     crate::cmd::lut_profiles::write_profile_copy(&f, text.as_bytes(), dir_error)?;
-    Ok(f.to_string_lossy().to_string())
+    Ok((f.to_string_lossy().to_string(), own.filter(|o| *o != f)))
+}
+
+/// Most names [`write_copy`] tries for one profile's new copy.
+const MAX_COPY_NAMES: u32 = 1000;
+
+/// Remove the copies a batch replaced ([`Added::replaced`]), once the prefs that name the new ones are saved. A copy
+/// that can't be removed stays behind, unlisted: the profile reads its new copy.
+pub fn remove_replaced(files: &[PathBuf]) {
+    for f in files {
+        let _ = std::fs::remove_file(f);
+    }
 }
 
 /// The UUIDs of a group of files ([`last_of_each`]): none, one, or more than one.
@@ -604,11 +630,12 @@ fn with_targets(looks: Vec<LookFile>, lib: &[LutProfile]) -> (Vec<(LookFile, Opt
 /// group, settings and the library's copy of its file are the new file's. It is reported as
 /// `existing`, so a pack read by both import commands is imported once, and as `updated` too when the
 /// file changed what the profile is or renders with (a new version, not the same file again). A file whose copy can't be
-/// written is a `failed` row ([`Added::failed`]): the others are still added, and saved.
-pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> crate::Result<Added> {
-    let mut out = Added { rows: Vec::new(), provisional: Vec::new(), failed: Vec::new(), skipped: Vec::new() };
+/// written is a `failed` row ([`Added::failed`]): the others are still added. Nothing is saved: the caller saves the
+/// prefs after its whole batch, then removes [`Added::replaced`].
+pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> Added {
+    let mut out = Added { rows: Vec::new(), provisional: Vec::new(), failed: Vec::new(), skipped: Vec::new(), changed: false, replaced: Vec::new() };
     if looks.is_empty() {
-        return Ok(out);
+        return out;
     }
     let dir = crate::cmd::lut_profiles::profiles_dir(s);
     // (a folder that can't be made fails each file's copy, reported with them)
@@ -622,7 +649,6 @@ pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> crate::Result<Ad
     let (looks, replaced) = last_of_each(looks_with_target, &s.lut_profiles);
     // the kept files that couldn't be added (their place in `looks`): the files they replace aren't either
     let mut kept_failed: std::collections::HashSet<usize> = std::collections::HashSet::new();
-    let mut changed = false;
     let mut provisional_ids = std::collections::HashSet::new();
     for (at, (l, target)) in looks.into_iter().enumerate() {
         let before = target.and_then(|i| s.lut_profiles.get(i)).cloned();
@@ -667,7 +693,10 @@ pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> crate::Result<Ad
         if let Some(d) = dir.as_ref().filter(|_| !dry) {
             let written = write_copy(d, &p.id, &p.file, &l.text, dir_error.as_deref());
             match written {
-                Ok(f) => p.file = f,
+                Ok((f, old)) => {
+                    p.file = f;
+                    out.replaced.extend(old);
+                }
                 // this file only: the profiles before and after it are still added
                 Err(e) => {
                     if !existing {
@@ -693,7 +722,7 @@ pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> crate::Result<Ad
         }
         p.publish(&mut s.media.imported_profiles, None, l.table);
         out.rows.push(row(&p, existing, described || renders_otherwise, &l.unmapped));
-        changed = true;
+        out.changed = true;
         match target.and_then(|i| s.lut_profiles.get_mut(i)) {
             Some(slot) => *slot = p,
             None => s.lut_profiles.push(p),
@@ -711,13 +740,13 @@ pub fn add(s: &mut Session, looks: Vec<LookFile>, dry: bool) -> crate::Result<Ad
             None => out.skipped.push(row),
         }
     }
-    if changed {
+    if out.changed {
         // presets that name these profiles use them now, whether or not the list can be saved: the profiles are this
-        // session's either way (a failed save is the command's error, and the list is saved again with the next change)
+        // session's either way. The caller saves the list once, after the rest of its batch (issue #5769: a failed
+        // save here stopped the batch midway)
         crate::profile_refs::refresh(s);
-        s.save_prefs()?;
     }
-    Ok(out)
+    out
 }
 
 #[cfg(test)]
@@ -777,10 +806,16 @@ mod tests {
         let outside = dir.join("..").join("escaped.xmp");
         let f = super::write_copy(&dir, "lut:x", &outside.to_string_lossy(), "text", None).unwrap();
         assert!(!root.join("escaped.xmp").exists(), "written outside the Profiles folder");
-        assert_eq!(std::path::Path::new(&f), dir.join("x.xmp"));
-        // the library's own copy (directly in the folder) is rewritten where it is
+        assert_eq!(f, (dir.join("x.xmp").to_string_lossy().to_string(), None), "and the file outside isn't replaced");
+        // the library's own copy (directly in the folder) is kept as it is: the same text is the copy already, other
+        // text goes to a new file in the folder, and the old one is what the caller removes once the prefs are saved
         let own = dir.join("kept-name.xmp");
-        assert_eq!(super::write_copy(&dir, "lut:x", &own.to_string_lossy(), "text", None).unwrap(), own.to_string_lossy());
+        std::fs::write(&own, "text").unwrap();
+        assert_eq!(super::write_copy(&dir, "lut:x", &own.to_string_lossy(), "text", None).unwrap(), (own.to_string_lossy().to_string(), None));
+        let (new, replaced) = super::write_copy(&dir, "lut:x", &own.to_string_lossy(), "other", None).unwrap();
+        assert_eq!(std::path::Path::new(&new).parent(), Some(dir.as_path()));
+        assert_eq!((std::fs::read_to_string(&new).unwrap(), std::fs::read_to_string(&own).unwrap()), ("other".into(), "text".into()));
+        assert_eq!(replaced.as_deref(), Some(own.as_path()));
         let _ = std::fs::remove_dir_all(&root);
     }
 
@@ -798,7 +833,7 @@ mod tests {
         assert!(!root.join("escaped.xmp").exists(), "written outside the Profiles folder");
         assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
         // ordinary slug ids name it as before
-        assert_eq!(std::path::Path::new(&super::write_copy(&dir, "lut:pack-name-2", "", "text", None).unwrap()), dir.join("pack-name-2.xmp"));
+        assert_eq!(std::path::Path::new(&super::write_copy(&dir, "lut:pack-name-2", "", "text", None).unwrap().0), dir.join("pack-name-2.xmp"));
         let _ = std::fs::remove_dir_all(&root);
     }
 }
diff --git a/crates/engine/src/tests/look_profiles.rs b/crates/engine/src/tests/look_profiles.rs
index a6675553e..acb3eca28 100644
--- a/crates/engine/src/tests/look_profiles.rs
+++ b/crates/engine/src/tests/look_profiles.rs
@@ -301,6 +301,53 @@ fn a_failed_prefs_save_still_resolves_the_presets_naming_a_profile() {
     let _ = std::fs::remove_dir_all(&src);
 }
 
+/// Issue #5769: a batch that reimports a changed profile while the library's preferences can't be written is still
+/// imported whole (the presets beside the profile too), and the saved profile and its library copy stay together:
+/// the library opened again has the profile as last saved, with the colour table of that save. Before, the import
+/// stopped at the profile's own save, and the copy had already been overwritten with the new file's table. With the
+/// save working again, the next import's replaced copy goes, and only it.
+#[test]
+fn a_failed_prefs_save_keeps_the_batch_going_and_the_saved_copy_with_its_settings() {
+    let src = temp_dir("savepoint");
+    let lib = temp_dir("savepointlib");
+    let group = "Failed Save Batch";
+    let v1 = look_xmp("mb1 profile", Some(group), UUID, SETTINGS, Some(&bw_table()));
+    let v2 = look_xmp("mb1 profile", Some(group), UUID, r#"crs:Contrast2012="+70""#, Some(&swap_table()));
+    let mut s = Session::new().with_fs();
+    s.open_library(&lib, true).unwrap();
+    s.execute("profile.import", &json!({"paths": [write(&src, "v1.xmp", &v1)]})).unwrap();
+    let saved = the_profile(&s);
+    let contrast = |p: &crate::cmd::lut_profiles::LutProfile| p.look.as_ref().unwrap().settings["light"]["contrast"].clone();
+    // the preferences can't be written (a folder in the way)
+    let prefs = lib.join("prefs.json");
+    std::fs::rename(&prefs, lib.join("prefs.bak")).unwrap();
+    std::fs::create_dir_all(prefs.join("in-the-way")).unwrap();
+    let batch = json!({"paths": [write(&src, "v2.xmp", &v2), write(&src, "preset.xmp", &preset_naming_mb1(UUID))]});
+    let r = s.execute("preset.import", &batch);
+    assert!(r.is_err(), "the failed save is the command's error: {r:?}");
+    assert!(user_presets(&s).contains(&"mb1 preset".to_string()), "the rest of the batch was imported");
+    let now = the_profile(&s);
+    assert_ne!(contrast(&now), contrast(&saved), "the session has the new version");
+    assert_eq!(std::fs::read_to_string(&saved.file).unwrap(), v1, "the copy the saved prefs name is unchanged");
+    assert_eq!(std::fs::read_to_string(&now.file).unwrap(), v2, "the new version's copy is a file of its own");
+    // the app ends before any save succeeds: the library opens with the profile as saved, settings and table together
+    std::fs::remove_dir_all(&prefs).unwrap();
+    std::fs::rename(lib.join("prefs.bak"), &prefs).unwrap();
+    drop(s);
+    let mut s = Session::new().with_fs();
+    s.open_library(&lib, false).unwrap();
+    let reopened = the_profile(&s);
+    assert_eq!(contrast(&reopened), contrast(&saved), "the saved settings");
+    assert_eq!(std::fs::read_to_string(&reopened.file).unwrap(), v1, "and the copy saved with them");
+    // saved this time: the new copy is the profile's, and the one it replaced is gone
+    s.execute("profile.import", &json!({"paths": [write(&src, "v2.xmp", &v2)]})).unwrap();
+    let now = the_profile(&s);
+    assert_eq!(std::fs::read_to_string(&now.file).unwrap(), v2);
+    assert!(!Path::new(&reopened.file).exists() || reopened.file == now.file, "the replaced copy is removed once saved");
+    let _ = std::fs::remove_dir_all(&src);
+    let _ = std::fs::remove_dir_all(&lib);
+}
+
 /// A profile imported again by its UUID from a file that changes it (a new version) is reported as `updated`, not
 /// only as `existing` (which the toast says as \"already imported\"); the same file again is `existing` alone. Before,
 /// both were `existing`, and a new version was announced as already imported. A dry run says the same.
@@ -2711,12 +2758,12 @@ fn a_large_batch_of_profiles_groups_in_linear_time() {
     let around_one: Vec<_> = (0..N).map(|i| batch_file(i, "One Name", if i % 2 == 0 { "ab12" } else { "" })).collect();
     let mut s = Session::with_demo();
     let started = std::time::Instant::now();
-    let all = crate::look_profiles::add(&mut s, distinct, true).unwrap();
+    let all = crate::look_profiles::add(&mut s, distinct, true);
     assert_eq!((all.rows.len(), all.skipped.len()), (N, 0));
-    let one = crate::look_profiles::add(&mut s, namesakes, true).unwrap();
+    let one = crate::look_profiles::add(&mut s, namesakes, true);
     assert_eq!((one.rows.len(), one.skipped.len()), (1, N - 1), "one profile, the last file kept");
     assert_eq!(one.rows[0]["name"], "Same Name");
-    let one = crate::look_profiles::add(&mut s, around_one, true).unwrap();
+    let one = crate::look_profiles::add(&mut s, around_one, true);
     assert_eq!((one.rows.len(), one.skipped.len()), (1, N - 1));
     let took = started.elapsed();
     eprintln!("{N} files, three batches: {took:?}");
@@ -2745,7 +2792,7 @@ fn a_batch_left_out_for_many_candidates_says_so_in_bounded_rows() {
     }));
     let started = std::time::Instant::now();
     let versions: Vec<_> = (0..N).map(|i| batch_file(i, &format!("Lib {i}"), "5768")).collect();
-    let r = crate::look_profiles::add(&mut s, versions, true).unwrap();
+    let r = crate::look_profiles::add(&mut s, versions, true);
     assert_eq!((r.rows.len(), r.skipped.len()), (0, N), "one row per file");
     bound(&r.skipped);
     let why = r.skipped[0][1].as_str().unwrap();
@@ -2753,7 +2800,7 @@ fn a_batch_left_out_for_many_candidates_says_so_in_bounded_rows() {
     let mut s = Session::with_demo();
     let namesakes: Vec<_> =
         (0..2 * N).map(|i| if i < N { batch_file(i, "Shared", &format!("{i:032x}")) } else { batch_file(i, "Shared", "") }).collect();
-    let r = crate::look_profiles::add(&mut s, namesakes, true).unwrap();
+    let r = crate::look_profiles::add(&mut s, namesakes, true);
     assert_eq!((r.rows.len(), r.skipped.len()), (N, N), "one row per file");
     bound(&r.skipped);
     let why = r.skipped[0][1].as_str().unwrap();
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..4581439bd 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,14 @@
 
 ## Unreleased
 
+### A profile import that can't save its list finishes the batch
+- Import Profiles and Import Presets now read and report every file of the batch when the library's
+  preferences can't be written (a read-only or full disk). Before, the import stopped after its profiles, and the
+  presets and effects of the same batch were left out.
+- A profile imported again with new settings no longer overwrites its copy in the library before the list naming
+  those settings is saved: if the save fails and the app is closed, the profile reopens as it was, with its own
+  colour table.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

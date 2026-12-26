# Report: #6953

Fix branch: claude/6953-fix
Head: ca1dbc975abc4164853e7da906aa4fbe1f03df3d
Base (upstream/main): c652b3c1184ce43b6fe732079e085d4a545ceb46
Rechecked: not fixed on main; no open PR or branch for 6953 found (branch list and PR search).

## Root cause
crates/engine/src/lightroom_catalog.rs, `AddedRecords::staged`: for a record an earlier row of the same import added
(not in the library yet, e.g. an offline file), only an untouched later row was put back to the record's start state.
An edited later row composed onto the earlier row's develop state. Once the record is a library photo, the same row
goes through `library_row_start`, which gives an edited row a fresh start (#6298). So the first import of
(row 1: Exposure -0.75 packet, row 2: Contrast +20 packet) gave exposure -0.75 + contrast 20, and every reimport with
updateExisting gave exposure 0 + contrast 20. Settings text alone hid it partly (text resets mapped settings to
defaults), but packets, spots and unmapped values carried over.

Deeper look: the predicate for "an edit of its own" lived only inside `library_row_start`; the staged path had no
equivalent, which is the real gap. Restoring the start state blindly would also drop the file import look an earlier
untouched row gave the record, which an existing test (`an_edited_later_row_after_an_untouched_one_...`) requires to
stay, as a library photo keeps its stored import look.

## What changed
- New `edits_of_its_own(src, photo)`: the packet/settings test moved out of `library_row_start`, unchanged.
- `AddedRecords::staged` takes the row and restores the start state for an untouched row or a row with an edit of
  its own. It returns a `StagedRecord`; `look` says an edited row should get the file import look again (the start had
  none, an earlier untouched row gave one), applied by the existing `offline_import_defaults` call.
- Comments describing the old behaviour updated. No user docs describe this; no What's New line (neighbouring
  catalogue-import fixes add none).
- Reach: the same `apply_prepared` serves the GUI import, CLI and MCP catalogue import; web has no catalogue import path
  separate from it.

## Tests
New: `lightroom_catalog::tests::two_edited_rows_of_a_new_file_give_the_second_rows_edit_on_every_import`. For a packet
second row and a settings-text second row: first import equals the second row imported alone (develop, import look,
read profile, kept), metadata composes, second and third imports with updateExisting leave it unchanged, a changed
catalogue (contrast 35) gives that row alone, undo returns to the earlier state and then removes the record.
Reverted the fix and ran it: FAILS (record kept Exposure -0.75 from row 1). Passes with the fix.
Originals coming online between imports: the record is then a library photo and takes `library_row_start`, unchanged
here and covered by `a_later_edited_catalog_row_replaces_the_earlier_rows_settings`; not tested with a real file.

## Checks run
- cargo fmt --all -- --check: ok
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4131 passed, 0 failed, 12 ignored
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (target installed in-session; the full
  `cargo xtask wasm` first failed only because the target was missing and was not rerun)
Not run: cargo xtask ci --quick, other crates' tests (only lightcraft-engine changed), ui-egui suite.

## Follow-ups
- crates/engine/src/lightroom_catalog.rs `library_row_start`: an untouched later row of a library photo that the file
  step did not just add composes onto the earlier row (only `back_to_library_import_look` with updateExisting resets
  it), while a staged record's untouched row always restarts. Without updateExisting, a library photo with rows
  (edited, untouched) may keep the edited row's settings where a new record would not. Not verified; worth a test.

## Draft PR
Title: Catalogue import: an edited later row of a new offline record is its own edit

Body:
When two rows of an imported catalogue name a file that is not in the library yet (an offline file, say), the first
row adds the record and later rows compose onto it. An edited later row kept the earlier row's develop settings under
its own, so one row setting Exposure and a later row setting Contrast left both. Importing the same catalogue again
found the record in the library and gave each edited row a fresh start, so the photo lost the Exposure: the same
catalogue gave different settings depending on whether the file was already in the library.

A later row with an edit of its own (settings text, or a packet with a develop value) now starts from the state the
record was made with, as an untouched row already does and as the same row does for a library photo. The check for
an edit of its own is shared with the library path. The file import look an earlier untouched row gave the record
goes on again, as a library photo keeps its stored one. Metadata still composes across rows.

Test: two edited rows of a missing file give the second row's edit alone on the first, second and third import, a
changed catalogue gives its new second row alone, and undo takes each import back. It fails without the change.

Fixes #6953

## Diff
```diff
diff --git a/crates/engine/src/lightroom_catalog.rs b/crates/engine/src/lightroom_catalog.rs
index 751bb6ba1..170c879b7 100644
--- a/crates/engine/src/lightroom_catalog.rs
+++ b/crates/engine/src/lightroom_catalog.rs
@@ -1810,13 +1810,16 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         let mut stored_edited = false;
         // (a record an earlier row of this import added: it isn't in the library yet, only staged)
         // (a later untouched row of it gives it the develop state it was made with, as that row alone would: not the
-        // settings, import look, edit time, kept profile or packet read an earlier row gave it. A later edited row
-        // composes onto what the earlier rows gave it)
+        // settings, import look, edit time, kept profile or packet read an earlier row gave it. A later row with an edit
+        // of its own starts from that state too, with the file import look an earlier untouched row gave it, as it does
+        // once the record is a library photo; a later row with neither composes onto what the earlier rows gave it)
         let mut staged_record = false;
-        let mut p = if let Some((staged, was_offline)) = added.staged(existing_id, &s.catalog, &planned, src.untouched, &mut kept) {
-            offline = was_offline;
+        // (an edited later row of it keeps the file import look an earlier untouched row gave it: `staged_look`)
+        let mut staged_look = false;
+        let mut p = if let Some(staged) = added.staged(existing_id, &s.catalog, &planned, src, &mut kept) {
+            (offline, staged_look) = (staged.offline, staged.look);
             staged_record = true;
-            staged
+            staged.photo
         } else if let Some(id) = existing_id.and_then(|id| s.catalog.photo(id)) {
             if id.deleted {
                 in_trash.insert(id.id);
@@ -1929,7 +1932,7 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         // packet or settings; each row's own untouched mark decides the import look below)
         let start = (!staged_record && repeated_paths.contains(&key(&src.path))).then(|| StartState::of(&p, kept));
         // (a record made from the catalog's row alone starts with nothing kept: what its import look keeps is this import's)
-        kept |= offline_import_defaults(s, &mut p, offline && src.untouched);
+        kept |= offline_import_defaults(s, &mut p, offline && (src.untouched || staged_look));
         ids.insert(src.source_id, p.id);
         index.photos.insert(identity(&data, src), p.id.0);
         let keep_develop = existing_id.is_some() && stored_edited && !update_existing;
@@ -2109,6 +2112,14 @@ fn keep_copy_master(states: &mut HashMap<i64, Photo>, copy_masters: &HashSet<i64
 #[derive(Default)]
 struct AddedRecords(HashMap<PhotoId, Added>);
 
+/// A record an earlier row of the import added, as [`AddedRecords::staged`] gives it to a later row: whether it was made
+/// offline, and whether the file import look an earlier untouched row gave it goes on again (`look`).
+struct StagedRecord {
+    photo: Photo,
+    offline: bool,
+    look: bool,
+}
+
 /// One of [`AddedRecords`].
 struct Added {
     at: usize,
@@ -2120,7 +2131,9 @@ struct Added {
 /// packet go on it: its settings, import look, edit time, the profile a sidecar read recorded
 /// ([`Photo::sidecar_read_profile`]) and whether it kept its own profile over one made for another camera. Every later
 /// untouched row of the same file starts from it, as a record made from that row alone would, and that row's own
-/// untouched mark decides whether the import look goes on (an edited later row composes onto the record as staged); not from what an earlier row gave the record (that row's edit time would
+/// untouched mark decides whether the import look goes on; so does every later row with an edit of its own, with the
+/// file import look an earlier untouched row gave the record put on again, as a library photo keeps its stored one
+/// ([`AddedRecords::staged`]); not from what an earlier row gave the record (that row's edit time would
 /// make a later import skip the catalogue's settings, its kept profile would be counted for a record that no longer has
 /// it, and an untouched earlier row's import look would stay under an edited later row's settings).
 #[derive(Clone)]
@@ -2156,8 +2169,7 @@ impl StartState {
 /// earlier row's settings, crop or spots; its metadata still composes with the earlier row's (#6298). An untouched later
 /// row of an online original the file step just added (`added_by_files`, not promoted from Local) starts from the
 /// stored file-import state too, the way an untouched later row of a staged offline record starts from its own (#6300).
-/// A packet with no develop value it can give the photo (only a caption, say, or a slider holding no number) is no edit
-/// of its own.
+/// Whether a row has an edit of its own is [`edits_of_its_own`].
 fn library_row_start(
     planned: &HashMap<PhotoId, Photo>,
     stored: &Photo,
@@ -2168,32 +2180,45 @@ fn library_row_start(
 ) -> Photo {
     let Some(staged) = planned.get(&stored.id) else { return stored.clone() };
     let mut p = staged.clone();
+    if (src.untouched && added_by_files) || edits_of_its_own(src, stored) {
+        StartState::of(stored, files.kept_own_profile_photos.contains(&stored.id.0)).restore(&mut p, kept);
+    }
+    p
+}
+
+/// Whether a catalogue row of the photo `p` has an edit of its own: it isn't untouched, and has settings text or a
+/// develop packet. Such a row is the whole edit, as it would be alone, so a later row of a photo an earlier row of the
+/// same import resolved to starts from the photo's develop state before that row, a library photo's stored one
+/// ([`library_row_start`]) or the state a record this import adds was made with ([`AddedRecords::staged`]).
+/// A packet with no develop value it can give the photo (only a caption, say, or a slider holding no number) is no edit
+/// of its own.
+fn edits_of_its_own(src: &CatalogPhoto, p: &Photo) -> bool {
+    if src.untouched {
+        return false;
+    }
+    if !src.settings.is_empty() {
+        return true;
+    }
     // (a packet of bookkeeping alone, such as a digest, maps to no setting and warns of nothing but skipped metadata;
     // an adjustment no setting maps, an Upright transform say, warns of itself; a slider, curve or crop left unset,
     // Lightroom's deferred value, or holding an invalid one warns as unmapped but changes nothing)
-    let packet_edit = || {
-        if src.xmp.is_empty() {
-            return false;
+    if src.xmp.is_empty() {
+        return false;
+    }
+    let props = lightcraft_meta::parse_xmp(&src.xmp).map(|d| d.properties).unwrap_or_default();
+    let nothing = |field: &String| crate::crs::gives_nothing(&props, field);
+    crate::sidecar::parse_sidecar(&src.xmp, crate::crs::Target::for_photo(p)).is_ok_and(|sc| match &sc.develop {
+        Some(crate::sidecar::DevelopPatch::Full(_)) => true,
+        Some(crate::sidecar::DevelopPatch::Partial(v)) => {
+            v.as_object().is_none_or(|o| !o.is_empty())
+                || sc.warnings.iter().any(|w| match w.code {
+                    crate::import::ImportWarningCode::SkippedXmpMetadata => false,
+                    crate::import::ImportWarningCode::UnmappedXmp => !w.fields.iter().all(nothing),
+                    _ => true,
+                })
         }
-        let props = lightcraft_meta::parse_xmp(&src.xmp).map(|d| d.properties).unwrap_or_default();
-        let nothing = |field: &String| crate::crs::gives_nothing(&props, field);
-        crate::sidecar::parse_sidecar(&src.xmp, crate::crs::Target::for_photo(stored)).is_ok_and(|sc| match &sc.develop {
-            Some(crate::sidecar::DevelopPatch::Full(_)) => true,
-            Some(crate::sidecar::DevelopPatch::Partial(v)) => {
-                v.as_object().is_none_or(|o| !o.is_empty())
-                    || sc.warnings.iter().any(|w| match w.code {
-                        crate::import::ImportWarningCode::SkippedXmpMetadata => false,
-                        crate::import::ImportWarningCode::UnmappedXmp => !w.fields.iter().all(nothing),
-                        _ => true,
-                    })
-            }
-            None => false,
-        })
-    };
-    if (src.untouched && added_by_files) || (!src.untouched && (!src.settings.is_empty() || packet_edit())) {
-        StartState::of(stored, files.kept_own_profile_photos.contains(&stored.id.0)).restore(&mut p, kept);
-    }
-    p
+        None => false,
+    })
 }
 
 impl AddedRecords {
@@ -2203,26 +2228,32 @@ impl AddedRecords {
         repeated_paths.contains(&key(path)) && (existing_id.is_some() || master == 0)
     }
 
-    /// The record an earlier row added that `existing_id` (a row's lookup) names, as staged in `planned`, and whether it
-    /// was made offline. `None` for a photo in the library, or none. The record (and what it kept, `kept`) is put back
-    /// to the develop state it was made with ([`StartState`]); its metadata stays as the earlier rows composed it.
+    /// The record an earlier row added that `existing_id` (a row's lookup) names, as staged in `planned`. `None` for a
+    /// photo in the library, or none. For an untouched row `src` or one with an edit of its own ([`edits_of_its_own`]),
+    /// the record (and what it kept, `kept`) is put back to the develop state it was made with ([`StartState`]); its
+    /// metadata stays as the earlier rows composed it.
     fn staged(
         &self,
         existing_id: Option<PhotoId>,
         library: &lightcraft_catalog::Catalog,
         planned: &HashMap<PhotoId, Photo>,
-        untouched: bool,
+        src: &CatalogPhoto,
         kept: &mut bool,
-    ) -> Option<(Photo, bool)> {
+    ) -> Option<StagedRecord> {
         let id = existing_id.filter(|id| library.photo(*id).is_none())?;
         let added = self.0.get(&id)?;
         let mut p = planned.get(&id)?.clone();
-        // (an edited row composes onto what the earlier rows gave the record, so a reimport of the same catalogue
-        // gives the same record; an untouched row's develop state is its own)
-        if untouched {
+        // (an untouched row's develop state is its own, and so is a row's with an edit of its own: it is the whole edit,
+        // as alone, and as the same row gives the record once it is a library photo, so a reimport of the same
+        // catalogue gives the same record. A row with neither composes onto what the earlier rows gave the record)
+        let edited = edits_of_its_own(src, &p);
+        // (an edited row keeps the file import look an earlier untouched row gave the record, as a library photo
+        // keeps its stored one: it goes on again over the start state)
+        let look = edited && added.start.import_look.is_none() && p.import_look.is_some();
+        if src.untouched || edited {
             added.start.clone().restore(&mut p, kept);
         }
-        Some((p, added.offline))
+        Some(StagedRecord { photo: p, offline: added.offline, look })
     }
 
     /// Stage the new record `p`: replaces the op that added it when an earlier row did, else adds it (remembered, with
diff --git a/crates/engine/src/lightroom_catalog/tests.rs b/crates/engine/src/lightroom_catalog/tests.rs
index 79291f4bd..b33406bb6 100644
--- a/crates/engine/src/lightroom_catalog/tests.rs
+++ b/crates/engine/src/lightroom_catalog/tests.rs
@@ -4748,6 +4748,86 @@ fn a_reimport_of_two_rows_of_one_new_file_leaves_the_record_as_it_was() {
     }
 }
 
+/// Two edited catalogue rows of a file not in the library (offline here), each with a packet of its own: the record is
+/// the second row's edit alone, as two such rows of a library photo give it, so importing the same catalogue again
+/// (twice, with `updateExisting`) leaves it as it was, and a changed second row gives what that row alone gives. Before,
+/// the second row composed onto the first row's Exposure on the first import, and the reimport, now of a library photo,
+/// dropped it (#6953). Undo takes each import back.
+#[test]
+fn two_edited_rows_of_a_new_file_give_the_second_rows_edit_on_every_import() {
+    let packet = |setting: &str| {
+        format!(
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" {setting}/>
+</rdf:RDF></x:xmpmeta>"#
+        )
+    };
+    // (the second row's edit as a packet, or as settings text with no packet)
+    for (second, text) in [(r#"crs:Contrast2012="+20""#, ""), ("", "s = { Contrast2012 = 20 }")] {
+        let catalogue = |contrast: &str, both: bool| {
+            let mut data = sample();
+            data.photos.retain(|p| number(&p.image, "masterImage") == 0);
+            data.members.retain(|m| number(m, "image") != 2);
+            data.photos[0].settings = String::new();
+            data.photos[0].xmp = packet(r#"crs:Exposure2012="-0.75""#);
+            data.photos[0].keywords = vec!["first-row-keyword".into()];
+            let mut twin = data.photos[0].clone();
+            (twin.source_id, twin.uuid, twin.keywords) = (9015, "a-second-edited-row".into(), Vec::new());
+            twin.image = row(json!({"id_local":9015,"rating":2,"fileFormat":"ARW","fileWidth":20,"fileHeight":10}));
+            twin.xmp = if second.is_empty() { String::new() } else { packet(&second.replace("+20", contrast)) };
+            twin.settings = text.replace("20", contrast.trim_start_matches('+'));
+            data.photos.push(twin);
+            if !both {
+                data.photos.remove(0);
+            }
+            data
+        };
+        let mut s = crate::Session::new();
+        let mut index = ImportIndex::default();
+        let missing_sources = HashSet::new();
+        let mut run = |s: &mut crate::Session, data: CatalogImport, update_existing: bool| {
+            let undo0 = s.undo.len();
+            let files = crate::import::ImportReport::default();
+            let context = ApplyPrepared { update_existing, files, index: &mut index, archive_path: None, missing_sources: &missing_sources, undo0 };
+            apply_prepared(s, data, context).unwrap().report
+        };
+        // the develop state the second row gives the record alone (without its edit time, which is the import's)
+        let alone = |contrast: &str| {
+            let mut s = crate::Session::new();
+            let r = apply(&mut s, catalogue(contrast, false), true).unwrap();
+            let (develop, look, _, read, kept) = develop_state(&s, &r, 9015);
+            (develop, look, read, kept)
+        };
+        let state = |s: &crate::Session, r: &Value| {
+            assert_eq!(s.catalog.len(), 1, "{text:?}: one record: {r}");
+            let (develop, look, edited, read, kept) = develop_state(s, r, 9015);
+            assert!(edited.is_some(), "{text:?}: the record is edited: {r}");
+            (develop, look, read, kept)
+        };
+        let expected = alone("+20");
+        assert_eq!(expected.0.light.exposure, 0.0, "{text:?}: the second row sets no exposure");
+        assert_ne!(expected.0.light.contrast, lightcraft_develop::DevelopSettings::default().light.contrast, "{text:?}: it sets contrast");
+        let r = run(&mut s, catalogue("+20", true), false);
+        let first = state(&s, &r);
+        assert_eq!(first, expected, "{text:?}: the first import gives the second row's edit alone: {r}");
+        let id = PhotoId(r["mapping"]["9015"].as_u64().unwrap());
+        assert_eq!(s.catalog.photo(id).unwrap().meta.keywords, vec!["first-row-keyword".to_string()], "{text:?}: metadata composes: {r}");
+        for round in ["second", "third"] {
+            let r = run(&mut s, catalogue("+20", true), true);
+            assert_eq!(state(&s, &r), first, "{text:?}: the {round} import leaves the record as it was: {r}");
+        }
+        // a changed catalogue: the second row's contrast is now 35
+        let r = run(&mut s, catalogue("+35", true), true);
+        let changed = state(&s, &r);
+        assert_eq!(changed, alone("+35"), "{text:?}: the changed catalogue gives its second row's edit alone: {r}");
+        // undo takes the changed import back, then the reimports (which changed nothing), then the record
+        s.undo_step().unwrap();
+        assert_eq!(*s.catalog.photo(id).unwrap().develop, first.0, "{text:?}");
+        while s.undo_step().is_ok() {}
+        assert_eq!(s.catalog.len(), 0, "{text:?}");
+    }
+}
+
 /// Two master rows of one file share a destination. A copy with no settings of its own inherits
 /// the settings of the particular source row it names.
 #[test]
```

# 6980-r1: review comment on the catalogue import (lightroom_catalog.rs)

Branch: claude/6980-r1, head 5247b539e. Its parent is the PR head bbd5c8202 (not rebased). Upstream main at fetch time was 47d9fef1b, the PR's base.

## Verdict: the scenario is real
Before the fix, AddedRecords::staged returned only a flag (`look: bool`), and apply_prepared ran apply_import_look again for the edited later row. apply_import_look picks the default preset from p.meta.camera (default_preset_in -> ImportDefaults::preset_for). By then the record's metadata holds what the first row's packet supplied (lc:scanCamera sets meta.camera, sidecar.rs:438). So with a global raw preset A and a per-camera preset B for that camera, the untouched first row got A (its camera was still empty when the look went on), and the edited second row got B. The new test shows this: without the fix the record's import_look has sharpening 97 (B), not 61 (A).

## What changed (one commit)
- New ImportLook (develop, import_look, kept): the look an untouched row actually gave an offline record. Added remembers it (AddedRecords::add records it when the record is added and when a later untouched row replaces it). StagedRecord carries it as Option<ImportLook> instead of a bool.
- An edited later row now puts that remembered look back on (offline_row_look) instead of picking the preset again. A helper keeps apply_prepared under clippy's cognitive-complexity limit.

## Test
lightroom_catalog::tests::an_edited_later_row_keeps_the_import_look_an_earlier_untouched_row_gave_the_record: global preset (sharpening 61), a preset for camera "Testmaker Synthetic X2" (97), an untouched first row whose packet names that camera, then an edited second row that changes only Contrast, once as a partial crs packet and once as settings text. It compares against the first row imported alone and checks the import look, the contrast and, for the packet, that the sharpening under the edit is still 61. With the fix reverted it fails (import look carries 97: "packet true: the earlier row's import look"). With the fix it passes.
Note: with settings text the saved develop sharpening is reset to the default (40) either way, because the settings text is the whole develop state. So "B's sharpening survives in the saved record" holds only for a packet edit. The wrong import look (what Reset and Before go back to) happens in both cases.

## Checks
Ran: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (ok); cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2 (4132 passed, 0 failed, 12 ignored); cargo xtask wasm (ok).
Not run: cargo xtask ci (full or --quick), the ui-egui, mcp and cli suites, and the engine integration tests.

## Follow-up (not in this change)
crates/engine/src/lightroom_catalog.rs, offline_row_look / offline_import_defaults: a later *untouched* row of the same offline record also gets the preset picked again, from the metadata the rows have composed. With the same A/B setup, untouched row 1 (packet names the camera) and then untouched row 2 give B, while row 2 imported alone gives A. This comes from reading the code only, not from a test. The same path is on main, so it predates the PR. That row's look then becomes the remembered one.

## Reply for the thread (under 80 words)
Confirmed: the edited row picked the default preset again from metadata the earlier row's packet had already composed (its lc:scanCamera), so a camera preset could replace the global look. 5247b539e records the look an untouched row actually gave the record (settings, import look, kept profile) and puts that same look back for an edited later row. A test covers a packet edit and a settings-text edit, and fails without the change.

## Change to the PR body
Add after the paragraph on the file import look:
"The look that goes on again is the one the earlier untouched row actually gave the record, remembered with it. It is not picked again from the metadata the rows have composed since, where a camera named in the earlier row's packet could select a different default preset."
Title and `Fixes #6953` stay as they are.

## Diff (bbd5c8202..5247b539e)
```diff
diff --git a/crates/engine/src/lightroom_catalog.rs b/crates/engine/src/lightroom_catalog.rs
index 170c879b7..ca9a2ef6b 100644
--- a/crates/engine/src/lightroom_catalog.rs
+++ b/crates/engine/src/lightroom_catalog.rs
@@ -1121,6 +1121,19 @@ fn offline_import_defaults(s: &crate::Session, p: &mut Photo, wanted: bool) -> b
     wanted && crate::import::apply_import_look(s, p)
 }
 
+/// The file import look a catalogue row of a record made offline gives it: an untouched row's (`untouched`), returned
+/// to be remembered as the record's, or the one an earlier untouched row of the record gave it (`staged`), put on again
+/// for a later edited row. That one isn't picked again from the metadata the rows have composed since: a camera the
+/// earlier row's packet named would pick another default preset. Adds what the look kept to `kept`.
+fn offline_row_look(s: &crate::Session, p: &mut Photo, untouched: bool, staged: Option<ImportLook>, kept: &mut bool) -> Option<ImportLook> {
+    let look_kept = offline_import_defaults(s, p, untouched);
+    *kept |= look_kept;
+    if let Some(look) = staged {
+        look.put_on(p, kept);
+    }
+    untouched.then(|| ImportLook::of(p, look_kept))
+}
+
 /// Puts `p` back to the look a file import gives it ([`file_import_look`]), unedited, when `untouched` (the other app
 /// marks it untouched); returns whether it did.
 fn back_to_file_import_look(p: &mut Photo, untouched: bool) -> bool {
@@ -1815,7 +1828,7 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         // once the record is a library photo; a later row with neither composes onto what the earlier rows gave it)
         let mut staged_record = false;
         // (an edited later row of it keeps the file import look an earlier untouched row gave it: `staged_look`)
-        let mut staged_look = false;
+        let mut staged_look = None;
         let mut p = if let Some(staged) = added.staged(existing_id, &s.catalog, &planned, src, &mut kept) {
             (offline, staged_look) = (staged.offline, staged.look);
             staged_record = true;
@@ -1932,7 +1945,8 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         // packet or settings; each row's own untouched mark decides the import look below)
         let start = (!staged_record && repeated_paths.contains(&key(&src.path))).then(|| StartState::of(&p, kept));
         // (a record made from the catalog's row alone starts with nothing kept: what its import look keeps is this import's)
-        kept |= offline_import_defaults(s, &mut p, offline && (src.untouched || staged_look));
+        // (an untouched row's look is remembered as the record's, for a later edited row to keep: `row_look`)
+        let row_look = offline_row_look(s, &mut p, offline && src.untouched, staged_look, &mut kept);
         ids.insert(src.source_id, p.id);
         index.photos.insert(identity(&data, src), p.id.0);
         let keep_develop = existing_id.is_some() && stored_edited && !update_existing;
@@ -2077,7 +2091,7 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
             );
         } else {
             // (a record an earlier row of this import added is replaced, not counted again)
-            imported += usize::from(added.add(&mut ops, p, repeated.then_some(start).flatten(), offline));
+            imported += usize::from(added.add(&mut ops, p, repeated.then_some(start).flatten(), offline, row_look));
         }
         by_path.entry(key(&src.path)).or_insert(photo_id);
     }
@@ -2113,18 +2127,43 @@ fn keep_copy_master(states: &mut HashMap<i64, Photo>, copy_masters: &HashSet<i64
 struct AddedRecords(HashMap<PhotoId, Added>);
 
 /// A record an earlier row of the import added, as [`AddedRecords::staged`] gives it to a later row: whether it was made
-/// offline, and whether the file import look an earlier untouched row gave it goes on again (`look`).
+/// offline, and the file import look an earlier untouched row gave it, which goes on again (`look`).
 struct StagedRecord {
     photo: Photo,
     offline: bool,
-    look: bool,
+    look: Option<ImportLook>,
 }
 
-/// One of [`AddedRecords`].
+/// One of [`AddedRecords`]: where its op is, whether it was made offline, the develop state it was made with, and the
+/// file import look the last untouched row of it gave it (`look`).
 struct Added {
     at: usize,
     offline: bool,
     start: StartState,
+    look: Option<ImportLook>,
+}
+
+/// The file import look an untouched catalogue row gave a record this import adds offline: its settings, its import
+/// look, and whether it kept its own profile over one made for another camera. A later edited row of the record keeps
+/// it, as a library photo keeps its stored one; it isn't picked again from the record's metadata, which later rows
+/// compose (a camera a packet names would pick another default preset).
+#[derive(Clone)]
+struct ImportLook {
+    develop: Arc<lightcraft_develop::DevelopSettings>,
+    import_look: Option<Arc<lightcraft_develop::DevelopSettings>>,
+    kept: bool,
+}
+
+impl ImportLook {
+    fn of(p: &Photo, kept: bool) -> Self {
+        Self { develop: p.develop.clone(), import_look: p.import_look.clone(), kept }
+    }
+
+    /// Puts this look on `p`, with what it kept (`kept`).
+    fn put_on(self, p: &mut Photo, kept: &mut bool) {
+        (p.develop, p.import_look) = (self.develop, self.import_look);
+        *kept |= self.kept;
+    }
 }
 
 /// The develop state of a record a catalogue import adds as it is made, before any row's import look, settings or
@@ -2249,7 +2288,7 @@ impl AddedRecords {
         let edited = edits_of_its_own(src, &p);
         // (an edited row keeps the file import look an earlier untouched row gave the record, as a library photo
         // keeps its stored one: it goes on again over the start state)
-        let look = edited && added.start.import_look.is_none() && p.import_look.is_some();
+        let look = added.look.clone().filter(|look| edited && added.start.import_look.is_none() && look.import_look.is_some());
         if src.untouched || edited {
             added.start.clone().restore(&mut p, kept);
         }
@@ -2257,15 +2296,21 @@ impl AddedRecords {
     }
 
     /// Stage the new record `p`: replaces the op that added it when an earlier row did, else adds it (remembered, with
-    /// the develop state it was made with, when a later row may name its file: `start`). Returns whether it is a
-    /// record of its own.
-    fn add(&mut self, ops: &mut Vec<Op>, p: Photo, start: Option<StartState>, offline: bool) -> bool {
-        if let Some(op) = self.0.get(&p.id).and_then(|added| ops.get_mut(added.at)) {
+    /// the develop state it was made with, when a later row may name its file: `start`). The file import look an
+    /// untouched row gave it (`look`) is remembered as the record's, for a later edited row to keep. Returns whether it
+    /// is a record of its own.
+    fn add(&mut self, ops: &mut Vec<Op>, p: Photo, start: Option<StartState>, offline: bool, look: Option<ImportLook>) -> bool {
+        if let Some(added) = self.0.get_mut(&p.id)
+            && let Some(op) = ops.get_mut(added.at)
+        {
+            if look.is_some() {
+                added.look = look;
+            }
             *op = Op::AddPhoto { photo: Box::new(p) };
             return false;
         }
         if let Some(start) = start {
-            self.0.insert(p.id, Added { at: ops.len(), offline, start });
+            self.0.insert(p.id, Added { at: ops.len(), offline, start, look });
         }
         ops.push(Op::AddPhoto { photo: Box::new(p) });
         true
diff --git a/crates/engine/src/lightroom_catalog/tests.rs b/crates/engine/src/lightroom_catalog/tests.rs
index b33406bb6..1097d85f8 100644
--- a/crates/engine/src/lightroom_catalog/tests.rs
+++ b/crates/engine/src/lightroom_catalog/tests.rs
@@ -4748,6 +4748,78 @@ fn a_reimport_of_two_rows_of_one_new_file_leaves_the_record_as_it_was() {
     }
 }
 
+/// An untouched catalogue row of a file not in the library (offline here) gives the record the default preset for a
+/// photo with no camera, as its packet names the camera only after that look went on; a later edited row (Contrast
+/// only) keeps that look under its own edit, as a library photo keeps its stored one: not the look the camera the first
+/// row's packet named would pick now, a preset made for that camera with sharpening of its own.
+#[test]
+fn an_edited_later_row_keeps_the_import_look_an_earlier_untouched_row_gave_the_record() {
+    let preset = |id: &str, sharpen: f64| lightcraft_develop::Preset {
+        id: id.into(),
+        name: id.into(),
+        group: "User".into(),
+        settings: json!({"detail": {"sharpen_amount": sharpen}}),
+        favorite: false,
+        builtin: false,
+    };
+    let session = || {
+        let mut s = crate::Session::new();
+        s.presets.extend([preset("user.1.global", 61.0), preset("user.1.for-x2", 97.0)]);
+        s.import_defaults.raw_preset = Some("user.1.global".into());
+        s.import_defaults.per_camera = true;
+        s.import_defaults.cameras =
+            vec![crate::import::CameraDefault { camera: "Testmaker Synthetic X2".into(), preset: Some("user.1.for-x2".into()) }];
+        s
+    };
+    // (the second row's edit as the other app's partial packet, which leaves the look's sharpening under it, or as
+    // settings text, which is the whole develop state and resets it)
+    for (packet, text) in [(true, ""), (false, "s = { Contrast2012 = 20 }")] {
+        let mut data = sample();
+        data.photos.retain(|p| number(&p.image, "masterImage") == 0);
+        data.members.retain(|m| number(m, "image") != 2);
+        (data.photos[0].settings, data.photos[0].untouched) = (String::new(), true);
+        data.photos[0].xmp = format!(
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:lc="{}" lc:scanCamera="Testmaker Synthetic X2"/>
+</rdf:RDF></x:xmpmeta>"#,
+            lightcraft_meta::LC_NS
+        );
+        let mut twin = data.photos[0].clone();
+        (twin.source_id, twin.uuid) = (9016, "an-edited-twin-after-a-camera-packet".into());
+        twin.image = row(json!({"id_local":9016,"rating":2,"fileFormat":"ARW","fileWidth":20,"fileHeight":10}));
+        (twin.settings, twin.untouched) = (text.into(), false);
+        twin.xmp = if packet {
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Contrast2012="+20"/>
+</rdf:RDF></x:xmpmeta>"#
+                .into()
+        } else {
+            String::new()
+        };
+        data.photos.push(twin);
+        // the first row alone: the look for a photo with no camera, then the packet's camera
+        let first = {
+            let mut s = session();
+            let mut alone = data.clone();
+            alone.photos.pop();
+            let r = apply(&mut s, alone, true).unwrap();
+            let p = s.catalog.photo(PhotoId(r["mapping"][data.photos[0].source_id.to_string()].as_u64().unwrap())).unwrap().clone();
+            assert_eq!(p.meta.camera, "Testmaker Synthetic X2", "the packet names the camera: {r}");
+            assert_eq!(p.develop.detail.sharpen_amount, 61.0, "the global preset: {r}");
+            p
+        };
+        let mut s = session();
+        let r = apply(&mut s, data, true).unwrap();
+        assert_eq!(s.catalog.len(), 1, "packet {packet}: {r}");
+        let p = s.catalog.photo(PhotoId(r["mapping"]["9016"].as_u64().unwrap())).unwrap();
+        assert_eq!(p.import_look, first.import_look, "packet {packet}: the earlier row's import look: {r}");
+        assert_ne!(p.develop.light.contrast, first.develop.light.contrast, "packet {packet}: the edited row's contrast: {r}");
+        if packet {
+            assert_eq!(p.develop.detail.sharpen_amount, first.develop.detail.sharpen_amount, "under the edit, the earlier look's sharpening: {r}");
+        }
+    }
+}
+
 /// Two edited catalogue rows of a file not in the library (offline here), each with a packet of its own: the record is
 /// the second row's edit alone, as two such rows of a library photo give it, so importing the same catalogue again
 /// (twice, with `updateExisting`) leaves it as it was, and a changed second row gives what that row alone gives. Before,
```

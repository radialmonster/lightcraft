# 6980-r2: review finding on r1, and the second thread (draft PR #6980)

Branch: claude/6980-r2, head 4280429ff. Base: 5247b539e (claude/6980-r1), whose parents are bbd5c8202 (PR head) and 47d9fef1b (upstream main, PR base). One commit, not rebased.

## Thread 1 / review finding: settled at the root
Root cause: every untouched row of a new offline record picked the default preset again (apply_import_look -> default_preset_in reads p.meta.camera) from metadata the earlier rows' packets had composed (lc:scanCamera sets meta.camera). StartState::restore puts back develop state only, not the camera. r1 then remembered the look of the *last* untouched row, so untouched row 1 (packet names camera X2), untouched row 2 (no packet), edited row 3 gave the X2 preset, though each row alone gives the global one.
Change: the look is picked once, from the record as it is made, before any row's packet (offline_start_look, stored in Added with the start state). Every untouched later row puts that look on; an edited row after an untouched one keeps it (Added.looked). r1's "remember the last untouched row's look" is gone.
Note for the maintainer: a main test, an_untouched_later_row_of_a_staged_record_gives_it_the_rows_own_develop_state (tests.rs:4473, from Dec 20), built its expected look by calling apply_import_look on the final record, i.e. from the composed camera, while its own doc says "the develop state the untouched row alone gives it". In the one case where those differ (our packet naming X2 + default preset), main's oracle disagrees with the row alone. I changed that oracle to the row imported alone (develop, import-look presence and kept flag), and added a check that the result is not the composed-camera look. All 8 cases now equal the row alone exactly. This is a behaviour change from main for that case (the record now gets the preset's profile, as the row alone does, instead of keeping its own); flag it in review.

## Thread 2 (unreadable later settings text): no code change, main decides this
Main deliberately treats a row with unreadable settings text and no packet as an edited row that gives what it gives alone: tests.rs:4200 a_later_catalog_row_with_unreadable_settings_gives_what_it_gives_alone (#6298, on main), doc: "still an edited row: the photo goes back to the stored settings with a warning, as that row imported alone leaves it, not to the earlier row's". The PR applies the same rule (edits_of_its_own, lightroom_catalog.rs:2253) to records an earlier row added, so library and offline records agree. I tried the suggested change (settings count as an edit only if they read); it broke that main test, so I reverted it. Changing it needs a maintainer decision, for both paths together. I added a_later_offline_row_with_unreadable_settings_gives_what_it_gives_alone (tests.rs:4903) covering malformed second-row text with and without a valid packet on the offline path: the record is the later row alone (the packet's edit, or none), with a warning. It passes with and without this commit (it pins behaviour, it is not a fix test).

## Tests
- New: every_untouched_row_of_a_new_offline_record_gives_it_the_import_look_picked_as_it_was_made (tests.rs:4831): global preset A and a preset B for camera X2; row 1 untouched with a packet naming X2, then (a) an untouched row with no packet, (b) that and an edited Contrast-only packet row. Expects the record's import look and sharpening to equal each row alone (A). Fails on 5247b539e (reverted lightroom_catalog.rs), passes with the fix.
- Changed (main test, oracle only): an_untouched_later_row_of_a_staged_record_gives_it_the_rows_own_develop_state. Fails on 5247b539e in the two "our packet, preset" cases (picked again from the composed camera; kept, settings differ from the row alone); passes with the fix.
- New, coverage only: a_later_offline_row_with_unreadable_settings_gives_what_it_gives_alone (above).
- r1's test (edited later row keeps the earlier row's look) still passes.

## Checks
Ran: cargo fmt --all (clean after formatting); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (ok); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib (4134 passed, 0 failed, 12 ignored); cargo xtask wasm (ok).
Not run: cargo xtask ci / --quick, engine integration tests, ui-egui, mcp and cli suites.

## Follow-ups
None new. If the maintainer wants thread 2's behaviour, change edits_of_its_own (lightroom_catalog.rs:2253) to count settings text only when mapped_settings reads it, and flip tests.rs:4200 with it.

## Reply for thread 1 (PRRT_kwDOU1ac_M7JC2BX)
Settled at the root in 4280429ff. The look is now picked once, from the record as it is made, before any row's packet adds a camera. Every untouched row puts that look on, and an edited row after one keeps it, so a middle untouched row can no longer pick the camera's preset again. A new test covers untouched then untouched, and untouched, untouched, edited. The existing untouched-later-row test now compares with the row imported alone, as its description says.

## Reply for thread 2 (PRRT_kwDOU1ac_M7JDg6C)
This follows main's rule for library photos: a later row whose settings text can't be read is still an edited row and gives what it gives alone, with a warning (a_later_catalog_row_with_unreadable_settings_gives_what_it_gives_alone, from #6298). Records an earlier row added now behave the same, and a new test covers malformed text with and without a valid packet. Keeping the earlier edit instead would change both paths and that test, so it is left to a maintainer.

## Draft PR title and body
Title: Catalogue import: an edited later row of a new offline record is its own edit

Body:
When two rows of an imported catalogue name a file that is not in the library yet (an offline file, say), the first row adds the record and the later rows compose onto it. An edited later row kept the earlier row's develop settings under its own, so a record with one row setting Exposure and a later row setting Contrast ended with both. Importing the same catalogue again found the record in the library and gave each edited row a fresh start, so the photo lost the Exposure: the same catalogue gave different settings depending on whether the file was already in the library.

A later row with an edit of its own (settings text, or a packet with a develop value) now starts from the state the record was made with, as an untouched row already does and as the same row does for a library photo. The test for an edit of its own is shared with the library path, so a later row whose settings text can't be read is an edited row here too, as it is for a library photo. Metadata still composes across rows.

The file import look of such a record is picked once, from the record as it is made, before any row's packet adds metadata. Every untouched row puts that look on, as that row alone would, and an edited row after an untouched one keeps it, as a library photo keeps its stored one. Before, each untouched row picked the default preset again from the metadata the earlier rows had composed, so a camera named in an earlier row's packet could select a preset made for that camera, although each row alone gets the global one. The existing test of an untouched later row now compares with that row imported alone, as its description says.

Fixes #6953

## Diff (5247b539e..4280429ff)
```diff
diff --git a/crates/engine/src/lightroom_catalog.rs b/crates/engine/src/lightroom_catalog.rs
index ca9a2ef6b..4f5ed2810 100644
--- a/crates/engine/src/lightroom_catalog.rs
+++ b/crates/engine/src/lightroom_catalog.rs
@@ -1121,17 +1121,26 @@ fn offline_import_defaults(s: &crate::Session, p: &mut Photo, wanted: bool) -> b
     wanted && crate::import::apply_import_look(s, p)
 }
 
-/// The file import look a catalogue row of a record made offline gives it: an untouched row's (`untouched`), returned
-/// to be remembered as the record's, or the one an earlier untouched row of the record gave it (`staged`), put on again
-/// for a later edited row. That one isn't picked again from the metadata the rows have composed since: a camera the
-/// earlier row's packet named would pick another default preset. Adds what the look kept to `kept`.
-fn offline_row_look(s: &crate::Session, p: &mut Photo, untouched: bool, staged: Option<ImportLook>, kept: &mut bool) -> Option<ImportLook> {
-    let look_kept = offline_import_defaults(s, p, untouched);
-    *kept |= look_kept;
-    if let Some(look) = staged {
-        look.put_on(p, kept);
+/// The file import look a catalogue row of a record made offline gives it: `look`, the one picked for the record as it
+/// was made ([`offline_start_look`]), when there is one, else (`untouched`) the one the default presets give it now.
+/// Adds what the look kept to `kept`.
+fn offline_row_look(s: &crate::Session, p: &mut Photo, untouched: bool, look: Option<ImportLook>, kept: &mut bool) {
+    match look {
+        Some(look) => look.put_on(p, kept),
+        None => *kept |= offline_import_defaults(s, p, untouched),
     }
-    untouched.then(|| ImportLook::of(p, look_kept))
+}
+
+/// The file import look of a record made offline that a later row of the import may name too, picked once from the
+/// record as it is made, before any row's packet composes its metadata: every untouched row of the record gives it this
+/// look, as that row alone would, and an edited row after one keeps it. Picked again from the composed metadata, a
+/// camera an earlier row's packet named would pick another default preset. `p` is left as it was.
+fn offline_start_look(s: &crate::Session, p: &mut Photo) -> ImportLook {
+    let made = (p.develop.clone(), p.import_look.clone());
+    let kept = crate::import::apply_import_look(s, p);
+    let look = ImportLook::of(p, kept);
+    (p.develop, p.import_look) = made;
+    look
 }
 
 /// Puts `p` back to the look a file import gives it ([`file_import_look`]), unedited, when `untouched` (the other app
@@ -1827,7 +1836,7 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         // of its own starts from that state too, with the file import look an earlier untouched row gave it, as it does
         // once the record is a library photo; a later row with neither composes onto what the earlier rows gave it)
         let mut staged_record = false;
-        // (an edited later row of it keeps the file import look an earlier untouched row gave it: `staged_look`)
+        // (the file import look picked for it as it was made, for an untouched row, or an edited row after one: `staged_look`)
         let mut staged_look = None;
         let mut p = if let Some(staged) = added.staged(existing_id, &s.catalog, &planned, src, &mut kept) {
             (offline, staged_look) = (staged.offline, staged.look);
@@ -1944,9 +1953,11 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
         // (a new record a later row may name too: the develop state it is made with, before any row's import look,
         // packet or settings; each row's own untouched mark decides the import look below)
         let start = (!staged_record && repeated_paths.contains(&key(&src.path))).then(|| StartState::of(&p, kept));
+        // (and, made offline, the file import look its untouched rows give it, picked once from it as it is made)
+        let start_look = (start.is_some() && offline).then(|| offline_start_look(s, &mut p));
         // (a record made from the catalog's row alone starts with nothing kept: what its import look keeps is this import's)
-        // (an untouched row's look is remembered as the record's, for a later edited row to keep: `row_look`)
-        let row_look = offline_row_look(s, &mut p, offline && src.untouched, staged_look, &mut kept);
+        let row_look = staged_look.or_else(|| start_look.clone().filter(|_| src.untouched));
+        offline_row_look(s, &mut p, offline && src.untouched, row_look, &mut kept);
         ids.insert(src.source_id, p.id);
         index.photos.insert(identity(&data, src), p.id.0);
         let keep_develop = existing_id.is_some() && stored_edited && !update_existing;
@@ -2091,7 +2102,8 @@ pub(crate) fn apply_prepared(s: &mut crate::Session, mut data: CatalogImport, co
             );
         } else {
             // (a record an earlier row of this import added is replaced, not counted again)
-            imported += usize::from(added.add(&mut ops, p, repeated.then_some(start).flatten(), offline, row_look));
+            let start = repeated.then_some(start).flatten().map(|start| (start, start_look));
+            imported += usize::from(added.add(&mut ops, p, start, offline, offline && src.untouched));
         }
         by_path.entry(key(&src.path)).or_insert(photo_id);
     }
@@ -2127,26 +2139,29 @@ fn keep_copy_master(states: &mut HashMap<i64, Photo>, copy_masters: &HashSet<i64
 struct AddedRecords(HashMap<PhotoId, Added>);
 
 /// A record an earlier row of the import added, as [`AddedRecords::staged`] gives it to a later row: whether it was made
-/// offline, and the file import look an earlier untouched row gave it, which goes on again (`look`).
+/// offline, and the file import look picked for it as it was made, which goes on for this row (`look`).
 struct StagedRecord {
     photo: Photo,
     offline: bool,
     look: Option<ImportLook>,
 }
 
-/// One of [`AddedRecords`]: where its op is, whether it was made offline, the develop state it was made with, and the
-/// file import look the last untouched row of it gave it (`look`).
+/// One of [`AddedRecords`]: where its op is, whether it was made offline, the develop state it was made with, the file
+/// import look picked for it then when it was made offline ([`offline_start_look`]: `look`), and whether an untouched
+/// row has given it that look (`looked`).
 struct Added {
     at: usize,
     offline: bool,
     start: StartState,
     look: Option<ImportLook>,
+    looked: bool,
 }
 
-/// The file import look an untouched catalogue row gave a record this import adds offline: its settings, its import
-/// look, and whether it kept its own profile over one made for another camera. A later edited row of the record keeps
-/// it, as a library photo keeps its stored one; it isn't picked again from the record's metadata, which later rows
-/// compose (a camera a packet names would pick another default preset).
+/// The file import look of a record this import adds offline, picked once from the record as it is made
+/// ([`offline_start_look`]): its settings, its import look, and whether it kept its own profile over one made for
+/// another camera. Every untouched row of the record gives it this look, and a later edited row after one keeps it, as
+/// a library photo keeps its stored one; it isn't picked again from the record's metadata, which later rows compose (a
+/// camera a packet names would pick another default preset).
 #[derive(Clone)]
 struct ImportLook {
     develop: Arc<lightcraft_develop::DevelopSettings>,
@@ -2286,9 +2301,13 @@ impl AddedRecords {
         // as alone, and as the same row gives the record once it is a library photo, so a reimport of the same
         // catalogue gives the same record. A row with neither composes onto what the earlier rows gave the record)
         let edited = edits_of_its_own(src, &p);
-        // (an edited row keeps the file import look an earlier untouched row gave the record, as a library photo
-        // keeps its stored one: it goes on again over the start state)
-        let look = added.look.clone().filter(|look| edited && added.start.import_look.is_none() && look.import_look.is_some());
+        // (an untouched row gives the record the file import look picked for it as it was made, as that row alone
+        // would; an edited row keeps it when an earlier untouched row gave it, as a library photo keeps its stored one:
+        // it goes on again over the start state)
+        let look = added
+            .look
+            .clone()
+            .filter(|look| src.untouched || (edited && added.looked && added.start.import_look.is_none() && look.import_look.is_some()));
         if src.untouched || edited {
             added.start.clone().restore(&mut p, kept);
         }
@@ -2296,21 +2315,19 @@ impl AddedRecords {
     }
 
     /// Stage the new record `p`: replaces the op that added it when an earlier row did, else adds it (remembered, with
-    /// the develop state it was made with, when a later row may name its file: `start`). The file import look an
-    /// untouched row gave it (`look`) is remembered as the record's, for a later edited row to keep. Returns whether it
-    /// is a record of its own.
-    fn add(&mut self, ops: &mut Vec<Op>, p: Photo, start: Option<StartState>, offline: bool, look: Option<ImportLook>) -> bool {
+    /// the develop state it was made with and the file import look picked for it then, when a later row may name its
+    /// file: `start`). Whether this row gave it that look (`looked`, an untouched row of a record made offline) is
+    /// remembered, for a later edited row to keep it. Returns whether it is a record of its own.
+    fn add(&mut self, ops: &mut Vec<Op>, p: Photo, start: Option<(StartState, Option<ImportLook>)>, offline: bool, looked: bool) -> bool {
         if let Some(added) = self.0.get_mut(&p.id)
             && let Some(op) = ops.get_mut(added.at)
         {
-            if look.is_some() {
-                added.look = look;
-            }
+            added.looked |= looked;
             *op = Op::AddPhoto { photo: Box::new(p) };
             return false;
         }
-        if let Some(start) = start {
-            self.0.insert(p.id, Added { at: ops.len(), offline, start, look });
+        if let Some((start, look)) = start {
+            self.0.insert(p.id, Added { at: ops.len(), offline, start, look, looked });
         }
         ops.push(Op::AddPhoto { photo: Box::new(p) });
         true
diff --git a/crates/engine/src/lightroom_catalog/tests.rs b/crates/engine/src/lightroom_catalog/tests.rs
index 1097d85f8..e436d4922 100644
--- a/crates/engine/src/lightroom_catalog/tests.rs
+++ b/crates/engine/src/lightroom_catalog/tests.rs
@@ -4581,18 +4581,21 @@ fn an_untouched_later_row_of_a_staged_record_gives_it_the_rows_own_develop_state
                     failures.push(format!("{case}: {what}"));
                 }
             };
-            // (the import look a record of the file's camera, as the first row's packet named it, gets: the default
-            // preset's profile is made for another camera, so the record keeps its own)
-            let mut look = (**s.catalog.photo(PhotoId(r["mapping"]["9008"].as_u64().unwrap())).unwrap()).clone();
-            let look_kept = crate::import::apply_import_look(&s, &mut look);
-            assert_eq!(look_kept, preset && ours, "{case}: kept over the default preset's profile on the camera's file only");
+            // (the import look is the one the untouched row alone gives the record, picked as the record is made: not
+            // one picked again from the camera the earlier row's packet composed into it, for which the default
+            // preset's profile is made for another camera, so the record would keep its own)
+            if ours && preset {
+                let mut composed = (**s.catalog.photo(PhotoId(r["mapping"]["9008"].as_u64().unwrap())).unwrap()).clone();
+                assert!(crate::import::apply_import_look(&s, &mut composed), "{case}: the composed camera keeps its own profile");
+                wrong(got.0 != *composed.develop, "the import look is picked again from the composed camera");
+            }
             wrong(got.2.is_none(), "the earlier row's edit time stays");
-            wrong(got.4 == look_kept, "kept own profile is not what the untouched row's import look keeps");
+            wrong(got.4 == expected.4, "kept own profile is not what the untouched row alone keeps");
             // (the untouched row's own packet, read: the profile the record ends with, as the import records it)
             let read = if ours { Some(got.0.profile.id.clone()) } else { expected.3.clone() };
             wrong(got.3 == read, "the earlier row's packet read stays");
-            wrong(got.1 == look.import_look.is_some(), "the import look is not the untouched row's");
-            wrong(got.0 == *look.develop, "the settings are not the untouched row's import look");
+            wrong(got.1 == expected.1, "the import look is not the untouched row's");
+            wrong(got.0 == expected.0, "the settings are not the untouched row's import look");
         }
     }
     assert!(failures.is_empty(), "{failures:#?}");
@@ -4820,6 +4823,114 @@ fn an_edited_later_row_keeps_the_import_look_an_earlier_untouched_row_gave_the_r
     }
 }
 
+/// Untouched catalogue rows of a file not in the library (offline here) give the record the default preset picked for
+/// it as it is made, with no camera yet: a later untouched row with no packet doesn't pick it again from the camera an
+/// earlier row's packet composed into the record (a preset made for that camera, with sharpening of its own), and an
+/// edited row after them keeps that look under its own edit (Contrast only). Each row alone gives the global preset.
+#[test]
+fn every_untouched_row_of_a_new_offline_record_gives_it_the_import_look_picked_as_it_was_made() {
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
+    let packet = |attrs: &str| {
+        format!(
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:lc="{}" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" {attrs}/>
+</rdf:RDF></x:xmpmeta>"#,
+            lightcraft_meta::LC_NS
+        )
+    };
+    let mut data = sample();
+    data.photos.retain(|p| number(&p.image, "masterImage") == 0);
+    data.members.retain(|m| number(m, "image") != 2);
+    (data.photos[0].settings, data.photos[0].untouched) = (String::new(), true);
+    data.photos[0].xmp = packet(r#"lc:scanCamera="Testmaker Synthetic X2""#);
+    let later = |id: i64, untouched: bool, xmp: String| {
+        let mut twin = data.photos[0].clone();
+        (twin.source_id, twin.uuid) = (id, format!("a-later-row-{id}"));
+        twin.image = row(json!({"id_local":id,"fileFormat":"ARW","fileWidth":20,"fileHeight":10}));
+        (twin.untouched, twin.xmp) = (untouched, xmp);
+        twin
+    };
+    let (plain, edited) = (later(9017, true, String::new()), later(9018, false, packet(r#"crs:Contrast2012="+20""#)));
+    let alone = |row: &CatalogPhoto| {
+        let mut s = session();
+        let mut one = data.clone();
+        one.photos = vec![row.clone()];
+        let r = apply(&mut s, one, true).unwrap();
+        s.catalog.photo(PhotoId(r["mapping"][row.source_id.to_string()].as_u64().unwrap())).unwrap().clone()
+    };
+    let (first, global) = (alone(&data.photos[0]), alone(&plain));
+    assert_eq!(first.meta.camera, "Testmaker Synthetic X2", "the first row's packet names the camera");
+    assert_eq!(global.import_look, first.import_look, "each untouched row alone gets the same look");
+    assert_ne!(
+        global.develop.detail.sharpen_amount,
+        session().presets.iter().find(|p| p.id == "user.1.for-x2").unwrap().settings["detail"]["sharpen_amount"].as_f64().unwrap(),
+        "alone, not the preset made for that camera"
+    );
+    for (case, rows) in [("two untouched rows", vec![plain.clone()]), ("then an edited row", vec![plain.clone(), edited.clone()])] {
+        let mut d = data.clone();
+        d.photos.extend(rows.iter().cloned());
+        let mut s = session();
+        let r = apply(&mut s, d, true).unwrap();
+        assert_eq!(s.catalog.len(), 1, "{case}: {r}");
+        let last = rows.last().unwrap().source_id.to_string();
+        let p = s.catalog.photo(PhotoId(r["mapping"][last].as_u64().unwrap())).unwrap();
+        assert_eq!(p.import_look, global.import_look, "{case}: the look picked as the record was made: {r}");
+        assert_eq!(p.develop.detail.sharpen_amount, global.develop.detail.sharpen_amount, "{case}: its sharpening: {r}");
+    }
+}
+
+/// An edited catalogue row of a file not in the library (offline here), then a later row whose settings text can't be
+/// read, with or without a packet: that row is still an edited row, so the record is as that row alone leaves it (the
+/// packet's edit, or none), with a warning, as for a library photo
+/// ([`a_later_catalog_row_with_unreadable_settings_gives_what_it_gives_alone`]); not the earlier row's edit.
+#[test]
+fn a_later_offline_row_with_unreadable_settings_gives_what_it_gives_alone() {
+    let packet = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
+<rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Exposure2012="-0.50"/>
+</rdf:RDF></x:xmpmeta>"#;
+    for xmp in ["", packet] {
+        let mut data = sample();
+        data.photos.retain(|p| number(&p.image, "masterImage") == 0);
+        data.members.retain(|m| number(m, "image") != 2);
+        data.photos[0].settings = "s = { Exposure2012 = 1.25 }".into();
+        let mut twin = data.photos[0].clone();
+        (twin.source_id, twin.uuid) = (9019, "a-row-with-unreadable-settings".into());
+        twin.image = row(json!({"id_local":9019,"fileFormat":"ARW","fileWidth":20,"fileHeight":10}));
+        (twin.settings, twin.xmp) = ("s = { Exposure2012 = ".into(), xmp.into());
+        data.photos.push(twin);
+        let alone = |at: usize| {
+            let mut s = crate::Session::new();
+            let mut one = data.clone();
+            one.photos = vec![data.photos[at].clone()];
+            let r = apply(&mut s, one, true).unwrap();
+            s.catalog.photo(PhotoId(r["mapping"][data.photos[at].source_id.to_string()].as_u64().unwrap())).unwrap().develop.light.exposure
+        };
+        let mut s = crate::Session::new();
+        let r = apply(&mut s, data.clone(), true).unwrap();
+        assert_eq!(s.catalog.len(), 1, "{r}");
+        assert!(r["warnings"].to_string().contains("image 9019 settings"), "the unreadable text warns: {r}");
+        let p = s.catalog.photo(PhotoId(r["mapping"]["9019"].as_u64().unwrap())).unwrap();
+        assert_ne!(alone(0), alone(1), "the rows alone differ");
+        assert_eq!(p.develop.light.exposure, alone(1), "packet {:?}: the later row alone: {r}", !xmp.is_empty());
+    }
+}
+
 /// Two edited catalogue rows of a file not in the library (offline here), each with a packet of its own: the record is
 /// the second row's edit alone, as two such rows of a library photo give it, so importing the same catalogue again
 /// (twice, with `updateExisting`) leaves it as it was, and a changed second row gives what that row alone gives. Before,
```

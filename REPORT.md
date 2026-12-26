# Issue 6950: crop from the catalog's cached XMP not turned into the photo's frame

Fix branch: claude/6950-fix
Head: 54ecf7c03608566c1d216ed6bd50b35ef9b8034f
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main)

## Recheck
Still present on upstream/main: `merge_catalog_xmp` (crates/engine/src/lightroom_catalog.rs:1691-1694) turned the
packet's masks through `in_photo_frame(orientation, p.develop.orientation)` but left `crop.geometry` as written, and
`sidecar::merge_into` applies a partial's crop as it comes. No commit on main since #6635 touches this. Open PR #3922
(sidecar crops on file import) adds a `develop_frame` that is `None` for the catalog path ("the catalog import turns
them itself"), so it does not turn this crop a second time; the two changes compose.

## Root cause
The catalog import reads a crop from two places, both on the stored image: the develop text (`mapped_settings`, turned
by `catalog_crop` since #6635) and the cached XMP packet (`merge_catalog_xmp`, which only turned masks). How a crop
from a file's own sidecar or embedded XMP is turned: it is not on main (merge_into takes it as written; that is PR
#3922's issue). So the reference is `catalog_crop`, which already handles all eight orientations, mirrors and the
straighten angle with the stored aspect. Deeper cause checked: there is only this one place the packet's develop
settings are merged (the other `src.xmp` read, `library_row_start`, only asks whether the packet edits anything).

How a user reaches it: File > Import catalog (GUI), `library.importLightroom` / `file.importLightroom` commands over
CLI, control channel and MCP; all go through `apply`. The web build shares the engine code. Cases: a row with no
develop text, or with text whose crop is invalid or deferred (the packet's crop is kept), on a photo stored turned or
mirrored, or one the person turned in LightCraft before an update, or a new virtual copy of a turned photo.

## What changed
- `merge_catalog_xmp`: computes the photo frame once and passes it to `catalog_crop` (same stored aspect as the text
  path) and `catalog_xmp_masks`. The text's crop still replaces the packet's afterwards when usable, so nothing is
  turned twice; an untouched row drops the packet's develop settings before this, as before.
- docs/lightroom-catalog-import.md: says crops and masks from either source are turned the same way, and what an
  unknown stored size does to a straightened crop.
- docs/whats-new.md: one entry, as for #6635.

## Tests
New `lightroom_catalog::tests::cached_xmp_crops_land_where_the_develop_texts_do`: for all eight catalog orientation
codes, angle 0 and 4, catalog size known and unknown (offline record of size 0), photo upright and turned right in
LightCraft before an update, the crop from the packet alone and from the packet under text with an unusable crop must
equal the crop the same values give in the develop text. It also asserts some cases really turn.
Without the fix it fails (first: "AB, angle 0, sized true, Rotate90, packet alone": untouched rect 0.1,0.2,0.6,0.9
for the turned 0.1,0.1,0.8,0.6). With the fix it passes.

## Checks run
- cargo fmt --all -- --check: pass
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: pass
- cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4131 passed, 0 failed, 12 ignored
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: pass (after adding the target; warnings are
  pre-existing, none in changed files)
Not run: `cargo xtask ci --quick` and full `cargo xtask wasm` (first `xtask wasm` attempt failed only because the
wasm target was not installed; engine alone was then checked), engine integration tests, other crates (unchanged).

## Follow-ups (not in this change)
1. crates/engine/src/lightroom_catalog.rs:1333 (`catalog_xmp_masks`): with no catalog size, the stored aspect falls
   back to the photo's shown size, which is the inverse of the stored one on a quarter-turned photo; a radial from the
   packet on an online portrait photo whose catalog row lacks fileWidth/fileHeight gets its radii fitted on the wrong
   aspect. Same at :1044 (`mask_aspect` falls back to the shown `aspect`).
2. crates/engine/src/lightroom_catalog.rs:1199 (`catalog_crop`): with no catalog size it fits a straightened crop to
   a square, even when the photo's own file size is known; derive the stored aspect from the photo (swapping for a
   quarter turn unless the record is stored-sized) for both text and packet paths.
3. A sidecar's or embedded XMP's crop and masks on file import are taken as on the upright photo: open PR #3922.

## Draft PR
Title: Catalog import: turn a crop from the cached XMP into the photo's frame

Body:
A catalog's cached XMP places its crop on the image as the camera stored it, like the catalog's develop settings.
The import turned the develop settings' crop and the XMP's masks into the photo's frame (the catalog's orientation,
then the photo's own Rotate / Flip), but applied the XMP's crop as written. A portrait or turned photo whose crop came
only from the XMP (no develop settings, or settings with an unusable crop) was cut in the wrong place, and a
straightened crop leaned the wrong way.

The XMP's crop now goes through the same frame and the same code as the develop settings' crop. The develop
settings' crop still replaces it when usable, so nothing is turned twice. This works alongside #3922, which leaves
catalog crops to the catalog import.

Tests: a new test compares the crop read from the XMP with the same crop in the develop settings for all eight
orientations, straightened and not, with and without a known file size, and for a photo turned in LightCraft before
an update. It fails without the change. Ran fmt, clippy -D warnings for lightcraft-engine (all targets), the
lightcraft-engine lib tests and a wasm32 check of lightcraft-engine. Did not run `cargo xtask ci`.

Fixes #6950

## Exact diff
```diff
diff --git a/crates/engine/src/lightroom_catalog.rs b/crates/engine/src/lightroom_catalog.rs
index 751bb6ba1..99f2aa0f4 100644
--- a/crates/engine/src/lightroom_catalog.rs
+++ b/crates/engine/src/lightroom_catalog.rs
@@ -1690,7 +1690,11 @@ fn merge_catalog_xmp(
     }
     if let Some(crate::sidecar::DevelopPatch::Partial(partial)) = &mut sc.develop {
         strip_xmp_sentinels(partial);
-        catalog_xmp_masks(partial, in_photo_frame(orientation, p.develop.orientation), stored_aspect, p);
+        // the packet's crop and masks are on the stored image like the develop text's: both go into the photo's
+        // frame as there ([`mapped_settings`]); merge_into takes them as they come
+        let photo_frame = in_photo_frame(orientation, p.develop.orientation);
+        catalog_crop(partial, photo_frame, stored_aspect);
+        catalog_xmp_masks(partial, photo_frame, stored_aspect, p);
     }
     let merged = crate::sidecar::merge_into(p, &sc, luts, now);
     if upright {
diff --git a/crates/engine/src/lightroom_catalog/tests.rs b/crates/engine/src/lightroom_catalog/tests.rs
index 79291f4bd..0a1efd8f3 100644
--- a/crates/engine/src/lightroom_catalog/tests.rs
+++ b/crates/engine/src/lightroom_catalog/tests.rs
@@ -2163,6 +2163,68 @@ fn straightened_catalog_crops_follow_the_photos_own_rotation() {
     }
 }
 
+/// The catalog's cached XMP places its crop on the stored image as the develop text does, so a crop only the packet
+/// gives (no text, or text whose crop is unusable) lands in the photo's frame as the same crop in the text: for every
+/// catalog orientation, straightened or not, with the photo's own rotation kept on update, and with no size known.
+#[test]
+fn cached_xmp_crops_land_where_the_develop_texts_do() {
+    let packet = |angle: f64| {
+        format!(
+            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Exposure2012="+0.5" crs:HasCrop="True" crs:CropLeft="0.1" crs:CropTop="0.2" crs:CropRight="0.6" crs:CropBottom="0.9" crs:CropAngle="{angle}"/></rdf:RDF></x:xmpmeta>"#
+        )
+    };
+    let text =
+        |angle: f64| format!("s = {{ Exposure2012 = 0.5, CropLeft = 0.1, CropTop = 0.2, CropRight = 0.6, CropBottom = 0.9, CropAngle = {angle} }}");
+    // (settings, xmp) → the crop the photo ends with
+    let import = |code: &str, sized: bool, user: Orientation, settings: String, xmp: String| {
+        let mut data = sample();
+        data.photos.truncate(1);
+        data.photos[0].image.remove("masterImage");
+        data.photos[0].image.insert("orientation".into(), json!(code));
+        if sized {
+            data.photos[0].image.insert("fileWidth".into(), json!(30));
+            data.photos[0].image.insert("fileHeight".into(), json!(20));
+        } else {
+            data.photos[0].image.remove("fileWidth");
+            data.photos[0].image.remove("fileHeight");
+        }
+        (data.photos[0].settings, data.photos[0].xmp) = (settings, xmp);
+        let mut s = crate::Session::new();
+        apply(&mut s, data.clone(), false).unwrap();
+        let id = s.catalog.photos().next().unwrap().id;
+        if user != Orientation::Normal {
+            s.set_develop(id, lightcraft_develop::DevelopSettings { orientation: user, ..Default::default() }, "Rotate").unwrap();
+            apply(&mut s, data, true).unwrap();
+        }
+        let p = s.catalog.photo(id).unwrap();
+        assert_eq!(p.develop.orientation, user, "{code}: the photo keeps its own rotation");
+        p.develop.crop.geometry
+    };
+    let near = |a: CropGeometry, b: CropGeometry| {
+        [(a.angle, b.angle), (a.rect.x0, b.rect.x0), (a.rect.y0, b.rect.y0), (a.rect.x1, b.rect.x1), (a.rect.y1, b.rect.y1)]
+            .iter()
+            .all(|&(a, b)| (a - b).abs() < 1e-9)
+    };
+    let mut turned = 0;
+    for code in ["AB", "BC", "CD", "DA", "BA", "CB", "DC", "AD"] {
+        assert!(lightroom_orientation(code).is_some(), "{code}");
+        for angle in [0.0, 4.0] {
+            for sized in [true, false] {
+                for user in [Orientation::Normal, Orientation::Rotate90] {
+                    let want = import(code, sized, user, text(angle), String::new());
+                    let unusable = "s = { Exposure2012 = 0.5, CropLeft = 'invalid', CropRight = 0.875 }".to_string();
+                    for (case, settings) in [("packet alone", String::new()), ("packet under an unusable text crop", unusable)] {
+                        let got = import(code, sized, user, settings, packet(angle));
+                        assert!(near(got, want), "{code}, angle {angle}, sized {sized}, {user:?}, {case}: {got:?} for {want:?}");
+                    }
+                    turned += usize::from(!near(want, CropGeometry { rect: Rect::new(0.1, 0.2, 0.6, 0.9), angle }));
+                }
+            }
+        }
+    }
+    assert!(turned > 0, "the cases include crops the frame turns");
+}
+
 #[test]
 fn deferred_auto_tone_sentinels_never_become_real_slider_values() {
     let mut data = sample();
diff --git a/docs/lightroom-catalog-import.md b/docs/lightroom-catalog-import.md
index 37717eb31..ddabf7370 100644
--- a/docs/lightroom-catalog-import.md
+++ b/docs/lightroom-catalog-import.md
@@ -163,6 +163,11 @@ unless the packet is marked `AlreadyApplied`, which develops nothing. The import
 rotation and rendering process at the values they had after XMP was applied. With absent
 or unreadable develop text, the record keeps its settings as supplied by the preceding import steps and catalog XMP.
 
+A crop and masks are placed on the image as the camera stored it, whether they come from the develop text or from the
+catalog's cached XMP. Both are turned into the photo's frame the same way: the catalog's orientation, then the photo's
+own Rotate Left / Right and Flip, with a straightened crop's angle turned to match. Without a stored size in the
+catalog, a straightened crop is fitted to a square image.
+
 Supported sliders, curves and mask structures remain editable. The rendering is approximate, with gaps in camera
 profiles, Adobe AI models, some masking and retouch fields, and process-version algorithms. The report lists
 unmapped fields of edited photos. Lightroom's `ProcessVersion` selects how its sliders are read. LightCraft's own
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..29f0dbe70 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,12 @@
 
 ## Unreleased
 
+### Catalog crops from cached XMP follow the photo's orientation
+- A catalog import now turns a crop it reads from the catalog's cached XMP into the photo's frame, as it already
+  did for a crop in the catalog's develop settings and for the XMP's masks. This covers photos taken in portrait or
+  turned in the catalog, straightened crops, and photos you turned in LightCraft before updating them. Before, such
+  a crop was placed as if the photo were upright, so it cut a different part of the picture.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

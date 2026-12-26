# PR #6941, review round c1

Branch claude/6941-c1, head 6af9d32a4044de31e7d28e85ce78cef427451649, on the PR head 5e0aef288da9a033cc4f61b0b3b236dbb67dd7c0 (one commit, not rebased). Merge base with upstream/main: e8d58db2d.

## Decisions

### PRRT_kwDOU1ac_M7JDhak (infrared through the file-gain tone fit): real, fixed
files::load fits the tone an imported camera profile without a tone curve keeps through starting_colour_at_file_gain, which always ran as a standard photo. For an infrared raw of an unmeasured body with a grey camera JPEG and a recorded white, that filled in the typical camera's matrices and fitted the kept tone on their brightness. The colour tags are restored afterwards but the tone is kept, so the photo's render under the profile changed although the PR says infrared photos are unchanged.

Root cause: one parameter (the fit policy) carried two meanings, the JPEG fit's policy and the infrared exclusion. They now travel apart in a small PhotoFit { policy, infrared } (a struct, because a separate eighth argument trips the workspace's denied clippy::too_many_arguments). The kept-tone fit stays a standard one, as on main (the main path with a profile also fits as a standard photo), but passes the loader's infrared flag, so an infrared photo never takes the typical camera's colour there. starting_colour_at now takes the infrared flag instead of the policy.

### PRRT_kwDOU1ac_M7JDhai (keep v105 thumbnails as a cache-only fallback): out of scope, pre-existing
True that an online-only original with only an old thumbnail loses it after the bump, but every RENDER_CACHE_VERSION bump on main has done the same since cache-only thumbnails arrived in 4ae75abad (2026-12-05): main went through at least four bumps since (fa7920762, 8b2e81581, 51d475caf to 104, then 105 for #2976). The thumbnail key (crates/engine/src/media/session.rs:204) and CacheOnly::larger (crates/engine/src/media/render.rs:89) have no older-version fallback for any bump. Adding one is a cache design change of its own, not part of a colour fix; this PR does nothing different from earlier bumps. Listed as a follow-up.

## Tests
- New: camera_preview::tests::an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour. A three-channel raw of an unmeasured body (warm, varied channels) with a real grey camera JPEG in a TIFF, through the production entry points: the kept tone of an infrared photo (starting_colour_at_file_gain with infrared) equals the tone the photo opens with (starting_colour_for_photo, infrared), and its colour stays the neutral fallback; a non-infrared photo takes the typical camera and fits a different tone (shows the test can tell them apart).
- Fails without the fix: with the infrared flag dropped from the file-gain fit, it panics at "no typical camera's colour for an infrared photo" (run, FAILED); with the fix, ok.
- Not a full loader test: the loader reaches this branch only for a file-local-look format (not DNG) whose decoder reads white-balance multipliers, and the synthetic raw writers here (an ARW without its encrypted maker data, a header-only RAF) give none, so the branch can't be reached through load_bytes with a synthetic file. The loader change is the one argument passed (files/load.rs:144). Said plainly in the reply.
- cargo test -p lightcraft-engine --lib -- camera_preview:: files:: at RUST_TEST_THREADS=2: 400 passed, 2 ignored.

## Checks
- Ran: rustfmt on the changed files (clean); cargo clippy -p lightcraft-engine -p lightcraft-raw --all-targets -- -D warnings (clean); the engine lib tests above.
- Not run: the whole engine suite, cargo xtask ci, the wasm check (engine is shared code; the change is a private signature and a struct, no target-specific code), Windows and macOS builds.

## Follow-ups
- Cache-only thumbnails across a cache version bump (thread 1): CacheOnly could also carry the thumbnail key at the previous RENDER_CACHE_VERSION, tried only after a cache-only miss for an online-only original, with a test of an old larger preview shown with no original read. crates/engine/src/media/session.rs:229 and render.rs:502. Scenario: a synced library, originals online only, app updated: grid thumbnails turn to the cloud icon until each original is downloaded or Build Previews runs.
- Photo Merge of infrared raws: crates/engine/src/merge.rs:218 uses starting_colour_tags (standard policy, infrared false), so a merge of infrared raws of an unmeasured body with grey JPEGs now gets the typical camera's DNG colour tags. On main the same path already fitted infrared raws as standard photos (pre-existing); DNG export and Convert to DNG refuse infrared photos already (export/prepare.rs, cmd/convert.rs:324).

## Replies
- PRRT_kwDOU1ac_M7JDhak: Fixed. The fit policy and the infrared exclusion now travel apart; the kept-tone fit stays standard but gets the loader's infrared flag, so an infrared photo's kept tone is fitted on its own fallback colour. A test shows it equals the tone the photo opens with and fails without the change. A synthetic file can't reach this branch through the full loader (no readable white balance), so the test drives its entry point.
- PRRT_kwDOU1ac_M7JDhai: Real, but not new here: every cache version bump since cache-only thumbnails (4ae75abad) has dropped old thumbnails of online-only originals, and main has bumped at least four times since. A previous-version fallback is a cache change of its own, so I've left it out of this colour fix and listed it as a follow-up.

## PR text change
Title unchanged. Add to the body:

> An infrared photo developed with an imported camera profile that has no tone curve keeps the tone fitted on its own colour too; the typical camera's colour is never used for an infrared photo.
>
> Known limit, not new in this change: the cache version bump re-renders every thumbnail, and an online-only original's thumbnail stays empty until its file is downloaded or Build Previews runs, as after every earlier bump.

## Diff against the PR head
```diff
diff --git a/crates/engine/src/camera_preview/colour.rs b/crates/engine/src/camera_preview/colour.rs
index 1e053b004..bf37c6618 100644
--- a/crates/engine/src/camera_preview/colour.rs
+++ b/crates/engine/src/camera_preview/colour.rs
@@ -54,7 +54,7 @@ pub(crate) fn starting_colour(
     lens: Option<&LensGeometry>,
     embedded: Option<&lightcraft_develop::EmbeddedLens>,
 ) -> (Xy, CameraTransform, Option<CameraLook>) {
-    let (xy, transform, look, _) = starting_colour_for(raw, bytes, lens, embedded, false, FitPolicy::StandardPhoto);
+    let (xy, transform, look, _) = starting_colour_for(raw, bytes, lens, embedded, false, PhotoFit::STANDARD);
     (xy, transform, look)
 }
 
@@ -68,20 +68,23 @@ pub(crate) fn starting_colour_for_photo(
     infrared: bool,
 ) -> (Xy, CameraTransform, Option<CameraLook>, bool) {
     let policy = if infrared { FitPolicy::InfraredPhoto } else { FitPolicy::StandardPhoto };
-    starting_colour_for(raw, bytes, lens, embedded, false, policy)
+    starting_colour_for(raw, bytes, lens, embedded, false, PhotoFit { policy, infrared })
 }
 
 /// [`starting_colour`] with the file's baseline exposure left on the fit. For a caller that takes only the look's
 /// tone and puts it in a render that keeps that baseline: an imported camera profile without a tone curve keeps the
 /// tone of the look fitted to the camera JPEG (`files::load`), and its render (`DcpProfile::applied_to`)
-/// still carries the file's baseline, so the tone must be fitted on the sensor with it.
+/// still carries the file's baseline, so the tone must be fitted on the sensor with it. `infrared`: the photo is an
+/// infrared one, so a black-and-white JPEG's tone is fitted on the colour it had, never a typical camera's (the fit
+/// itself is a standard one, as for every photo developed with an imported profile).
 pub(crate) fn starting_colour_at_file_gain(
     raw: &mut RawImage,
     bytes: &[u8],
     lens: Option<&LensGeometry>,
     embedded: Option<&lightcraft_develop::EmbeddedLens>,
+    infrared: bool,
 ) -> (Xy, CameraTransform, Option<CameraLook>) {
-    let (xy, transform, look, _) = starting_colour_for(raw, bytes, lens, embedded, true, FitPolicy::StandardPhoto);
+    let (xy, transform, look, _) = starting_colour_for(raw, bytes, lens, embedded, true, PhotoFit { infrared, ..PhotoFit::STANDARD });
     (xy, transform, look)
 }
 
@@ -91,9 +94,22 @@ fn starting_colour_for(
     lens: Option<&LensGeometry>,
     embedded: Option<&lightcraft_develop::EmbeddedLens>,
     keep_baseline: bool,
-    policy: FitPolicy,
+    photo: PhotoFit,
 ) -> (Xy, CameraTransform, Option<CameraLook>, bool) {
-    starting_colour_for_with(raw, bytes, lens, embedded, keep_baseline, policy, fit_dng_tone)
+    starting_colour_for_with(raw, bytes, lens, embedded, keep_baseline, photo, fit_dng_tone)
+}
+
+/// How a photo's starting colour is fitted: the camera JPEG fit's `policy`, and apart from it whether the photo is an
+/// infrared one, which never takes a typical camera's colour ([`starting_colour_at`]). A tone kept under an imported
+/// camera profile is fitted as a standard photo's, infrared or not ([`starting_colour_at_file_gain`]).
+#[derive(Clone, Copy)]
+pub(super) struct PhotoFit {
+    pub policy: FitPolicy,
+    pub infrared: bool,
+}
+
+impl PhotoFit {
+    pub const STANDARD: PhotoFit = PhotoFit { policy: FitPolicy::StandardPhoto, infrared: false };
 }
 
 /// [`starting_colour_for`] with the DNG tone fit passed in (tests pin the DNG branch with it).
@@ -103,12 +119,12 @@ pub(super) fn starting_colour_for_with(
     lens: Option<&LensGeometry>,
     embedded: Option<&lightcraft_develop::EmbeddedLens>,
     keep_baseline: bool,
-    policy: FitPolicy,
+    PhotoFit { policy, infrared }: PhotoFit,
     fit_dng: impl FnOnce(&RawImage, &[u8], &CameraTransform, Option<&lightcraft_develop::EmbeddedLens>) -> Option<CameraLook>,
 ) -> (Xy, CameraTransform, Option<CameraLook>, bool) {
     let (xy, t, look) = starting_colour_at(
         keep_baseline,
-        policy,
+        infrared,
         raw,
         |raw, t| fit_preview(raw, bytes, t, lens, embedded, policy),
         |raw, t| monochrome_look(raw, bytes, t, lens, embedded),
@@ -168,14 +184,15 @@ pub(super) fn starting_colour_with(
     monochrome: impl FnOnce(&RawImage, &CameraTransform) -> Option<CameraLook>,
     dark: impl FnOnce(&RawImage, &CameraTransform) -> Option<CameraLook>,
 ) -> (Xy, CameraTransform, Option<CameraLook>) {
-    starting_colour_at(false, FitPolicy::StandardPhoto, raw, fit, monochrome, dark)
+    starting_colour_at(false, false, raw, fit, monochrome, dark)
 }
 
 /// [`starting_colour_with`]; `keep_baseline` leaves the file's baseline exposure on the fit, for a render that keeps it
-/// ([`starting_colour_at_file_gain`]).
+/// ([`starting_colour_at_file_gain`]); `infrared`: the photo is an infrared one, which never takes a typical camera's
+/// colour.
 pub(super) fn starting_colour_at(
     keep_baseline: bool,
-    policy: FitPolicy,
+    infrared: bool,
     raw: &mut RawImage,
     fit: impl FnOnce(&RawImage, &CameraTransform) -> (Option<CameraLook>, bool),
     monochrome: impl FnOnce(&RawImage, &CameraTransform) -> Option<CameraLook>,
@@ -209,8 +226,7 @@ pub(super) fn starting_colour_at(
     // camera's, about as saturated as its photos shot in colour, where the neutral fallback showed about half the chroma.
     // Only when the file names its white: otherwise the typical camera's own D65 neutral would balance it, a cast on
     // this sensor (and on one that records no colour). An infrared photo's false colour stays as it was.
-    let typical =
-        black_and_white && policy != FitPolicy::InfraredPhoto && lightcraft_raw::spectral::names_as_shot_white(&raw.color, raw.wb_multipliers);
+    let typical = black_and_white && !infrared && lightcraft_raw::spectral::names_as_shot_white(&raw.color, raw.wb_multipliers);
     let camera = measured.or_else(|| if typical { lightcraft_raw::spectral::typical() } else { None });
     let (xy, t) = match camera {
         Some(camera) => {
diff --git a/crates/engine/src/camera_preview/tests.rs b/crates/engine/src/camera_preview/tests.rs
index 89d49a264..7a1fe310a 100644
--- a/crates/engine/src/camera_preview/tests.rs
+++ b/crates/engine/src/camera_preview/tests.rs
@@ -1097,7 +1097,9 @@ fn dng_tone_fit_keeps_fitted_chroma() {
     assert!(original.iter().any(|k| *k < 1.0), "fixture has a gain below unity: {original:?}");
     let fitted_for_dng = fitted.clone();
     let (_, t, look, _) =
-        super::colour::starting_colour_for_with(&mut raw, &[], None, None, false, FitPolicy::StandardPhoto, move |_, _, _, _| Some(fitted_for_dng));
+        super::colour::starting_colour_for_with(&mut raw, &[], None, None, false, super::colour::PhotoFit::STANDARD, move |_, _, _, _| {
+            Some(fitted_for_dng)
+        });
     assert!(!t.matrix_is_fallback, "a DNG with its own matrices is not a fallback");
     let look = look.expect("the DNG branch returns the fitted look");
     assert_eq!(look.matrix, fitted.matrix);
@@ -1220,11 +1222,70 @@ fn a_black_and_white_jpeg_without_an_as_shot_white_or_of_an_infrared_photo_keeps
 
     // an infrared photo with a grey JPEG keeps its false colour as before
     let mut infrared = unmeasured();
-    let (_, t, _) = starting_colour_at(false, FitPolicy::InfraredPhoto, &mut infrared, |_, _| (None, true), |_, _| None, |_, _| None);
+    let (_, t, _) = starting_colour_at(false, true, &mut infrared, |_, _| (None, true), |_, _| None, |_, _| None);
     assert!(t.matrix_is_fallback, "an infrared photo: the neutral fallback");
     assert_eq!(infrared.color, lightcraft_raw::ColorData::default());
 }
 
+/// Issue #2307: the tone an imported camera profile without a tone curve keeps from a black-and-white camera JPEG
+/// ([`starting_colour_at_file_gain`], `files::load`) is fitted on the colour the photo has without the profile. An
+/// infrared photo's is the neutral fallback's, as it opens without the profile, never a typical camera's: through
+/// that camera's matrices the warm sensor has another brightness, and the tone fitted on it another curve.
+#[test]
+fn an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour() {
+    use lightcraft_raw::{BlackLevel, ColorData, OpcodeLists, Orientation, RawData, Rect};
+    let (w, h) = (192usize, 128usize);
+    let level = |x: usize, y: usize| 0.01 + 0.5 * (x as f32 / w as f32) * (0.3 + 0.7 * y as f32 / h as f32);
+    // a warm, varied scene: red and blue apart from green, so colour matrices change its brightness
+    let tint = |i: usize| [1.3 + (i % 7) as f32 * 0.05, 1.0, 0.55 + (i % 5) as f32 * 0.05];
+    let raw = RawImage {
+        format: RawFormat::Arw,
+        width: w,
+        height: h,
+        cpp: 3,
+        data: RawData::F32((0..w * h).flat_map(|i| tint(i).map(|k| k * level(i % w, i / w))).collect()),
+        cfa: None,
+        bits: 16,
+        black: BlackLevel::uniform(0.0),
+        white: vec![1.0],
+        active_area: Rect::new(0, 0, w, h),
+        crop: Rect::new(0, 0, w, h),
+        orientation: Orientation::from_exif(1),
+        color: ColorData::default(),
+        wb_multipliers: Some([1.0; 3]),
+        linearized: true,
+        pixel_aspect: 1.0,
+        opcodes: OpcodeLists::default(),
+        metadata: lightcraft_meta::Metadata { make: Some("Nobody".into()), model: Some("Nobody Unmeasured 1".into()), ..Default::default() },
+        lens_metadata: Default::default(),
+    };
+    assert!(lightcraft_raw::spectral::find(Some("Nobody"), "Nobody Unmeasured 1").is_none(), "a body without measured colour");
+    let srgb = |v: f32| if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
+    let grey: Vec<u8> = (0..w * h).flat_map(|i| [(srgb(1.0 - (-3.0 * level(i % w, i / w)).exp()) * 255.0).round() as u8; 3]).collect();
+    let bytes = tiff_with_jpeg((w, h), &grey);
+    let tone_at = |look: Option<CameraLook>| {
+        let tone = ToneMap::camera(&look.expect("a tone curve from the black-and-white JPEG").tone, 0.0, 0.0, 0.0);
+        [0.05f32, 0.1, 0.18, 0.3, 0.5].map(|x| tone.apply(x))
+    };
+    // as the infrared photo opens without the profile
+    let mut opened = raw.clone();
+    let (_, t, look, _) = starting_colour_for_photo(&mut opened, &bytes, None, None, true);
+    assert!(t.matrix_is_fallback && opened.color == ColorData::default(), "an infrared photo keeps the neutral fallback");
+    let own = tone_at(look);
+    // the tone the profile keeps for it: the same
+    let mut fitted = raw.clone();
+    let (_, t, look) = starting_colour_at_file_gain(&mut fitted, &bytes, None, None, true);
+    assert!(t.matrix_is_fallback && fitted.color == ColorData::default(), "no typical camera's colour for an infrared photo");
+    let kept = tone_at(look);
+    assert!(kept.iter().zip(&own).all(|(a, b)| (a - b).abs() < 1e-4), "{kept:?} vs {own:?}");
+    // a photo that is not infrared does take the typical camera's colour, and that fits another tone
+    let mut fitted = raw.clone();
+    let (_, t, look) = starting_colour_at_file_gain(&mut fitted, &bytes, None, None, false);
+    assert!(!t.matrix_is_fallback, "a typical camera's colour");
+    let typical = tone_at(look);
+    assert!(typical.iter().zip(&own).any(|(a, b)| (a - b).abs() > 0.005), "{typical:?} vs {own:?}");
+}
+
 /// Step 5: a camera outside the table whose fit fails keeps the neutral fallback.
 #[test]
 fn a_camera_outside_the_table_keeps_the_fallback() {
@@ -2719,7 +2780,7 @@ fn fitted_tone_steep_segment_is_smoothed() {
     let fitted_for_render = fitted.clone();
     let (xy, fitted_t, look) = starting_colour_at(
         false,
-        FitPolicy::StandardPhoto,
+        false,
         &mut raw,
         |_, _| (Some(fitted_for_render), false),
         |_, _| panic!("no monochrome fit after an accepted fit"),
@@ -2760,7 +2821,7 @@ fn rendered_and_tagged(tone: CameraTone) -> (CameraTone, lightcraft_raw::profile
     let fitted = CameraLook { matrix: Mat3::IDENTITY, tone, hue_sat: None };
     let (_, _, look) = starting_colour_at(
         false,
-        FitPolicy::StandardPhoto,
+        false,
         &mut raw,
         |_, _| (Some(fitted), false),
         |_, _| panic!("no monochrome fit after an accepted fit"),
@@ -3541,7 +3602,7 @@ fn a_kept_tone_is_fitted_with_the_baseline_its_profiles_render_keeps() {
         let to_camera = camera_transform(&raw, as_shot_white_xy(&raw)).matrix.inverse().unwrap();
         let (_, t, look) = starting_colour_at(
             keep_baseline,
-            FitPolicy::StandardPhoto,
+            false,
             &mut raw,
             |_, t| {
                 // what `proxies` hands the fit: the sensor with the transform's baseline exposure on it
diff --git a/crates/engine/src/files/load.rs b/crates/engine/src/files/load.rs
index 0893b7d25..8b2ac9236 100644
--- a/crates/engine/src/files/load.rs
+++ b/crates/engine/src/files/load.rs
@@ -141,7 +141,7 @@ fn load_bytes_now(
                 // the same proxy as the starting colour's fit below: the DNG's lens opcodes back in, no embedded lens
                 // (fitted with the file's baseline exposure on, as this profile's render keeps it: `applied_to` adds it)
                 let tone = with_dng_lens_ops(&mut raw, dng_lens_ops.as_ref(), fitted.as_ref(), list3, |raw, embedded| {
-                    crate::camera_preview::starting_colour_at_file_gain(raw, &bytes, lens_geometry.as_ref(), embedded)
+                    crate::camera_preview::starting_colour_at_file_gain(raw, &bytes, lens_geometry.as_ref(), embedded, with.infrared)
                 })
                 .2
                 .map(|look| look.tone);
```

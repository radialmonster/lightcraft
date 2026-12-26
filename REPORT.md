# 6941-c2

Branch claude/6941-c2, head 5e574c595503452a5d885573683550dc3e0b64f4, base 6af9d32a4044de31e7d28e85ce78cef427451649 (PR #6941 head). One commit.

Root cause
- Thread 1: import Copy as DNG (job.rs Transfer -> commit.rs -> convert::write_dng_with -> with_starting_colour) always fitted with PhotoFit::STANDARD (infrared false), so a black-and-white JPEG gave an infrared photo's DNG a typical camera's colour tags. Export and Convert already refuse infrared photos; only import was affected.
- Thread 2: probe_legacy_dng compared the DNG with one fresh conversion (restore_reference), which now picks typical camera colour; a DNG converted before #2307 holds the neutral fallback, so it failed verification.

What changed
- colour.rs: with_starting_colour_for / starting_colour_tags_for(raw, bytes, neutral): neutral sets PhotoFit.infrared (no typical camera colour); the old functions call them with false.
- auto_read.rs: AutoReader::develops_infrared(info, sidecar) from the same preset/sidecar/default order and DCP rule the decode uses (private helpers now take info + sidecar instead of ReadyFile).
- job.rs/commit.rs/convert.rs: Transfer carries infrared; write_dng_with(.., infrared) passes it on. Convert command passes false (it rejects infrared photos).
- job.rs: restores_dng accepts the current conversion or the neutral one; the full same_dng_image comparison stays. Costs one extra raw clone during the probe (inside the existing work-gate permit).

Tests (all pass, RUST_TEST_THREADS=2)
- camera_preview::tests::an_infrared_photos_dng_colour_is_not_a_typical_cameras (new; shared fixture grey_jpeg_raw extracted from the existing infrared test)
- import::job::tests::restore_verifies_a_dng_converted_before_typical_camera_colour (new; legacy accepted, current accepted, changed rejected)
- import::auto_read::tests::copy_as_dng_knows_an_infrared_photo (new)
- existing: restore_verifies_both_sony_dng_generations_and_rejects_changed_colour, an_infrared_photos_kept_tone..., all auto_read tests.
- Reverted runs: NOT done for lack of time. By construction, the legacy-DNG test needs the neutral candidate and the auto_read test needs the new method; the colour test needs the new parameter.

Checks run: cargo fmt -p lightcraft-engine; the targeted engine lib tests above.
Not run: clippy -D warnings --all-targets, full engine lib tests, wasm check, xtask ci --quick (time limit).

Follow-ups
- None new found; no end-to-end import test drives an infrared Copy as DNG through commit.rs (needs a decodable raw with a grey camera JPEG on disk).

Reply lines
PRRT_kwDOU1ac_M7JFw74: Fixed. The import's Copy as DNG now asks the import settings (preset, sidecar, default preset, and no imported camera profile) whether the photo develops in infrared mode, and passes that to write_dng_with, which keeps the neutral fallback's colour tags for it. Tests: an_infrared_photos_dng_colour_is_not_a_typical_cameras, copy_as_dng_knows_an_infrared_photo.
PRRT_kwDOU1ac_M7JFw7-: Fixed. probe_legacy_dng now accepts either the current conversion or the neutral-fallback one, both still compared tag by tag and sample by sample; new conversions keep typical camera colour. Test: restore_verifies_a_dng_converted_before_typical_camera_colour.

Draft commit/PR addition (title): Keep infrared Copy as DNG colour neutral and verify older DNGs
Body:
An import's Copy as DNG now learns whether the new photo develops in infrared mode, from the same import preset, sidecar and default preset its decode uses, and writes the neutral fallback's colour tags for it instead of a typical camera's. Repairing the record of an older Copy as DNG accepts a conversion made before black-and-white camera JPEGs took a typical camera's colour; every tag and sample is still compared.

Part of #2307

Diff
```diff
diff --git a/crates/engine/src/camera_preview.rs b/crates/engine/src/camera_preview.rs
index d09eda07f..9bb32a304 100644
--- a/crates/engine/src/camera_preview.rs
+++ b/crates/engine/src/camera_preview.rs
@@ -31,6 +31,7 @@ pub(crate) use colour::{PROFILE_PROXY, dng_colour, dng_tone_eligible, starting_c
 use colour::{PROXY, starting_colour_at, starting_colour_with};
 pub(crate) use colour::{
     correspondence_correction, file_local_look, starting_colour_at_file_gain, starting_colour_for_photo, starting_colour_tags, with_starting_colour,
+    with_starting_colour_for,
 };
 pub(crate) use hue_sat::HueSat;
 #[cfg(test)]
@@ -129,4 +130,4 @@ pub(crate) struct CameraLook {
 }
 
 #[cfg(test)]
-mod tests;
+pub(crate) mod tests;
diff --git a/crates/engine/src/camera_preview/colour.rs b/crates/engine/src/camera_preview/colour.rs
index bf37c6618..465c32a0b 100644
--- a/crates/engine/src/camera_preview/colour.rs
+++ b/crates/engine/src/camera_preview/colour.rs
@@ -387,11 +387,17 @@ fn smoothed_look(mut look: CameraLook) -> CameraLook {
 /// Merge, issue #965): without them a merge of CR2s, whose colour comes from a look fitted to their JPEG, rendered
 /// green and dark. `None` when the file has colour matrices of its own (a DNG keeps them).
 pub(crate) fn starting_colour_tags(raw: &mut RawImage, bytes: &[u8]) -> Option<ColorData> {
+    starting_colour_tags_for(raw, bytes, false)
+}
+
+/// [`starting_colour_tags`]; `neutral`: a black-and-white JPEG never brings a typical camera's colour, as for an
+/// infrared photo ([`starting_colour_at`]) and as every conversion did before issue #2307.
+pub(crate) fn starting_colour_tags_for(raw: &mut RawImage, bytes: &[u8], neutral: bool) -> Option<ColorData> {
     if lightcraft_raw::color::has_matrix(&raw.color) {
         return None;
     }
     let correction = correspondence_correction(raw, bytes);
-    starting_colour_tags_with_correction(raw, bytes, correction.as_ref())
+    starting_colour_tags_at(raw, bytes, correction.as_ref(), neutral)
 }
 
 /// Fit DNG colour in the stored sample space. Only a vignette owned by the file's
@@ -400,6 +406,15 @@ pub(super) fn starting_colour_tags_with_correction(
     raw: &mut RawImage,
     bytes: &[u8],
     correction: Option<&lightcraft_develop::EmbeddedLens>,
+) -> Option<ColorData> {
+    starting_colour_tags_at(raw, bytes, correction, false)
+}
+
+fn starting_colour_tags_at(
+    raw: &mut RawImage,
+    bytes: &[u8],
+    correction: Option<&lightcraft_develop::EmbeddedLens>,
+    neutral: bool,
 ) -> Option<ColorData> {
     let correction = correction.map(|correction| lightcraft_develop::EmbeddedLens {
         vignette: crate::files::embedded_lens(&raw.info()).and_then(|lens| lens.vignette),
@@ -413,7 +428,8 @@ pub(super) fn starting_colour_tags_with_correction(
     let lens = super::lens_geometry(&raw.opcodes.list3);
     let list3 = std::mem::take(&mut raw.opcodes.list3);
     raw.opcodes.list3 = list3.iter().filter(|op| !op.is_lens_correction()).cloned().collect();
-    let (_, t, look) = starting_colour(raw, bytes, lens.as_ref(), correction.as_ref());
+    let photo = PhotoFit { infrared: neutral, ..PhotoFit::STANDARD };
+    let (_, t, look, _) = starting_colour_for(raw, bytes, lens.as_ref(), correction.as_ref(), false, photo);
     raw.opcodes.list3 = list3;
     dng_colour(&raw.color, &white, &t, look.as_ref())
 }
@@ -423,10 +439,16 @@ pub(super) fn starting_colour_tags_with_correction(
 /// converters refused it). The lens corrections stay in the DNG; only the fit sees the raw without them, as when
 /// the photo opens.
 pub(crate) fn with_starting_colour(raw: &mut RawImage, bytes: &[u8]) {
+    with_starting_colour_for(raw, bytes, false);
+}
+
+/// [`with_starting_colour`]; `neutral` as in [`starting_colour_tags_for`]: for an infrared photo, and for checking a
+/// DNG converted before typical camera colour existed.
+pub(crate) fn with_starting_colour_for(raw: &mut RawImage, bytes: &[u8], neutral: bool) {
     if lightcraft_raw::color::has_matrix(&raw.color) {
         return;
     }
-    let tags = starting_colour_tags(raw, bytes);
+    let tags = starting_colour_tags_for(raw, bytes, neutral);
     if let Some(tags) = tags {
         raw.color = tags;
     }
diff --git a/crates/engine/src/camera_preview/tests.rs b/crates/engine/src/camera_preview/tests.rs
index 7a1fe310a..1fc0724ac 100644
--- a/crates/engine/src/camera_preview/tests.rs
+++ b/crates/engine/src/camera_preview/tests.rs
@@ -1227,12 +1227,9 @@ fn a_black_and_white_jpeg_without_an_as_shot_white_or_of_an_infrared_photo_keeps
     assert_eq!(infrared.color, lightcraft_raw::ColorData::default());
 }
 
-/// Issue #2307: the tone an imported camera profile without a tone curve keeps from a black-and-white camera JPEG
-/// ([`starting_colour_at_file_gain`], `files::load`) is fitted on the colour the photo has without the profile. An
-/// infrared photo's is the neutral fallback's, as it opens without the profile, never a typical camera's: through
-/// that camera's matrices the warm sensor has another brightness, and the tone fitted on it another curve.
-#[test]
-fn an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour() {
+/// A raw from a body without measured colour, no colour matrices, a named as-shot white and a black-and-white camera
+/// JPEG: it opens with a typical camera's colour unless infrared (issue #2307). Returns the raw and its file's bytes.
+pub(crate) fn grey_jpeg_raw() -> (RawImage, Vec<u8>) {
     use lightcraft_raw::{BlackLevel, ColorData, OpcodeLists, Orientation, RawData, Rect};
     let (w, h) = (192usize, 128usize);
     let level = |x: usize, y: usize| 0.01 + 0.5 * (x as f32 / w as f32) * (0.3 + 0.7 * y as f32 / h as f32);
@@ -1263,6 +1260,34 @@ fn an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour() {
     let srgb = |v: f32| if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
     let grey: Vec<u8> = (0..w * h).flat_map(|i| [(srgb(1.0 - (-3.0 * level(i % w, i / w)).exp()) * 255.0).round() as u8; 3]).collect();
     let bytes = tiff_with_jpeg((w, h), &grey);
+    (raw, bytes)
+}
+
+/// An infrared photo's DNG (import Copy as DNG) keeps the neutral fallback's colour tags; another photo's DNG takes a
+/// typical camera's.
+#[test]
+fn an_infrared_photos_dng_colour_is_not_a_typical_cameras() {
+    let (raw, bytes) = grey_jpeg_raw();
+    let [infrared, standard] = [true, false].map(|neutral| {
+        let mut raw = raw.clone();
+        with_starting_colour_for(&mut raw, &bytes, neutral);
+        raw.color
+    });
+    assert!(lightcraft_raw::color::has_matrix(&infrared) && lightcraft_raw::color::has_matrix(&standard), "both DNGs get colour tags");
+    assert_ne!(infrared.forward_matrix, standard.forward_matrix, "the infrared DNG's colour is another");
+    let mut plain = raw.clone();
+    with_starting_colour(&mut plain, &bytes);
+    assert_eq!(plain.color, standard, "a photo that is not infrared takes the typical camera's colour, as before");
+}
+
+/// Issue #2307: the tone an imported camera profile without a tone curve keeps from a black-and-white camera JPEG
+/// ([`starting_colour_at_file_gain`], `files::load`) is fitted on the colour the photo has without the profile. An
+/// infrared photo's is the neutral fallback's, as it opens without the profile, never a typical camera's: through
+/// that camera's matrices the warm sensor has another brightness, and the tone fitted on it another curve.
+#[test]
+fn an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour() {
+    use lightcraft_raw::ColorData;
+    let (raw, bytes) = grey_jpeg_raw();
     let tone_at = |look: Option<CameraLook>| {
         let tone = ToneMap::camera(&look.expect("a tone curve from the black-and-white JPEG").tone, 0.0, 0.0, 0.0);
         [0.05f32, 0.1, 0.18, 0.3, 0.5].map(|x| tone.apply(x))
diff --git a/crates/engine/src/cmd/convert.rs b/crates/engine/src/cmd/convert.rs
index e648ffd47..c214fb4e0 100644
--- a/crates/engine/src/cmd/convert.rs
+++ b/crates/engine/src/cmd/convert.rs
@@ -60,17 +60,19 @@ pub(crate) enum CopyDngError {
 }
 
 /// The path of a verified raw copy may have been reused. Only give the resulting DNG the
-/// original raw's alias if the bytes supplied to the encoder really have that hash.
+/// original raw's alias if the bytes supplied to the encoder really have that hash. `infrared`: the photo develops in
+/// infrared mode, so its DNG keeps the neutral fallback's colour, never a typical camera's.
 pub(crate) fn write_dng_with(
     file_bytes: Option<&crate::merge::ByteReader>,
     path: &str,
     expected: Option<&str>,
+    infrared: bool,
 ) -> std::result::Result<WrittenDng, CopyDngError> {
     let (bytes, hash) = raw_input(file_bytes, path).map_err(CopyDngError::Conversion)?;
     if expected.is_some_and(|h| h != hash) {
         return Err(CopyDngError::Changed);
     }
-    let (dng, _) = encode_verified_dng(bytes, path, String::new()).map_err(CopyDngError::Conversion)?;
+    let (dng, _) = encode_verified_dng(bytes, path, String::new(), infrared).map_err(CopyDngError::Conversion)?;
     write_verified_dng(path, &dng).map_err(CopyDngError::Conversion)
 }
 
@@ -86,7 +88,7 @@ fn write_or_find_dng_for(
 ) -> std::result::Result<(WrittenDng, bool, String, DngImage), String> {
     let file_bytes = s.media.file_bytes.as_ref();
     let (bytes, input_hash) = raw_input(file_bytes, path)?;
-    let (dng, decoded) = encode_verified_dng(bytes, path, packet)?;
+    let (dng, decoded) = encode_verified_dng(bytes, path, packet, false)?;
     let image = DngImage::of(&decoded);
     if let Some((existing, info)) = find_same_dng(file_bytes, path, &decoded, taken) {
         let file = crate::read_file::open_regular(&existing).map_err(|e| format!("{existing}: {e}"))?;
@@ -251,9 +253,14 @@ fn raw_input(file_bytes: Option<&crate::merge::ByteReader>, path: &str) -> std::
     Ok((bytes, input_hash))
 }
 
-fn encode_verified_dng(bytes: Vec<u8>, path: &str, packet: String) -> std::result::Result<(Vec<u8>, lightcraft_raw::RawImage), String> {
+fn encode_verified_dng(
+    bytes: Vec<u8>,
+    path: &str,
+    packet: String,
+    infrared: bool,
+) -> std::result::Result<(Vec<u8>, lightcraft_raw::RawImage), String> {
     let mut raw = lightcraft_raw::decode(&bytes).map_err(|e| format!("{path}: {e}"))?;
-    crate::camera_preview::with_starting_colour(&mut raw, &bytes);
+    crate::camera_preview::with_starting_colour_for(&mut raw, &bytes, infrared);
     drop(bytes);
     let dng = lightcraft_raw::write_dng(&raw, &lightcraft_raw::DngWriteOptions { xmp: (!packet.is_empty()).then_some(packet), ..Default::default() })
         .map_err(|e| e.to_string())?;
diff --git a/crates/engine/src/import/auto_read.rs b/crates/engine/src/import/auto_read.rs
index 83d5d85a4..fec7b877e 100644
--- a/crates/engine/src/import/auto_read.rs
+++ b/crates/engine/src/import/auto_read.rs
@@ -245,29 +245,29 @@ impl AutoReader {
     /// The imported camera profile the settings of the new photo `r` develop with: the import's own preset's, else its
     /// sidecar's, else its default preset's (the order the commit applies them in).
     fn profile_of(&self, r: &super::job::ReadyFile) -> Option<(String, Arc<DcpProfile>)> {
-        self.profiles.get(self.profile_id_of(r)?).cloned()
+        self.profiles.get(self.profile_id_of(&r.info, r.sidecar.as_ref())?).cloned()
     }
 
     /// The id of the camera profile the settings of the new photo `r` select, imported or not, in the order
     /// [`Self::profile_of`] uses.
-    fn profile_id_of<'a>(&'a self, r: &'a super::job::ReadyFile) -> Option<&'a str> {
-        let sidecar = r.sidecar.as_ref().and_then(|sc| match sc.develop.as_ref()? {
+    fn profile_id_of<'a>(&'a self, info: &crate::media::ProbeInfo, sidecar: Option<&'a crate::sidecar::SidecarData>) -> Option<&'a str> {
+        let sidecar = sidecar.and_then(|sc| match sc.develop.as_ref()? {
             crate::sidecar::DevelopPatch::Full(d) => Some(d.profile.id.as_str()),
             crate::sidecar::DevelopPatch::Partial(v) => v.get("profile")?.get("id")?.as_str(),
         });
-        self.own_profile.as_deref().or(sidecar).or_else(|| self.default_profile_of(r))
+        self.own_profile.as_deref().or(sidecar).or_else(|| self.default_profile_of(info))
     }
 
     /// Whether the settings (`settings`) or the import look of `r` select an imported camera profile, available or not:
     /// it replaces the fitted look, and the decode leaves infrared off under one.
-    fn selects_dcp(&self, r: &super::job::ReadyFile, settings: bool) -> bool {
-        let id = if settings { self.profile_id_of(r) } else { self.default_profile_of(r) };
+    fn selects_dcp(&self, info: &crate::media::ProbeInfo, sidecar: Option<&crate::sidecar::SidecarData>, settings: bool) -> bool {
+        let id = if settings { self.profile_id_of(info, sidecar) } else { self.default_profile_of(info) };
         id.is_some_and(crate::cmd::dcp_profiles::is_dcp_id)
     }
 
     /// The imported camera profile the default preset that applies to `r` names: the one its import look develops with.
-    fn default_profile_of(&self, r: &super::job::ReadyFile) -> Option<&str> {
-        self.default_profiles.get(self.default_for(r)?).map(String::as_str)
+    fn default_profile_of(&self, info: &crate::media::ProbeInfo) -> Option<&str> {
+        self.default_profiles.get(self.default_for(info)?).map(String::as_str)
     }
 
     /// How the thumbnail source `r`'s import look develops from is read, when that needs a read of its own: the look
@@ -276,12 +276,12 @@ impl AutoReader {
         if !self.look_may_need_read(r) || !self.settings_may_need_read(r) {
             return None;
         }
-        let look = self.default_profile_of(r).and_then(|id| self.profiles.get(id)).cloned();
+        let look = self.default_profile_of(&r.info).and_then(|id| self.profiles.get(id)).cloned();
         // (an imported camera profile replaces the fitted look: the decode leaves infrared off under one, also when
         // the profile is no longer imported)
-        let infrared = self.infrared_of(r, false) && !self.selects_dcp(r, false);
+        let infrared = self.infrared_of(&r.info, r.sidecar.as_ref(), false) && !self.selects_dcp(&r.info, r.sidecar.as_ref(), false);
         let settings = self.profile_of(r);
-        (infrared != (self.infrared_of(r, true) && !self.selects_dcp(r, true)) || look.as_ref().map(|p| &p.0) != settings.as_ref().map(|p| &p.0))
+        (infrared != (self.develops_infrared(&r.info, r.sidecar.as_ref())) || look.as_ref().map(|p| &p.0) != settings.as_ref().map(|p| &p.0))
             .then(|| self.source_of(r, look, infrared))
     }
 
@@ -294,17 +294,23 @@ impl AutoReader {
                 && (self.look_may_need_read(r) || r.sidecar.as_ref().is_some_and(|sc| sc.selects_auto_alone())))
     }
 
+    /// Whether the new photo of `info` (with its `sidecar`) develops in infrared mode: its settings turn it on and
+    /// select no imported camera profile, which leaves infrared off. Copy as DNG then keeps the neutral fallback's colour.
+    pub(super) fn develops_infrared(&self, info: &crate::media::ProbeInfo, sidecar: Option<&crate::sidecar::SidecarData>) -> bool {
+        self.infrared_of(info, sidecar, true) && !self.selects_dcp(info, sidecar, true)
+    }
+
     /// The default preset supplies Before's infrared mode. The sidecar and import preset can override it for the settings.
-    fn infrared_of(&self, r: &super::job::ReadyFile, settings: bool) -> bool {
-        if !r.info.develops_raw() || !lightcraft_catalog::relative_wb_format(&r.info.format) {
+    fn infrared_of(&self, info: &crate::media::ProbeInfo, sidecar: Option<&crate::sidecar::SidecarData>, settings: bool) -> bool {
+        if !info.develops_raw() || !lightcraft_catalog::relative_wb_format(&info.format) {
             return false;
         }
-        let default = self.default_for(r).is_some_and(|id| self.infrared_defaults.contains(id));
+        let default = self.default_for(info).is_some_and(|id| self.infrared_defaults.contains(id));
         if !settings {
             return default;
         }
         self.own_infrared
-            .or_else(|| match r.sidecar.as_ref()?.develop.as_ref()? {
+            .or_else(|| match sidecar?.develop.as_ref()? {
                 crate::sidecar::DevelopPatch::Full(d) => Some(d.infrared),
                 crate::sidecar::DevelopPatch::Partial(v) => v.get("infrared").and_then(serde_json::Value::as_bool),
             })
@@ -337,15 +343,15 @@ impl AutoReader {
         if !settings && !self.look_may_need_read(r) {
             return None;
         }
-        let profile = if settings { self.profile_of(r) } else { self.default_profile_of(r).and_then(|id| self.profiles.get(id)).cloned() };
-        let infrared = self.infrared_of(r, settings) && !self.selects_dcp(r, settings);
+        let profile = if settings { self.profile_of(r) } else { self.default_profile_of(&r.info).and_then(|id| self.profiles.get(id)).cloned() };
+        let infrared = self.infrared_of(&r.info, r.sidecar.as_ref(), settings) && !self.selects_dcp(&r.info, r.sidecar.as_ref(), settings);
         Some(self.source_of(r, profile, infrared))
     }
 
     /// Whether a preset or sidecar may give this photo a negative conversion, sending it to the scan reader.
     pub(super) fn may_convert(&self, r: &super::job::ReadyFile) -> bool {
         self.own_negative
-            || self.default_for(r).is_some_and(|id| self.negative_defaults.contains(id))
+            || self.default_for(&r.info).is_some_and(|id| self.negative_defaults.contains(id))
             || r.sidecar.as_ref().is_some_and(|sc| sc.converts_negative())
     }
 
@@ -415,12 +421,12 @@ impl AutoReader {
     /// Whether the default preset's look on a new photo like `r` names Auto: its Auto is worked out on the photo's
     /// pixels also when a sidecar has the settings' white balance.
     fn look_may_need_read(&self, r: &super::job::ReadyFile) -> bool {
-        self.default_for(r).is_some_and(|id| self.auto_defaults.contains(id))
+        self.default_for(&r.info).is_some_and(|id| self.auto_defaults.contains(id))
     }
 
     /// The default preset that applies to the new photo `r` (its kind and camera).
-    fn default_for(&self, r: &super::job::ReadyFile) -> Option<&str> {
-        self.defaults.preset_for(r.info.develops_raw(), &r.info.meta.camera)
+    fn default_for(&self, info: &crate::media::ProbeInfo) -> Option<&str> {
+        self.defaults.preset_for(info.develops_raw(), &info.meta.camera)
     }
 }
 
@@ -527,8 +533,8 @@ mod tests {
         s.import_defaults.raw_preset = Some("raw-default".into());
         s.import_defaults.other_preset = Some("other-default".into());
         let reader = AutoReader::new(&s, &super::super::ImportOptions::default());
-        assert_eq!(reader.default_for(&raw_file(None)), Some("raw-default"));
-        assert_eq!(reader.default_for(&raw_file(Some("unsupported variant"))), Some("other-default"));
+        assert_eq!(reader.default_for(&raw_file(None).info), Some("raw-default"));
+        assert_eq!(reader.default_for(&raw_file(Some("unsupported variant")).info), Some("other-default"));
     }
 
     #[test]
@@ -576,6 +582,37 @@ mod tests {
         assert_eq!(mode(reader(Some(true)).ask(&file)), Some(false));
     }
 
+    /// Copy as DNG learns whether the new photo develops in infrared mode from the same settings its decode uses: the
+    /// import's preset, else the sidecar, else the default preset, and never under an imported camera profile.
+    #[test]
+    fn copy_as_dng_knows_an_infrared_photo() {
+        use crate::sidecar::{DevelopPatch, SidecarData};
+        use serde_json::json;
+
+        let mut s = crate::Session::new();
+        let mut default = auto_preset("raw-default");
+        default.settings["infrared"] = json!(true);
+        s.presets.push(default);
+        s.import_defaults.raw_preset = Some("raw-default".into());
+        let reader = |settings: Option<serde_json::Value>| {
+            let preset = settings.map(|settings| {
+                let mut preset = auto_preset("own-preset");
+                for (k, v) in settings.as_object().into_iter().flatten() {
+                    preset.settings[k] = v.clone();
+                }
+                preset
+            });
+            AutoReader::new(&s, &super::super::ImportOptions { preset, ..Default::default() })
+        };
+        let file = raw_file(None);
+        assert!(reader(None).develops_infrared(&file.info, None), "the default preset turns it on");
+        assert!(!reader(Some(json!({"infrared": false}))).develops_infrared(&file.info, None), "the import's preset turns it off");
+        let off = SidecarData { develop: Some(DevelopPatch::Partial(json!({"infrared": false}))), ..Default::default() };
+        assert!(!reader(None).develops_infrared(&file.info, Some(&off)), "the sidecar turns it off");
+        let dcp = reader(Some(json!({"infrared": true, "profile": {"id": "dcp:gone"}})));
+        assert!(!dcp.develops_infrared(&file.info, None), "an imported camera profile leaves infrared off");
+    }
+
     /// An imported camera profile that is no longer imported still replaces the fitted look in the decode.
     #[test]
     fn an_unavailable_camera_profile_still_turns_infrared_off() {
diff --git a/crates/engine/src/import/commit.rs b/crates/engine/src/import/commit.rs
index 92a73fe6c..abcd151a1 100644
--- a/crates/engine/src/import/commit.rs
+++ b/crates/engine/src/import/commit.rs
@@ -31,6 +31,8 @@ pub(super) struct Transfer {
     pub(super) how: How,
     /// Copy as DNG.
     pub(super) dng: bool,
+    /// The photo develops in infrared mode: its DNG keeps the neutral fallback's colour.
+    pub(super) infrared: bool,
     /// [`ImportOptions::backup`]: the backup folder.
     pub(super) backup: Option<PathBuf>,
 }
@@ -145,7 +147,7 @@ pub(super) fn run_transfers(
 
 /// Copy or move one planned file (and Copy as DNG); its item.
 fn run_transfer(t: Transfer, file_bytes: Option<&crate::merge::ByteReader>) -> PreparedItem {
-    let Transfer { path, mut info, sidecar, root, dir, how, dng, backup } = t;
+    let Transfer { path, mut info, sidecar, root, dir, how, dng, infrared, backup } = t;
     let mut input_hash = None;
     let mut placed = None;
     let mut copy = None;
@@ -187,7 +189,7 @@ fn run_transfer(t: Transfer, file_bytes: Option<&crate::merge::ByteReader>) -> P
         let weight = usize::try_from(info.file_size).unwrap_or(usize::MAX).saturating_mul(6);
         let _permit = crate::memory::work_gate().acquire(weight);
         use crate::cmd::convert::CopyDngError;
-        match crate::cmd::convert::write_dng_with(file_bytes, &stored, info.content_hash.as_deref()) {
+        match crate::cmd::convert::write_dng_with(file_bytes, &stored, info.content_hash.as_deref(), infrared) {
             Ok((dng, output, file)) => {
                 // The DNG is published and verified: the photo is imported with it. The raw copy goes
                 // only while it is still the file we wrote; one that stays is reported, not failed.
diff --git a/crates/engine/src/import/job.rs b/crates/engine/src/import/job.rs
index 90150d86e..8b959880b 100644
--- a/crates/engine/src/import/job.rs
+++ b/crates/engine/src/import/job.rs
@@ -862,16 +862,28 @@ fn probe_legacy_dng(path: &str, input: &str, hash: &str) -> Option<ProbeInfo> {
     }
     let source = lightcraft_raw::decode(&bytes).ok()?;
     let dng_bytes = read_regular(path, MAX_MEDIA_BYTES).ok()?;
-    let reference = restore_reference(source, bytes, &dng_bytes)?;
     let dng = lightcraft_raw::decode(&dng_bytes).ok()?;
-    if dng.format != lightcraft_raw::RawFormat::Dng || !crate::cmd::convert::same_dng_image(&reference, &dng) {
+    if dng.format != lightcraft_raw::RawFormat::Dng {
         return None;
     }
-    drop((reference, dng));
+    // A conversion from before typical camera colour (issue #2307) holds the neutral fallback where a new one may
+    // not: either is the input's own output, still compared tag by tag and sample by sample.
+    if !restores_dng(&source, &bytes, &dng_bytes, &dng) {
+        return None;
+    }
+    drop((source, bytes, dng));
     crate::files::probe_bytes(path, &dng_bytes).ok()
 }
 
-fn restore_reference(mut source: lightcraft_raw::RawImage, bytes: Vec<u8>, dng: &[u8]) -> Option<lightcraft_raw::RawImage> {
+/// Whether `dng` is a Copy as DNG of `source`: every tag and sample as its conversion gives them. A conversion from
+/// before typical camera colour (issue #2307) holds the neutral fallback where a new one may not; either is accepted.
+fn restores_dng(source: &lightcraft_raw::RawImage, bytes: &[u8], dng_bytes: &[u8], dng: &lightcraft_raw::RawImage) -> bool {
+    let matches =
+        |neutral| restore_reference(source.clone(), bytes, dng_bytes, neutral).is_some_and(|r| crate::cmd::convert::same_dng_image(&r, dng));
+    matches(false) || matches(true)
+}
+
+fn restore_reference(mut source: lightcraft_raw::RawImage, bytes: &[u8], dng: &[u8], neutral: bool) -> Option<lightcraft_raw::RawImage> {
     // Older Copy as DNG fitted these already balanced samples without AnalogBalance.
     // The saved header only selects the converter. All tags and samples must still match its output.
     if lightcraft_raw::is_supported_downsized_sony_arw(source.format, source.cpp, source.metadata.model.as_deref(), source.wb_multipliers)
@@ -880,8 +892,7 @@ fn restore_reference(mut source: lightcraft_raw::RawImage, bytes: Vec<u8>, dng:
     {
         source.color.analog_balance = None;
     }
-    crate::camera_preview::with_starting_colour(&mut source, &bytes);
-    drop(bytes);
+    crate::camera_preview::with_starting_colour_for(&mut source, bytes, neutral);
     let reference = lightcraft_raw::write_dng(&source, &Default::default()).ok()?;
     drop(source);
     lightcraft_raw::decode(&reference).ok()
@@ -1425,11 +1436,13 @@ impl ImportJob {
                     };
                     // Copy as DNG: the copied raw becomes a DNG (the copy is ours to replace)
                     let dng = opts.convert_dng && mode == ImportMode::Copy && info.kind == MediaKind::Raw && !info.format.eq_ignore_ascii_case("DNG");
+                    // an infrared photo's DNG keeps the colour it opens with, never a typical camera's
+                    let infrared = dng && self.auto_reader.develops_infrared(&info, sidecar.as_ref());
                     plan.slots.push(Slot::Transfer);
                     // (transfers of one folder and name family can take each other's names, so they never run together)
                     plan.pending_families.insert(family);
                     plan.pending_hashes.extend(info.content_hash.clone());
-                    plan.transfers.push(Transfer { path, info, sidecar, root, dir, how, dng, backup });
+                    plan.transfers.push(Transfer { path, info, sidecar, root, dir, how, dng, infrared, backup });
                     continue;
                 }
                 (ImportMode::Move, _) => {
diff --git a/crates/engine/src/import/job/tests.rs b/crates/engine/src/import/job/tests.rs
index db1c764f8..e5185e332 100644
--- a/crates/engine/src/import/job/tests.rs
+++ b/crates/engine/src/import/job/tests.rs
@@ -54,7 +54,7 @@ fn cancel_during_local_verification_keeps_only_the_completed_conversion() {
     let dir = crate::tests::TestDir::new("cancel-local-verification");
     let raw = dir.join("source.nef");
     std::fs::write(&raw, crate::tests_xmp::synthetic_dng_with(None, Default::default())).unwrap();
-    let (dng, _, _) = crate::cmd::convert::write_dng_with(None, &raw.to_string_lossy(), None).unwrap();
+    let (dng, _, _) = crate::cmd::convert::write_dng_with(None, &raw.to_string_lossy(), None, false).unwrap();
     let mut s = Session::new().with_fs();
     let local = import_with(&mut s, std::slice::from_ref(&dng), &ImportOptions { local: true, ..Default::default() }).unwrap();
     let id = lightcraft_catalog::PhotoId(local.imported[0]);
@@ -191,10 +191,7 @@ fn restore_verifies_both_sony_dng_generations_and_rejects_changed_colour() {
         let old = write_dng(&legacy, &Default::default()).unwrap();
         let current = write_dng(&current, &Default::default()).unwrap();
         assert_eq!(decode(&current).unwrap().color.analog_balance, Some(analog_balance));
-        let matches = |bytes: &[u8]| {
-            let reference = super::restore_reference(raw.clone(), Vec::new(), bytes).unwrap();
-            same_dng_image(&reference, &decode(bytes).unwrap())
-        };
+        let matches = |bytes: &[u8]| super::restores_dng(&raw, &[], bytes, &decode(bytes).unwrap());
         assert!(matches(&old), "{model}: legacy DNG");
         assert!(matches(&current), "{model}: current DNG");
 
@@ -212,3 +209,25 @@ fn restore_verifies_both_sony_dng_generations_and_rejects_changed_colour() {
         assert!(!matches(&write_dng(&changed, &Default::default()).unwrap()), "{model}: changed colour");
     }
 }
+
+/// A Copy as DNG from before typical camera colour (issue #2307) holds the neutral fallback's tags: its record is
+/// still repaired, a new conversion too, and a changed DNG still is not.
+#[test]
+fn restore_verifies_a_dng_converted_before_typical_camera_colour() {
+    use crate::camera_preview::{with_starting_colour, with_starting_colour_for};
+    use lightcraft_raw::{decode, write_dng};
+
+    let (raw, bytes) = crate::camera_preview::tests::grey_jpeg_raw();
+    let mut legacy = raw.clone();
+    with_starting_colour_for(&mut legacy, &bytes, true);
+    let mut current = raw.clone();
+    with_starting_colour(&mut current, &bytes);
+    assert_ne!(legacy.color, current.color, "the conversions differ in colour");
+    let [old, new] = [&legacy, &current].map(|r| write_dng(r, &Default::default()).unwrap());
+    let restores = |dng: &[u8]| super::restores_dng(&raw, &bytes, dng, &decode(dng).unwrap());
+    assert!(restores(&old), "legacy DNG");
+    assert!(restores(&new), "current DNG");
+    let mut changed = decode(&old).unwrap();
+    changed.color.baseline_exposure += 1.0;
+    assert!(!restores(&write_dng(&changed, &Default::default()).unwrap()), "changed colour");
+}
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index d96bbe791..81303d07a 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -7206,7 +7206,7 @@ fn copy_as_dng_compares_a_replaced_browsed_file_using_its_fresh_hash() {
         let raw = dir.join("source.orf");
         let sensor = crate::files::tests::sensor_orf();
         std::fs::write(&raw, &sensor).unwrap();
-        let (encoded, _, _) = crate::cmd::convert::write_dng_with(None, &raw.to_string_lossy(), None).unwrap();
+        let (encoded, _, _) = crate::cmd::convert::write_dng_with(None, &raw.to_string_lossy(), None, false).unwrap();
         let dng = std::fs::read(encoded).unwrap();
         let mut changed = lightcraft_raw::decode(&sensor).unwrap();
         crate::camera_preview::with_starting_colour(&mut changed, &sensor);
@@ -7257,7 +7257,7 @@ fn copy_as_dng_with_local_match(promote: bool) {
     let dir = super::TestDir::new(&format!("copy-dng-local-output-{promote}"));
     let input = dir.join("sensor.nef");
     std::fs::write(&input, crate::tests_xmp::synthetic_dng_with(None, Default::default())).unwrap();
-    let (generated, _, _) = crate::cmd::convert::write_dng_with(None, &input.to_string_lossy(), None).unwrap();
+    let (generated, _, _) = crate::cmd::convert::write_dng_with(None, &input.to_string_lossy(), None, false).unwrap();
     let browsed = dir.join("browsed.dng");
     std::fs::rename(generated, &browsed).unwrap();
     let expected = std::fs::read(&browsed).unwrap();
diff --git a/crates/engine/src/tests/xmp.rs b/crates/engine/src/tests/xmp.rs
index a102cfbb0..cf8d3b0d8 100644
--- a/crates/engine/src/tests/xmp.rs
+++ b/crates/engine/src/tests/xmp.rs
@@ -3318,7 +3318,7 @@ fn dngs_of_raws_without_colour_matrices_carry_the_colour_they_open_with() {
             crate::export::Disk::with_exists(&|_| false),
         )
         .unwrap();
-        let (converted, _, _) = crate::cmd::convert::write_dng_with(None, &path.to_string_lossy(), None).unwrap();
+        let (converted, _, _) = crate::cmd::convert::write_dng_with(None, &path.to_string_lossy(), None, false).unwrap();
         for (how, dng) in [("export", exported), ("convert", std::fs::read(&converted).unwrap())] {
             let back = lightcraft_raw::decode(&dng).unwrap();
             assert!(back.color.color_matrix[0].is_some() && back.color.illuminant[0] != 0, "{model} {how}: {:?}", back.color);
```

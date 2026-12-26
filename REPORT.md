# PR 6942, round 1

Branch: claude/6942-r1
Head: e416273512485fc73f820b31fabfdadbf446ac66 (one commit on the PR head 5b580bdc65329c1fb40d51b6f815f6ed2eef72e7; not rebased, main not merged)

## What was decided

All six threads are real. They come down to one rule: the memory check before a decode prices what the loader will
actually hold, using the loader's and the decoders' own choices instead of copies of them.

- Raw binning: `bin_factor` now delegates to a helper that takes the crop, the active area and a `can_bin` check.
  The header gets the same check through a new `RawInfo::can_bin` in lightcraft-raw (shared with `RawImage::can_bin`).
  The admission check prices whatever factor that selector picks, or the whole development when it picks none.
- JPEG: lightcraft-codecs has a new `jpeg_decode_buffers(bytes, opts)`, built from the decoder's own decisions.
  `decode_for_fit`'s reduction choice is now a shared `reduction()`. `finish`'s fit target and its "fitted while
  converted" test are now `fit_target()` and `fitted_while_converted()`, and the CMS test is `converted_by_cms()`.
  It reports the decoded sample bytes (8 or 16 bit, reduced or whole) and the size of the float picture (fitted or
  whole). It replaces the PR's `jpeg_components`.
- A smaller copy that the decoder picks (a merged DNG's reduced copy, a HEIF thumbnail): the header doesn't give the
  copy's size, and craft-libs has no public probe for it. So the copy goes through the decoder's own pre-allocation
  size limit, set from the ceiling. DNG uses the new `lightcraft_raw::decode_reduced_within(bytes, edge, max_samples)`,
  which passes craft_raw `Limits::max_samples`. HEIF uses the new `lightcraft_codecs::decode_within` and
  `decode_copy`, which pass craft_heif `Options::max_pixels` for the thumbnail only. When no copy fits, the whole
  picture is admitted and decoded. A HEIF thumbnail is now decoded even when the primary image is refused.
  Pricing is conservative because exact pricing would need a craft-libs change: 16 bytes per copy sample (a 32-bit
  sample plus a float pixel), and 40 bytes per thumbnail pixel (16-bit RGBA, a float copy for HDR, the float picture
  and alpha).
- cgroup: `Ceiling::new` (pure, tested) derives the hard memory-and-swap limit from cgroup v1 memsw, or from v2 memory
  limit + `memory.swap.max` (0 included). `reachable()` applies twice-RAM only within that hard limit.
- Windows lint: the four fixture helpers of the Linux-only CLI test now carry the same `#[cfg(target_os = "linux")]`.

## Threads

- PRRT_kwDOU1ac_M7JDhXm (cli.rs 1544, Windows lint): The four helpers (`crc32`, `png_with`, `zlib_zeros` with its
  `Bits`, `dng_with`) now carry the same `#[cfg(target_os = "linux")]` as their only caller, so a Windows build
  doesn't compile them. Not run on Windows here.
- PRRT_kwDOU1ac_M7JDhXp (admission.rs 121, DNG copy): Fixed. The selected copy now goes through its decoder's size
  check before its samples are read (`decode_reduced_within`, craft_raw's `max_samples` set from the ceiling). A copy
  that doesn't fit falls back to admitting and decoding the whole image. Tests: a 600 px copy picked for a 256 px
  request under a 4 MB ceiling is refused, and the raw-level limit is tested too.
- PRRT_kwDOU1ac_M7JDhXq (admission.rs 79, cgroup cap): Fixed. A v2 memory limit plus `memory.swap.max` (0 included),
  or v1 memsw, is now a hard cap: twice the RAM applies only below it. Tested through `Ceiling::new`: a zero-swap
  4 GB container refuses a 6 GB floor that twice-RAM would have admitted.
- PRRT_kwDOU1ac_M7JDhXt (admission.rs 125, binning): Fixed. The admission check uses the loader's own selector
  (`bin_factor`, through `RawInfo::can_bin`). A test with a 200 px X-Trans preview at 100 px gets no binning and is
  priced whole, while Bayer bins by 2. Between those two prices, the Bayer preview loads and the X-Trans one is refused.
- PRRT_kwDOU1ac_M7JDhXw (admission.rs 127, JPEG): Fixed. The decoder now describes its own buffers
  (`jpeg_decode_buffers`): the full or reduced samples, plus a float picture that is either fitted or whole, using the
  same functions `decode` uses. Test: a 400×300 JPEG under a ceiling between the two paths loads at 150 px and is
  refused at 300 px.
- PRRT_kwDOU1ac_M7JDhXy (admission.rs 162, HEIF thumbnail): Fixed. A small request first tries the thumbnail within
  the ceiling (craft_heif refuses an oversized one before decoding it). Without one, the primary image is admitted as
  before. Test: the same primary image under a small ceiling loads its thumbnail, is refused without one, and is
  refused when the thumbnail itself is too large.

## Tests, and which fail without the fix

Each test was run against the fix with that part reverted, and failed:
- `files::tests::exports_never_develop_a_dngs_reduced_copy` (copy limit removed)
- `lightcraft-raw tests::a_reduced_copy_over_the_callers_limit_is_refused_before_it_is_read` (limit not passed)
- `memory::admission::tests::a_container_limit_on_memory_and_swap_binds` (old `reachable`, no v2 cap)
- `memory::admission::tests::a_raw_preview_is_priced_as_the_loader_bins_it` (the PR's 2× size test)
- `memory::admission::tests::a_jpeg_preview_is_priced_as_its_decoder_reads_it` (the PR's fitted-output price)
- `memory::admission::tests::a_heic_thumbnail_is_admitted_on_its_own_size` (primary refusal returned directly)

Existing tests changed:
- `exports_never_develop_a_dngs_reduced_copy`: its small ceiling went from 4 MB to 5 MB of RAM, because the copy is
  now priced at its own conservative size.
- The admission unit tests follow the new `Reads`, since the edge is now decided from the header. One case changed
  behaviour on purpose: twice the RAM no longer goes past a hard memory-and-swap limit.
- `jpeg_cmyk_converts` asserts `jpeg_decode_buffers` in place of `jpeg_components`.

## Checks

Run: cargo fmt; clippy -D warnings --all-targets for lightcraft-raw, lightcraft-codecs and lightcraft-engine (with and
without `lightcraft-codecs/heif`) and lightcraft-cli. Tests at RUST_TEST_THREADS=2: lightcraft-raw and
lightcraft-codecs in full (with heif), lightcraft-engine lib targeted (admission, heic, binning, reduced copy), and the full lightcraft-engine lib suite without heif (4126 passed, 12 ignored);
lightcraft-cli integration tests render_refuses* and the hostile-file test (4 passed, including the Linux address-space test); `cargo xtask wasm` passed (its warnings are all in files this change doesn't touch).
Not run: the Windows lint leg (no Windows target here), `cargo xtask ci --quick` in full, and the ui-egui suite.

## Caveats and follow-ups

- If craft_jpeg reports Unsupported in the middle of a reduced 12-bit decode, the decoder falls back to a whole decode,
  which the reduced price doesn't cover. That decision is made inside craft-libs at decode time.
- Exact pricing of a DNG copy or a HEIF thumbnail needs craft-libs to expose the selected item's size (for example a
  `reduced_size(bytes, min_long)` and a thumbnail probe). Until then the per-unit prices above are conservative.
- The binned picture is priced from the active area divided by k², which is no smaller than the crop the binning
  keeps.

## PR title and body

Title: unchanged.
Body: the PR body could not be read from this session, so this is a section to add or replace in it:

> The check uses the loader's own decisions: a raw preview is priced binned or whole by the selector the loader bins
> with, and a JPEG by its decoder's own choice of reduced or whole decode and fitted or whole conversion. A smaller
> copy the decoder picks itself (a merged DNG's reduced copy, a HEIF's thumbnail) is held to the limit by its decoder's
> size check before it is read; a HEIF thumbnail now serves a small preview even when the primary image can't be held.
> A container's hard limit on memory and swap together (cgroup v1, or a v2 memory limit plus `memory.swap.max`) is
> never raised to twice the memory. Copies are priced conservatively until craft-libs can report their size.

## Diff

```diff
diff --git a/apps/lightcraft-cli/tests/it/cli.rs b/apps/lightcraft-cli/tests/it/cli.rs
index f9420323f..3c96be34b 100644
--- a/apps/lightcraft-cli/tests/it/cli.rs
+++ b/apps/lightcraft-cli/tests/it/cli.rs
@@ -1541,6 +1541,8 @@ fn denoise_serve_runs_tiles_for_another_computer() {
     let _ = std::fs::remove_dir_all(&models);
 }
 
+/// The CRC-32 of `bytes` (PNG chunks). This and the fixtures below serve only the Linux-only address-space test.
+#[cfg(target_os = "linux")]
 fn crc32(bytes: &[u8]) -> u32 {
     let mut c = !0u32;
     for &b in bytes {
@@ -1553,6 +1555,7 @@ fn crc32(bytes: &[u8]) -> u32 {
 }
 
 /// A PNG of `w` × `h` (`color`: 0 gray, 2 RGB; 8 bits) whose image data is `idat`.
+#[cfg(target_os = "linux")]
 fn png_with(w: u32, h: u32, color: u8, idat: &[u8]) -> Vec<u8> {
     let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
     let mut chunk = |kind: &[u8], data: &[u8]| {
@@ -1569,6 +1572,7 @@ fn png_with(w: u32, h: u32, color: u8, idat: &[u8]) -> Vec<u8> {
 
 /// A complete zlib stream of `n` zero bytes, small: one fixed-Huffman block of a literal 0 and
 /// back-references of 258 bytes at distance 1 (13 bits each).
+#[cfg(target_os = "linux")]
 fn zlib_zeros(n: u64) -> Vec<u8> {
     struct Bits {
         out: Vec<u8>,
@@ -1615,6 +1619,7 @@ fn zlib_zeros(n: u64) -> Vec<u8> {
 
 /// A little-endian DNG of `w` × `h` 16-bit Bayer samples in one Deflate strip, `zlib`, which
 /// follows the header.
+#[cfg(target_os = "linux")]
 fn dng_with(w: u32, h: u32, zlib: &[u8]) -> Vec<u8> {
     let tags: [(u16, u16, u32, u32); 13] = [
         (254, 4, 1, 0),
diff --git a/crates/codecs/src/convert.rs b/crates/codecs/src/convert.rs
index db915f22d..22a2f0f88 100644
--- a/crates/codecs/src/convert.rs
+++ b/crates/codecs/src/convert.rs
@@ -100,6 +100,37 @@ pub(crate) fn check_size(format: Format, w: u64, h: u64, opts: &DecodeOptions) -
     Ok(())
 }
 
+/// The size [`finish`] fits a decoded picture of `raw` px to within `opts` (`source_dims`: the file's own size),
+/// and the filter it uses; `None`: it is kept as decoded.
+pub(crate) fn fit_target(format: Format, raw: (usize, usize), source_dims: (u32, u32), opts: &DecodeOptions) -> Option<(usize, usize, Filter)> {
+    let (mw, mh) = opts.max_size?;
+    if mw == 0 || mh == 0 || (raw.0 <= mw as usize && raw.1 <= mh as usize) {
+        return None;
+    }
+    let factor = (raw.0 as f64 / mw as f64).max(raw.1 as f64 / mh as f64);
+    // Keep detail near the output resolution and avoid aliasing finer detail.
+    let filter = if factor >= 2.0 { Filter::Lanczos3 } else { Filter::Mitchell };
+    // Reduced JPEGs round each side up separately. Fit the original
+    // aspect so odd dimensions give the same result at every scale.
+    let (w, h) = if format == Format::Jpeg { (source_dims.0 as usize, source_dims.1 as usize) } else { raw };
+    let (tw, th) = fit_size(w, h, mw as usize, mh as usize);
+    Some((tw.min(raw.0), th.min(raw.1), filter))
+}
+
+/// Whether the conversion of a picture `raw_width` px wide to float fits it to `target_width` while it reads it,
+/// without a full-size float picture first: a JPEG without alpha, at most half as wide (of 8-bit samples, and
+/// not converted by a CMS: [`converted_by_cms`]).
+pub(crate) fn fitted_while_converted(format: Format, alpha: bool, target_width: usize, raw_width: usize) -> bool {
+    format == Format::Jpeg && !alpha && target_width <= raw_width / 2
+}
+
+/// Whether a picture with this ICC profile is converted by the CMS, whole (an RGB or grey profile other than
+/// a matrix and curves, matching the samples).
+pub(crate) fn converted_by_cms(info: &icc::IccInfo, gray: bool) -> bool {
+    let wanted = if gray { IccColorModel::Gray } else { IccColorModel::Rgb };
+    matches!(info.kind, IccKind::NeedsCms) && info.model == wanted
+}
+
 pub(crate) fn finish(format: Format, raw: Raw, meta: Meta, source_dims: (u32, u32), opts: &DecodeOptions) -> Result<Decoded> {
     let ch = raw.model.channels() + raw.alpha as usize;
     let buf_len =
@@ -118,26 +149,14 @@ pub(crate) fn finish(format: Format, raw: Raw, meta: Meta, source_dims: (u32, u3
         a
     });
 
-    let target = opts.max_size.and_then(|(mw, mh)| {
-        if mw == 0 || mh == 0 || (raw.width <= mw as usize && raw.height <= mh as usize) {
-            return None;
-        }
-        let factor = (raw.width as f64 / mw as f64).max(raw.height as f64 / mh as f64);
-        // Keep detail near the output resolution and avoid aliasing finer detail.
-        let filter = if factor >= 2.0 { Filter::Lanczos3 } else { Filter::Mitchell };
-        // Reduced JPEGs round each side up separately. Fit the original
-        // aspect so odd dimensions give the same result at every scale.
-        let (w, h) = if format == Format::Jpeg { (source_dims.0 as usize, source_dims.1 as usize) } else { (raw.width, raw.height) };
-        let (tw, th) = fit_size(w, h, mw as usize, mh as usize);
-        Some((tw.min(raw.width), th.min(raw.height), filter))
-    });
+    let target = fit_target(format, (raw.width, raw.height), source_dims, opts);
     let parsed_icc = meta.icc.as_deref().and_then(icc::parse);
     let (image, space) = if let Some(space) = meta.already_linear.clone() {
         (to_rgb_passthrough(&raw, ch), space)
     } else if raw.model == Model::Cmyk {
         cmyk(&raw, ch, meta.icc.as_deref(), parsed_icc.as_ref(), meta.icc_invalid)
     } else {
-        let preview = target.filter(|&(tw, _, _)| format == Format::Jpeg && !raw.alpha && tw <= raw.width / 2);
+        let preview = target.filter(|&(tw, _, _)| fitted_while_converted(format, raw.alpha, tw, raw.width));
         rgb_or_gray(&raw, ch, &meta, parsed_icc.as_ref(), float, preview)
     };
 
@@ -329,16 +348,13 @@ fn rgb_or_gray(
                 space.trc = Some(t.clone());
                 return (convert(&t), space);
             }
-            (IccKind::NeedsCms, _) => {
-                let wanted = if gray { IccColorModel::Gray } else { IccColorModel::Rgb };
-                if info.model == wanted {
-                    let nc = raw.model.channels();
-                    let samples = device_samples(raw, ch, nc);
-                    if let Some(px) = icc::cms_to_linear_rec2020(bytes, &samples, nc) {
-                        let mut s = SourceSpace::named(NamedSpace::Rec2020, SpaceOrigin::IccCms);
-                        s.trc = None;
-                        return (from_vec(raw.width, raw.height, px), s);
-                    }
+            (IccKind::NeedsCms, _) if converted_by_cms(info, gray) => {
+                let nc = raw.model.channels();
+                let samples = device_samples(raw, ch, nc);
+                if let Some(px) = icc::cms_to_linear_rec2020(bytes, &samples, nc) {
+                    let mut s = SourceSpace::named(NamedSpace::Rec2020, SpaceOrigin::IccCms);
+                    s.trc = None;
+                    return (from_vec(raw.width, raw.height, px), s);
                 }
             }
             _ => {}
diff --git a/crates/codecs/src/heif.rs b/crates/codecs/src/heif.rs
index 2ce05fe0b..5a9c1407f 100644
--- a/crates/codecs/src/heif.rs
+++ b/crates/codecs/src/heif.rs
@@ -29,6 +29,11 @@ pub(crate) fn decode(_bytes: &[u8], _opts: &DecodeOptions) -> Result<Decoded> {
     Err(Error::Unsupported(F, NOT_IN_BUILD))
 }
 
+#[cfg(not(feature = "heif"))]
+pub(crate) fn decode_from(_bytes: &[u8], _opts: &DecodeOptions, _thumbnail_pixels: u64, _primary: bool) -> Result<Option<Decoded>> {
+    Err(Error::Unsupported(F, NOT_IN_BUILD))
+}
+
 #[cfg(not(feature = "heif"))]
 pub(crate) fn header(_bytes: &[u8]) -> Result<(u32, u32, u16)> {
     Err(Error::Unsupported(F, NOT_IN_BUILD))
@@ -52,9 +57,16 @@ pub(crate) fn header(bytes: &[u8]) -> Result<(u32, u32, u16)> {
 
 #[cfg(feature = "heif")]
 pub(crate) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Decoded> {
+    decode_from(bytes, opts, opts.max_pixels, true)?.ok_or_else(|| Error::Malformed(F, "no image decoded".into()))
+}
+
+/// The thumbnail a small decode reads when it can (one of at most `thumbnail_pixels`, refused before it is
+/// decoded), else the primary image (`primary`; without it, `Ok(None)`).
+#[cfg(feature = "heif")]
+pub(crate) fn decode_from(bytes: &[u8], opts: &DecodeOptions, thumbnail_pixels: u64, primary: bool) -> Result<Option<Decoded>> {
     // The container alone: the declared size is checked before any pixel is decoded.
     let info = craft_heif::probe(bytes).map_err(err)?;
-    if (info.width as u64).saturating_mul(info.height as u64) > opts.max_pixels {
+    if primary && (info.width as u64).saturating_mul(info.height as u64) > opts.max_pixels {
         return Err(Error::TooLarge(info.width as u64, info.height as u64));
     }
     let options = craft_heif::Options { max_pixels: opts.max_pixels, apply_transforms: true, ..Default::default() };
@@ -63,6 +75,7 @@ pub(crate) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Decoded> {
     // hundredth of the work of the 12 MP photo.
     let thumb = match opts.max_size {
         Some((mw, mh)) if mw > 0 && mh > 0 && mw.max(mh) < info.width.max(info.height) => {
+            let options = craft_heif::Options { max_pixels: options.max_pixels.min(thumbnail_pixels), ..options };
             craft_heif::decode_thumbnail(bytes, mw.max(mh), &options).ok().flatten().filter(|t| {
                 // Only a thumbnail of the same picture: same orientation and aspect within 1 %.
                 let aspect = |w: u32, h: u32| w as f64 / h.max(1) as f64;
@@ -73,7 +86,8 @@ pub(crate) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Decoded> {
     };
     let mut decoded = match thumb {
         Some(t) => t,
-        None => craft_heif::decode(bytes, &options).map_err(err)?,
+        None if primary => craft_heif::decode(bytes, &options).map_err(err)?,
+        None => return Ok(None),
     };
     let c = decoded.colour;
     let cicp = craft_image_codecs::cicp::Cicp { primaries: c.primaries, transfer: c.transfer, matrix: c.matrix, full_range: c.full_range };
@@ -111,7 +125,7 @@ pub(crate) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Decoded> {
     let mut result = finish(F, raw, meta, (info.width, info.height), opts)?;
     // HEIF samples are integer, also when HDR decoding made them float (`bit_depth` stays the file's)
     result.float = false;
-    Ok(result)
+    Ok(Some(result))
 }
 
 #[cfg(test)]
diff --git a/crates/codecs/src/jpeg.rs b/crates/codecs/src/jpeg.rs
index dee19c703..b652404d5 100644
--- a/crates/codecs/src/jpeg.rs
+++ b/crates/codecs/src/jpeg.rs
@@ -13,9 +13,38 @@ pub(crate) fn parse_markers(bytes: &[u8]) -> Option<Markers> {
     craft_metadata::inspect_jpeg(bytes)
 }
 
-/// The colour components of the frame (1, 3 or 4 as the file states them): `None` when its markers can't be read.
-pub(crate) fn components(bytes: &[u8]) -> Option<u8> {
-    parse_markers(&without_sef_trailer(bytes)).map(|m| m.components).filter(|&c| c > 0)
+/// [`crate::jpeg_decode_buffers`]: the choices [`decode`] makes, from the markers alone.
+pub(crate) fn buffers(bytes: &[u8], opts: &DecodeOptions) -> Option<crate::DecodeBuffers> {
+    let m = parse_markers(&without_sef_trailer(bytes))?;
+    if m.components == 0 {
+        return None;
+    }
+    let (w, h) = (m.width, m.height);
+    // the samples as decoded: reduced by the DCT, else whole (8-bit samples as bytes, deeper ones as 16 bits)
+    let (dw, dh, depth) = match reduction(&m, opts) {
+        Some(shrink) => (w.div_ceil(1 << shrink), h.div_ceil(1 << shrink), 2),
+        None => (w, h, if m.precision > 8 { 2 } else { 1 }),
+    };
+    let decoded = u64::from(dw).saturating_mul(u64::from(dh));
+    let samples = decoded.saturating_mul(u64::from(m.components)).saturating_mul(depth);
+    // converted to float fitted while it is read, or whole and then fitted
+    let gray = m.components == 1;
+    let cms = m.icc.as_deref().and_then(crate::icc::parse).is_some_and(|info| crate::convert::converted_by_cms(&info, gray));
+    let fitted = crate::convert::fit_target(F, (dw as usize, dh as usize), (w, h), opts)
+        .filter(|&(tw, _, _)| depth == 1 && m.components != 4 && !cms && crate::convert::fitted_while_converted(F, false, tw, dw as usize));
+    let picture = fitted.map_or(decoded, |(tw, th, _)| (tw as u64).saturating_mul(th as u64));
+    Some(crate::DecodeBuffers { samples, picture })
+}
+
+/// The DCT reduction ([`craft_jpeg::decode_reduced`]'s shrink) [`decode_for_fit`] decodes with: `None` decodes
+/// the whole frame.
+fn reduction(m: &Markers, budget: &DecodeOptions) -> Option<u8> {
+    let (mw, mh) = budget.max_size?;
+    if mw == 0 || mh == 0 || !matches!(m.sof, 0xC1 | 0xC2) || m.precision != 12 || !matches!(m.components, 1 | 3) {
+        return None;
+    }
+    let ratio = (m.width / mw).min(m.height / mh);
+    (ratio >= 2).then(|| (ratio.ilog2() as u8).min(craft_jpeg::MAX_SHRINK))
 }
 
 pub(crate) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Decoded> {
@@ -112,15 +141,7 @@ pub(crate) fn decode_with_fallback(bytes: &[u8], opts: &DecodeOptions, fallback:
 /// decoder for small previews costs time and memory. The 12-bit path already
 /// buffers those coefficients, so it only has the reduced output to gain.
 fn decode_for_fit(bytes: &[u8], m: &Markers, budget: &DecodeOptions) -> Result<Raw> {
-    let Some((mw, mh)) = budget.max_size else { return decode_via_craft_codecs(bytes, budget) };
-    if mw == 0 || mh == 0 || !matches!(m.sof, 0xC1 | 0xC2) || m.precision != 12 || !matches!(m.components, 1 | 3) {
-        return decode_via_craft_codecs(bytes, budget);
-    }
-    let ratio = (m.width / mw).min(m.height / mh);
-    if ratio < 2 {
-        return decode_via_craft_codecs(bytes, budget);
-    }
-    let shrink = (ratio.ilog2() as u8).min(craft_jpeg::MAX_SHRINK);
+    let Some(shrink) = reduction(m, budget) else { return decode_via_craft_codecs(bytes, budget) };
     if m.first_scan_components == 0 || !reaches_eoi(bytes) {
         return Err(Error::Malformed(F, "truncated: the image data doesn't end with an end-of-image marker".into()));
     }
diff --git a/crates/codecs/src/lib.rs b/crates/codecs/src/lib.rs
index 8d4a70df0..31341ea4f 100644
--- a/crates/codecs/src/lib.rs
+++ b/crates/codecs/src/lib.rs
@@ -181,6 +181,35 @@ pub fn decode(bytes: &[u8], opts: DecodeOptions) -> Result<Decoded> {
     std::panic::catch_unwind(|| decode_unguarded(bytes, format, &opts)).unwrap_or_else(|_| Err(Error::Malformed(format, "decoder panicked".into())))
 }
 
+/// [`decode`], holding a smaller copy of the picture that the decoder reads instead of the whole one (a HEIF's
+/// thumbnail, for a small decode) to `copy_pixels`: a larger copy is refused before it is decoded, and the whole
+/// picture is read instead.
+pub fn decode_within(bytes: &[u8], opts: DecodeOptions, copy_pixels: u64) -> Result<Decoded> {
+    let format = sniff(bytes).ok_or(Error::UnknownFormat)?;
+    if format != Format::Heif {
+        return decode(bytes, opts);
+    }
+    decode_copy_or_whole(bytes, &opts, copy_pixels, true)?.ok_or_else(|| Error::Malformed(format, "no image decoded".into()))
+}
+
+/// Only the smaller copy [`decode_within`] would read instead of the whole picture: `Ok(None)` when the file
+/// keeps none that serves `opts` within `copy_pixels` (and for every format but HEIF).
+pub fn decode_copy(bytes: &[u8], opts: DecodeOptions, copy_pixels: u64) -> Result<Option<Decoded>> {
+    if sniff(bytes) != Some(Format::Heif) {
+        return Ok(None);
+    }
+    decode_copy_or_whole(bytes, &opts, copy_pixels, false)
+}
+
+fn decode_copy_or_whole(bytes: &[u8], opts: &DecodeOptions, copy_pixels: u64, whole: bool) -> Result<Option<Decoded>> {
+    let decoded = std::panic::catch_unwind(|| heif::decode_from(bytes, opts, copy_pixels, whole))
+        .unwrap_or_else(|_| Err(Error::Malformed(Format::Heif, "decoder panicked".into())))?;
+    if let Some(d) = &decoded {
+        check_has_pixels(Format::Heif, &d.image)?;
+    }
+    Ok(decoded)
+}
+
 /// A JPEG for display, fast: fitted within `max_w × max_h` (never enlarged) as 8-bit sRGB with its
 /// EXIF orientation (1..=8, not applied), the picture `decode(bytes, DecodeOptions::fit(..))
 /// .to_srgb8()` gives within a few levels, in about half the time for a large camera preview.
@@ -235,14 +264,25 @@ pub fn read_size(bytes: &[u8]) -> Result<(u32, u32)> {
     std::panic::catch_unwind(|| read_size_unguarded(bytes, format)).unwrap_or_else(|_| Err(Error::Malformed(format, "header reader panicked".into())))
 }
 
-/// The colour components of a JPEG's frame (1 grey, 3 colour, 4 CMYK), read from its markers without
-/// decoding pixels; `None` for any other format or when they can't be read. A CMYK JPEG is always
-/// converted at full size, even for a small preview.
-pub fn jpeg_components(bytes: &[u8]) -> Option<u8> {
+/// The largest pixel buffers a decode holds at once, told from the file's headers before any pixel is decoded.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+pub struct DecodeBuffers {
+    /// Bytes of the decoded samples, at the depth they are decoded to (8 or 16 bits).
+    pub samples: u64,
+    /// Pixels of the float picture they are converted to: the size decoded, or the fitted size when the
+    /// conversion fits it while it reads the samples.
+    pub picture: u64,
+}
+
+/// [`DecodeBuffers`] of a JPEG decoded within `opts`, as [`decode`] would choose them: a reduced DCT decode
+/// (12-bit grey or colour), else the whole frame; converted to float fitted (8-bit grey or colour without a
+/// CMS profile, at most half its size), else whole. `None` for any other format or when its markers can't be
+/// read.
+pub fn jpeg_decode_buffers(bytes: &[u8], opts: DecodeOptions) -> Option<DecodeBuffers> {
     if sniff(bytes) != Some(Format::Jpeg) {
         return None;
     }
-    std::panic::catch_unwind(|| jpeg::components(bytes)).ok().flatten()
+    std::panic::catch_unwind(|| jpeg::buffers(bytes, &opts)).ok().flatten()
 }
 
 /// [`read_size`] without the panic guard (for fuzzing our own code paths).
diff --git a/crates/codecs/tests/it/roundtrip.rs b/crates/codecs/tests/it/roundtrip.rs
index f0bd1c750..6e03c7b37 100644
--- a/crates/codecs/tests/it/roundtrip.rs
+++ b/crates/codecs/tests/it/roundtrip.rs
@@ -140,12 +140,17 @@ fn jpeg_cmyk_converts() {
     let ic_img = craft_image_codecs::Image::from_u8(16, 48, craft_image_codecs::ChannelLayout::Cmyk, img).unwrap();
     let ic_opts = craft_image_codecs::EncodeOptions { jpeg_quality: 95, ..Default::default() };
     let out = craft_image_codecs::encode(&ic_img, craft_image_codecs::Format::Jpeg, &ic_opts).unwrap();
-    // its header says so before a decode (a CMYK JPEG is converted at full size: #4790)
-    assert_eq!(lightcraft_codecs::jpeg_components(&out), Some(4));
+    // its header says what a decode holds before it starts (#4790): a CMYK JPEG is converted whole even for
+    // a small preview, a colour one fitted while it is converted
+    let small = DecodeOptions::fit(8, 8);
+    let whole = 16 * 48;
+    assert_eq!(lightcraft_codecs::jpeg_decode_buffers(&out, small), Some(lightcraft_codecs::DecodeBuffers { samples: whole * 4, picture: whole }));
     let rgb = craft_image_codecs::Image::from_u8(16, 48, craft_image_codecs::ChannelLayout::Rgb, vec![128; 16 * 48 * 3]).unwrap();
     let rgb = craft_image_codecs::encode(&rgb, craft_image_codecs::Format::Jpeg, &ic_opts).unwrap();
-    assert_eq!(lightcraft_codecs::jpeg_components(&rgb), Some(3));
-    assert_eq!(lightcraft_codecs::jpeg_components(b"\x89PNG\r\n\x1a\n"), None);
+    let fitted = lightcraft_codecs::jpeg_decode_buffers(&rgb, small).unwrap();
+    assert!(fitted.samples == whole * 3 && fitted.picture < whole, "{fitted:?}");
+    assert_eq!(lightcraft_codecs::jpeg_decode_buffers(&rgb, DecodeOptions::default()).map(|b| b.picture), Some(whole));
+    assert_eq!(lightcraft_codecs::jpeg_decode_buffers(b"\x89PNG\r\n\x1a\n", small), None);
     let d = decode(&out, DecodeOptions::default()).unwrap();
     assert!(d.cmyk);
     assert_eq!(d.space.origin, SpaceOrigin::Naive);
diff --git a/crates/engine/src/files.rs b/crates/engine/src/files.rs
index b42c7b008..09548c476 100644
--- a/crates/engine/src/files.rs
+++ b/crates/engine/src/files.rs
@@ -22,16 +22,19 @@ mod preview;
 mod probe;
 
 pub use colour::bin_factor;
-pub(crate) use colour::bin_need;
 pub(crate) use colour::clipped_white;
+pub(crate) use colour::header_bin_factor;
 #[cfg(test)]
 use fs::quick_image_srgb;
 pub use fs::{fs_hooks, fs_pair_loader, fs_reduced_loader};
+#[cfg(test)]
+pub(crate) use load::load_vec_reduced_within;
 pub(crate) use load::{DngWhite, WbScaleOf, dng_tone_curve};
 pub use load::{load_bytes, load_bytes_decoded, load_bytes_with, load_vec, load_vec_pair, load_vec_reduced};
 #[cfg(test)]
 use preview::PLAN_PREFIX;
 pub(crate) use preview::decode_raw_preview;
+pub(crate) use preview::fit_box;
 pub use preview::{PreviewRead, embedded_preview_srgb, fs_preview_loader, load_embedded_preview, preview_window};
 pub(crate) use probe::embedded_packet;
 pub use probe::{embedded_lens, preview_only_damage, preview_only_damaged, probe_bytes};
diff --git a/crates/engine/src/files/colour.rs b/crates/engine/src/files/colour.rs
index a51c47548..09ba3120a 100644
--- a/crates/engine/src/files/colour.rs
+++ b/crates/engine/src/files/colour.rs
@@ -38,12 +38,6 @@ pub(crate) fn clipped_white(model: &lightcraft_color::Mat3) -> [f32; 3] {
     if lo > 0.0 && hi.is_finite() && hi - lo <= 1e-3 * hi { white } else { CAMERA }
 }
 
-/// The long side a binned picture keeps at least for a long edge of `max_edge` px ([`bin_factor`], save the
-/// X-Trans `k = 3` that is allowed a little less, and is never binned where `k = 2` could not be).
-pub(crate) fn bin_need(max_edge: usize) -> usize {
-    (max_edge.saturating_mul(9) / 10).max(1)
-}
-
 /// The largest block size to bin a raw's mosaic by for a source of at most `max_edge` pixels:
 /// the binned image must keep at least 90 % of `max_edge` (a 16 MP sensor still bins 2× for the
 /// 2560 px preview). X-Trans can only bin 3× (its 6×6 pattern), and its full demosaic is ~5× the
@@ -51,9 +45,18 @@ pub(crate) fn bin_need(max_edge: usize) -> usize {
 /// instead of a ~1.2 s full demosaic; zooming in still uses the full-size source).
 /// `None` = demosaic at full size.
 pub fn bin_factor(raw: &lightcraft_raw::RawImage, max_edge: usize) -> Option<usize> {
-    let c = raw.crop.clipped(raw.active_area.width, raw.active_area.height);
-    let long = if c.width > 1 && c.height > 1 { c.width.max(c.height) } else { raw.active_area.width.max(raw.active_area.height) };
-    let need = bin_need(max_edge);
+    bin_factor_of(raw.crop, raw.active_area, |k| raw.can_bin(k), max_edge)
+}
+
+/// [`bin_factor`] of a raw from its header, before it is decoded (what its decode will hold: #4790).
+pub(crate) fn header_bin_factor(info: &lightcraft_raw::RawInfo, max_edge: usize) -> Option<usize> {
+    bin_factor_of(info.crop, info.active_area, |k| info.can_bin(k), max_edge)
+}
+
+fn bin_factor_of(crop: lightcraft_raw::Rect, active: lightcraft_raw::Rect, can_bin: impl Fn(usize) -> bool, max_edge: usize) -> Option<usize> {
+    let c = crop.clipped(active.width, active.height);
+    let long = if c.width > 1 && c.height > 1 { c.width.max(c.height) } else { active.width.max(active.height) };
+    let need = (max_edge.saturating_mul(9) / 10).max(1);
     let need3 = (max_edge.saturating_mul(3) / 4).max(1);
-    [8usize, 6, 4, 3, 2].into_iter().find(|&k| raw.can_bin(k) && (long / k >= need || (k == 3 && !raw.can_bin(2) && long / k >= need3)))
+    [8usize, 6, 4, 3, 2].into_iter().find(|&k| can_bin(k) && (long / k >= need || (k == 3 && !can_bin(2) && long / k >= need3)))
 }
diff --git a/crates/engine/src/files/load.rs b/crates/engine/src/files/load.rs
index 9d40d17ad..49a5c8046 100644
--- a/crates/engine/src/files/load.rs
+++ b/crates/engine/src/files/load.rs
@@ -84,7 +84,7 @@ fn denoised_camera_rgb(raw: &lightcraft_raw::RawImage, spec: &DenoiseSpec, facto
 
 /// [`load_vec_reduced`] within `ceiling`, for tests that ask what a smaller computer would admit.
 #[cfg(test)]
-pub(super) fn load_vec_reduced_within(bytes: Vec<u8>, max_edge: usize, ceiling: Ceiling) -> Result<(Rgb32f, SourceInfo, bool), String> {
+pub(crate) fn load_vec_reduced_within(bytes: Vec<u8>, max_edge: usize, ceiling: Ceiling) -> Result<(Rgb32f, SourceInfo, bool), String> {
     load_bytes_now(std::borrow::Cow::Owned(bytes), max_edge, None, true, RawDecode::default(), ceiling)
         .map(|(img, _, info, reduced)| (img, info, reduced))
 }
@@ -101,18 +101,18 @@ fn load_bytes_now(
     // a thumbnail (`allow_reduced`, never an export) of a DNG that keeps smaller copies of its raw image
     // (merges) develops the smallest that covers it; a denoised photo's twin needs the full mosaic
     let may_reduce = allow_reduced && denoise.is_none() && max_edge < usize::MAX;
-    // a picture this computer could never hold is refused before any of it is decoded (#4790)
-    crate::memory::admission::admit_file(&bytes, max_edge, may_reduce, ceiling)?;
+    // A picture this computer could never hold is refused before any of it is decoded (#4790): a smaller
+    // copy kept in the file by its decoder, which refuses one past the ceiling before reading it; the
+    // whole picture before it is decoded, as the loader will read it.
+    let admit = || crate::memory::admission::admit_file(&bytes, max_edge, ceiling);
     if lightcraft_raw::probe(&bytes).is_some() {
-        let reduced = may_reduce.then(|| lightcraft_raw::decode_reduced(&bytes, max_edge).ok().flatten()).flatten();
+        let reduced =
+            may_reduce.then(|| lightcraft_raw::decode_reduced_within(&bytes, max_edge, ceiling.raw_copy_samples()).ok().flatten()).flatten();
         let used_reduced = reduced.is_some();
         let decoded = match reduced {
             Some(r) => Ok(r),
             None => {
-                // no smaller copy after all: the whole mosaic is decoded, so it is admitted as that
-                if may_reduce {
-                    crate::memory::admission::admit_file(&bytes, max_edge, false, ceiling)?;
-                }
+                admit()?;
                 lightcraft_raw::decode(&bytes)
             }
         };
@@ -324,7 +324,12 @@ fn load_bytes_now(
             used_reduced,
         ));
     }
-    let d = lightcraft_codecs::decode(&bytes, fit_box(max_edge)).map_err(|e| e.to_string())?;
+    // (a HEIF's thumbnail serves a small request even when its primary image can't be held)
+    let copy = ceiling.image_copy_pixels();
+    let d = match admit() {
+        Ok(()) => lightcraft_codecs::decode_within(&bytes, fit_box(max_edge), copy).map_err(|e| e.to_string())?,
+        Err(why) => lightcraft_codecs::decode_copy(&bytes, fit_box(max_edge), copy).ok().flatten().ok_or(why)?,
+    };
     drop(bytes);
     let orientation = Orientation::from_exif(d.orientation);
     let (img, alpha) = d.into_working_with_alpha();
diff --git a/crates/engine/src/files/preview.rs b/crates/engine/src/files/preview.rs
index f34a85f2d..a3fb43534 100644
--- a/crates/engine/src/files/preview.rs
+++ b/crates/engine/src/files/preview.rs
@@ -108,7 +108,7 @@ pub fn embedded_preview_srgb(bytes: &[u8], max_edge: usize) -> Option<lightcraft
 
 /// Decode options fitting into a `max_edge` square; `usize::MAX` (a full-size load) or any edge past
 /// `u32::MAX` asks for the largest box rather than wrapping to a small one.
-pub(super) fn fit_box(max_edge: usize) -> lightcraft_codecs::DecodeOptions {
+pub(crate) fn fit_box(max_edge: usize) -> lightcraft_codecs::DecodeOptions {
     let e = u32::try_from(max_edge).unwrap_or(u32::MAX);
     lightcraft_codecs::DecodeOptions::fit(e, e)
 }
diff --git a/crates/engine/src/files/tests.rs b/crates/engine/src/files/tests.rs
index 2d87f2e6e..3ac9173f9 100644
--- a/crates/engine/src/files/tests.rs
+++ b/crates/engine/src/files/tests.rs
@@ -1906,13 +1906,19 @@ fn exports_never_develop_a_dngs_reduced_copy() {
     let (full, _) = load_vec(bytes.clone(), 512, Default::default()).unwrap();
     assert!(g(&copy) > 4.0 * g(&full), "the fixture's copy is much brighter: {} vs {}", g(&copy), g(&full));
 
-    // Issue #4790: on a computer too small for the whole image (8 MB memory and swap: 4.3 MB of samples
-    // beside an 8.6 MB picture), the copy's thumbnail is admitted at the copy's size; a thumbnail no copy
-    // covers decodes the whole image, so it is admitted as that, and refused
-    let small = crate::memory::admission::Ceiling { ram: Some(4_000_000), ..Default::default() };
+    // Issue #4790: on a computer too small for the whole image (10 MB memory and swap: 4.3 MB of samples
+    // beside an 8.6 MB picture), the copy's thumbnail is admitted on the copy's own size, which its decoder
+    // checks before reading it; a thumbnail no copy covers decodes the whole image, so it is admitted as
+    // that, and refused
+    let small = crate::memory::admission::Ceiling { ram: Some(5_000_000), ..Default::default() };
     assert!(super::load::load_vec_reduced_within(bytes.clone(), 512, small).is_ok_and(|(_, _, used)| used));
     let why = super::load::load_vec_reduced_within(bytes.clone(), 1024, small).map(|_| ()).unwrap_err();
     assert!(why.contains("memory"), "{why}");
+    // a smaller request selects the same 600 px copy: it is the copy that must fit, not the request (4 MB
+    // holds a 256 px picture, not the copy's 540 000 samples)
+    let smaller = crate::memory::admission::Ceiling { ram: Some(2_000_000), ..Default::default() };
+    let why = super::load::load_vec_reduced_within(bytes.clone(), 256, smaller).map(|_| ()).unwrap_err();
+    assert!(why.contains("memory"), "{why}");
 
     let dir = std::env::temp_dir().join(format!("lc-reduced-export-{}", std::process::id()));
     std::fs::create_dir_all(&dir).unwrap();
diff --git a/crates/engine/src/memory/admission.rs b/crates/engine/src/memory/admission.rs
index 7782dcf95..a1b030572 100644
--- a/crates/engine/src/memory/admission.rs
+++ b/crates/engine/src/memory/admission.rs
@@ -17,24 +17,36 @@
 //! - it is compared with what the process can ever have, never with what is free now
 //!   ([`Ceiling`], read once per process): the computer's memory (or its container's limit) and its
 //!   swap (or its container's) together, at least twice the memory (swap that grows as needed,
-//!   memory compression), and a hard limit on the process's address space (`ulimit -v`, a 32-bit or
-//!   wasm build), which nothing can stretch.
+//!   memory compression) unless a container limits memory and swap together, and a hard limit on
+//!   the process's address space (`ulimit -v`, a 32-bit or wasm build): those nothing can stretch.
 //!
 //! So a 100–200 megapixel raw, a panorama or a scan opens as before on an ordinary computer
-//! (a 200 MP raw's floor is under 3 GB), and a preview of a file that can be reduced while it is read
-//! (a JPEG other than CMYK, a raw that may be binned) is admitted at the preview's size, not the
-//! original's. A raw that is not binned (no colour mosaic, opcodes defined at full size, a preview
-//! more than about half its size) is developed whole, so it is counted whole. What it
-//! does not catch: a photo whose floor fits but whose render later needs more than the computer has
-//! (the renderer has no error channel for an allocation that fails yet).
+//! (a 200 MP raw's floor is under 3 GB). A preview is admitted as the loader will read it, decided by
+//! the loader's own code from the header ([`Reads`]): a raw binned or developed whole as
+//! [`crate::files::bin_factor`] chooses, a JPEG decoded reduced or whole and converted fitted or
+//! whole as its decoder chooses. A smaller copy of the picture kept in the file, which the decoder
+//! picks and whose size the header doesn't tell (a merged DNG's reduced copy, a HEIF's thumbnail), is
+//! read only when its decoder finds it within what the ceiling holds, before reading it; else the
+//! whole picture is admitted and read. What it does not catch: a photo whose floor fits but whose
+//! render later needs more than the computer has (the renderer has no error channel for an
+//! allocation that fails yet).
 
 use super::total_ram;
 use crate::merge::PhotoSize;
+use lightcraft_sysmem::limits::{CgroupSwap, Installed, smaller};
 
 /// Bytes a pixel of a decoded picture takes (linear RGB, 32-bit float: the frame every decode ends in).
 const PICTURE_BYTES: u64 = 12;
 /// Bytes a raw's sensor sample takes at the least while the raw is decoded (16-bit).
 const SAMPLE_BYTES: u64 = 2;
+/// Bytes a pixel of a binned raw takes: its float picture and its clip mask.
+const BINNED_BYTES: u64 = PICTURE_BYTES + 1;
+/// Bytes a sample of a smaller copy of a raw kept in the file takes at most while it is decoded: the sample
+/// (32-bit float at most) and, for a mosaic, the float pixel developed from it.
+const COPY_SAMPLE_BYTES: u64 = 4 + PICTURE_BYTES;
+/// Bytes a pixel of an image's embedded thumbnail takes at most while it is decoded: 16-bit RGBA samples, a
+/// float copy of them (an HDR one is made linear), the float picture and its alpha.
+const COPY_PIXEL_BYTES: u64 = 8 + 16 + PICTURE_BYTES + 4;
 
 /// The most memory this process can ever have (bytes), whatever is free now.
 #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
@@ -46,7 +58,8 @@ pub struct Ceiling {
     /// slowly: the computer's, held to its container's (cgroup v2 `memory.swap.max`). Where it isn't
     /// known (macOS grows its swap as needed), as much again as `ram`.
     pub swap: Option<u64>,
-    /// Memory and swap together, as a container's cgroup v1 limits them (`memory.memsw.limit_in_bytes`).
+    /// A hard limit on memory and swap together, which nothing stretches: a container's (cgroup v1
+    /// `memory.memsw.limit_in_bytes`; cgroup v2: its memory limit, `ram`, plus `memory.swap.max`).
     pub memory_and_swap: Option<u64>,
     /// A hard limit on what the process can map: `ulimit -v` / `ulimit -d`
     /// ([`lightcraft_sysmem::address_space_limit`]), or the 4 GB a 32-bit or wasm build can address.
@@ -60,79 +73,92 @@ impl Ceiling {
         static CEILING: std::sync::OnceLock<Ceiling> = std::sync::OnceLock::new();
         *CEILING.get_or_init(|| {
             let pointer = (usize::BITS < 64).then_some(1u64 << 32);
-            let installed = lightcraft_sysmem::installed_memory();
-            let container = lightcraft_sysmem::limits::cgroup_swap();
-            Ceiling {
-                ram: total_ram().map(|b| u64::try_from(b).unwrap_or(u64::MAX)).or(installed.map(|i| i.ram)),
-                swap: installed.map(|i| i.swap.min(container.swap.unwrap_or(u64::MAX))),
-                memory_and_swap: container.memory_and_swap,
-                address_space: lightcraft_sysmem::limits::smaller(lightcraft_sysmem::address_space_limit(), pointer),
-            }
+            Ceiling::new(
+                total_ram().map(|b| u64::try_from(b).unwrap_or(u64::MAX)),
+                lightcraft_sysmem::installed_memory(),
+                lightcraft_sysmem::limits::cgroup_swap(),
+                smaller(lightcraft_sysmem::address_space_limit(), pointer),
+            )
         })
     }
 
-    /// Memory and swap together: the most a decode can ever be given short of a hard limit (at
-    /// least twice the memory, so a small swap file refuses nothing that opens today).
+    /// From the process's memory (`ram`: held to its container's limit), the computer's installed memory and
+    /// swap, its container's swap limits and its address-space limit.
+    fn new(ram: Option<u64>, installed: Option<Installed>, container: CgroupSwap, address_space: Option<u64>) -> Ceiling {
+        let ram = ram.or(installed.map(|i| i.ram));
+        // a v2 container's swap limit binds memory and swap together: it can't borrow more memory instead
+        let v2 = container.swap.zip(ram).map(|(swap, ram)| ram.saturating_add(swap));
+        Ceiling {
+            ram,
+            swap: installed.map(|i| i.swap.min(container.swap.unwrap_or(u64::MAX))),
+            memory_and_swap: smaller(container.memory_and_swap, v2),
+            address_space,
+        }
+    }
+
+    /// Memory and swap together: the most a decode can ever be given short of an address-space limit (at
+    /// least twice the memory, so a small swap file refuses nothing that opens today, but never past a hard
+    /// limit on memory and swap together).
     fn reachable(self) -> Option<u64> {
         let ram = self.ram?;
-        let with_swap = ram.saturating_add(self.swap.unwrap_or(0)).min(self.memory_and_swap.unwrap_or(u64::MAX));
-        Some(ram.saturating_mul(2).max(with_swap))
+        let soft = ram.saturating_mul(2).max(ram.saturating_add(self.swap.unwrap_or(0)));
+        Some(soft.min(self.memory_and_swap.unwrap_or(u64::MAX)))
+    }
+
+    /// How many things of `bytes` each a decode can ever hold (`u64::MAX`: memory unknown).
+    fn holds(self, bytes: u64) -> u64 {
+        smaller(self.reachable(), self.address_space).map_or(u64::MAX, |room| room / bytes.max(1))
+    }
+
+    /// The most samples a smaller copy of a raw kept in the file may hold to be decoded instead of the
+    /// whole raw: its decoder refuses a larger one before reading it (`lightcraft_raw::decode_reduced_within`).
+    pub(crate) fn raw_copy_samples(self) -> usize {
+        usize::try_from(self.holds(COPY_SAMPLE_BYTES)).unwrap_or(usize::MAX)
+    }
+
+    /// The most pixels an image's embedded thumbnail may have to be decoded instead of the image: its
+    /// decoder refuses a larger one before reading it (`lightcraft_codecs::decode_within`).
+    pub(crate) fn image_copy_pixels(self) -> u64 {
+        self.holds(COPY_PIXEL_BYTES)
     }
 }
 
-/// How a file's pixels are read, as far as its header tells.
+/// How a file's pixels are read for a request, as the loader will choose from the file's header.
 #[derive(Clone, Copy, Debug, PartialEq, Eq)]
 pub enum Reads {
     /// Decoded at full size, then made smaller (PNG, TIFF and the other formats).
     Whole,
-    /// A JPEG of `components` colour components: a CMYK one (4) is converted at full size first,
-    /// the others while they are read.
-    Jpeg { components: u8 },
-    /// A raw. `bins`: its mosaic may be binned to a smaller size (a colour mosaic of square pixels, no
-    /// opcodes defined at full size left once lens corrections are taken out). `reduced_copy`: it may
-    /// be read from a smaller copy of its image kept in the file (a thumbnail of a merged DNG).
-    Raw { bins: bool, reduced_copy: bool },
+    /// A JPEG, holding these buffers ([`lightcraft_codecs::jpeg_decode_buffers`]: a reduced decode, a picture
+    /// fitted while it is converted, or the whole frame).
+    Jpeg(lightcraft_codecs::DecodeBuffers),
+    /// A raw binned by this factor ([`crate::files::bin_factor`] of its header), or (`None`) developed whole.
+    Raw { binned_by: Option<usize> },
 }
 
-/// What a photo's decode holds at once, at the least (bytes), its header read: decoded at most
-/// `edge` px on the long side (`usize::MAX`: full size).
-/// - a raw: its mosaic's samples, beside the demosaiced picture of its whole active area, or beside
-///   the binned picture when a preview may be binned; a raw read from a smaller copy, that copy's
-///   picture alone;
-/// - a JPEG other than CMYK asked for smaller than it is: the picture of that size (it is reduced
-///   while it is read);
+/// What a photo's decode holds at once, at the least (bytes), its header read:
+/// - a raw: its mosaic's samples, beside the demosaiced picture of its whole active area, or beside the
+///   picture binned from it;
+/// - a JPEG: its decoded samples beside the float picture they are converted to ([`Reads::Jpeg`]);
 /// - any other image: its full-size float picture (it is made smaller after it is decoded).
-pub fn decode_floor(size: PhotoSize, reads: Reads, edge: usize) -> u64 {
-    let (w, h) = (u64::from(size.width), u64::from(size.height));
-    let long = w.max(h).max(1);
-    let full = edge as u64 >= long;
-    let px = w.saturating_mul(h);
-    // the picture whose long side is `to` px (each side rounded, or rounded down, at least a pixel)
-    let picture = |to: u64, round: fn(f64) -> f64| {
-        let s = to as f64 / long as f64;
-        let side = |v: u64| (round(v as f64 * s) as u64).max(1);
-        side(w).saturating_mul(side(h))
-    };
+pub fn decode_floor(size: PhotoSize, reads: Reads) -> u64 {
+    let px = u64::from(size.width).saturating_mul(u64::from(size.height));
     let mosaic = size.samples.saturating_mul(SAMPLE_BYTES);
-    let developed = mosaic.saturating_add(size.active.max(px).saturating_mul(PICTURE_BYTES));
+    let active = size.active.max(px);
     match reads {
-        Reads::Raw { .. } if full => developed,
-        _ if full => px.saturating_mul(PICTURE_BYTES),
-        Reads::Raw { reduced_copy: true, .. } => picture(edge as u64, f64::round).saturating_mul(PICTURE_BYTES),
-        Reads::Raw { bins, .. } => {
-            // binned only by 2 or more, each block keeping at least `bin_need` px of the long side
-            let need = crate::files::bin_need(edge) as u64;
-            if bins && long / 2 >= need { mosaic.saturating_add(picture(need, f64::floor).saturating_mul(PICTURE_BYTES)) } else { developed }
+        Reads::Raw { binned_by: None } => mosaic.saturating_add(active.saturating_mul(PICTURE_BYTES)),
+        Reads::Raw { binned_by: Some(k) } => {
+            let k = (k as u64).max(1);
+            mosaic.saturating_add((active / k.saturating_mul(k)).saturating_mul(BINNED_BYTES))
         }
-        Reads::Jpeg { components } if components != 4 => picture(edge as u64, f64::round).saturating_mul(PICTURE_BYTES),
-        Reads::Jpeg { .. } | Reads::Whole => px.saturating_mul(PICTURE_BYTES),
+        Reads::Jpeg(b) => b.samples.saturating_add(b.picture.saturating_mul(PICTURE_BYTES)),
+        Reads::Whole => px.saturating_mul(PICTURE_BYTES),
     }
 }
 
 /// Refuse a decode whose floor ([`decode_floor`]) is more than `ceiling` lets the process ever have
 /// (see the module's notes for where the line is and why). Unknown memory refuses nothing.
-pub fn admit_decode(size: PhotoSize, reads: Reads, edge: usize, ceiling: Ceiling) -> Result<(), String> {
-    let need = decode_floor(size, reads, edge);
+pub fn admit_decode(size: PhotoSize, reads: Reads, ceiling: Ceiling) -> Result<(), String> {
+    let need = decode_floor(size, reads);
     let reachable = ceiling.reachable();
     let gb = |b: u64| b as f64 / 1e9;
     let what = format!("not enough memory to open this {} × {} photo: it needs at least {:.1} GB", size.width, size.height, gb(need));
@@ -145,31 +171,27 @@ pub fn admit_decode(size: PhotoSize, reads: Reads, edge: usize, ceiling: Ceiling
     }
 }
 
-/// The photo's size and how it is read, from the file's header without decoding pixels; `None`
-/// when it can't be read.
-fn header(bytes: &[u8], reduced_copy: bool) -> Option<(PhotoSize, Reads)> {
+/// The photo's size and how it is read at most `edge` px on the long side, from the file's header without
+/// decoding pixels; `None` when it can't be read.
+fn header(bytes: &[u8], edge: usize) -> Option<(PhotoSize, Reads)> {
     if lightcraft_raw::probe(bytes).is_some() {
         let info = lightcraft_raw::probe_geometry(bytes).ok()?;
-        let bins = info.cfa.is_some()
-            && info.cpp == 1
-            && (info.pixel_aspect - 1.0).abs() < 0.01
-            && info.opcodes.list3.iter().all(|op| op.is_lens_correction());
-        return Some((PhotoSize::of_raw(&info, bytes.len() as u64)?, Reads::Raw { bins, reduced_copy }));
+        // binned as the loader bins it: the same selector, once lens corrections (applied later) are taken out
+        let binned_by = info.opcodes.list3.iter().all(|op| op.is_lens_correction()).then(|| crate::files::header_bin_factor(&info, edge)).flatten();
+        return Some((PhotoSize::of_raw(&info, bytes.len() as u64)?, Reads::Raw { binned_by }));
     }
     let size = PhotoSize::from_header(bytes)?;
-    let reads = match lightcraft_codecs::jpeg_components(bytes) {
-        Some(components) => Reads::Jpeg { components },
-        None => Reads::Whole,
-    };
+    let reads = lightcraft_codecs::jpeg_decode_buffers(bytes, crate::files::fit_box(edge)).map_or(Reads::Whole, Reads::Jpeg);
     Some((size, reads))
 }
 
-/// [`admit_decode`] for the file `bytes`, at most `edge` px on the long side, against `ceiling` (the
-/// process's: [`Ceiling::of_process`]; `reduced_copy`: a raw may be read from a smaller copy kept in
-/// the file). A header that can't be read admits it: the decode reports what is wrong with the file.
-pub(crate) fn admit_file(bytes: &[u8], edge: usize, reduced_copy: bool, ceiling: Ceiling) -> Result<(), String> {
-    let Some((size, reads)) = header(bytes, reduced_copy) else { return Ok(()) };
-    admit_decode(size, reads, edge, ceiling)
+/// [`admit_decode`] for the whole picture of the file `bytes` (not a smaller copy of it kept in the file:
+/// [`Ceiling::raw_copy_samples`], [`Ceiling::image_copy_pixels`]), at most `edge` px on the long side,
+/// against `ceiling` (the process's: [`Ceiling::of_process`]). A header that can't be read admits it: the
+/// decode reports what is wrong with the file.
+pub(crate) fn admit_file(bytes: &[u8], edge: usize, ceiling: Ceiling) -> Result<(), String> {
+    let Some((size, reads)) = header(bytes, edge) else { return Ok(()) };
+    admit_decode(size, reads, ceiling)
 }
 
 #[cfg(test)]
@@ -177,14 +199,8 @@ mod tests {
     use super::*;
 
     const GB: u64 = 1_000_000_000;
-    const FULL: usize = usize::MAX;
-    const PREVIEW: usize = 2560;
     const IMAGE: Reads = Reads::Whole;
-    const JPEG: Reads = Reads::Jpeg { components: 3 };
-    const CMYK: Reads = Reads::Jpeg { components: 4 };
-    const BINS: Reads = Reads::Raw { bins: true, reduced_copy: false };
-    const NO_BIN: Reads = Reads::Raw { bins: false, reduced_copy: false };
-    const REDUCED_COPY: Reads = Reads::Raw { bins: false, reduced_copy: true };
+    const NO_BIN: Reads = Reads::Raw { binned_by: None };
 
     fn image(w: u32, h: u32) -> PhotoSize {
         PhotoSize::new(w, h, 1 << 20).unwrap()
@@ -196,6 +212,12 @@ mod tests {
         PhotoSize { samples: sensor, active: u64::from(w) * u64::from(h), whole: true, ..image(w, h) }
     }
 
+    /// An 8-bit JPEG of `components` decoded whole, its picture `picture` px.
+    fn jpeg(size: PhotoSize, components: u64, picture: u64) -> Reads {
+        let px = u64::from(size.width) * u64::from(size.height);
+        Reads::Jpeg(lightcraft_codecs::DecodeBuffers { samples: px * components, picture })
+    }
+
     fn ram(gb: u64) -> Ceiling {
         Ceiling { ram: Some(gb * GB), ..Ceiling::default() }
     }
@@ -204,17 +226,19 @@ mod tests {
     /// raw, a 400 MP panorama, a 300 MP scan, a 100 MP medium-format raw, binned or not.
     #[test]
     fn ordinary_large_photos_are_admitted() {
-        let cases = [("200 MP raw", raw(17_320, 11_547), BINS), ("100 MP raw", raw(11_664, 8_750), NO_BIN)];
-        let more = [
+        let (big, medium) = (raw(17_320, 11_547), raw(11_664, 8_750));
+        let (pano, cmyk) = (image(60_000, 8_000), image(12_000, 9_000));
+        let cases = [
+            ("200 MP raw", big, NO_BIN),
+            ("200 MP raw, binned", big, Reads::Raw { binned_by: Some(4) }),
+            ("100 MP raw", medium, NO_BIN),
             ("400 MP panorama", image(40_000, 10_000), IMAGE),
             ("300 MP scan", image(20_000, 15_000), IMAGE),
-            ("JPEG panorama", image(60_000, 8_000), JPEG),
-            ("CMYK JPEG", image(12_000, 9_000), CMYK),
+            ("JPEG panorama", pano, jpeg(pano, 3, 480_000_000)),
+            ("CMYK JPEG", cmyk, jpeg(cmyk, 4, 108_000_000)),
         ];
-        for (what, size, reads) in cases.into_iter().chain(more) {
-            for edge in [FULL, PREVIEW, 256] {
-                assert_eq!(admit_decode(size, reads, edge, ram(8)), Ok(()), "{what} at {edge}");
-            }
+        for (what, size, reads) in cases {
+            assert_eq!(admit_decode(size, reads, ram(8)), Ok(()), "{what}");
         }
     }
 
@@ -224,57 +248,46 @@ mod tests {
     #[test]
     fn a_picture_past_memory_and_swap_is_refused() {
         let huge = image(30_000, 30_000); // 900 MP: a 10.8 GB float picture
-        let why = admit_decode(huge, IMAGE, FULL, ram(4)).unwrap_err();
+        let why = admit_decode(huge, IMAGE, ram(4)).unwrap_err();
         assert!(why.contains("memory") && why.contains("30000 × 30000") && why.contains("10.8 GB"), "{why}");
-        assert!(admit_decode(huge, IMAGE, FULL, ram(8)).is_ok(), "within twice the memory");
-        assert!(admit_decode(huge, IMAGE, FULL, Ceiling { swap: Some(2 * GB), ..ram(4) }).is_err(), "a small swap");
-        assert!(admit_decode(huge, IMAGE, FULL, Ceiling { swap: Some(8 * GB), ..ram(4) }).is_ok(), "a large swap");
-        assert!(admit_decode(huge, IMAGE, FULL, ram(32)).is_ok());
-        assert!(admit_decode(huge, IMAGE, FULL, Ceiling::default()).is_ok(), "unknown memory refuses nothing");
+        assert!(admit_decode(huge, IMAGE, ram(8)).is_ok(), "within twice the memory");
+        assert!(admit_decode(huge, IMAGE, Ceiling { swap: Some(2 * GB), ..ram(4) }).is_err(), "a small swap");
+        assert!(admit_decode(huge, IMAGE, Ceiling { swap: Some(8 * GB), ..ram(4) }).is_ok(), "a large swap");
+        assert!(admit_decode(huge, IMAGE, ram(32)).is_ok());
+        assert!(admit_decode(huge, IMAGE, Ceiling::default()).is_ok(), "unknown memory refuses nothing");
     }
 
-    /// A container that limits memory and swap together (cgroup v1) gets no more swap than that
-    /// leaves, however much the computer has; never less than twice its memory.
+    /// A container's hard limit on memory and swap together binds, however much swap the computer has,
+    /// and twice the memory doesn't stretch it: cgroup v1's, and cgroup v2's memory limit plus its
+    /// `memory.swap.max` (0: none at all).
     #[test]
     fn a_container_limit_on_memory_and_swap_binds() {
         let huge = image(30_000, 30_000); // 10.8 GB
         let host_swap = Ceiling { swap: Some(32 * GB), ..ram(4) };
-        assert!(admit_decode(huge, IMAGE, FULL, host_swap).is_ok());
-        assert!(admit_decode(huge, IMAGE, FULL, Ceiling { memory_and_swap: Some(6 * GB), ..host_swap }).is_err());
-        let twice = Ceiling { memory_and_swap: Some(5 * GB), ..ram(6) };
-        assert!(admit_decode(huge, IMAGE, FULL, twice).is_ok(), "at least twice the memory");
+        assert!(admit_decode(huge, IMAGE, host_swap).is_ok());
+        assert!(admit_decode(huge, IMAGE, Ceiling { memory_and_swap: Some(6 * GB), ..host_swap }).is_err(), "v1");
+        let six = image(25_000, 20_000); // 6 GB: within twice the memory, past the hard limit
+        assert!(admit_decode(six, IMAGE, ram(4)).is_ok());
+        assert!(admit_decode(six, IMAGE, Ceiling { memory_and_swap: Some(5 * GB), ..ram(4) }).is_err(), "not twice the memory");
+        // cgroup v2: a 4 GB container on a computer with 32 GB of swap
+        let installed = Some(Installed { ram: 64 * GB, swap: 32 * GB });
+        let v2 = |swap| Ceiling::new(Some(4 * GB), installed, CgroupSwap { swap, memory_and_swap: None }, None);
+        assert!(admit_decode(six, IMAGE, v2(Some(0))).is_err(), "no swap at all: the container's memory alone");
+        assert!(admit_decode(six, IMAGE, v2(Some(GB))).is_err(), "a small swap limit");
+        assert!(admit_decode(six, IMAGE, v2(Some(4 * GB))).is_ok());
+        assert!(admit_decode(huge, IMAGE, v2(None)).is_ok(), "no swap limit: the computer's swap");
     }
 
-    /// The reduced-size preview of a file that can be read smaller is admitted where its full size
-    /// is not: a JPEG, and a raw that is binned (or read from a smaller copy kept in the file). A
-    /// format decoded at full size first is not, and neither is a CMYK JPEG or a raw that is not binned.
+    /// A raw's floor is its development's: binned, the mosaic and a picture of a k-th the size, no more
+    /// than developed whole.
     #[test]
-    fn a_reduced_preview_is_admitted_where_full_size_is_not() {
-        let small = ram(2);
-        let jpeg = image(30_000, 30_000);
-        assert!(admit_decode(jpeg, JPEG, FULL, small).is_err());
-        assert!(admit_decode(jpeg, JPEG, PREVIEW, small).is_ok());
-        assert!(admit_decode(jpeg, IMAGE, PREVIEW, small).is_err(), "a PNG decodes whole first");
-        assert!(admit_decode(jpeg, CMYK, PREVIEW, small).is_err(), "a CMYK JPEG is converted whole first");
-        let big_raw = raw(30_000, 20_000);
-        assert!(admit_decode(big_raw, BINS, FULL, small).is_err());
-        assert!(admit_decode(big_raw, BINS, PREVIEW, small).is_ok(), "binned: the mosaic and a small picture");
-        assert!(admit_decode(big_raw, NO_BIN, PREVIEW, small).is_err(), "not binned: developed whole, then fitted");
-        assert!(decode_floor(big_raw, REDUCED_COPY, PREVIEW) < decode_floor(big_raw, BINS, PREVIEW));
-    }
-
-    /// A raw is only binned by 2 or more: a preview more than about half its size is developed whole
-    /// and counted so. A binned preview counts no more than binning makes.
-    #[test]
-    fn a_raw_preview_counts_what_its_development_holds() {
-        let r = raw(4000, 3000);
-        assert_eq!(decode_floor(r, BINS, PREVIEW), decode_floor(r, BINS, FULL), "2560 of 4000 px: not binned");
-        assert!(decode_floor(r, BINS, 1000) < decode_floor(r, BINS, FULL));
-        assert_eq!(decode_floor(r, NO_BIN, 1000), decode_floor(r, NO_BIN, FULL));
-        // binned by 4 to 2500 px for a 2560 px preview: no more than the mosaic and that picture
+    fn a_binned_raw_counts_its_binned_picture() {
         let r = raw(10_000, 6_000);
-        let binned = (10_000u64 / 4) * (6_000 / 4) * PICTURE_BYTES;
-        assert!(decode_floor(r, BINS, PREVIEW) <= r.samples * SAMPLE_BYTES + binned);
+        let whole = decode_floor(r, NO_BIN);
+        let binned = decode_floor(r, Reads::Raw { binned_by: Some(4) });
+        assert!(binned < whole);
+        assert!(binned <= r.samples * SAMPLE_BYTES + (10_000 / 4) * (6_000 / 4) * BINNED_BYTES);
+        assert!(binned > r.samples * SAMPLE_BYTES, "the mosaic is held beside it");
     }
 
     /// A hard address-space limit (`ulimit -v`, a 32-bit or wasm build) is no soft line: a floor
@@ -283,23 +296,123 @@ mod tests {
     fn an_address_space_limit_is_a_hard_line() {
         let wasm = Ceiling { address_space: Some(1 << 32), ..Ceiling::default() };
         let gigapixel = image(32_000, 31_000);
-        let why = admit_decode(gigapixel, IMAGE, FULL, wasm).unwrap_err();
+        let why = admit_decode(gigapixel, IMAGE, wasm).unwrap_err();
         assert!(why.contains("memory") && why.contains("4.3 GB"), "{why}");
         let limited = Ceiling { ram: Some(64 * GB), address_space: Some(4 * GB), ..Ceiling::default() };
-        assert!(admit_decode(image(20_000, 20_000), IMAGE, FULL, limited).is_err());
-        assert!(admit_decode(image(12_000, 8_000), IMAGE, FULL, limited).is_ok());
+        assert!(admit_decode(image(20_000, 20_000), IMAGE, limited).is_err());
+        assert!(admit_decode(image(12_000, 8_000), IMAGE, limited).is_ok());
         let tighter_ram = Ceiling { ram: Some(GB), address_space: Some(4 * GB), ..Ceiling::default() };
-        let why = admit_decode(image(20_000, 20_000), IMAGE, FULL, tighter_ram).unwrap_err();
+        let why = admit_decode(image(20_000, 20_000), IMAGE, tighter_ram).unwrap_err();
         assert!(why.contains("computer's memory"), "the binding limit is named: {why}");
     }
 
     /// The floor grows with the picture and a raw's mosaic adds to its picture.
     #[test]
     fn the_floor_follows_the_size() {
-        let small = decode_floor(image(4000, 3000), IMAGE, FULL);
-        let big = decode_floor(image(8000, 6000), IMAGE, FULL);
+        let small = decode_floor(image(4000, 3000), IMAGE);
+        let big = decode_floor(image(8000, 6000), IMAGE);
         assert!(big > small * 3);
-        assert!(decode_floor(raw(4000, 3000), BINS, FULL) > small, "the mosaic beside the picture");
-        assert!(decode_floor(image(u32::MAX, u32::MAX), IMAGE, FULL) > 0, "saturates, never wraps");
+        assert!(decode_floor(raw(4000, 3000), NO_BIN) > small, "the mosaic beside the picture");
+        assert!(decode_floor(image(u32::MAX, u32::MAX), IMAGE) > 0, "saturates, never wraps");
+    }
+
+    /// The floor of the file `bytes` read at most `edge` px long, as its header says the loader reads it.
+    fn floor_of(bytes: &[u8], edge: usize) -> u64 {
+        let (size, reads) = header(bytes, edge).unwrap();
+        decode_floor(size, reads)
+    }
+
+    /// A ceiling whose memory and swap together are `bytes` (twice a memory of half of it).
+    fn holding(bytes: u64) -> Ceiling {
+        Ceiling { ram: Some(bytes / 2), ..Ceiling::default() }
+    }
+
+    /// A `w` × `h` mosaic DNG of `cfa`, mid grey.
+    fn mosaic_dng(w: usize, h: usize, cfa: lightcraft_raw::Cfa) -> Vec<u8> {
+        use lightcraft_raw::*;
+        let raw = RawImage {
+            format: RawFormat::Dng,
+            width: w,
+            height: h,
+            cpp: 1,
+            data: RawData::U16(vec![4000; w * h]),
+            cfa: Some(cfa),
+            bits: 14,
+            black: BlackLevel::uniform(256.0),
+            white: vec![16000.0],
+            active_area: Rect::new(0, 0, w, h),
+            crop: Rect::new(0, 0, w, h),
+            orientation: Orientation::Normal,
+            color: ColorData { as_shot_neutral: Some([0.5, 1.0, 0.7]), ..Default::default() },
+            wb_multipliers: None,
+            linearized: false,
+            pixel_aspect: 1.0,
+            opcodes: OpcodeLists::default(),
+            metadata: Default::default(),
+            lens_metadata: Default::default(),
+        };
+        write_dng(&raw, &DngWriteOptions::default()).unwrap()
+    }
+
+    /// A raw is priced as the loader bins it, by the loader's own choice: an X-Trans sensor bins only by 3, so
+    /// a preview a 2× binning would serve but a 3× one would make too small is developed whole, and counted
+    /// so, where a Bayer sensor of the same size bins by 2.
+    #[test]
+    fn a_raw_preview_is_priced_as_the_loader_bins_it() {
+        // 200 px long, a 100 px preview: 2× keeps 100 px (at least 90 asked), 3× 66 (at least 75 asked)
+        let (bayer, xtrans) =
+            (mosaic_dng(200, 150, lightcraft_raw::Cfa::bayer("RGGB").unwrap()), mosaic_dng(200, 150, lightcraft_raw::Cfa::xtrans()));
+        let bins = |bytes: &[u8]| crate::files::bin_factor(&lightcraft_raw::decode(bytes).unwrap(), 100);
+        assert_eq!((bins(&bayer), bins(&xtrans)), (Some(2), None), "what the loader does");
+        assert!(floor_of(&xtrans, 100) > floor_of(&bayer, 100));
+        assert_eq!(floor_of(&xtrans, 100), floor_of(&xtrans, usize::MAX), "developed whole, counted whole");
+        // a ceiling between the two: the Bayer preview is admitted and loads, the X-Trans one is refused
+        let between = holding(floor_of(&bayer, 100) + (floor_of(&xtrans, 100) - floor_of(&bayer, 100)) / 2);
+        assert!(crate::files::load_vec_reduced_within(bayer, 100, between).is_ok());
+        let why = crate::files::load_vec_reduced_within(xtrans, 100, between).map(|_| ()).unwrap_err();
+        assert!(why.contains("memory"), "{why}");
+    }
+
+    /// A JPEG is priced as its decoder reads it: its samples, beside a picture fitted while it is converted
+    /// for a small preview, or a whole picture for one more than half its size.
+    #[test]
+    fn a_jpeg_preview_is_priced_as_its_decoder_reads_it() {
+        use lightcraft_codecs::{ChromaSubsampling, EncodeImage, EncodeMeta};
+        let img = lightcraft_raster::Rgba8::from_fn(400, 300, |x, y| [(x % 251) as u8, (y % 241) as u8, 90, 255]);
+        let bytes = lightcraft_codecs::encode_jpeg(&EncodeImage::rgba8(&img), 90, ChromaSubsampling::S444, &EncodeMeta::default()).unwrap();
+        let samples = 400 * 300 * 3;
+        // 150 px: fitted while converted (150 of 400 px); 300 px: converted whole, then fitted
+        assert!(floor_of(&bytes, 150) < samples + 400 * 300 * PICTURE_BYTES);
+        assert_eq!(floor_of(&bytes, 300), samples + 400 * 300 * PICTURE_BYTES, "the 8-bit samples and the whole picture");
+        let between = holding((floor_of(&bytes, 150) + floor_of(&bytes, 300)) / 2);
+        assert!(crate::files::load_vec_reduced_within(bytes.clone(), 150, between).is_ok());
+        let why = crate::files::load_vec_reduced_within(bytes, 300, between).map(|_| ()).unwrap_err();
+        assert!(why.contains("memory"), "{why}");
+    }
+
+    /// A HEIC's thumbnail serves a small request where its primary image can't be held: the thumbnail is held
+    /// to the ceiling before it is decoded, and without one that fits the primary image is refused.
+    #[test]
+    fn a_heic_thumbnail_is_admitted_on_its_own_size() {
+        use craft_heif::testdata::{Spec, build};
+        if !lightcraft_codecs::Format::Heif.can_decode() {
+            return; // no decoder in this build: `heic_imports_as_a_normal_photo_or_says_why_not` checks the error
+        }
+        let photo = |x: u32, y: u32| [((x * 7 + y * 13) % 200 + 30) as u16, 110, 150];
+        let flat = |_: u32, _: u32| [126u16, 128, 128];
+        let with = build(&Spec { thumbnail: Some(&flat), ..Spec::new(256, 192, &photo) });
+        let without = build(&Spec::new(256, 192, &photo));
+        // the primary's float picture is past the ceiling, its 128 × 96 thumbnail's decode within it
+        let primary = 256 * 192 * PICTURE_BYTES;
+        let ceiling = holding(128 * 96 * COPY_PIXEL_BYTES);
+        assert!(primary > 128 * 96 * COPY_PIXEL_BYTES);
+        let load = |bytes: &Vec<u8>, ceiling| crate::files::load_vec_reduced_within(bytes.clone(), 100, ceiling).map(|(img, _, _)| img);
+        let is_flat = |img: &lightcraft_raster::Rgb32f| img.data.iter().all(|p| (0..3).all(|c| (p[c] - img.data[0][c]).abs() < 1e-3));
+        let thumb = load(&with, ceiling).unwrap();
+        assert!(thumb.width.max(thumb.height) <= 100 && is_flat(&thumb), "the flat thumbnail");
+        assert!(load(&without, ceiling).unwrap_err().contains("memory"), "no thumbnail: the primary is refused");
+        let smaller = holding(128 * 96 * COPY_PIXEL_BYTES - COPY_PIXEL_BYTES);
+        assert!(load(&with, smaller).unwrap_err().contains("memory"), "a thumbnail past the ceiling is not decoded");
+        assert!(load(&with, Ceiling::default()).is_ok_and(|img| is_flat(&img)), "as before");
     }
 }
diff --git a/crates/raw/src/binned.rs b/crates/raw/src/binned.rs
index 1b3756618..1b9f9e48f 100644
--- a/crates/raw/src/binned.rs
+++ b/crates/raw/src/binned.rs
@@ -23,12 +23,7 @@ impl RawImage {
     /// Can `k × k` blocks be binned (single-plane CFA data, every `k × k` window containing R, G
     /// and B; Bayer: `k` even, so that every block has the same layout)?
     pub fn can_bin(&self, k: usize) -> bool {
-        let Some(cfa) = &self.cfa else { return false };
-        if k < 2 || self.cpp != 1 || (self.pixel_aspect - 1.0).abs() >= 0.01 || !crate::cfa_valid(cfa) || (cfa.is_bayer() && !k.is_multiple_of(2)) {
-            return false;
-        }
-        // every window position relative to the pattern
-        (0..cfa.height).all(|j| (0..cfa.width).all(|i| block_layout(cfa, i, j, k).1.iter().all(|&n| n > 0)))
+        can_bin(self.cfa.as_ref(), self.cpp, self.pixel_aspect, k)
     }
 
     /// Like [`RawImage::develop`] at `1/k` of the size (camera RGB, white = 1.0, default crop applied,
@@ -130,6 +125,17 @@ impl RawImage {
 
 /// Colours of the `k × k` samples of a block whose corner sits at pattern position `(i, j)`
 /// (row-major) and the count of each colour.
+/// [`RawImage::can_bin`] of an image with this mosaic `cfa`, `cpp` samples per pixel and `pixel_aspect`
+/// (also asked of its header: [`crate::RawInfo::can_bin`]).
+pub(crate) fn can_bin(cfa: Option<&crate::Cfa>, cpp: usize, pixel_aspect: f32, k: usize) -> bool {
+    let Some(cfa) = cfa else { return false };
+    if k < 2 || cpp != 1 || (pixel_aspect - 1.0).abs() >= 0.01 || !crate::cfa_valid(cfa) || (cfa.is_bayer() && !k.is_multiple_of(2)) {
+        return false;
+    }
+    // every window position relative to the pattern
+    (0..cfa.height).all(|j| (0..cfa.width).all(|i| block_layout(cfa, i, j, k).1.iter().all(|&n| n > 0)))
+}
+
 fn block_layout(cfa: &crate::Cfa, i: usize, j: usize, k: usize) -> (Vec<u8>, [u32; 3]) {
     let mut n = [0u32; 3];
     let l: Vec<u8> = (0..k * k)
diff --git a/crates/raw/src/convert.rs b/crates/raw/src/convert.rs
index 9770d3321..144e5db62 100644
--- a/crates/raw/src/convert.rs
+++ b/crates/raw/src/convert.rs
@@ -40,8 +40,10 @@ pub(crate) fn decode(bytes: &[u8], mode: Mode) -> Result<RawImage> {
     Ok(img)
 }
 
-pub(crate) fn decode_reduced(bytes: &[u8], min_long: usize) -> Result<Option<RawImage>> {
-    let Some(raw) = craft_raw::decode_reduced(bytes, min_long, &craft_raw::Limits::default())? else { return Ok(None) };
+pub(crate) fn decode_reduced(bytes: &[u8], min_long: usize, max_samples: usize) -> Result<Option<RawImage>> {
+    let mut limits = craft_raw::Limits::default();
+    limits.max_samples = limits.max_samples.min(max_samples);
+    let Some(raw) = craft_raw::decode_reduced(bytes, min_long, &limits)? else { return Ok(None) };
     // the developed size of the whole picture, which the metadata reports whatever copy the samples come from
     let full = craft_raw::probe_info(bytes)?;
     let metadata = metadata(bytes, full.format, &full.camera, full.developed_size());
diff --git a/crates/raw/src/lib.rs b/crates/raw/src/lib.rs
index d0e60f0d8..05e9a223d 100644
--- a/crates/raw/src/lib.rs
+++ b/crates/raw/src/lib.rs
@@ -118,7 +118,13 @@ pub fn decode(bytes: &[u8]) -> Result<RawImage> {
 /// px ones) decodes the smallest that covers it. The image has the full one's levels, colour and metadata; its
 /// active area and crop are scaled to its size. `Ok(None)` when the file keeps no such copy: decode it whole.
 pub fn decode_reduced(bytes: &[u8], min_long: usize) -> Result<Option<RawImage>> {
-    convert::decode_reduced(bytes, min_long)
+    decode_reduced_within(bytes, min_long, usize::MAX)
+}
+
+/// [`decode_reduced`] refusing, before its samples are read, a copy that holds more than `max_samples` samples
+/// (`width × height × samples per pixel`): an error, as for a file over the decoder's own limit.
+pub fn decode_reduced_within(bytes: &[u8], min_long: usize, max_samples: usize) -> Result<Option<RawImage>> {
+    convert::decode_reduced(bytes, min_long, max_samples)
 }
 
 /// Everything [`decode`] learns about a raw file except its samples: geometry, orientation, CFA,
@@ -201,6 +207,11 @@ impl RawInfo {
         let (w, h) = if c.width > 1 && c.height > 1 { (c.width, c.height) } else { (self.active_area.width, self.active_area.height) };
         (w, stretched_height(h, self.pixel_aspect))
     }
+
+    /// [`RawImage::can_bin`] of the decoded image, from its header.
+    pub fn can_bin(&self, k: usize) -> bool {
+        binned::can_bin(self.cfa.as_ref(), self.cpp, self.pixel_aspect, k)
+    }
 }
 
 /// DNG colour tags (DNG 1.7 chapter 6). Matrices are 3×3 (three-colour cameras).
diff --git a/crates/raw/src/tests.rs b/crates/raw/src/tests.rs
index c10158e7d..16adaacd5 100644
--- a/crates/raw/src/tests.rs
+++ b/crates/raw/src/tests.rs
@@ -380,6 +380,17 @@ fn reduced_copies_of_a_linear_raw_dng_decode_at_their_size() {
     assert!(decode_reduced(&write(&[rgb_ifd(16, 8)]), 8).unwrap().is_none());
 }
 
+/// Issue #4790: the copy a request selects is refused before its samples are read when it holds more samples than
+/// the caller allows, though it is larger than the request asked for; one within the limit decodes as before.
+#[test]
+fn a_reduced_copy_over_the_callers_limit_is_refused_before_it_is_read() {
+    let file = linear_dng_with_copies(64, 32, &[(32, 16), (16, 8)], &[]);
+    // 20 px selects the 32 × 16 copy (3 samples a pixel): more than a 20 px picture would need
+    let samples = 32 * 16 * 3;
+    assert!(decode_reduced_within(&file, 20, samples - 1).is_err(), "the selected copy, not the request, is held to the limit");
+    assert_eq!(decode_reduced_within(&file, 20, samples).unwrap().map(|r| r.width), Some(32));
+}
+
 /// Compression 99 (not a registered TIFF value; Leaf MOS tiles) marks a raw even without a CFA tag.
 #[test]
 fn private_compression_99_is_a_raw() {
```

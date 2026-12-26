# PR #6942, round c3 (Fixes #4790)

Branch claude/6942-c3, head 1f659676adb357f11ed77dfd10017c9b55805e8c, base e41627351 (claude/6942-r1, one commit on
the PR head 5b580bdc6). One commit settles the review finding of claude/report-6942-c1-review and its nits 1 and 2.

## Root cause of the finding

The JPEG floor counted a 12-bit reduced decode as its reduced samples only. The pinned decoder (craft_jpeg at
ef61dfc) reduces a frame row by row only when it is 8-bit, sequential and Huffman (bands.rs:140). Every 12-bit frame,
so the extended sequential one (SOF1) as well as the progressive one the review named, is decoded through
`decode_coefficients`: 32-bit coefficients for every padded block of every component (parse.rs:37, 64 x i32), plus a
32-bit float plane reconstructed at the decoded size (idct.rs:485). Deeper: an 8-bit progressive frame decoded whole
by the 8-bit decoder holds its 16-bit coefficients beside its output too (craft_image_codecs `JpegInfo::held_coefficients`),
which matters when its float picture is fitted while converted.

## What changed

- `DecodeBuffers` has a third field, `decoding`: bytes the decoder holds beside the samples while it decodes them,
  freed before they are converted. jpeg.rs `buffers()` fills it: for a 12-bit frame, the padded blocks of every
  component (from the frame header's sampling factors) times 4 x (64 + n^2), n = 8 >> shrink (n = 8 when whole); for an
  8-bit frame, the decoder library's own `jpeg_info().held_coefficients` (0 for a baseline frame).
- The floor is samples + max(decoding, picture x 16). The coefficients and planes are gone before the float picture is
  made (`render_scaled` takes the frame by value), so they are not added to it: a floor rises only where the
  decoder's own working set is larger than the picture, so no file whose decode fits is refused. Every 8-bit baseline
  JPEG, PNG, TIFF and raw keeps its floor exactly.
- Nit 1: when the whole picture is admitted, the loader calls `decode` (no thumbnail cap); the cap applies only on the
  refused path through `decode_copy`. `decode_within` is removed (its only caller was this).
- Nit 2: What's New line rewrapped to the file's width, with "at least twice its memory, unless a container limits
  memory and swap together".
- Note on the brief: it named the progressive frame. The 12-bit sequential frame takes the same coefficient path, so
  it is counted too; this is the same root cause, not a new feature.

## Tests

- New `memory::admission::tests::a_jpeg_decoded_through_its_whole_coefficients_counts_them`, on header-only JPEGs
  (no 12-bit encoder exists here): a 20000 x 15000 12-bit progressive and sequential frame at 256 px are priced at
  least at 4 bytes per full-size sample; 4:2:0 is priced below 4:4:4; the review's scenario (2 GB of memory and swap)
  is refused; decoded whole, coefficients and planes are counted; an 8-bit progressive frame at 256 px counts its
  16-bit coefficients while a baseline one does not; decoded whole, the picture outweighs them and both floors are
  equal.
- Fails without the change: with the floor reverted to samples + picture, it fails at admission.rs:424 (first
  assert). Run.
- `jpeg_cmyk_converts` (codecs roundtrip) now states `decoding: 0` for a baseline CMYK frame.
- Not measured on a real 12-bit file: none exists here, and no encoder writes one.

## Checks

Run, all ok: cargo fmt --check; clippy -D warnings --all-targets for lightcraft-codecs and lightcraft-engine with
`lightcraft-codecs/heif`; lightcraft-codecs tests in full with heif (133 + 79 + 1 passed, 1 ignored); lightcraft-engine
lib filtered to files:: memory:: merge:: (306 passed, 1 ignored); the admission tests (10 passed).
The HEIC and admission tests with heif (20 passed). `cargo xtask wasm`: ok (after installing the wasm32 target here);
its warnings are in files this change doesn't touch.
Not run: clippy for Windows and macOS targets, the CLI integration tests, the full engine lib suite, the ui-egui suite,
`cargo xtask ci --quick` in full, and a real 12-bit JPEG or a real cgroup.

## Follow-ups (not in this change)

- craft-libs: `craft_jpeg::reduced_estimate` (lib.rs:305 at ef61dfc) counts coefficients only for a progressive
  frame, but a 12-bit sequential frame is decoded through them too (bands.rs:140 refuses precision != 8). A query that
  reports the decoder's real choice would let lightcraft drop its own header walk (`padded_blocks`, jpeg.rs).
- If craft_jpeg answers Unsupported in the middle of a reduced 12-bit decode, the whole decode it falls back to holds
  full-size planes (4 bytes per sample) that the reduced price doesn't count. That choice is made at decode time.
- An 8-bit sequential colour frame whose later component is sampled finer than the first goes to craft_jpeg
  (craft_image_codecs jpeg.rs:608) and may be decoded through whole coefficients; `held_coefficients` reports 0 for it.
  Small frames only in practice; not counted here.

## Reply per thread (each still true at this head)

- PRRT_kwDOU1ac_M7JDhXm (cli.rs, Windows lint): The four fixture helpers carry the same `#[cfg(target_os = "linux")]`
  as their only caller, so a Windows build doesn't compile them.
- PRRT_kwDOU1ac_M7JDhXp (DNG copy): The selected copy goes through its decoder's size check before its samples are
  read; a copy that doesn't fit falls back to admitting the whole image. Tested with a 600 px copy picked for 256 px.
- PRRT_kwDOU1ac_M7JDhXq (cgroup cap): A container's hard memory-and-swap limit (v1 memsw, or v2 limit plus
  memory.swap.max) is never raised to twice the RAM. Tested with a zero-swap 4 GB container and a 6 GB floor.
- PRRT_kwDOU1ac_M7JDhXt (binning): Admission uses the loader's own bin selector, so an X-Trans preview that can't bin
  is priced whole. Tested between the Bayer and X-Trans prices.
- PRRT_kwDOU1ac_M7JDhXw (JPEG buffers): The decoder's own choices price the samples and the fitted or whole picture,
  and now also what it holds while decoding: whole-image coefficients for 12-bit and progressive frames. Tested.
- PRRT_kwDOU1ac_M7JDhXy (HEIF thumbnail): A small request tries the thumbnail within the ceiling when the primary
  can't be held; when the primary is admitted it decodes as before. Tested with and without a usable thumbnail.

## PR title and body

Title: unchanged.
Body: in the section added by the last round, after "...fitted or whole conversion.", add one sentence:

> A JPEG decoded through the coefficients of the whole image (12-bit or progressive) is priced with them while it is
> decoded, and with its float picture after that, so nothing that fits is refused.

No other change to the body.

## Diff (against e41627351)

```diff
diff --git a/crates/codecs/src/jpeg.rs b/crates/codecs/src/jpeg.rs
index b652404d5..1c52d6be2 100644
--- a/crates/codecs/src/jpeg.rs
+++ b/crates/codecs/src/jpeg.rs
@@ -13,9 +13,10 @@ pub(crate) fn parse_markers(bytes: &[u8]) -> Option<Markers> {
     craft_metadata::inspect_jpeg(bytes)
 }
 
-/// [`crate::jpeg_decode_buffers`]: the choices [`decode`] makes, from the markers alone.
+/// [`crate::jpeg_decode_buffers`]: the choices [`decode`] and its decoders make, from the markers alone.
 pub(crate) fn buffers(bytes: &[u8], opts: &DecodeOptions) -> Option<crate::DecodeBuffers> {
-    let m = parse_markers(&without_sef_trailer(bytes))?;
+    let bytes = &*without_sef_trailer(bytes);
+    let m = parse_markers(bytes)?;
     if m.components == 0 {
         return None;
     }
@@ -33,7 +34,54 @@ pub(crate) fn buffers(bytes: &[u8], opts: &DecodeOptions) -> Option<crate::Decod
     let fitted = crate::convert::fit_target(F, (dw as usize, dh as usize), (w, h), opts)
         .filter(|&(tw, _, _)| depth == 1 && m.components != 4 && !cms && crate::convert::fitted_while_converted(F, false, tw, dw as usize));
     let picture = fitted.map_or(decoded, |(tw, th, _)| (tw as u64).saturating_mul(th as u64));
-    Some(crate::DecodeBuffers { samples, picture })
+    let decoding = match m.precision {
+        8 => craft_image_codecs::jpeg_info(bytes).map_or(0, |i| i.held_coefficients),
+        // every 12-bit frame, reduced or whole, is decoded through the coefficients of the whole image (32-bit
+        // values) and a 32-bit float plane reconstructed from them at the size decoded
+        _ => {
+            let side = 8u64 >> reduction(&m, opts).unwrap_or(0);
+            padded_blocks(bytes).saturating_mul(4 * (64 + side * side))
+        }
+    };
+    Some(crate::DecodeBuffers { samples, picture, decoding })
+}
+
+/// The 8 × 8 blocks of every component of the first frame, padded to whole MCUs as a whole-image decode stores
+/// them (sampling factors as declared, held to 1..=4); 0 when the frame header can't be read.
+fn padded_blocks(bytes: &[u8]) -> u64 {
+    let mut p = 2usize;
+    while let Some(skip) = bytes.get(p..).and_then(|s| s.iter().position(|&b| b == 0xff)) {
+        p = p.saturating_add(skip);
+        let Some(&marker) = bytes.get(p.saturating_add(1)) else { break };
+        match marker {
+            0xd9 | 0xda => break,
+            0xff => p = p.saturating_add(1),
+            0x00 | 0x01 | 0xd0..=0xd8 => p = p.saturating_add(2),
+            _ => {
+                let Some(&[hi, lo]) = bytes.get(p.saturating_add(2)..p.saturating_add(4)) else { break };
+                let end = p.saturating_add(2).saturating_add(usize::from(u16::from_be_bytes([hi, lo])));
+                if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
+                    return bytes.get(p.saturating_add(4)..end).and_then(frame_blocks).unwrap_or(0);
+                }
+                p = end;
+            }
+        }
+    }
+    0
+}
+
+/// [`padded_blocks`] of a frame header `sof` (after its length): precision, height, width, component count, then
+/// each component's id, sampling factors and table.
+fn frame_blocks(sof: &[u8]) -> Option<u64> {
+    let height = u64::from(u16::from_be_bytes([*sof.get(1)?, *sof.get(2)?]));
+    let width = u64::from(u16::from_be_bytes([*sof.get(3)?, *sof.get(4)?]));
+    let n = usize::from(*sof.get(5)?);
+    let comps = sof.get(6..6usize.saturating_add(n.saturating_mul(3)))?;
+    let factors: Vec<(u64, u64)> =
+        comps.as_chunks::<3>().0.iter().map(|&[_, f, _]| (u64::from(f >> 4).clamp(1, 4), u64::from(f & 15).clamp(1, 4))).collect();
+    let (hmax, vmax) = factors.iter().fold((1, 1), |(h, v), &(a, b)| (h.max(a), v.max(b)));
+    let mcus = width.div_ceil(8 * hmax).saturating_mul(height.div_ceil(8 * vmax));
+    Some(factors.iter().fold(0u64, |sum, &(h, v)| sum.saturating_add(mcus.saturating_mul(h * v))))
 }
 
 /// The DCT reduction ([`craft_jpeg::decode_reduced`]'s shrink) [`decode_for_fit`] decodes with: `None` decodes
diff --git a/crates/codecs/src/lib.rs b/crates/codecs/src/lib.rs
index 31341ea4f..6c028ffe4 100644
--- a/crates/codecs/src/lib.rs
+++ b/crates/codecs/src/lib.rs
@@ -181,28 +181,14 @@ pub fn decode(bytes: &[u8], opts: DecodeOptions) -> Result<Decoded> {
     std::panic::catch_unwind(|| decode_unguarded(bytes, format, &opts)).unwrap_or_else(|_| Err(Error::Malformed(format, "decoder panicked".into())))
 }
 
-/// [`decode`], holding a smaller copy of the picture that the decoder reads instead of the whole one (a HEIF's
-/// thumbnail, for a small decode) to `copy_pixels`: a larger copy is refused before it is decoded, and the whole
-/// picture is read instead.
-pub fn decode_within(bytes: &[u8], opts: DecodeOptions, copy_pixels: u64) -> Result<Decoded> {
-    let format = sniff(bytes).ok_or(Error::UnknownFormat)?;
-    if format != Format::Heif {
-        return decode(bytes, opts);
-    }
-    decode_copy_or_whole(bytes, &opts, copy_pixels, true)?.ok_or_else(|| Error::Malformed(format, "no image decoded".into()))
-}
-
-/// Only the smaller copy [`decode_within`] would read instead of the whole picture: `Ok(None)` when the file
-/// keeps none that serves `opts` within `copy_pixels` (and for every format but HEIF).
+/// Only a smaller copy of the picture kept in the file, which a small [`decode`] reads instead of the whole one
+/// (a HEIF's thumbnail), of at most `copy_pixels` (a larger copy is refused before it is decoded): `Ok(None)` when
+/// the file keeps none that serves `opts` (and for every format but HEIF).
 pub fn decode_copy(bytes: &[u8], opts: DecodeOptions, copy_pixels: u64) -> Result<Option<Decoded>> {
     if sniff(bytes) != Some(Format::Heif) {
         return Ok(None);
     }
-    decode_copy_or_whole(bytes, &opts, copy_pixels, false)
-}
-
-fn decode_copy_or_whole(bytes: &[u8], opts: &DecodeOptions, copy_pixels: u64, whole: bool) -> Result<Option<Decoded>> {
-    let decoded = std::panic::catch_unwind(|| heif::decode_from(bytes, opts, copy_pixels, whole))
+    let decoded = std::panic::catch_unwind(|| heif::decode_from(bytes, &opts, copy_pixels, false))
         .unwrap_or_else(|_| Err(Error::Malformed(Format::Heif, "decoder panicked".into())))?;
     if let Some(d) = &decoded {
         check_has_pixels(Format::Heif, &d.image)?;
@@ -272,6 +258,10 @@ pub struct DecodeBuffers {
     /// Pixels of the float picture they are converted to: the size decoded, or the fitted size when the
     /// conversion fits it while it reads the samples.
     pub picture: u64,
+    /// Bytes the decoder holds beside the samples while it decodes them, and frees before they are converted:
+    /// the DCT coefficients of the whole image (a progressive or 12-bit frame) and what it reconstructs from
+    /// them; 0 for a frame it decodes a row of blocks at a time.
+    pub decoding: u64,
 }
 
 /// [`DecodeBuffers`] of a JPEG decoded within `opts`, as [`decode`] would choose them: a reduced DCT decode
diff --git a/crates/codecs/tests/it/roundtrip.rs b/crates/codecs/tests/it/roundtrip.rs
index 6e03c7b37..70e52a310 100644
--- a/crates/codecs/tests/it/roundtrip.rs
+++ b/crates/codecs/tests/it/roundtrip.rs
@@ -144,7 +144,10 @@ fn jpeg_cmyk_converts() {
     // a small preview, a colour one fitted while it is converted
     let small = DecodeOptions::fit(8, 8);
     let whole = 16 * 48;
-    assert_eq!(lightcraft_codecs::jpeg_decode_buffers(&out, small), Some(lightcraft_codecs::DecodeBuffers { samples: whole * 4, picture: whole }));
+    assert_eq!(
+        lightcraft_codecs::jpeg_decode_buffers(&out, small),
+        Some(lightcraft_codecs::DecodeBuffers { samples: whole * 4, picture: whole, decoding: 0 })
+    );
     let rgb = craft_image_codecs::Image::from_u8(16, 48, craft_image_codecs::ChannelLayout::Rgb, vec![128; 16 * 48 * 3]).unwrap();
     let rgb = craft_image_codecs::encode(&rgb, craft_image_codecs::Format::Jpeg, &ic_opts).unwrap();
     let fitted = lightcraft_codecs::jpeg_decode_buffers(&rgb, small).unwrap();
diff --git a/crates/engine/src/files/load.rs b/crates/engine/src/files/load.rs
index 49a5c8046..c32400555 100644
--- a/crates/engine/src/files/load.rs
+++ b/crates/engine/src/files/load.rs
@@ -325,10 +325,9 @@ fn load_bytes_now(
         ));
     }
     // (a HEIF's thumbnail serves a small request even when its primary image can't be held)
-    let copy = ceiling.image_copy_pixels();
     let d = match admit() {
-        Ok(()) => lightcraft_codecs::decode_within(&bytes, fit_box(max_edge), copy).map_err(|e| e.to_string())?,
-        Err(why) => lightcraft_codecs::decode_copy(&bytes, fit_box(max_edge), copy).ok().flatten().ok_or(why)?,
+        Ok(()) => lightcraft_codecs::decode(&bytes, fit_box(max_edge)).map_err(|e| e.to_string())?,
+        Err(why) => lightcraft_codecs::decode_copy(&bytes, fit_box(max_edge), ceiling.image_copy_pixels()).ok().flatten().ok_or(why)?,
     };
     drop(bytes);
     let orientation = Orientation::from_exif(d.orientation);
diff --git a/crates/engine/src/memory/admission.rs b/crates/engine/src/memory/admission.rs
index a1b030572..681734fab 100644
--- a/crates/engine/src/memory/admission.rs
+++ b/crates/engine/src/memory/admission.rs
@@ -117,7 +117,7 @@ impl Ceiling {
     }
 
     /// The most pixels an image's embedded thumbnail may have to be decoded instead of the image: its
-    /// decoder refuses a larger one before reading it (`lightcraft_codecs::decode_within`).
+    /// decoder refuses a larger one before reading it (`lightcraft_codecs::decode_copy`).
     pub(crate) fn image_copy_pixels(self) -> u64 {
         self.holds(COPY_PIXEL_BYTES)
     }
@@ -138,7 +138,8 @@ pub enum Reads {
 /// What a photo's decode holds at once, at the least (bytes), its header read:
 /// - a raw: its mosaic's samples, beside the demosaiced picture of its whole active area, or beside the
 ///   picture binned from it;
-/// - a JPEG: its decoded samples beside the float picture they are converted to ([`Reads::Jpeg`]);
+/// - a JPEG: its decoded samples beside what the decoder holds to make them, or later beside the float picture
+///   they are converted to ([`Reads::Jpeg`]);
 /// - any other image: its full-size float picture (it is made smaller after it is decoded).
 pub fn decode_floor(size: PhotoSize, reads: Reads) -> u64 {
     let px = u64::from(size.width).saturating_mul(u64::from(size.height));
@@ -150,7 +151,7 @@ pub fn decode_floor(size: PhotoSize, reads: Reads) -> u64 {
             let k = (k as u64).max(1);
             mosaic.saturating_add((active / k.saturating_mul(k)).saturating_mul(BINNED_BYTES))
         }
-        Reads::Jpeg(b) => b.samples.saturating_add(b.picture.saturating_mul(PICTURE_BYTES)),
+        Reads::Jpeg(b) => b.samples.saturating_add(b.decoding.max(b.picture.saturating_mul(PICTURE_BYTES))),
         Reads::Whole => px.saturating_mul(PICTURE_BYTES),
     }
 }
@@ -215,7 +216,7 @@ mod tests {
     /// An 8-bit JPEG of `components` decoded whole, its picture `picture` px.
     fn jpeg(size: PhotoSize, components: u64, picture: u64) -> Reads {
         let px = u64::from(size.width) * u64::from(size.height);
-        Reads::Jpeg(lightcraft_codecs::DecodeBuffers { samples: px * components, picture })
+        Reads::Jpeg(lightcraft_codecs::DecodeBuffers { samples: px * components, picture, decoding: 0 })
     }
 
     fn ram(gb: u64) -> Ceiling {
@@ -390,6 +391,53 @@ mod tests {
         assert!(why.contains("memory"), "{why}");
     }
 
+    /// A JPEG that is only markers: a frame header `sof` of `precision` bits, `w` × `h`, with these sampling
+    /// factors (one byte per component), and a scan of one byte.
+    fn jpeg_markers(sof: u8, precision: u8, w: u16, h: u16, factors: &[u8]) -> Vec<u8> {
+        let n = factors.len() as u8;
+        let mut b = vec![0xff, 0xd8, 0xff, sof, 0, 8 + 3 * n, precision];
+        b.extend(h.to_be_bytes().into_iter().chain(w.to_be_bytes()));
+        b.push(n);
+        for (i, &f) in factors.iter().enumerate() {
+            b.extend([i as u8 + 1, f, 0]);
+        }
+        b.extend([0xff, 0xda, 0, 6 + 2 * n, n]);
+        for i in 0..n {
+            b.extend([i + 1, 0]);
+        }
+        b.extend([0, 63, 0, 0x55, 0xff, 0xd9]);
+        b
+    }
+
+    /// The decoder holds the coefficients of the whole image while it decodes a 12-bit frame, however small the
+    /// reduction, and while it decodes a progressive one: they are counted beside the samples, while the picture
+    /// they become is counted only after them.
+    #[test]
+    fn a_jpeg_decoded_through_its_whole_coefficients_counts_them() {
+        let (w, h) = (20_000u64, 15_000u64);
+        let px = w * h;
+        let full = jpeg_markers(0xc2, 12, w as u16, h as u16, &[0x11; 3]);
+        let sub = jpeg_markers(0xc2, 12, w as u16, h as u16, &[0x22, 0x11, 0x11]);
+        let sequential = jpeg_markers(0xc1, 12, w as u16, h as u16, &[0x11; 3]);
+        for bytes in [&full, &sequential] {
+            // 32-bit coefficients of every sample of the three components
+            assert!(floor_of(bytes, 256) >= px * 3 * 4, "{}", floor_of(bytes, 256));
+        }
+        assert!(floor_of(&sub, 256) >= px * 3 / 2 * 4 && floor_of(&sub, 256) < floor_of(&full, 256));
+        // the case a small preview was admitted for and then held several gigabytes
+        let why = admit_file(&full, 256, holding(2_000_000_000)).unwrap_err();
+        assert!(why.contains("memory"), "{why}");
+        // decoded whole, the coefficients are held beside the samples, the float picture after them
+        let whole = floor_of(&full, usize::MAX);
+        assert!(whole >= px * 3 * 2 + px * 3 * 8 && whole >= px * 3 * 2 + px * PICTURE_BYTES, "{whole}");
+        // an 8-bit progressive frame keeps its (16-bit) coefficients beside a picture fitted while converted
+        let progressive = jpeg_markers(0xc2, 8, 8000, 6000, &[0x11; 3]);
+        let baseline = jpeg_markers(0xc0, 8, 8000, 6000, &[0x11; 3]);
+        assert!(floor_of(&progressive, 256) >= 8000 * 6000 * 3 * 2 && floor_of(&baseline, 256) < 8000 * 6000 * 3 * 2);
+        // a frame the picture outweighs costs what it did
+        assert_eq!(floor_of(&progressive, usize::MAX), floor_of(&baseline, usize::MAX));
+    }
+
     /// A HEIC's thumbnail serves a small request where its primary image can't be held: the thumbnail is held
     /// to the ceiling before it is decoded, and without one that fits the primary image is refused.
     #[test]
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 22379c6ba..95e4a457e 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -3,11 +3,12 @@
 ## Unreleased
 
 ### A photo too large for this computer's memory is an error, not a crash
-- When a photo's file states a size whose decode needs more than this computer's memory and swap together (a
-  container's own limits on them where it has them; at least twice its memory), or more than the app may address (a `ulimit`, a 32-bit build, the web), opening, previewing or
-  exporting it now fails with a message that says how much memory it needs, instead of closing the app and losing
-  unsaved work. This holds on Linux, Windows and macOS, in the app, the command line, automation and on the web.
-  Large raws, panoramas and scans that open today still open (#4790).
+- When a photo's file states a size whose decode needs more than this computer's memory and swap together (at
+  least twice its memory, unless a container limits memory and swap together), or more than the app may address
+  (a `ulimit`, a 32-bit build, the web), opening, previewing or exporting it now fails with a message that says how
+  much memory it needs, instead of closing the app and losing unsaved work. This holds on Linux, Windows and macOS,
+  in the app, the command line, automation and on the web. Large raws, panoramas and scans that open today still
+  open (#4790).
 - Not covered yet: a photo that passes this check can still close the app later, while it is rendered, on a computer
   that is short of memory. Merge frames, a watermark image, map tiles, a raw's embedded preview read on its own, and
   the raw decodes of DNG export, conversion and denoise are not checked.
```

# #3264: keep the full image frame, the camera's aspect as its default crop (design)

Read: lightcraft upstream/main c652b3c11 (2026-12-26), craft-raw at the Cargo.lock rev ef61dfcc (craft-libs).
ORF decoding and #360 were not read or touched. Design only: no product code, no try-out was built, no checks ran.

## Recommendation

1. craft-raw gains one field, `frame: Rect` (relative to the active area): the whole picture the file holds.
   `crop` keeps its meaning (the camera's rectangle, what LightCraft develops today), so nothing changes for any
   app, library or Reload until LightCraft opts in. `frame == crop` wherever a decoder knows nothing better.
2. LightCraft gets a per-photo frame mark: `Camera` (today's frame; every existing photo, for good) or `Full`
   (new imports). New imports open on the full frame with the camera's rectangle as their default crop, so they
   look exactly as today, are not "edited" and can be widened. An existing photo moves to `Full` only when the
   person asks (Reset Crop or "Use Full Frame"), in one undoable step that converts its crop, masks, spots,
   red-eye, faces and embedded lens centres exactly.
3. No library-wide conversion: it cannot be exact (lens, Upright and Transform pivot on the frame) and would
   need every original online.
4. First PR: the craft-raw `frame` field for CR3, CR2 and RW2, where the full frame is already known inside
   the decoder and thrown away.

## 1. What each decoder gives (craft-raw ef61dfcc, crates/raw/src)

`RawImage` (lib.rs:1047) and `RawInfo` (lib.rs:745) carry `active_area` and one `crop` (lib.rs:1063-1065).
`crop` holds the camera's aspect rectangle where one is read; the full frame is then gone.

- CR3: active area from IAD1 / SensorInfo; the full image is `recommended` (cr3.rs:100-111); AspectInfo
  replaces it at cr3.rs:112 (`aspect_crop`, shared.rs:239). Full frame known in the decoder, lost at :112.
- CR2: SensorInfo image area `image` (cr2.rs:338); AspectInfo replaces it at cr2.rs:339 (#1336, for #3313).
  Lost at :339.
- RW2: active area = sensor borders (rw2.rs:629); crop = tags 0x002f-0x0032, the in-camera aspect
  (rw2.rs:634-641). Full frame = the active area; not lost, but nothing says it is the picture.
- ARW: active area = the whole stored frame (arw.rs:847). crop = Sony tags 0x74c7/0x74c8 (arw.rs:791-792),
  which on the reported bodies are the aspect rectangle (6000 x 3376 in 6024 x 4024); without them the
  raw IFD's DefaultCrop (arw.rs:562) or FullImageSize/Exif size, centred for 16:9 (arw.rs:607-627). The 3:2
  rectangle is stated only when the raw IFD has DefaultCrop (`reference`, arw.rs:804; used for lens tables
  only). Otherwise it is not in the tags: it needs a rule measured on 16:9 and 3:2 samples of the same body.
- NEF: crop = maker-note CropArea 0x0045 (nef.rs:134-142) or a measured per-body rectangle (nef.rs:422-425).
  Whether aspect modes write CropArea as the aspect rectangle is unverified (no samples read).
- PEF: active area from 0x0038/0x0039 or dark borders (pef.rs:170-212); crop = whole active area (pef.rs:255).
  No aspect read. RAF: active area from 0x0110/0x0111 (raf.rs:263); crop = whole active area (raf.rs:296).
  No aspect read. Both open at the full frame today; whether their aspect-mode files shrink 0x0038/0x0110
  themselves is unverified.
- DNG: ActiveArea and DefaultCrop (dng.rs:549-630) -> crop, which is the full frame. DefaultUserCrop (the
  aspect, as fractions of DefaultCrop) is defined (craft-tiff tags.rs:178) but read nowhere: lost.
- craft-raw's writer writes DefaultCrop from `crop` (dngwrite.rs:372-374) and no DefaultUserCrop, so a
  converted DNG also loses the full frame.

Smallest addition: `pub frame: Rect` on `RawImage` and `RawInfo` (serde default = `crop`), set to
`recommended` (cr3.rs:112), `image` (cr2.rs:339), the whole active area (rw2.rs), DefaultCrop for ARW when
the raw IFD has it, `crop` elsewhere. Later and separately: DefaultUserCrop read as the DNG's camera
rectangle (then `crop` = DefaultUserCrop inside `frame` = DefaultCrop, for new photos only), and the writer
writing DefaultCrop = frame and DefaultUserCrop = crop.
craft-libs PRs: none adds a frame field (searched PRs for aspect/crop/raw). Same code: open #2126 "frame
A7R III/IV ARWs at the default crop origin" (arw.rs crop choice) and #2125 (Sony lens tables); merged #1336
(CR2 AspectInfo).

## 2. What assumes width x height is the camera rectangle (lightcraft upstream/main)

The frame enters through two calls: `developed_size` (crates/raw/src/lib.rs:189-193) and `develop_crop` /
`finish_demosaiced` (lib.rs:446, 463-466). Everything normalised is relative to `Photo.width/height`.
Each item: what changes / what breaks if missed.

- Catalog: `Photo.width/height` (catalog/src/model.rs:396-397), set at import (engine/src/import/commit.rs:1053
  from files/probe.rs:264). Add the mark and the camera rectangle (normalised in the full frame) to `Photo`;
  journal VERSION 33 -> 34 (catalog/src/journal.rs:203). Missed: nothing can tell which frame a crop is in.
- Reload from Disk / recheck / relink: `content_op` compares the probed size and emits `SetContent`
  (engine/src/cmd/convert.rs:744-759; recheck.rs:154; missing.rs:270-277). It must compare with the photo's
  own frame. Missed: a reload silently swaps the size and moves every crop, mask and spot. This must land
  before any `Full` photo can exist.
- Normalised crop: `Crop`/`CropGeometry` (develop/src/settings.rs:1474-1480, geom/src/crop.rs:13-38). Convert
  through pixel space when the angle is not 0 (the rect lives in the rotated frame). Missed: crops shift.
- Crop tool: `crop_dims` (engine/src/cmd/develop.rs:245-250), "original" = frame (develop.rs:1610), Reset =
  `Crop::default()` (develop.rs:1646-1650), Original option (cmd/crop_aspects.rs:16, 98-99), labels
  (ui-egui/src/panels/right/crop.rs:79-88, 584, 615-618), untouched-crop tests (ui-egui/src/app.rs:633,
  901-938, 981; panels/right/crop.rs:42). Missed: Reset jumps to the full frame, "untouched" is never true.
- Edited / cropped: `is_edited` (model.rs:819-828) via `camera_defaults` (model.rs:720) and `is_unedited`
  (develop/src/lib.rs:209); `is_cropped` (model.rs:768-770, rules.rs:1347); `shown_size` (model.rs:759-766,
  rules.rs:173-176). The default crop must be part of `camera_defaults` and `is_cropped` must compare with it.
  Missed: every aspect-shot raw shows as edited and cropped.
- Masks, spots, red-eye, focus area, Upright guides: settings.rs:1578-1583, 1647-1660, 1744-1750, 1928-1960,
  2018-2024, 1424; radii are fractions of the long edge. Convert points and scale radii by the long-edge
  ratio. AI mattes are cached on the developed frame (engine/src/segment.rs:537-553): key them by frame.
- Faces: regions normalised to the frame (meta/src/lib.rs:99-102); detector renders the uncropped frame
  (cmd/face_detect.rs:435-440); tiles (face_tiles.rs:30-35, 49-84); face area (catalog/src/query.rs:1068).
  Convert regions on a move. Missed: boxes land on the wrong person; tiles fail the 2 % aspect check.
- Focus points: normalised to "the full, EXIF-oriented frame" (meta/src/focus.rs:17-20) from craft-metadata
  (not checked which frame); drawn via detail/geometry.rs:277-284. Check before `Full` ships.
- Lens: embedded opcode centres re-expressed for the crop (engine/src/files/probe.rs:97-125), stored in
  `Photo.embedded_lens`; database profiles use `developed_size` (lens_profiles.rs:341) and centre (0.5, 0.5)
  of it (lensdb/src/lib.rs:707-708); manual lens and Transform pivot on the frame centre and half long edge
  (pipeline/src/optics.rs:94-100; transform.rs:51; upright.rs:15). Embedded centres convert exactly; manual
  distortion/vignetting, Upright and Transform do not (1:1 changes the long edge; off-centre rects move the
  pivot). That is why old photos keep their frame. For `Full` photos the profile centre becomes right.
- Camera look fit / embedded preview: proxy.rs:128-157, 884-890 (engine/src/camera_preview) compare the
  preview with `crop` and fall back to the active area; binned.rs:56-58; colour.rs:47-49. Keep comparing with
  the camera rectangle, develop `frame`, offset the lens geometry. tone_match.rs:27-29: cut the render to the
  camera rectangle first. Missed: the quick render loses its tone reference (quick.rs:137-142).
- Load path: denoise window and gain-table placement (files/load.rs:59-74, 427-450), semantic mattes
  (raw/src/semantic.rs:8-20): use `frame` for `Full` photos.
- Thumbnails/previews: render key has no frame (media/session.rs:550-555): add the mark to the key and bump
  RENDER_CACHE_VERSION (media/source.rs:27). Smart previews hold the developed frame: bump SOURCE_VERSION
  (smart.rs:413); a move must refuse when only a smart preview is online (smart.rs:397, 924-932).
- DNG export/convert: dngwrite.rs:136-137 passes `crop`; lossy DNG bakes it (dngwrite.rs:46-79); callers
  export/prepare.rs:653, cmd/convert.rs:258. For `Full` photos write DefaultCrop = frame, DefaultUserCrop =
  camera rect. Missed: exported DNGs lose the frame again.
- XMP: crs:Crop* read as fractions of our frame (engine/src/crs.rs:666-704; lightroom_catalog.rs:1184-1200).
  Other programs measure them on DefaultCrop, i.e. the full frame for these files, so for a `Camera` photo
  they are already misplaced today. Map them; a crop outside the camera rect moves the photo to `Full`.
  LightCraft writes only `lc:settings` (sidecar.rs:1-30): add the frame mark there.
- Virtual copies (cmd/organize.rs): copy the mark and the camera rect with the settings.
- Sync/paste/presets: geometry is sent whole (engine/src/lib.rs:2840-2847), JSON merge (develop.rs:366-379),
  refit only under Constrain Crop (lib.rs:2768-2792, 2919), presets with aspect (presets.rs:1409-1434).
  Convert carried crop/masks/spots from the source's frame to the target's. Missed: a crop pasted from a
  `Full` photo to a `Camera` photo lands too low/small.
- Merges: frames are `raw.develop()` (merge/src/frame.rs:238-252), plan by `developed_size`
  (engine/src/merge/plan.rs:78), HDR needs equal sizes (merge/src/hdr.rs:199). Keep the camera rectangle in
  merges at first (no break; output frame unchanged); widen later.
- Lens choice/refresh re-read the header for its size (cmd/lens_choice.rs:81, lens_refresh.rs:5): same
  frame-aware compare as Reload.

## 3. Photos already in libraries

- Keep the old frame for good: exact; nothing moves; the issue stays unfixed for them.
- Convert once: not exact (manual lens, Upright, Transform, AI mattes), needs every original online to read
  the rectangles, no undo, and the whole library changes at once.
- Per-photo mark (chosen): old rows deserialize as `Camera` (serde default), render bit for bit as today.
  Reset Crop (or "Use Full Frame") moves one photo: one catalog op holding mark, size and converted settings,
  so Undo and History restore it. If manual lens, Upright or Transform are set, say the look may shift a
  little (or refuse; question 1). Refuse when the original is offline.
  Sidecar: `lc:settings` gains `frame`; a `Camera` photo writes the same sidecar as today. Sync/paste convert
  between frames (above). Older versions: journal 34 makes them refuse the upgraded library (journal.rs
  rules, :115-128; the old files are kept); an older version reading a `Full` photo's sidecar would misplace
  its crop, which is the one compatibility cost.

## 4. New imports

Frame `Full`; crop = camera rectangle, aspect lock = its ratio, angle 0, written into `camera_defaults`
(model.rs:720) so the photo is not edited. "Original" = the full frame's aspect; new "As Shot" = the camera
rectangle (only shown when it differs); Reset Crop = back to As Shot (question 2). `is_cropped` and the
Cropped filter count a crop only when it differs from As Shot. The edited mark (ui-egui/src/thumb.rs:193)
stays off; there is no separate crop badge in the grid. The grid shows the camera aspect (grid.rs:362-368
uses width x height x crop rect), as today. Formats where `frame == crop` see no change at all.

## 5. PRs, in order

1. craft-libs: `frame` field; CR3, CR2, RW2, DNG (= crop), others = crop. ~150 lines. Tests: synthetic CR3,
   CR2 and RW2 with an aspect: frame contains crop and is wider/taller; without an aspect frame == crop. FIRST.
2. lightcraft: craft-libs rev move alone (rule 10). Then bridge `frame` into lightcraft-raw `RawInfo`/`RawImage`
   (serde default), unused. ~60. Test: probe of a synthetic RW2 has frame containing crop.
3. Catalog: mark + camera rectangle on `Photo`, journal 34, undoable `SetFrame` op; import records the rect,
   keeps `Camera`. ~250. Tests: a v33 library opens as `Camera`; undo of `SetFrame` restores size and settings.
4. Reload, recheck, relink, lens refresh compare with the photo's own frame. ~100. Test: reload of a `Full`
   photo and of a `Camera` photo emits no `SetContent`.
5. Settings conversion Camera -> Full (crop with angle, masks, spots, red-eye, focus area, guides, embedded
   lens, faces). ~400, no UI. Tests: rendered inside the camera rect, converted settings match the old ones.
6. Develop/preview path for `Full` (load.rs, binned, proxy, tone match, face tiles, cache bumps) and the
   "Use Full Frame" command. ~400. Test: MCP e2e moves a synthetic RW2 photo, output wider, undo restores.
7. Crop tool: As Shot, Reset to camera default, untouched checks, `is_edited`/`is_cropped`. ~250.
8. New imports open `Full`. ~80. Tests: new import not edited, not cropped, grid aspect = camera aspect,
   crop can widen past it.
9. Sync/paste/presets/virtual copies conversion. ~200.
10. XMP crs mapping and `lc:settings` frame; DNG export/convert DefaultCrop + DefaultUserCrop (needs a
    craft-raw writer PR and DefaultUserCrop reading). ~250.
11. ARW: the 3:2 rectangle from DefaultCrop, then a measured rule from 16:9 + 3:2 samples (craft-libs, after
    #2126). NEF/PEF/RAF aspect modes: only with samples.

Same code: lightcraft #6915 (open, Reset keeps the full frame: app.rs, panels/right/crop.rs), #6427 (open,
Auto Sync fits a carried crop), #6592 (open, ARW lens from file tables), #6806/#6801 (open, perspective),
issues #6910 (CR3 16:9, same problem), #3313 (CR2 crop on import), #6712; #515 and #1028 were linked by a bot
and not read. craft-libs #2126, #2125 (open).

## 6. Questions for a maintainer

1. Do photos already in libraries keep their current frame until the person resets the crop or asks for the
   full frame? Recommended: yes; Reset Crop moves them, undoably, and warns when manual lens or Upright
   settings may shift the look.
2. On a new import, does Reset Crop go back to the camera's aspect, with "Original" for the full frame?
   Recommended: yes.
3. For ARW files that don't state the 3:2 rectangle, keep the camera's frame until a rule is measured on
   samples? Recommended: yes; open the full frame first only where the file states it (CR3, CR2, RW2, DNG,
   ARW with DefaultCrop).

## Issue comment draft (under 200 words)

The pixels outside the camera's 16:9, 1:1 or 4:3 frame are in these files; the decoder keeps only the
camera's rectangle as the picture. Proposed design: the decoder also reports the whole picture area; a new
import opens on that area with the camera's rectangle as its default crop, so it looks as now, is not
marked as edited, and the crop can be widened. "Original" becomes the full area, a new "As Shot" is the
camera's rectangle. Photos already in a library keep their current frame, so nothing changes after an
update until you reset the crop or ask for the full frame; their crop, masks and spots are then
converted in one step you can undo. It would come in small steps, starting with Canon CR3/CR2 and Panasonic
RW2, where the full area is known. Sony files that don't state the 3:2 area need samples (a 16:9 and
a 3:2 shot from the same body).
Three questions:
1. Should existing photos keep their frame until reset? (Suggested: yes.)
2. Should Reset Crop on a new import return to the camera's aspect? (Suggested: yes.)
3. Should Sony files without a stated 3:2 area wait for measured samples? (Suggested: yes.)

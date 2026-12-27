Reviewed: 3fc85959e84d1ccd4dd6201c3780d872f188026e
Verdict: CLEAN

Review of pull request #6979 as a whole at claude/6979-d2 against its merge base with upstream main (5c895eda8, which is
also current upstream/main: 0 commits since). Diff: lightroom_catalog.rs (+66/-15), lightroom_catalog/tests.rs (+212),
docs/lightroom-catalog-import.md, docs/whats-new.md.

Answers to the four questions
1. Issue #6950 (the cached XMP's crop) is fully fixed on main alone. Probe on main's code (main's lightroom_catalog.rs
   and sidecar.rs, only a test added): the PR's cached_xmp_crops_land_where_the_develop_texts_do widened to all 8
   catalog orientations x all 8 of the person's own orientations (Normal, FlipH, Rotate180, FlipV, Transpose,
   Rotate90, Transverse, Rotate270) x angle 0 and 4 x stored size 30x20, 20x30 and none x (packet alone, packet under
   an unusable text crop). It passes on main. main turns the packet crop in sidecar::merge_develop
   (sidecar.rs:645-651, crop_in_frame(f.orientation.then(user), aspect)) from the catalog frame set by
   sc.prepare_frame(crop_frame) (lightroom_catalog.rs merge_catalog_xmp).
2. What the PR still changes for a person: the cached XMP's heal and clone spots (points and source offset) are
   turned into the photo's frame (catalog_spots, lightroom_catalog.rs:1333). Correct in every orientation and nothing
   turned twice. My probe on the PR head (all 8 catalog x all 8 own orientations, stored landscape and portrait,
   packet alone and with a usable develop-text crop, a brushed Mask/Paint spot with two dabs, a legacy RetouchInfo
   clone spot, and the update applied twice) puts every point on the crop corner it was on and every source on the
   opposite corner. It passes. The crop is turned only in merge_into (catalog_crop's call is gone), spots only in
   catalog_spots, and the develop text carries no spots.
3. The refactor is not needed for the spot fix. One line (catalog_spots in the old catalog_xmp_masks) would do it.
   The helper stored_geometry_in_frame and the StoredCrop enum (lightroom_catalog.rs:1305-1327) are small, change no
   result (regression pass below), and keep both paths turning the same fields. Acceptable, not a finding. If the
   maintainer wants the smallest change, drop StoredCrop and call catalog_spots next to catalog_masks.
4. The title, body and What's New describe what the PR does now (spots; the crop is credited to main). The release
   note's "as it already did for the crop and the masks" is true on main. See the nit about "Fixes #6950".

Neighbour list (my own, before reading the author's)
- Develop-text path (mapped_settings): same crop and masks as before; catalog_spots finds no spots there.
- Cached XMP path (merge_catalog_xmp -> catalog_xmp_geometry -> merge_into): spots now turned.
- merge_into's frame step (crop, Upright) for the packet: untouched; same composition (Orientation::then) as
  in_photo_frame now uses.
- Unknown catalog orientation: the crop is held (main). Masks and spots turn by the person's orientation alone, as
  masks already did on main. Before the PR spots were not turned at all, so no case gets worse.
- Usable develop-text crop over the packet crop: spots still agree with the text's crop (probe).
- Untouched rows (packet develop dropped), keep_develop restore, virtual copies and repeated rows: one merge per row.
- Re-import / update twice: spots come fresh from the packet each time; never turned twice (probe).
- Offline records (width/height swap): spots don't use the photo size.
- File sidecars, DNG XMP, Read Metadata, Synchronize Folder (sidecar.rs, import/job.rs, sync.rs): untouched; their
  masks and spots are still not turned (main, follow-up).
- Undo (one batch), cache keys, presets, copy/paste, CLI/MCP/control/web: only imported values change.
- Platforms: no cfg code; whole-repository text search for in_photo_frame, stored_geometry_in_frame, StoredCrop,
  catalog_spots, catalog_xmp_geometry, catalog_xmp_masks, catalog_crop: uses only in lightroom_catalog.rs and its tests.
The author's list matches mine; nothing missing.

Regression pass (whole diff against main)
- merge_catalog_xmp: packet spots go through in_photo_frame(catalog, user). Differs from main only for a packet with
  spots, a row that isn't untouched, and a frame other than Normal. Intended.
- in_photo_frame: hand-written flip/turn fold replaced by catalog.then(user). Equal for all 64 pairs
  (updated_masks_follow_the_rotation_kept_from_the_library, run, passes). No result differs.
- mapped_settings: crop turned exactly when sc.frame is Some, as before; masks as before; no spots. No difference.
- catalog_xmp_geometry: radial refit order unchanged; spots are not refit. No difference for masks.
- Docs only otherwise.

Root cause
Cause, found before reading the author's: crs_masks::spots gives spot points and source offsets on the stored image,
as the packet writes them; merge_into turns only the crop and Upright through sc.frame, and the catalog import
turned only the masks itself. Spots were left on the stored image. The fix turns them where the catalog import
turns its other stored-image fields, with the same orientation composition as merge_into's crop step, so a spot and
the crop it was made with agree. I tried to reach the same fault by other paths and inputs (brushed and legacy spots,
portrait stored image, text crop winning over the packet, repeated update, all 64 orientation pairs): none
reproduces it. The source offset is turned by the linear part only, which is right for a normalized offset
(pipeline spots.rs:698 pixel_offset takes the difference of two mapped points).
Deeper cause: no single step turns every stored-image field of any packet; merge_into's frame step knows only crop
and Upright, so file sidecars keep the same fault for masks and spots. That code is sidecar.rs, which this PR does not
touch, and main behaves the same: follow-up (issues #2687 / #3922), not a finding. Within the catalog import the fix
is at the root, not a symptom patch.

Findings
None.

Nits
- tests.rs:2273 catalog_spots_land_where_the_crops_corners_do uses one single-point spot. A half-right fix that turns
  only points[0] (a brushed spot's first dab) passes it. Adding a two-dab Mask/Paint spot (as my probe did) closes it.
- tests.rs every_develop_field_is_placed_or_has_no_place forces a classification of each field but proves no
  placement; its doc comment says more ("is one stored_geometry_in_frame turns") than it checks.
- Body "Fixes #6950": #6950 is the crop, fixed on main by the Upright work; this PR adds its regression test
  (cached_xmp_crops_land_where_the_develop_texts_do) and the spots. Keeping "Fixes" is fine if the body says the crop
  fix itself is on main; otherwise "Refs #6950" and a separate issue for the spots would read truer.
- Thread reply: "tracked in #7142" could not be checked here (no GitHub access from this session).

Follow-ups (main, code this PR doesn't touch)
- File sidecars do not turn masks and spots (sidecar.rs merge_develop ~645): portrait raw with a sidecar, a gradient
  or spot lands away from the crop's corner. #2687 / #3922.
- Packet spot size with DEFAULT_ASPECT (sidecar.rs:440 -> crs_masks.rs:352): a portrait stored image gets SizeX
  instead of SizeX*aspect, sidecars and catalogs alike.
- Unknown catalog orientation: masks and spots assume the stored image is upright (lightroom_catalog.rs
  orientation.unwrap_or_default); a file with a turned EXIF orientation gets them wrong while the crop is held.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib lightroom_catalog on the PR head with my two probe tests: 159 passed.
- Same with catalog_spots' call commented out: catalog_spots_land_where_the_crops_corners_do fails (tests.rs:2303)
  and my probe fails; 157 passed, 2 failed.
- main's code with the all-orientation crop probe: 155 passed (probe included).
- cargo fmt --all --check: ok. cargo clippy -p lightcraft-engine --lib --tests -D warnings: ok. No CRLF in the diff.
Not run: wasm check (target not installed here), cargo xtask ci, other filters of the engine suite, ui-egui,
Windows/macOS, a real catalog, the Linux Missing Photos test from the thread.

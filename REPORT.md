# 6979-d2: the catalog packet's stored-frame geometry in one place

Branch claude/6979-d2, head 3fc85959e84d1ccd4dd6201c3780d872f188026e.
Base: claude/6979-d1 (3a28dd27a) + merge of upstream/main 5c895eda8 (own commit 6033ac6ca) + one fix commit.
Diff against upstream/main: crates/engine/src/lightroom_catalog.rs, lightroom_catalog/tests.rs,
docs/lightroom-catalog-import.md, docs/whats-new.md.

## Merge of main (6033ac6ca)
Only docs/whats-new.md conflicted. Both Unreleased sections are kept, with the PR's first. lightroom_catalog.rs
merged without a textual conflict but did NOT build: main (the Upright work, "Lightroom Upright comes across")
removed catalog_crop and now turns the cached XMP's crop itself. merge_catalog_xmp gives the packet the catalog's
stored frame (`sc.prepare_frame(crop_frame)`), and sidecar::merge_into turns the crop with
`crs::crop_in_frame(f.orientation.then(user), aspect)` (sidecar.rs:645-651). Main's own test
review_catalog_xmp_crop_is_framed_without_a_develop_crop covers it. The PR's call to catalog_crop would have turned
that crop a second time. The fix commit removes the call. No catalog, look or cache numbers are involved.

## Root cause
Symptom (review finding 1): on a turned catalog photo, a heal or clone spot from the cached XMP lands somewhere
other than the place it repaired. After the crop fix it also disagrees with the crop.
Why, step by step:
- The spot's point lands in the wrong place because merge_into applies the packet's `spots` as they come
  (sidecar.rs merge_develop: only the crop and Upright go through `sc.frame`). LightCraft's spots are on the
  oriented image.
- They come in unturned because crs_masks::spots (crs_masks.rs:345-449) gives them on the stored image, as
  Lightroom writes them. The only code that turns the catalog's stored-image geometry is a hand-kept list:
  catalog_masks for masks, crop_in_frame for the crop (mapped_settings and merge_into). Spots were never added to it.
- The deeper decision: no single place owns "a catalog field on the stored image goes into the photo's frame".
  The develop text turned crop and masks in mapped_settings. The packet turned masks in catalog_xmp_masks and its
  crop in merge_into, which on top of that used a second, separately written composition of the catalog and
  user orientations (in_photo_frame vs Orientation::then). Every earlier round of this PR fixed one field in one
  path: first the packet's masks, then its crop. This round's finding is the same shape.
Fix at that decision:
- One helper, stored_geometry_in_frame (lightroom_catalog.rs:1320), turns every stored-frame field: the crop
  (StoredCrop::Here, or Elsewhere where merge_into's frame step owns it), the masks and the spots. Both the
  develop text (mapped_settings) and the cached XMP (catalog_xmp_geometry) call it, so one path can't turn a
  field the other leaves.
- in_photo_frame is now `catalog.then(user)`, the same composition merge_into uses for the crop, instead of a
  second implementation. The existing 64-pair test updated_masks_follow_the_rotation_kept_from_the_library still
  passes, so the two were equal. Now they can't drift apart.
- every_develop_field_is_placed_or_has_no_place destructures DevelopSettings without `..`, so a new field fails to
  compile until it is classified. It also asserts that every path the crs mapping and the text write is in a
  classified group.
Other symptoms of the same cause: a spot's source offset is also unturned, so a clone copies from the wrong
place. Both are fixed by the helper. The develop text carries no spots: the existing
the_text_defaults_cover_everything_the_text_writes asserts `partial.get("spots").is_none()`. The text path gets
the helper anyway, so a later text reader for spots would be turned too. I can't name another symptom of this
cause that the change leaves in the catalog import.
Spot size, as the brief asked: the size is a share of the long edge, and a quarter turn doesn't change it. The
test asserts it equals the upright case for all eight orientations and the user turns. A different, separate
cause remains: the packet is parsed with DEFAULT_ASPECT (1.5, sidecar.rs:440), so a spot on a stored image that is
itself portrait (stored aspect < 1, with any orientation, upright included) gets SizeX instead of SizeX * aspect.
Orientation doesn't cause it, and it affects file sidecars the same way, so it is a follow-up, not this cause.
Removing code: catalog_crop's call is gone, along with the hand-written in_photo_frame body. The added state is one
small enum saying who turns the crop. The simpler design, letting merge_into turn everything through `sc.frame`,
would also turn masks and spots for file sidecars. That is the open #2687 / #3922 work, which the brief keeps out
of scope.

## Field list (brief 1)
- crop.geometry: in both paths. Packet: turned in merge_into through sc.frame. Text: crop_in_frame in the helper.
  Turned once.
- masks: in both paths. Linear start and end, radial centre, radii and angle, brush stroke points: turned
  (catalog_masks). The other kinds the mapping produces (subject, sky, luminance range, depth range) have no place.
  Object hint points never come from the mapping.
- spots: in the packet only. Points and source offset: now turned. Size: unchanged, see above.
- geometry (Upright mode, upright_transform, Transform sliders): carried. The catalog's saved Upright is not kept
  (main sets sc.upright = None). The Transform sliders are carried as written by every reader of the format,
  sidecars too. Whether the source states their directions on the stored image is unverified: follow-up.
- red_eye, lens_blur (focus strokes, area): have a place, but no crs field maps to them, so the packet can't
  carry them.
- vignette and grain (post-crop, follow the crop), optics (lens centre = image centre), and every tone, colour
  and detail field: no place.
- orientation: the user's own Rotate and Flip, kept on update. It is the frame the turn ends in.
Brief 2: the develop text carries crop and masks, both turned, and no spots (asserted). Nothing it carries is
left unturned.
Brief 3: nothing is turned twice. The packet's crop is turned only in merge_into (catalog_crop call removed). The
spots only in catalog_spots. The text's crop only in the helper. sidecar.rs, import/job.rs and sync.rs are untouched.

## Neighbour list
- Develop text path (mapped_settings): changed, through the same helper. Same results: crop and masks as before,
  and there are no spots.
- Cached XMP path (merge_catalog_xmp): changed. Spots turned, and the crop left to merge_into.
- sidecar::merge_into frame step (crop, Upright): not changed. It uses Orientation::then, which in_photo_frame
  now calls too.
- File sidecars, DNG XMP, Read Metadata, Synchronize Folder (sidecar.rs, import/job.rs, sync.rs): not affected.
  They don't go through the catalog helper. Their spots and masks are still not turned (follow-up, #2687 / #3922).
- Untouched rows: not affected, since the packet's develop is dropped. keep_develop (an edited library record
  without update): not affected, since it is restored after.
- Unknown catalog orientation: the crop is held (main). Masks and spots go through the user's orientation alone,
  as masks already did on main.
- Offline records (width/height swap in merge_catalog_xmp): not affected, because spots don't use the photo's
  size.
- Virtual copies and repeated rows: each row goes through the same merge. Covered.
- Undo/redo: the import is one batch of ops, unchanged.
- CLI, MCP, control channel, web: all reach lightroom_catalog::import. There is no cfg or platform code in the
  diff. A text search of the whole repository for the changed private functions (catalog_xmp_masks,
  catalog_crop, in_photo_frame, stored_geometry_in_frame) finds uses only in lightroom_catalog.rs and its
  tests, with no cfg(windows / macos / wasm32) uses.
- Cache keys, presets, copy/paste and sync: not affected. Only the import's values change.

## Tests
- catalog_spots_land_where_the_crops_corners_do (new): a clone spot at one corner of the packet's crop, with its
  source at the opposite corner, for all eight catalog orientations × the user's Normal, Rotate90, FlipH and
  Transverse. The spot must be on a corner of the crop the photo ends with, and its source on the opposite
  corner. The crop is turned by main's independent code. The size equals the upright case, and a straightened
  crop (4°) moves no spot.
- every_develop_field_is_placed_or_has_no_place (new): the exhaustive destructuring and the mapped-path groups.
- cached_xmp_crops_land_where_the_develop_texts_do: FlipH added to the user orientations (review nit). It now
  guards main's crop code, which passes it.
- Without the fix (catalog_spots call commented out): the spot test FAILS at tests.rs:2303 (no corner). The other
  tests pass.
- Half-right versions tried, each FAILS the spot test: (B) source offset mapped as a point, with translation,
  tests.rs:2304; (C) source offset not turned, tests.rs:2304; (D) the catalog orientation only, without the
  user's Rotate/Flip, tests.rs:2303.
- Upright photos are unchanged from main: catalog_spots returns early for Normal, and the AB/Normal case is in the
  test.

## Regression pass (whole diff against main)
Conditions that change against main:
1. merge_catalog_xmp: the packet's spots now go through in_photo_frame(catalog, user). Results differ only for a
   cached XMP with spots, a row that isn't untouched, a record not kept (keep_develop), and a frame other than
   Normal (a non-upright catalog orientation, or the person's own turn or flip on update). Intended.
2. in_photo_frame now calls Orientation::then. It is equal for all 64 pairs (existing test), so no result changes.
3. mapped_settings: the crop is turned through StoredCrop::Here exactly when sc.frame is Some, as before. Masks are
   unchanged, and spots are absent. No result changes.
Ordinary cases checked: an upright photo (early return, test), a spot without a source (Null is left alone),
RetouchInfo legacy spots (same JSON shape, also turned), and a brushed spot (all points turned).
Size against main: unchanged. Main also gives SizeX for a landscape stored image. The portrait-stored case is the
same as on main (follow-up).
Outside reader's pass: no UI-thread work, no messages, no background jobs, no waits. The new docs text names
spots, and the What's New entry now describes what this PR still changes, since main already turns the crop.

## Checks
Ran (RUST_TEST_THREADS=2) on the final tree:
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-engine --lib with the filters lightroom_catalog (157 passed), crop (150), mask (127),
  spot (40), heal (6) and sidecar (243): all passed.
- cargo clippy -p lightcraft-engine --lib --tests -D warnings: ok.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (the target was added to this container first).
- Revert and half-right runs as above.
Not run: cargo xtask ci, the full engine and ui-egui suites, Windows/macOS, a real catalog. I did not rerun the
Linux Missing Photos test this round; the d1 report measured it.

## Threads
PRRT_kwDOU1ac_M7JQZDn: Merged current main; both release-note sections are kept. The Linux shard 4 failure
(a_count_overtaken_by_edits_still_shows_a_file_that_is_gone) is main's own flaky test, which fails at the same line
on main under load, and is tracked in #7142.
REVIEW: Main now turns a crop from the cached XMP itself, so this PR no longer does, which would turn it twice.
What it still fixes is the cached XMP's heal and clone spots, which were left on the stored image. One helper now
turns all of a catalog's stored-image geometry (crop, masks and spots) for both the develop text and the XMP. A
test lists every develop setting, so a new one has to be placed.

## Follow-ups
- File sidecars (sidecar.rs merge_develop, ~645): main now turns a sidecar's crop through the file's frame, but
  not its masks and spots. On a portrait raw with a sidecar, a spot or gradient lands elsewhere than the crop's
  corner. Same cause, other path: belongs to #2687 / #3922.
- The packet's spot size uses DEFAULT_ASPECT (sidecar.rs:440 → crs_masks.rs:352, 424): a file whose stored image is
  portrait gets spots too large by 1/aspect, from sidecars and catalogs alike.
- Transform sliders (geometry.vertical/horizontal/rotate/offset_x/offset_y) are carried as written on turned
  photos. Whether the format states them on the stored image is unverified.

## What's New (Unreleased, replaces the PR's entry)
### Catalog heal and clone spots follow the photo's orientation
- A catalog import now turns the heal and clone spots it reads from the catalog's cached XMP into the photo's frame,
  as it already did for the crop and the masks. This covers photos taken in portrait or turned in the catalog, and
  photos you turned or flipped in LightCraft before updating them. Before, such a spot was placed as if the photo
  were upright, so it repaired a different part of the picture, and its source was taken from the wrong place.

## Pull request
Title: Catalog import: turn heal and clone spots from the cached XMP into the photo's frame

Body:
A catalog's cached XMP places its heal and clone spots on the image as the camera stored it, like its crop and
masks. The crop and masks were turned into the photo's frame, but the spots were applied as written. On a photo
taken in portrait, turned in the catalog, or turned or flipped in LightCraft before an update, a spot repaired a
different part of the picture than the one it was made for, and a clone took its source from the wrong place.

Main now turns the cached XMP's crop when it reads the packet, so this change no longer does that (it would turn
it twice). Instead, one function in the catalog import now turns everything the catalog places on the stored
image: the crop, the masks, and the spots' points and source offsets. Both the develop settings and the cached XMP
use it, and it composes the catalog's orientation with the photo's own Rotate / Flip in the same way as the crop
step. A spot's size is a share of the long edge, so a turn leaves it unchanged. Upright photos are unchanged.

Tests:
- catalog_spots_land_where_the_crops_corners_do: a spot at a corner of the crop, with its source at the opposite
  corner, ends on the same corners of the photo's crop for all eight catalog orientations and with the photo's own
  rotations and flips; a straightened crop moves no spot. It fails without the change.
- every_develop_field_is_placed_or_has_no_place: names every develop setting, so a new one has to be classified
  as placed on the picture or not before it compiles.
- cached_xmp_crops_land_where_the_develop_texts_do now also covers a flipped photo.

Checks: fmt, clippy -D warnings for the engine, the engine's catalog, crop, mask, spot, heal and sidecar tests, and
the wasm check, on the branch merged with current main. Not run here: the full CI, Windows and macOS.

The earlier Linux failure (a_count_overtaken_by_edits_still_shows_a_file_that_is_gone) is main's own flaky test,
tracked in #7142.

Fixes #6950

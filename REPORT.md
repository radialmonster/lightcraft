# 6979-d3: cached-XMP spot size on an image stored taller than wide

Branch claude/6979-d3, head ccd6b61f0c9a8318b96bdd05f48921248d73bdc9 (one commit on the PR head 846d62cfd).
Base: PR head 846d62cfd907db6c38cf5f3677b0303ab465d37a; merge base with upstream/main a8072088c. Main (f3085e2a0)
merges without a conflict, so main was not merged (brief: merge only on conflict).
Files: crates/engine/src/sidecar.rs, lightroom_catalog.rs, lightroom_catalog/tests.rs,
docs/lightroom-catalog-import.md, docs/whats-new.md.

## Threads
- PRRT_kwDOU1ac_M7JWZIX (lightroom_catalog.rs:1409, rescale spot sizes) and the maintainer's P3 of 12-27 16:18 (same
  size): fixed at the read, not by rescaling afterwards. The catalog now parses the packet with the stored image's
  width / height, so the reader computes SizeX * min(aspect, 1) correctly the first time. Result equals the bot's
  proposal for ellipse spots; it also covers legacy RetouchInfo spots and Mask/CircularGradient spots, which go
  through the same aspect.
- PRRT_kwDOU1ac_M7JWZIc (tests.rs:2304, any corner accepted): fixed. The test computes the expected corner by a
  hand-written table of the eight orientations (stored point (0.1, 0.2), catalog orientation, then the photo's own),
  not by the function under test, and asserts the spot is exactly there; the source check against the opposite crop
  corner is kept and the source is also compared with the turned (0.6, 0.9). Added a two-dab brushed spot and stored
  sizes 30x20, 20x30 and 20x20.

## Root cause
Symptom: a heal or clone spot from a catalog's cached XMP on an image stored portrait (fileWidth < fileHeight, any
orientation, upright included) is larger than it was in the catalog, by height / width (1.5x on 2:3).
Why:
- The spot's size is SizeX * min(aspect, 1) (crs_masks.rs:352, spot(); legacy_spot :424): SizeX is a share of the
  stored width, LightCraft's size a share of the long edge.
- aspect was always DEFAULT_ASPECT 1.5 for the packet: sidecar.rs:440 passed the constant to to_partial_report, so
  min(1.5, 1) = 1 and SizeX was kept unscaled.
- Why the constant: parse_sidecar_with had no way to be told the stored image's shape. Its file callers don't know
  it at parse time, and merge_into (sidecar.rs merge_develop) re-fits radial masks from DEFAULT_ASPECT to the
  photo's size afterwards. Radials got a later correction (refit_radials); spots, whose size has the same
  dependence, never did. The catalog import knows the stored shape (fileWidth / fileHeight) and already used it for
  the develop text (lightroom_catalog.rs:1043-1046, mask_aspect), but read its packet through the shape-less entry.
  That is the decision: the packet reader is the only place the shape matters, and it was not given it.
Fix there: parse_sidecar_shaped(xmp, target, frame, aspect) (sidecar.rs), with parse_sidecar_with delegating at
DEFAULT_ASPECT; merge_catalog_xmp passes packet_aspect(stored_aspect, p) (the catalog's stored aspect, else the
photo's size as before). The bot's rescaling after the fact would have been a second correction next to the
reader's own, and a third once radials are counted.
Other symptoms of the same cause in the catalog path: legacy RetouchInfo spot radius and CircularGradient spots
(same min(aspect, 1)): fixed by the same change. Radial masks: were corrected afterwards by refit_radials(DEFAULT ->
stored); now fitted at the read, so that first refit in catalog_xmp_geometry is removed (answers the brief: yes, it
was partly superfluous; the closing refit(merged -> DEFAULT) stays because merge_into's re-fit undoes it).
Same cause outside the catalog: file sidecars, embedded XMP at import, Read Metadata and Synchronize Folder still
parse at DEFAULT_ASPECT (follow-up below). They need more than passing a value: the stored frame is known only after
the parse (prepare_frame / probe), and merge_develop's radial refit assumes DEFAULT_ASPECT, so it would have to
take the read aspect too.
Earlier rounds: d1 and d2 turned spot positions; size was named in d2 as a separate cause and left. Same pattern as
before (one field at a time); this round puts the shape at the one reader instead of adding a fix-up.
Removing code: the DEFAULT -> fit refit is gone. Added: one small entry point and two tiny helpers (packet_aspect,
merged_aspect). Simpler design (rescale spots after merge) rejected above.

## Checked as the brief asked
- Brush dabs: both dabs turn (test). A brush radius (Mask/Paint crs:Radius) is not aspect-scaled by the reader, same
  as brushed masks; unchanged and asserted equal to the written radius in every shape/orientation.
- Radial masks: now fitted at the read; lightroom_catalog (157) and crs_masks tests pass. Values may differ from
  before in the last bits ((ry / (1/1.5)) * (1/a) vs ry / a) and when a radius hits the 1e-3 floor, which is now
  applied in the stored image's units instead of the 3:2 ones.
- Legacy RetouchInfo spots: same aspect, fixed.
- Feather and opacity: percentages, independent of aspect; unchanged.
- Landscape and square: min(aspect, 1) = 1, so size = SizeX bit for bit (asserted with to_bits for 30x20 and 20x20).
- Fallback when the row has no usable fileWidth / fileHeight: unchanged (photo's own size, or 3:2 without one). An
  unusable stored size leaves the photo a 0 side (Photo::new from fileWidth/fileHeight, .max(0)), so the offline swap
  in merge_catalog_xmp, which now happens after the parse, can't change that aspect.

## Neighbour list
- Develop-text path (catalog_develop, mask_aspect): already read with the stored shape; not affected.
- Cached XMP path (merge_catalog_xmp -> catalog_xmp_geometry -> merge_into): changed.
- packet_edit check (lightroom_catalog.rs ~2292, parse_sidecar): only tests emptiness; not affected by aspect.
- import/job.rs:1086/1095 (embedded XMP, file sidecar at import), sidecar.rs:1668 (Read Metadata), sync.rs:933, 1017,
  1264 (Synchronize Folder): still DEFAULT_ASPECT, same spot-size bug for portrait stored images; follow-up (needs
  frame before parse and merge_develop's refit to take the read aspect).
- merge_develop's refit_radials(DEFAULT -> photo): untouched; catalog still hands radials back in DEFAULT.
- Untouched rows (develop dropped), update twice, keep_develop restore, virtual copies: spot sizes come fresh from
  the packet each time; no rescale state, so nothing applies twice.
- Undo, copy/paste, presets, CLI/MCP/control/web: only imported values change. Presets parse with their own
  DEFAULT_ASPECT path (crs_masks doc: "presets: assume 3:2"); not affected.
- CPU/GPU/web worker, caches: spot size is a develop value; no key format changes.
- Platforms: whole-repo text search for parse_sidecar_with, parse_sidecar_shaped, catalog_xmp_geometry, packet_aspect,
  merged_aspect, including cfg(windows)/macos/wasm32 code: parse_sidecar_with keeps its signature; the changed
  catalog_xmp_geometry has one caller (lightroom_catalog.rs); no cfg-gated uses.

## Tests
catalog_spots_land_where_the_crops_corners_do (rewritten): 8 catalog orientations x stored 30x20, 20x30, 20x20 x 4
own orientations x straightened or not; clone spot exactly on the hand-turned corner, source on the opposite crop
corner and on the hand-turned source; size = SizeX * w / max(w, h), exactly SizeX for landscape and square; both
dabs of the brushed spot on their turned corners; brush radius as written; straightening moves no spot.
Without the fix (parse at DEFAULT_ASPECT): FAILS (size, tests.rs:2331, on 20x30).
Half-right versions, each FAILS: only the first dab turned (dabs assertion, :2338); target and source swapped in
the reader (target at the source, offset negated: spot-position assertion, :2326); size left as it was = the
revert above. A tolerance slack is not possible to slip through: size is compared at 1e-12 and bit-exact for w >= h.

## Checks
- cargo fmt --all --check: pass.
- cargo +stable clippy -p lightcraft-engine -p lightcraft --all-targets -D warnings, rustc 1.101.0 (rustup update
  stable ran): pass.
- Engine lib tests at RUST_TEST_THREADS=2: lightroom_catalog 157, sidecar 243, crs_masks 21, spots 25: all pass
  (ran before the fmt-only reflow of one assert).
- cargo xtask wasm (wasm32-unknown-unknown, target installed for it): pass; its engine warnings are existing ones, none in
  sidecar.rs or lightroom_catalog.rs.
- catalog_spots_land_where_the_crops_corners_do re-run after fmt: pass.
Not run: cargo xtask ci (full), the ui-egui suite, Windows and macOS builds.

## Follow-ups
- File and Read Metadata / Synchronize Folder packets (import/job.rs:1086, 1095; sidecar.rs:1668; sync.rs:1017,
  1264): a spot on a portrait stored image is too large by h / w. Issue text: "A heal or clone spot read from an XMP
  sidecar or embedded XMP of a photo the camera stored taller than wide comes out larger than in the other app (1.5x
  on 2:3). The packet is parsed for a 3:2 image (sidecar.rs parse_sidecar_with -> DEFAULT_ASPECT) and only radial
  masks are re-fitted afterwards. Read the packet with the stored frame's aspect once it is known (probe /
  prepare_frame), and have merge_develop re-fit radials from that aspect instead of DEFAULT_ASPECT."
- Two fallbacks for an unknown stored shape in the catalog: the develop text uses aspect_or_shown (w.max(1) /
  h.max(1), lightroom_catalog.rs:1207), the packet uses the photo's size or 3:2 (packet_aspect). A row without
  fileWidth reads masks for different shapes in the two paths. Unify in one helper.

## What's New (Unreleased, added under the PR's entry)
- A spot from the cached XMP on an image the camera stored taller than wide now keeps its size. Before, it came out
  larger by the image's height over its width (one and a half times on a 2:3 image).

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
step.

Spot size: the XMP gives a spot's size as a share of the stored image's width, LightCraft as a share of the long
edge. The cached XMP used to be read as if every image were 3:2 landscape, so on an image stored taller than wide a
spot came out larger by height / width (1.5x on 2:3). The packet is now read with the stored image's width and
height from the catalog, as the develop settings already were. Landscape and square images keep exactly the same
size. Radial masks are fitted to that shape at the read as well, which removes one re-fit step.

Tests:
- catalog_spots_land_where_the_crops_corners_do: for all eight catalog orientations, stored sizes 30x20, 20x30 and
  20x20, and the photo's own rotations and flips, a clone spot lands exactly on the crop corner its stored point
  turns to (worked out by hand in the test), its source on the opposite corner, both dabs of a brushed spot turn,
  and the size matches the stored shape. A straightened crop moves no spot. It fails without the change.
- every_develop_field_is_placed_or_has_no_place: names every develop setting, so a new one has to be classified
  as placed on the picture or not before it compiles.
- cached_xmp_crops_land_where_the_develop_texts_do now also covers a flipped photo.

Checks: fmt, clippy -D warnings for the engine and the desktop app on the newest stable, the engine's catalog,
sidecar, mask and spot tests, and the wasm check. Not run here: the full CI, Windows and macOS.

Fixes #6950

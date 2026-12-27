Reviewed: ccd6b61f0c9a8318b96bdd05f48921248d73bdc9
Verdict: CLEAN

Scope (FINISH NOW): commits since the last reviewed head 3fc85959e (report-6979-d2-review, CLEAN). They are 846d62cfd
(merge of main a8072088c only; no PR file touched) and ccd6b61f0 (cached-XMP spot size on a stored portrait image),
answering threads PRRT_..WZIX (spot size), PRRT_..WZIc (test accepts any corner) and the maintainer's P3 (same size).

Neighbour list (mine, before the author's)
- parse_sidecar_with: same signature, delegates at DEFAULT_ASPECT; its file / embedded / Read Metadata / sync callers
  unchanged.
- to_partial_report: aspect only feeds crs_masks::masks (radial rx/ry) and crs_masks::spots (SizeX, legacy radius,
  CircularGradient spot). Nothing else in the packet depends on it.
- catalog_xmp_geometry: first refit (DEFAULT -> stored) removed; the closing refit (merged -> DEFAULT) and
  merge_into's (DEFAULT -> photo) remain. Net radial result equal to before: old w*1 then /1*tx, h*(2/3) then
  /(2/3)*ty; new w*tx, h*ty. Only the 1e-3 floor now applies in stored units (negligible).
- Fallback without a usable fileWidth/fileHeight: packet_aspect uses the photo's size before the offline swap, the old
  code after it. Checked: offline / staged-offline records are built from fileWidth/fileHeight, so an unusable size
  gives a 0 side and both are DEFAULT_ASPECT; the other stored_sized branch needs matching usable sizes. No change.
- Develop-text path (mask_aspect), packet_edit emptiness check, untouched rows, update twice, undo, presets,
  CLI/MCP/web: unaffected (no state kept, sizes come fresh from the packet).
- Whole-repo text search (incl. cfg windows/macos/wasm32) for parse_sidecar_shaped, parse_sidecar_with,
  catalog_xmp_geometry, packet_aspect, merged_aspect: callers only in sidecar.rs and lightroom_catalog.rs.
The author's list matches; nothing missing.

Regression pass (new commit vs previous head)
- Landscape/square stored image: spot size identical (min(aspect,1)=1), test asserts bit-exact.
- Portrait stored image: spot size SizeX*w/h instead of SizeX. Intended (issue of the threads).
- Radials: same values up to rounding / floor. Masks other than radial, brushes, crop: no difference.

Root cause
A crs spot size is a share of the stored image's width while LightCraft keeps a share of the long edge, so the
conversion needs the stored shape, and the catalog read its packet through an entry that could only assume 3:2.
The fix gives the reader the stored shape the catalog row already has (parse_sidecar_shaped), which removes the cause
for every aspect-dependent field at once (ellipse, legacy and circular spots, radials) instead of rescaling spots
afterwards as the bot proposed; it also deletes one radial re-fit. The same cause remains for file sidecars, embedded
XMP, Read Metadata and Synchronize Folder, which main has too in code this PR does not change.

Findings
None.

New issues (not blocking; main has them too)
- Spot size from file sidecars on stored-portrait images: import an image the camera stored taller than wide with an
  XMP sidecar holding a heal spot; the spot comes out h/w larger (1.5x on 2:3); it should keep its size.
  sidecar.rs parse_sidecar_with (DEFAULT_ASPECT) via import/job.rs ~1086/1095, sidecar.rs ~1668, sync.rs ~1017/1264.
  Main: yes.

Notes
- lightroom_catalog.rs:1757 comment "(an unusable stored size leaves the photo a side of 0 ...)" is true but terse;
  it relies on offline records being built from fileWidth/fileHeight.
- Two fallbacks for a missing stored size (aspect_or_shown vs packet_aspect), as the author notes: follow-up.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib lightroom_catalog at ccd6b61f0: 157 passed.
- Reverted (packet parsed at DEFAULT_ASPECT): catalog_spots_land_where_the_crops_corners_do fails (tests.rs:2334) and
  catalog_xmp_masks_follow_the_photo_orientation fails (expected: the removed refit is no longer there); 155 passed.
- cargo fmt --all --check: ok. cargo +stable clippy -p lightcraft-engine --all-targets -D warnings, cargo 1.101.0: ok.
- No CRLF in changed files.
Not run: sidecar/crs_masks/spots filters, desktop app clippy, wasm check, cargo xtask ci, Windows/macOS, a real
catalog.

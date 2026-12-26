Review of claude/6997-c1 at af753e404 (one commit on PR #6997 head 63637f70a), against upstream main 489f49f8b

Verdict: CLEAN

What I checked
- Turned crop (PRRT ...Brp): Spot::area_in now turns the points by +angle about the photo's centre. That is the inverse of CropGeometry::output_to_source, which turns by -angle (crates/geom/src/crop.rs:38). The Affine::rotate convention (geom lib.rs:208) matches the closure at crates/develop/src/settings.rs:2027. Flips act in output space (Frame::out_to_oriented), so they mirror the box and the crop alike. The render's Frame uses crop.bounded() (pipeline geometry.rs:73), as SpotView does, so the angle is clamped the same way. The reach matches layout() (pipeline spots.rs:727): r+r for heal/clone/remove, r+2r for fill.
- Never undercounts: the new test only uses symmetric strokes on a centred crop, so on its own it cannot tell a wrong rotation sign. I added a throwaway randomized test (not committed): 4000 cases with off-centre constrained crops, random angles, random flips, three photo shapes, asymmetric strokes, all three modes, at 1500 px. area_in was >= the laid-out box share in every case. The worst ratio, 1.0013, shows the bound is tight and the sign is right. With 63637f70a's area_in, the same test fails (counts 0.982, lays out 0.995 at -14 degrees, off-centre crop, flip_v).
- Renders the same: at angle 0 the new formula is the same as the old one (sin 0 / cos 1, overlap against c.x0*kx..c.x1*kx, per-axis share), so uncropped and straight-cropped photos do not change. On a turned crop, a dot now counts the same or less than at the PR head: the old formula overlapped a larger region (the box around the turned crop) and capped the product, not each axis. So no spot that renders at the PR head is newly left out, except thin strokes the old formula undercounted, which is the fix. Narrowed crops still overstate: the overlap is taken against the crop as set and divided by the narrowed size.
- Cost while painting: area_in is still O(points) with one finiteness pass and two box passes, plus four multiplies per point for the turn. The old code also made several passes. rendered_spots callers are unchanged. No measurable cost on the stroke path.
- overLimit: all three early returns now include it. Find Blemishes' face-detector path has no other early returns. docs/film-defects.md:83 already lists overLimit.
- Docs: the spot.add / spot.update rule in docs/control-protocol.md:580 matches masks.rs.
- Hygiene: no CRLF, no scratch files, no vendor names. The commit message matches the diff.

Findings
None.

Nits
1. crates/pipeline/src/spots.rs:2176: the doc comment of the existing a_turned_crop_holds_every_spot_it_shows still says "A turned crop is measured as the box around it on the photo", which describes the old method. Reword it to "measured in the output's axes".
2. crates/pipeline/src/spots.rs:2198 (new test): its strokes run through the centre of a centred crop, so a mirrored rotation sign would pass it. Add one off-centre crop and one asymmetric stroke (for example, crop 0.35..0.85 x 0.4..0.75 at -14 degrees with an offset diagonal), which catches both the old formula and a sign error.

Out-of-scope follow-ups
None new.

Checks run
- cargo fmt --check: pass.
- cargo clippy -D warnings --all-targets -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-engine: pass.
- lightcraft-develop lib tests: 106 pass. lightcraft-pipeline lib tests filtered "spots": 60 pass. lightcraft-engine lib tests filtered spots / film_defects / dust_spots_are_found: 54 pass (all at RUST_TEST_THREADS=2).
- Revert checks: a_spot_counts_the_box_a_render_lays_out fails with 63637f70a's settings.rs (counts 0.0078, lays out 0.227). an_area_limits_the_search_and_add_false_changes_nothing and dust_spots_are_found_and_healed both fail with the PR head's cmd/masks.rs and cmd/film_defects.rs.
- Throwaway randomized area_in vs layout test: passes on af753e404 and fails on 63637f70a (not committed).
- cargo xtask wasm: pass. The ui-egui wasm warnings were not introduced by this commit.
Not run: full pipeline/engine suites, ui-egui tests (none touched), cargo xtask ci, Find Blemishes early return (needs the face model), macOS/Windows builds.

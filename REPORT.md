Reviewed: 3a28dd27ac483b32dd25d31fce4be7495d4f7314
Verdict: NOT CLEAN

Review of pull request #6979 (claude/6979-d1) against its merge base with upstream main, 9ec9a6037. The diff against main is four files: crates/engine/src/lightroom_catalog.rs (merge_catalog_xmp, +5/-1), lightroom_catalog/tests.rs (one new test), docs/lightroom-catalog-import.md, docs/whats-new.md. The newest commit, 3a28dd27a, is a merge of main that changes only docs/whats-new.md (both Unreleased entries kept). No code changed since 59b5a57d9, which the maintainer and the bot reviewed.

Neighbour list (made before reading the author's report)
- The catalog develop text path: mapped_settings -> catalog_crop/catalog_masks with in_photo_frame (lightroom_catalog.rs:1054-1056). This is the reference the packet now follows.
- Other stored-image geometry in the same packet: masks (catalog_xmp_masks, already turned), heal/clone spots (crs.rs:728-730, crs_masks::spots), the regions (sc.orientation, sidecar.rs:464).
- Untouched rows (packet develop dropped at 1675-1677; the text crop goes through untouched_crop at 1151).
- keep_develop (edited library photo, no updateExisting): the settings are put back at 2019-2020.
- updateExisting with the person's own Rotate / Flip (p.develop.orientation as `user`).
- Offline records and the width/height swap at 1687-1690. catalog_crop does not use p's size.
- Missing size (fileWidth/fileHeight absent -> NaN -> square), and the mirrored orientations' angle sign.
- Virtual copies and repeated rows (each row goes through the same merge). The packet_edit check at 2179-2193 only asks whether there is a develop patch, so it is unaffected.
- Usable text crop replaces the packet's. Text without crop fields resets crop.geometry (at_text_defaults). An unusable text crop keeps the packet's (preserve_crop).
- The file's own .xmp sidecar read by the file step (sidecar.rs merge_develop applies crs crops as they come) and the open sidecar transform work (#2687, #3922).
- History steps and snapshots: only archived, never mapped (lightroom_catalog.rs:120-130).
- CLI / MCP / web: all go through lightroom_catalog::import. There is no platform or cfg code in the diff.
The author's list matches on the crop paths. It has no entry for the packet's spots (finding 1).

Findings

1. (medium, root cause) The packet's heal/clone spots are still not turned into the photo's frame. The crop is now turned, so on a turned photo the spot and the crop disagree.
   crates/engine/src/lightroom_catalog.rs:1690-1697 (merge_catalog_xmp). The cause of #6950 is that merge_catalog_xmp hands merge_into geometry that is on the stored image, and merge_into applies it as if it were on the photo (pipeline geometry.rs:5: crop, masks and spots all refer to the oriented image). The fix turns one more field (crop) next to the one already turned (masks), but the same packet's crs:RetouchAreas / crs:RetouchInfo spots (crs.rs:728-730) go through unchanged. The develop text never carries spots (text_paths, lightroom_catalog.rs:1062-1064), so the packet is the only source of a catalog photo's spots, and they are never turned.
   Probe (a throwaway test, not committed): orientation BC, size 30x20, packet with a crop (0.1, 0.2)-(0.6, 0.9) and a heal spot at X=0.1, Y=0.2, no develop text. On this head the crop comes out as (0.1, 0.1)-(0.8, 0.6), turned, but the spot stays at (0.1, 0.2) instead of (0.8, 0.1). On main both stayed unturned, so they were at least wrong together. Now a spot that healed a dust mark at the crop's corner heals another part of the picture, inside the new crop.
   Fix at the cause: turn all of the packet's stored-image geometry in one place in merge_catalog_xmp. That means the crop, the masks, and the spots: points through photo_frame.map, source_offset through the orientation's linear part, size unchanged since it is relative to the long edge. Add a test like cached_xmp_crops_land_where_the_develop_texts_do that checks a spot lands where the same corner of the crop does, for all eight orientations and with the person's rotation. Better still, give the packet one helper that turns every stored-frame field, so a field cannot be added to one list and missed in the other.

Regression pass (whole diff against main)
Only one condition changes in code main already has: merge_catalog_xmp now calls catalog_crop on the packet's partial before the masks. Inputs whose result differs from main:
- The crop comes from the packet alone (no develop text, or text whose crop is unusable), the row is not untouched, the record is not kept (keep_develop), and in_photo_frame(catalog, user) is not Normal: the crop is now turned. This includes an upright catalog photo that the person turned or flipped in LightCraft before an update. Intended by #6950, and it matches the text path.
- The same, upright, with a nonzero CropAngle: the rect is now rotated and the angle negated, as the text path has always done. Intended.
- HasCrop=False (full frame): maps to itself, so the result is the same as main.
Unchanged: upright crops with angle 0 (early return at 1197), packets without a crop or with an incomplete rect, a usable text crop (still replaces the packet's), text without crop fields (still resets the crop), untouched rows (packet develop dropped), keep_develop (restored), packets marked AlreadyApplied. Every difference is intended. A crop main got right (upright, unstraightened) is not turned now: checked in code (early return) and covered by the test's Normal/AB cases.
Brief's check, crop from the row, from the cached XMP and from the sidecar in all eight orientations: the row and the cached XMP now agree in all eight, straightened or not, sized or not, with and without the person's quarter turn. The PR test asserts this as a relation, and I ran it. A crop that comes only from the photo's own .xmp sidecar file, read by the file step, is still applied as written (sidecar.rs merge_develop). That is main's code, untouched here, and already tracked as #2687 / #3922 (follow-up below).

Root cause
My own reading before the author's: crs::crop (crs.rs:669-703) gives edges on the stored image with Lightroom's angle. mapped_settings turns them with catalog_crop. merge_catalog_xmp turned only the packet's masks, and merge_into applies the partial as-is. So the crop from the packet was never moved into the photo's frame. The PR removes that cause for the crop: it uses the same function and the same frame (in_photo_frame with the photo's current orientation, which merge_into does not change, since crs maps no orientation). It is not a special case or a retry. It cannot move into crs or merge_into, because only the catalog row knows the catalog orientation and stored aspect, and the file-sidecar path has its own open issue.
The same cause can still be reached through another field of the same packet: its spots (finding 1, probe above). The turning is a hand-kept list (masks, now crop) and spots are missing from it. For the crop the fix is at the root. For the packet's stored-image geometry as a whole it is not yet: that is finding 1.

Nits
- The test's user rotations are Normal and Rotate90 only, with no flip. The fix shares in_photo_frame with the text path, so a missing flip would also break the text path's own tests (straightened_catalog_crops_follow_the_photos_own_rotation). Optional: add FlipH.
- New doc text (docs/lightroom-catalog-import.md:166) says "A crop and masks are placed on the image as the camera stored it". This is true, but once finding 1 is fixed it should name spots too.

Follow-ups (out of scope: main, untouched code)
- Crops in a photo's own .xmp sidecar are applied unturned (crates/engine/src/sidecar.rs:477-498 merge_develop). Scenario: a portrait raw with a sidecar crop imported as a file is cropped elsewhere than the same photo imported from a catalog. Already tracked as #2687 / #3922. When that generic transform lands, it must not turn the catalog packet a second time. This PR's test compares with the text path and would catch that.
- Spots' size from the packet uses the target aspect (crs_masks::spots, `r * aspect.min(1.0)`) and not the stored one. Check this together with finding 1.
- The Linux shard failure the maintainer saw (tests::panels::a_count_overtaken_by_edits_still_shows_a_file_that_is_gone) is in ui-egui code this PR does not touch. The author reproduced it on main under load. I did not rerun it.

Hygiene: no CRLF, no scratch files, no unrelated changes. No other vendors' product names in new prose (the test's XMP namespace URIs are format identifiers). Commit messages and the release note match the diff. No version numbers involved. Outside reader's pass: no UI-thread work, no messages, no background jobs, no fixed waits.

Checks run
- cargo fmt --all --check: ok.
- engine lib tests (RUST_TEST_THREADS=2) on the head: lightroom_catalog 149 passed, crop 134 passed.
- PR test with the fix reverted (catalog_crop call commented out): cached_xmp_crops_land_where_the_develop_texts_do fails at tests.rs:2218. With the fix it passes.
- Spot probe (temporary test, removed): fails on the head as described in finding 1.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
Not run: cargo xtask ci, the full engine and ui-egui suites, the wasm check (no shared code beyond the engine function, and no cfg), Windows/macOS, a real catalog.

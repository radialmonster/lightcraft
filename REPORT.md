# 6942-d11

Branch claude/6942-d11. Head 714c9abf54d1f56308f4c9a21b8d0594daacec46 = claude/6942-d10 (1d8d473e7, reviewed CLEAN) plus one merge commit of upstream main b51c8c56f6901ddbf58f998a14db821113f86b4f. Old merge base e8d58db2d. No other change.

## Conflicts and how each was settled
- crates/engine/src/files/load.rs, two hunks.
  - Main (148eacff0, 6be6bae08, 88a678ce1: measured looks for the X-T4) added look_camera_rgb and a doc comment above load_bytes_now. The PR added the test helpers load_vec_within and load_vec_reduced_within there. Both kept.
  - The first line of load_bytes_now: main made it `let (dcp, for_look) = (with.dcp, with.for_look);`. The PR kept `let dcp = with.dcp;` and added may_reduce and the admit closure below it. Result: main's line, then the PR's lines.
  - Main's other load.rs changes merged on their own (the look model, fujifilm_dynamic_range, camera_rgb in the colour model).
- crates/raw/src/convert.rs, one hunk in decode_in.
  - Main (81bb93fb1, 30b23a896, 9ac7b1889: Sony RX1R M3) made the branch return (img, balanced_with) and passes it, with the bytes, to finish.
  - The PR made the samples go through crate::reads::decode_with(bytes, limits), the counted read under the sample cap. It also made the geometry probe skip the white-balance decode (`mode != Mode::Geometry && ...`).
  - Result: the PR's estimate_wb and read, with main's tuple. The auto-merged rest has both: reads::probe_info, `mode != Mode::Full` clears the samples, finish(bytes, &mut img, balanced_with), and decode_reduced with max_samples plus balanced_with.
- crates/sysmem/src/limits.rs, the module doc. Main (c532552b1) counts inactive and active file pages as room. The PR added the sentence on cgroup_swap. One paragraph now has main's text and then the PR's sentence. Main's code (the ["inactive_file", "active_file"] keys) and its tests are untouched.
- docs/whats-new.md: the PR's entry stays first under Unreleased. Main's entries follow unchanged.

## What of main the rules now cover
I looked for each kind of change the brief names in e8d58db2d..b51c8c56f (495 commits), in the production code of raw, codecs, engine files/memory/merge/camera_preview and sysmem, and in every other crate and app.
- New raw reads: none. Main's Sony step, finish_sony_ycbcr_wb and unapplied_ycbcr_wb, parses TIFF tags with Tiff::parse and reads no samples. It runs inside the PR's counted decode_in and decode_reduced. probe.rs's new preview_reason code uses the existing counted lightcraft_raw::probe_info. The clippy.toml rule finds no direct craft_raw read: clippy is clean.
- New decodes or picture picks: none. Main's look code (look_camera_rgb, fujifilm_dynamic_range) reads tags of a raw already decoded and admitted.
- New callers of the changed functions: one, load_vec_for_look, behind main's new fs_look_loader. It calls load_vec, which passes Ceiling::of_process(), so it is priced like every other load. In production code, main adds no caller of lightcraft_raw::decode_reduced, lightcraft_codecs::decode or decode_within, load_embedded_preview, read_size or PhotoSize::from_header.
- New memory limits: none. sysmem's change (c532552b1) is a better reading of room (active file pages), and available() keeps it. The PR's address-space and installed-memory code reads separate values.

## Root cause
Why the two sides touched the same lines:
- load.rs: both add a new input to load_bytes_now, read in its first line: main the look flag, the PR the ceiling. Both add a helper just above it.
- convert.rs: both change the one branch where a raw's samples are read. Main needs a value off the decoded raw (balanced_with). The PR needs that read to be the counted, capped one.
- limits.rs: both extend the same module doc sentence.
- whats-new: both add to the top of Unreleased.
No meaning was lost:
- The diff of this branch against main has the same added and removed lines as the d10 diff against its merge base (29 files, +2453 −108). The only difference is the limits.rs doc line: the PR's sentence now follows main's rewrapped text.
- The two diffs also differ in context lines, which are main's own code (look_camera_rgb, the tuple, fs_look_loader, the new probe exports).
- Main's new tests pass: its load.rs and files tests are within the 339 engine tests, its RX1RM3 convert tests within the 134 raw tests, and its active_file test within the 33 sysmem tests.

REVIEW: d10 (CLEAN) merged with main b51c8c56f: four conflicts, each kept both sides, no new work; main adds one loader entry (load_vec_for_look via load_vec, priced) and no new raw read, decode or limit.

## Corrections to the pull request body
None needed for this merge.

## Checks (at 714c9abf5, RUST_TEST_THREADS=2)
Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw -p lightcraft-sysmem --lib --tests -D warnings, with and without lightcraft-codecs/heif.
- Lib tests:
  - lightcraft-engine (heif), filters memory:: files:: merge:: heif heic: 339 passed, 1 ignored (pre-existing). d10 had 329; the 10 more are main's.
  - lightcraft-codecs (heif): 139.
  - lightcraft-raw: 134.
  - lightcraft-sysmem: 33, 1 ignored.
- cargo xtask wasm: passes. Its warnings are all in files this PR doesn't touch (import, immich, ui-egui).
Not run:
- clippy for the rest of the workspace. The grep for direct craft_raw reads covers the clippy.toml rule there.
- cargo xtask ci --quick, the full engine and ui-egui suites (out of memory here), and the CLI integration tests.

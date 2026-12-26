Reviewed: 6384dcbb0d55e22551b0af55939ab7b7155273dd
Verdict: CLEAN

PR #6942 at claude/6942-d5, against merge base e8d58db2d. Most care on the newest commit 6384dcbb0 (cropped HEIF coded canvas; opcode list 1/2 normalized copies). Earlier rounds (embedded-preview fallback, binned crop price, ERF/MEF single read) were checked as settled at 3f20bc2.

Neighbour list (made before reading the author's report)
- Loader paths: raw header admission (admit_file), ERF/MEF admit_raw (same raw_header, so lists are priced there too), the merged-DNG reduced copy (raw_copy_samples), the non-raw path and its thumbnail fallback (load.rs:350-352, decode_copy with image_copy_pixels).
- Raw developments: local RawImage::bin (normalizes only with list 1/2: raw/src/binned.rs:54), the whole development through craft-develop (develop_balanced_masked -> normalized, sensor/mod.rs:131 makes the list-1 sensor copy too), list 3 lens ops removed before binning.
- HEIF forms: clap crop, irot/imir only, Sony-style 1088 padding, grids, alpha, HDR (PQ/HLG), no-heif builds, AVIF (sniffed separately), unreadable containers.
- Other users of the size: merge planning (PhotoSize, read_size), CLI/MCP/web loaders (all through load_bytes_now), wasm build.

Findings
None that block. Each point is settled at its root:
- Cropped HEIF: craft-heif decode_item allocates ycc::to_rgb16 at the coded canvas (>= ispe coded size) with 4 channels when the primary has alpha (decode passes with_alpha = true), then to_declared/orient crop it. canvas_bytes = coded_w x coded_h x (3|4) x 2 is a true lower bound; max with px x 12 leaves uncropped, rotated and padded files at their old price. A refused cropped HEIF still falls back to its thumbnail (load.rs:350-352).
- Opcode lists: normalized() holds stage1 (whole data, f32) and the active-area f32 copy together, then the bin holds the area copy beside its picture and mask. The floor mosaic + max(area + binned x 13, sensor + area) matches that order; a raw without lists keeps its crop price; list 2 alone on the whole path is unchanged (12 B/px already above 4). ERF/MEF go through the same raw_header.
- Reply lines are true as written.

Tests
- a_binned_raw_with_opcode_lists_is_priced_with_its_normalized_copy: a half-right fix that drops list 1's sensor copy (sensor = 0) fails at admission.rs:497 (run here).
- a_cropped_heic_is_priced_at_its_coded_canvas: a half-right fix pricing the canvas at 1 byte per sample fails at admission.rs:684 (run here).
- Both use separate fixtures and no globals; fine at RUST_TEST_THREADS=2.

Nits
- admission.rs:494 asserts an exact floor for the plain file (mosaic + 50 x 37 x BINNED_BYTES); the rules prefer relations (e.g. equal to the pre-change price, or <= plain + small).
- The alpha channel count in heif.rs canvas_bytes is not covered: a fixture with an alpha image would catch a 3-for-4 slip.
- Every HEIF admission now runs craft_heif::probe twice (read_size, then decode_canvas_bytes), plus once more in decode_from. Cheap (container only), but read_size and the canvas could come from one probe.

Follow-ups (out of scope)
- Reduced copy price ignores the normalized copy: admission.rs:48 COPY_SAMPLE_BYTES = 4 + 12 per sample, but a copy developed whole always holds the f32 normalized area beside its picture (raw/src/lib.rs develop / craft-develop develop_balanced_masked), and with list 1 the sensor copy too. Scenario: a merged DNG copy just within raw_copy_samples is chosen while its development needs about 20 B/sample. Predates this commit.
- The author's follow-ups (AHD window over-pricing of whole Bayer loads; AVIF clap vs stored canvas) stand.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs --features lightcraft-codecs/heif --lib --tests -D warnings: ok.
- Engine lib tests with heif, filters memory:: heic opcode binned (RUST_TEST_THREADS=2): 38 passed. Codecs lib tests with heif, filter heif: 6 passed.
- Two half-right mutations above: each fails its test; sources restored.
Not run: wasm check (no shared-code change beyond codecs; the author reports it passed), full engine and ui-egui suites, cargo xtask ci, CLI/MCP e2e, GPU tests, clippy without heif.

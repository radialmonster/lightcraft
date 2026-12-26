# Review findings on #6942 (Fixes #4790)

Branch: claude/6942-r1, one commit on the PR head.
Head: 948364479 (on 2e08a554d54ea9bdc637c072b21b8586f13cf312). Base of the PR: upstream/main.
The PR branch fix/issue-4790 was not touched.

## What changed
- raw: new probe_geometry(bytes), the import probe without the white balance an ERF or MEF measures from its decoded samples. The memory check and merge planning (PhotoSize::from_header, now through PhotoSize::of_raw) use it, so checking such a file no longer decodes it first.
- engine admission: the floor is told how a file is read (Reads: Whole, Jpeg { components }, Raw { bins, reduced_copy }).
  - A raw preview is counted at full size when it can't be binned: no colour mosaic (LinearRaw), non-square pixels, a non-lens opcode left in OpcodeList3, or a preview more than about half the raw's size (binning is by 2 or more; files::bin_need is now shared with bin_factor). A binned preview counts the smallest picture binning can make, so it never counts more than binning makes (it counted the fitted size, up to about 10 % more).
  - A CMYK JPEG (4 components, read from its markers by the new lightcraft_codecs::jpeg_components) is counted at its full-size picture.
  - The ceiling reads the container's swap: memory.swap.max (v2) holds the swap down, memory.memsw.limit_in_bytes (v1) caps memory and swap together. It is never below twice the memory, as before.
- load.rs: when a thumbnail was admitted at a merged DNG's smaller copy and no copy covers it, the file is checked again at full size before the whole mosaic is decoded. load_bytes_now takes the ceiling as a parameter (the public loaders pass Ceiling::of_process()), so a test can give it a small one.
- sysmem: cgroup_swap() / cgroup_swap_at() and parse_swap, std only, on the existing cgroup walk.
- raster: get_clamped returns the default for an image with no rows or columns, and when the pixel offset would overflow (checked math, no wrapping). zip_map counts a last row that holds the overlap's width.
- docs/whats-new.md: one line (container limits).

## Revert checks (each run with the fix removed, then restored)
- raster: old get_clamped body: get_clamped_reads_a_default_from_an_image_with_no_pixels fails (zero-size literal with data read data[0]; wrapped offset read a pixel). Old row count: zip_map_of_images_of_different_sizes_combines_their_overlap fails at the size assertion.
- raw: geometry probe made to estimate the white balance: the_geometry_probe_decodes_no_samples fails.
- engine, memory_and_swap ignored: a_container_limit_on_memory_and_swap_binds fails.
- engine, fallback recheck removed from load.rs: exports_never_develop_a_dngs_reduced_copy fails (the 1024 px thumbnail is admitted under an 8 MB ceiling and decoded).
- engine, every raw preview treated as binned: a_raw_preview_counts_what_its_development_holds and a_reduced_preview_is_admitted_where_full_size_is_not fail.
- engine, CMYK counted like RGB: a_reduced_preview_is_admitted_where_full_size_is_not fails at "a CMYK JPEG is converted whole first".
- engine, binned picture counted at the fitted size: a_raw_preview_counts_what_its_development_holds fails.
- sysmem a_cgroup_swap_limit_is_read and the codecs jpeg_components assertions test new functions.
No test depends on this machine's memory or swap: ceilings are injected, cgroup trees are synthetic.

## Findings
1. Right. Inside a container the host's whole swap was added. Now v2 memory.swap.max and v1 memory.memsw.limit_in_bytes are read; the 2 x memory minimum stays, so nothing that fits the container is refused.
2. Right. A thumbnail of a raw with no smaller copy was admitted without its mosaic. The loader now checks again at full size when it falls back to the whole decode.
3. Right, and wider: a raw is also developed whole when the preview is more than about half its size. All these cases are now counted whole; the header tells LinearRaw, pixel aspect and opcodes.
4. Right. A CMYK JPEG is now counted at its full-size picture. The full-size 8-bit samples every other 8-bit JPEG holds while it is read (1 to 3 bytes a pixel) are still not counted: a 12-bit JPEG may be read reduced, telling them apart needs more of the header, and it is a small part of the floor.
5. Right: probe_info decoded every ERF and MEF sample for the white balance, so the check decoded those files twice. The check now uses probe_geometry, which reads no samples for them. The format library's own probe still reads a few rows for a compressed NEF and a PEF's borders; those are partial reads and were left.
6. Right. Zero width or height with data read data[0], and the offset could wrap. Both now give the default.
7. Right. A last row holding only the overlap's width is now counted.
8. Right. The test now asserts each expected size.
9. Left out. A debug_assert on the sizes would panic again in debug builds and tests, which is the crash this PR removes, and the mismatched-size test would have to be skipped in debug. No caller passes different sizes today.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy --all-targets -D warnings for raster, sysmem, raw, codecs, engine, lightcraft-cli: clean. Same for sysmem on x86_64-pc-windows-gnu: clean.
- cargo check -p lightcraft-sysmem --target x86_64-pc-windows-gnu: passes (compile only).
- Lib tests at RUST_TEST_THREADS=2: raster 69, sysmem 32 (1 ignored), raw 130, codecs 132, engine 4124 (12 ignored), all passed. codecs --test it roundtrip: 40 passed.
- cargo test -p lightcraft-cli --test it render_refuses: 3 passed.
- cargo xtask layers: OK. cargo xtask wasm: passes; its warnings are in files this change does not touch.
## Not run
- The full cargo xtask ci, the full CLI, mcp, pipeline and ui-egui suites, and anything on Windows or macOS.

## PR text and docs to change
- "The need is a floor: the full-size float picture, plus a raw's mosaic. A JPEG or binned raw preview is counted at its own size." becomes: "The need is a floor: the full-size float picture, plus a raw's mosaic. A JPEG preview (not CMYK) and a binned raw preview are counted at their own size; a raw that is not binned is counted whole."
- "memory (or a container's limit) plus swap, at least twice the memory" becomes: "memory and swap, or a container's limits on them, at least twice the memory".
- The sysmem bullet gains: "and a container's swap limits (cgroup v2 memory.swap.max, v1 memory.memsw.limit_in_bytes)".
- New bullets: "raw: probe_geometry reads a raw's size without decoding samples; the check and merge planning use it, so an ERF or MEF is no longer decoded once to be checked." and "codecs: jpeg_components reads a JPEG's colour components from its markers."
- The raster bullet: "get_clamped on an image with no pixels, or whose pixel offset would overflow, reads the default instead of panicking. zip_map of two different sizes combines their overlap instead of asserting".
- Checks line: add raw and codecs to clippy and lib tests, and the codecs roundtrip tests.
- docs/whats-new.md: already changed in the commit ("memory and swap together (a container's own limits on them where it has them; at least twice its memory)"). No other line must change.

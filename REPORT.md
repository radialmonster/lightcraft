# 6942-d8

Branch claude/6942-d8, head 7788e84df975e87ccabb548091aeb56b6e8c7b79, base e4d699da26354fd8b8187ff3ab235cba17655b04 (claude/6942-d7), plus one commit. No merge of main (merge base with upstream main still e8d58db2d).

## What changed and why

1. Finding 1 (the read-once test missed d6's double read). Root cause: the counter was bumped only in lightcraft_raw's convert::decode_in. d6's extra read called craft_raw::probe_info directly, and decode_reduced's own reads went straight to craft_raw, so neither was counted.
   - New crates/raw/src/reads.rs: the only place lightcraft_raw calls craft-raw's readers (decode_with, probe_info, decode_reduced; probe_info_with, decode and orientation are not called by this crate). Each wrapper counts one read, then calls craft-raw. convert.rs now reads through it (4 call sites). The thread-local counter moved there; there is no new counter in release code.
   - A runtime count can't see a call that bypasses the wrapper. So reads::tests::every_read_goes_through_here scans crates/raw/src for direct calls to those readers outside reads.rs. reads::tests::each_read_is_counted checks that each wrapper counts.
   - The engine test now also covers the thumbnail path (load_vec_reduced_within: the lookup for a smaller copy, then one read). Its doc and messages say "its samples are unpacked once".
2. Nits.
   - AVIF stored_size: the properties of every ipco in every iprp form one list, and every ipma's associations are searched in order, as the decoder joins them (first ispe of the primary). Over 65,536 properties gives None, where the decoder refuses the file.
   - admission::header(): its raw arm is gone from production. header() returns None for a raw (admit_file admits it; the doc says why: a raw is never priced from a header read before its decode, admit_raw prices what was decoded). Tests keep the header pricing in a test-only header()/admit_header() in the test module, to compare admit_raw with it.
   - Reply wording: "its samples are unpacked once" (below).

## Neighbour list

- Every craft-raw read in lightcraft_raw: convert::decode_in (Full, Header, Geometry, ERF/MEF white-balance decode) and convert::decode_reduced (the copy, plus the header of the whole picture). Changed: all go through reads.rs.
- craft-raw functions re-exported without wrapping (embedded_preview*, bounded_preview, semantic_masks, probe, ljpeg, binned_area): not affected. They read the embedded JPEG, sniff the magic or work on decoded data, not the raw image's samples.
- lightcraft_meta (also depends on craft-raw): not affected. It uses craft_raw::mrw::parse for Exif only. It is outside lightcraft_raw, so the counter does not see it; it unpacks no samples.
- Engine callers of lightcraft_raw::decode/probe_info/probe_geometry (import, sidecar, merge, export, convert, denoise): covered. Each read is now counted, which only tests look at.
- AVIF: decode_canvas_bytes, which admission header() alone calls. Changed: the reader matches the decoder on several ipco/ipma/iprp. Single-box files: unchanged.
- admit_file callers: load.rs only, after the raw branch has returned, so production never gave it a raw. Not affected.
- Wasm: reads.rs is pure Rust, and the AVIF reader is native-only as before. The wasm check ran.
- Caches, catalog, undo, sync, CLI, MCP, failure part way: nothing stored or returned changes.

## Tests (RUST_TEST_THREADS=2)

- raw reads::tests::every_read_goes_through_here (new). With d6's probe_mosaic put back exactly (its direct craft_raw::probe_info) and called in load.rs before decode_within, it fails at reads.rs:54 ("lib.rs calls craft_raw::probe_info directly").
  - In that same run, the engine read-once test still passed. A Rust counter cannot see a call that bypasses its wrapper, so the source check is the guard for that form.
- engine files::tests::a_raw_is_read_once_and_its_samples_held_to_the_ceiling_by_its_decoder (changed). With the same d6 read routed through the counted reader (reads::probe_info), it fails at tests.rs:1563 (96 px: 2 reads, expected 1). A d7-style header read through lightcraft_raw::probe_info is counted the same way.
- raw reads::tests::each_read_is_counted (new). It covers a half-right helper that leaves one reader uncounted. Not run against such a helper.
- codecs avif_decode::tests::the_stored_size_is_found_across_every_property_box (new). Half-right readers tried, each fails:
  - first iprp only: fails at :287;
  - first ipma only: fails at :284;
  - first ipco only: fails at :284.
  d7's reader has all three restrictions, so it fails at :284. That is inferred, not run separately.
- admission tests that priced raws through header() now use the test-only header()/admit_header(). They are unchanged otherwise and pass. Removing the raw arm adds no test: the arm had no production caller.

## Checks

Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw --features lightcraft-codecs/heif --lib --tests -D warnings.
- Lib tests: lightcraft-raw 134; lightcraft-codecs (heif) 136.
- lightcraft-engine (heif) lib, filters memory:: files:: merge::: 318 passed, 1 ignored (pre-existing).
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw -p lightcraft-codecs: ok. Its one warning is in engine face_download.rs, which this PR doesn't touch.

Not run:
- clippy without heif;
- the codecs integration tests;
- raster and sysmem tests (unchanged by this commit);
- the CLI and MCP e2e tests;
- the full engine and ui-egui suites;
- cargo xtask ci;
- GPU tests;
- macOS, Windows or FreeBSD.

## Outside reader's pass over the whole final diff (e8d58db2d..7788e84df)

Checked:
- Work on the UI thread: the ceiling is read once (OnceLock). A process is started only on macOS/FreeBSD (sysctl), and admission is pure arithmetic on the loader's path. There are no control-channel status queries.
- A success message after partial or no work: none. Refusals return errors, and the reduced-copy path reports used_reduced.
- A value saved by one path and used unchecked by another: nothing is saved. The ceiling is recomputed per process.
- A reply built from current state: n/a (no job replies).
- Delayed cleanup and two background jobs on one folder: none added. The CLI test writes per-test temp files and removes them.
- A fixed frame count or wait in a test: none.
- Follow-ups about code this PR added: none. The listed ones are in craft-libs or in main's unchanged merge planning.

## Follow-ups (unchanged from d7, outside this PR)

1. craft-raw cr2.rs:256 returns Corrupt, not Limit, over the caller's cap.
2. craft-raw: a distinct error for "over the caller's max_samples".
3. craft-raw arw.rs:676, :696, arw6.rs:530, coolpix.rs:49/99 don't check the caller's cap.
4. merge/plan.rs:78 probe_geometry unpacks some formats' samples to plan a merge, as on main.
5. ORF header read decodes the whole sensor for lossless and word16 files.
6. Windows reads the current commit limit.

## Replies

threads/6942.md lists no open threads (only its header line, PR head 6384dcbb0), so there is no per-thread reply line.

REVIEW: Since 6384dcbb0, two commits answer the d6 and d7 reviews.
- e4d699da2: decodes a raw once under its decoder's sample cap, with no header read before it. It prices a cropped AVIF at its stored canvas and a JPEG with a colour profile at its fitted picture.
- 7788e84df: counts every read craft-raw makes for the app, so the read-once test fails if a second read comes back, and joins every AVIF property box as the decoder does. No raw is priced from a header before its decode.
Each raw's samples are unpacked once per load (a DNG thumbnail still parses its header to look for a smaller copy).

## PR body draft (whole PR, final state; checked against 7788e84df)

Title: Refuse a photo too large for this computer's memory instead of crashing

Fixes #4790

A photo whose file states a size this computer can never hold used to end the app when its decode's allocation failed. Unsaved work was lost. Now the loader refuses such a photo first, with an error that says how much memory it needs. This covers opening, previews, thumbnails and export, in the app, the CLI, automation and the web.

What is refused:
- Only what certainly can't fit. The need is a floor: the buffers every decode at that size holds at once. The working memory around them is not counted.
- It is compared with what the process can ever have, not with what is free now. That is the computer's memory and swap together, at least twice its memory unless a container limits both. Where the swap size isn't known (macOS grows it as needed), memory alone refuses nothing. FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, a 32-bit build, wasm) always counts.

How each kind of photo is priced:
- Images are priced from their header, as their decoder will read them:
  - a JPEG by its samples beside the decoder's coefficients or the picture it converts to (fitted for a small preview, also with a colour profile);
  - a HEIF or AVIF at the canvas it is decoded on before its crop;
  - other formats at their full-size picture.
- A raw's samples are unpacked once, with no header read before its decode. Its samples are held to the ceiling by the decoder's own sample cap, which counts what the header declares before it unpacks anything. What is developed from them is then admitted from what was decoded: binned, or whole, a Bayer raw developed with AHD as the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower.
- A damaged raw, or one of an unsupported variant, still shows its embedded preview with its notice, unless its samples alone can't fit. A raw that decodes but can't be developed is a memory error for every caller, never its preview.
- A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is. A copy refused at its own price is an error, not traded for the larger picture.

Large raws, panoramas and scans that open today still open: a 200 MP raw needs under 3 GB.

Not covered:
- A photo that passes this check can still run out of memory later, while it is rendered.
- Merge frames, a watermark image, map tiles, an embedded preview read on its own, and the raw decodes of DNG export, conversion and denoise are not checked.
- Under a ceiling below about 2 GB, a damaged raw that its decoder stops on a size limit reports memory, not its preview.

Checks: fmt; clippy -D warnings with heif; lib tests of engine (memory, files, merge filters), raw and codecs (with heif); wasm check. Earlier rounds also ran clippy without heif, the codecs integration tests, and the raster and sysmem lib tests. Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI and MCP end-to-end tests, and runs on macOS, Windows or FreeBSD.

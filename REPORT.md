PR storytold/lightcraft#5558, round c1 (merge main, then answer review)

Branch claude/5558-c1
- Head 1c26beb9bc69ce3c2eb672f4965e15a1c92c8f68
- PR head it builds on: 6ea1d0d728b4c1a526c2ba0666720ec703983ac1
- Merged main: 2c204b43b745c69bb77b34519983d86bd25c3932
- Two commits on the PR head: e45d260fa merges main (merge commit), 1c26beb9b is the fix commit.

Merge
- Conflicts in previews.rs, smart.rs, media/source.rs, tests/import.rs, raw/convert.rs and raw/lib.rs.
- Main changed the smart-preview jobs into a SmartJob struct with build_smart/build_smart_once and PreviewPath::needs_refresh. The PR's Ages::checked was moved into that code. build_smart_once now takes &mut SmartJob and stores what a container read found, so a retry after a changed proxy doesn't read the original again. refresh_stale passes the checked ages through needs_refresh.
- raw: kept both the PR's wb_estimated field and main's balanced_with doc, and both new convert tests.
- Versions, picked in the merge: SOURCE_VERSION 3 (main's 2 is the Sony #4078 change). source_version_for gives 3 for CRW, ERF and MEF and 2 for everything else, so main's version-2 rule for every raw still holds. RENDER_CACHE_VERSION 106 (main is at 105).
- At the merge commit alone, six of the PR's smart-preview tests fail: main now refuses a source whose raw/non-raw kind doesn't match the catalog, and these tests use PNGs as stand-in raws. The fix commit adds a test loader that reports a raw decode (raw_look_loader). The branch head is green.

Threads
PRRT_kwDOU1ac_M7JDhdF (smart.rs, fresh source version): real. Fixed by the merge as above. The PR's tests now stamp proxies at 2 and mark folders checked at "2 2" (main's marker). That is the reviewer's case: a v2-checked folder whose CRW proxy is rebuilt by Build Smart Previews and by the opening scan. a_decode_change_for_some_raw_formats_rebuilds_only_their_smart_previews now also checks that an ARW proxy from version 1 is rebuilt by both paths while the current CRW is left alone.
Reply: "Moved to source version 3 after merging main. CRW, ERF and MEF need 3, and every other raw still needs main's 2. The tests now start from proxies at 2 in a folder already checked at 2. An ARW proxy from 1 is still rebuilt on open and on explicit build."

PRRT_kwDOU1ac_M7JDhdH (source.rs, render cache): real. RENDER_CACHE_VERSION is 106 (main 105), with a line in its version list.
Reply: "Render cache is now 106, one above main's 105 after the merge."

PRRT_kwDOU1ac_M7JDhdJ (wb_estimate.rs, RGB-gray previews): real. as_shot_rgb now treats a preview as monochrome when every pixel's channels are within 3 codes of each other. A monochrome preview goes to grey world, the same as a preview stored as Gray in as_shot. Test a_grey_preview_stored_as_rgb_is_not_a_neutral_reference uses a mosaic with a grey region and a coloured wall, and a grey preview with one-code noise. It checks that the cells alone would give a biased result, that the RGB-gray preview gives grey world, and that a preview with colour in it still uses cells.
Reply: "A preview whose pixels are all grey (channels within 3 codes) now uses grey world, as a Gray preview does. The new test uses a mosaic with differently coloured regions. It fails without the change: [1,1,1] from the cells against grey world's [1.14,1,1.23]."

PRRT_kwDOU1ac_M7JDhdM (previews.rs, sniff memory): real.
- Passing the length separately isn't possible here: craft-raw's header_plan and probe take a buffer of the file's full length, because ERF/MEF dispatch checks strip extents against it. That would be a craft-libs change.
- What changed instead: the structure read now runs only for originals up to 64 MiB (ERF and MEF files are a few tens of MB). The buffer is now fully fallible: buffer_for reserves the whole length, then it is filled. zeroed released its reservation before allocating, which left a window where the allocation could abort.
- A larger original has only its first 16 bytes read, which still tells a CRW.
- New test-only hook take_sniff_scratch records the largest buffer. the_smart_preview_container_read_of_a_large_original_takes_a_bounded_buffer uses a sparse 160 MiB ERF-shaped original and a 160 MiB CRW. It checks the buffer and the bytes read are both under 10 MiB, and that the CRW is still recognised.
Reply: "The structure read now runs only for originals up to 64 MiB, into a buffer reserved and filled fallibly, with no release-then-allocate window. Larger originals get the 16-byte read, which still tells a CRW. A new test checks buffer size and bytes read on a sparse 160 MiB original. Passing the length separately needs a craft-raw API change."

Tests that fail without the fix (each run with the change reverted)
- SOURCE_VERSION 2 and floors 2/1: a_decode_change_for_some_raw_formats_rebuilds_only_their_smart_previews and a_crw_under_another_raw_extension_has_its_smart_preview_rebuilt fail.
- Version 3 but no floor of 2 for other raws: a_decode_change... fails at the older-ARW step.
- Monochrome check disabled: a_grey_preview_stored_as_rgb_is_not_a_neutral_reference fails.
- Old 1 GiB structure cap: the_smart_preview_container_read_of_a_large_original_takes_a_bounded_buffer fails.

Checks run
- cargo fmt --all: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2: 4178 passed, 0 failed, 12 ignored.
- cargo test -p lightcraft-raw --lib and --tests: 135 + 4 + 139 + 1 passed.
- cargo check --target wasm32-unknown-unknown for lightcraft-raw and lightcraft-engine: builds. The only warning is an unused import in crates/engine/src/face_download.rs, a file this PR doesn't touch (it's on main).

Checks not run
- cargo xtask ci (and --quick). cargo xtask wasm failed at first because the wasm target wasn't installed; after installing it I ran the per-crate wasm checks above instead.
- mcp and cli e2e, ui-egui, Windows and macOS legs.

Follow-ups (not in this change)
- Bounding the sniff without a full-length buffer needs craft-raw's header_plan/probe to take the file length separately (craft-libs).
- crates/raw/src/wb_estimate.rs neutral() (about line 90) slices px with [] on internal, checked-bounds offsets. It can't panic as written, but it goes against the get() rule for input-derived numbers.

PR title and body: no title change. Replace "source version 2" and "render cache 101" in the body, wherever they appear, with "source version 3 (CRW, ERF and MEF; other raws keep 2)" and "render cache 106". Add:
"A grey embedded preview stored as RGB is treated like a Gray one (grey world), so its grey pixels are not taken as neutral references. Telling an original's container by its structure is limited to originals up to 64 MiB, in a fallibly reserved buffer; larger ones are read only for a CRW header."

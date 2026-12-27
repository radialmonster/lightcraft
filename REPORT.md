# 6942-d9

Branch claude/6942-d9, head b0c5b14440f86e774c45835d22d27d0313b6ea32, base 7788e84df975e87ccabb548091aeb56b6e8c7b79 (claude/6942-d8), plus one commit. No merge of main (merge base with upstream main still e8d58db2d).

## Root cause (the read-once guard, third round)

What must hold: a raw's samples are unpacked once per load. Each round counted something narrower:
- d7 counted reads in one function (convert::decode_in). d6's read called craft_raw::probe_info directly, so the count missed it.
- d8 counted at the wrappers in reads.rs, on the calling thread only. It used a source scan for direct calls, and that scan matched only `craft_raw::<name>(` inside crates/raw/src. The d8 review showed a read in the loader's rayon::join arm passes: the test thread is outside a pool, so both join arms run on other threads (load.rs:214-224).
The common cause: the count was tied to a place (a function, then a thread, then a text pattern), not to "every read, wherever it runs". Two gaps follow from that: reads made on threads other than the counting one, and reads that bypass the counter.

The fix closes both gaps at one owner each:
- Where reads run: the test's loads run inside a one-thread rayon pool (pool.install). Join, scope and par_iter work then stays on the thread that holds the count. The loader's raw branch spawns no std thread and builds no other pool (grep: no thread::spawn, ThreadPoolBuilder, rayon::spawn or install in files/, camera_preview.rs or crates/raw/src).
- Who may read: the root clippy.toml now disallows craft-raw's readers (decode, decode_with, decode_reduced, probe_info, probe_info_with, orientation, ljpeg_lines::decode, and dng_lines::read/unpack, which are feature-gated, so `allow-invalid`) in every crate. reads.rs alone allows them (`#![allow(clippy::disallowed_methods)]`). The compiler resolves paths, so this catches a plain call, an aliased or grouped import, and a function passed by value. It covers every crate, not just crates/raw/src. It replaces the source scan.
- Dropped as needless: reads::tests::each_read_is_counted (it tested three one-line wrappers; the engine test is the behavioural guard) and reads::tests::every_read_goes_through_here (replaced by the lint).
Why not a runtime count of direct calls: craft-raw is a pinned external crate, so a count inside it isn't possible here. A global atomic would race at RUST_TEST_THREADS=2. The lint is the one rule that makes a bypass fail to build clean.
Product code: none changed for this point. reads.rs gains only the lint allow and its doc; the wrappers are unchanged.

## AVIF: several pitm boxes (the nit)

Not safe, so changed. The price of an AVIF is max(picture, canvas) (engine memory/admission.rs:210). canvas_bytes came from the first pitm, but the decoder keeps the last (craft image-codecs avif_decode.rs:213-216 overwrites c.primary) and allocates its Canvas at that item's ispe (:870). Scenario: a file whose first pitm names an 8192×8192 av01 item and whose last names the 64×48 primary. The decoder opens it at 64×48, but this PR priced it at 8192×8192. Under a small enough ceiling it would refuse a file main opens, so it was not a floor.

Looking once more beside it, I found the same mistake in the item-type read. The decoder reads every infe of version 2 and later (32-bit id past version 2) and takes an item's first entry (:231-252, :394). The reader skipped versions above 3, so it could take a later av01 entry where the decoder takes a grid.

Fix (crates/codecs/src/avif_decode.rs stored_size): take the last pitm, and read infe versions 2.. as the decoder does. The first meta, first iinf (a primary not in it gives None, which prices less, so still a floor), the iprp/ipco/ipma join and the 65,536 cap are unchanged and already match the decoder.

## Neighbour list

- Reads on the calling thread: covered (the counter).
- Reads in the loader's rayon::join arms (camera look and starting colour, DNG mattes), and in par_iter/scope work: changed (one-thread pool).
- The public load_bytes/load_vec/load_vec_reduced/load_vec_pair: they run the same load_bytes_now inside rayon::scope. The test drives load_bytes_now through the *_within test entry points. Not affected.
- The thumbnail path (decode_reduced_within, then decode): covered. The test's lookup and load both run in the pool.
- Direct craft_raw reader calls in lightcraft_raw: changed (lint). Before this commit: none (clippy passes).
- Other crates: only lightcraft-raw and lightcraft-meta depend on craft-raw. meta uses mrw::parse (Exif) and isn't disallowed. Crates with craft-raw nowhere in their graph (geom, color, raster…) get no unresolved-path warning (checked in the clippy log).
- Re-exports from lightcraft_raw (embedded_preview*, bounded_preview, semantic_masks, ljpeg, probe): these read no raw samples. They are not disallowed, as in earlier rounds.
- A future read on a std::thread or another pool: the test would not see it. The lint still forces it through reads.rs, and its count would be on that thread. That limit is stated in the test's doc by naming the pool.
- AVIF: canvas_bytes's only caller is admission::header (engine). The HEIF counterpart uses craft_heif::probe, the decoder's own parse, so it is not affected. Wasm: the AVIF reader is native-only.
- Caches, catalog, undo, sync, CLI, MCP, a failure part way: nothing stored or returned changes.

## Tests (RUST_TEST_THREADS=2), and the forms earlier rounds missed

I ran one experiment build with each extra read switched by an env var, then reverted it. Results from engine files::tests::a_raw_is_read_once_and_its_samples_held_to_the_ceiling_by_its_decoder:
- no extra read: ok.
- d6's probe_mosaic restored exactly in lightcraft_raw (direct craft_raw::probe_info) and called before the decode: the runtime test passes, because a bypass isn't counted. Clippy fails, though: "error: use of a disallowed method `craft_raw::probe_info` --> crates/raw/src/lib.rs". The same happens for `use craft_raw::probe_info as peek; peek(..)` and `.map(craft_raw::probe_info)`: three errors, one per form.
- A header read through lightcraft_raw::probe_info before the decode: fails at tests.rs:1569 ("96: its samples are unpacked once", left 2, right 1).
- The same read in the first rayon::join arm: fails at :1569 (2 vs 1).
- The same read in the second arm (the d8 review's form): fails at :1569 (2 vs 1).
- A read only in the thumbnail path: fails at :1574 ("a thumbnail: … beside the lookup (1)", left 3, right 2).
- The half-right test, d8's measurement without the pool, with the read in either join arm: passes both times. That is the gap this closes.

codecs avif_decode::tests::the_stored_size_is_that_of_the_item_the_decoder_decodes (new):
- It asserts that the decoder's own header reads 64×48 for the two-pitm file, and that a version 4 grid entry makes the decoder's header fail.
- With the first pitm put back: fails at :318 ("the last pitm", Some((8192, 8192)) vs Some((64, 48))).
- With versions 2 and 3 only put back: fails at :326 ("a grid, version 4", Some((64, 48)) vs None).

## Checks (at b0c5b1444)

Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw --lib --tests -D warnings, with and without lightcraft-codecs/heif. This also lints their workspace dependencies under the new clippy.toml.
- Lib tests:
  - lightcraft-raw: 132 (134 less the two dropped);
  - lightcraft-codecs (heif): 137;
  - lightcraft-engine (heif), filters memory:: files:: merge::: 318 passed, 1 ignored (pre-existing).

Not run:
- the wasm check (the wasm32 target isn't installed in this container; the commit touches no wasm-built code beyond a lint attribute);
- clippy of ui-egui, mcp, the apps and web under the new clippy.toml (none depends on craft-raw directly);
- cargo xtask ci, and the full engine and ui-egui suites;
- the CLI and MCP e2e tests;
- codecs integration tests;
- GPU tests;
- macOS, Windows and FreeBSD.

## Outside reader's pass over my diff

- Rule added: any craft-raw reader call outside reads.rs fails clippy -D warnings. Ordinary cases now treated differently: none. Today there are no such calls, and crates without craft-raw get no warning. An unresolvable path warns, so the two feature-gated paths carry allow-invalid.
- AVIF inputs whose result differs from d8: a file with more than one pitm (now the decoder's choice), and an infe of version 4 or later (now read as the decoder reads it). Single-pitm files with version 2/3 entries are unchanged. That covers every encoder's output, and the existing AVIF tests pass.
- Test-only changes: the pool is local to the test, so nothing is shared or global. The refusal measurement now runs in the pool too.
- Work on the UI thread, success after partial work, values saved by one path and used unchecked by another, delayed cleanup, fixed waits: none added.

## Replies

threads/6942.md does not exist on the data branch, so there is no open thread and no per-thread line.

REVIEW: Since 6384dcbb0, three commits answer the d6, d7 and d8 reviews.
- e4d699da2: decodes a raw once under its decoder's sample cap, with no header read before it. It prices a cropped AVIF at its stored canvas and a JPEG with a colour profile at its fitted picture.
- 7788e84df: counts every read craft-raw makes for the app.
- b0c5b1444: the read-once test now runs its loads on a one-thread pool, so a second read in the loader's parallel work fails it. craft-raw's readers may be called only from lightcraft_raw's reads module (clippy.toml), which catches a read that bypasses the count in any crate. The AVIF stored size is that of the item the decoder decodes (the last pitm, item entries of every version).
Each raw's samples are unpacked once per load (a DNG thumbnail still parses its header to look for a smaller copy).

## PR body draft (whole PR, final state; checked against b0c5b1444)

Title: Refuse a photo too large for this computer's memory instead of crashing

Fixes #4790

A photo whose file states a size this computer can never hold used to end the app when its decode's allocation failed. Unsaved work was lost. Now the loader refuses such a photo first, with an error that says how much memory it needs. This covers opening, previews, thumbnails and export, in the app, the CLI, automation and the web.

What is refused:
- Only what certainly can't fit. The need is a floor: the buffers every decode at that size holds at once. The working memory around them is not counted.
- It is compared with what the process can ever have, not with what is free now. That is the computer's memory and swap together, at least twice its memory unless a container limits both. Where the swap size isn't known (macOS grows it as needed), memory alone refuses nothing. FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, a 32-bit build, wasm) always counts.

How each kind of photo is priced:
- Images are priced from their header, as their decoder will read them:
  - a JPEG by its samples beside the decoder's coefficients or the picture it converts to (fitted for a small preview, also with a colour profile);
  - a HEIF or AVIF at the canvas its primary image is decoded on before its crop;
  - other formats at their full-size picture.
- A raw's samples are unpacked once, with no header read before its decode. Its samples are held to the ceiling by the decoder's own sample cap, which counts what the header declares before it unpacks anything. What is developed from them is then admitted from what was decoded: binned, or whole, a Bayer raw developed with AHD as the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower. Every raw read goes through one counted place (enforced by clippy.toml), and a test checks that a load reads once.
- A damaged raw, or one of an unsupported variant, still shows its embedded preview with its notice, unless its samples alone can't fit. A raw that decodes but can't be developed is a memory error for every caller, never its preview.
- A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is. A copy refused at its own price is an error, not traded for the larger picture.

Large raws, panoramas and scans that open today still open: a 200 MP raw needs under 3 GB.

Not covered:
- A photo that passes this check can still run out of memory later, while it is rendered.
- Merge frames, a watermark image, map tiles, an embedded preview read on its own, and the raw decodes of DNG export, conversion and denoise are not checked.
- Under a ceiling below about 2 GB, a damaged raw that its decoder stops on a size limit reports memory, not its preview.

Checks: fmt; clippy -D warnings with and without heif; lib tests of engine (memory, files, merge filters), raw and codecs (with heif). Earlier rounds also ran the wasm check, the codecs integration tests, and the raster and sysmem lib tests. Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI and MCP end-to-end tests, and runs on macOS, Windows or FreeBSD.

## Follow-ups (unchanged, outside this PR)

1. craft-raw cr2.rs:256 returns Corrupt, not Limit, over the caller's cap.
2. craft-raw: a distinct error for "over the caller's max_samples".
3. craft-raw arw.rs:676, :696, arw6.rs:530, coolpix.rs:49/99 don't check the caller's cap.
4. merge/plan.rs:78 probe_geometry unpacks some formats' samples to plan a merge, as on main.
5. ORF header read decodes the whole sensor for lossless and word16 files.
6. Windows reads the current commit limit.

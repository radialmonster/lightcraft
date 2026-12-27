# 6942-d12: report

Branch claude/6942-d12. Head 564f6a850c307d040a1e81ea80f3b776ee3d0a2c. Base: the pull request's head 714c9abf54d1f56308f4c9a21b8d0594daacec46.
- Commit 1, 273375bf9: merge of upstream main d646a0da8. Two files conflicted:
  - crates/engine/src/files.rs: both re-exports kept (this PR's header_bin_factor, main's fs_frame_probe).
  - docs/whats-new.md: both sections kept, this PR's first.
- Commit 2, 564f6a850: the fix for the maintainer's review of 12-27 16:18.

## What main brought that this pull request's rules must cover
Main's new crates/engine/src/files/frame.rs (sidecar geometry probe, fs_frame_probe) calls lightcraft_raw::probe_info at the decoder's default limits (frame.rs:72). That is the same uncapped header read as the import probe (second review point). It isn't new to this PR's scope, so it is listed as a follow-up below. No other new raw read, decode or picture pick came in.

## Root cause

Symptom (P3): on a computer with a low ceiling, a raw that the decoder refuses for a limit on its structure, and that has a readable preview, shows the memory error instead of its preview.

The chain of whys:
1. The loader turned every RawError::Limit into the memory error whenever the cap was below the decoder's own limit (files/load.rs:175 at 714c9abf5: `Err(RawError::Limit(_)) if cap < MAX_SAMPLES => samples_refused`).
2. It had to guess because lightcraft_raw::decode_within passed the decoder's error through unchanged (crates/raw/src/lib.rs:130 at 714c9abf5).
3. The decoder reports the caller's cap and its own structural limits with one variant, `Limit(&'static str)`. This is true at the pinned craft-libs ef61dfc and at the newest craft-libs main 8cb13065 (crates/raw/src/lib.rs:351). Examples:
   - the cap: tiffraw.rs:38 "image too large";
   - structural: tiffraw.rs:60 "image data chunks far larger than the image", ljpeg.rs:772 "lossless JPEG frame larger than expected".
   The next why is inside craft-libs, so the chain stops there.

The decision in this code: the place that applies the cap (lightcraft_raw::decode_within) handed callers an error that can't say whether the cap refused the file.

Other symptoms with the same cause:
- A raw whose decode trips a limit only the full decode checks (a lossless JPEG frame coded larger than its tile) gave the memory error under a low ceiling. Fixed here; tested by the `coded` fixture.
- The pull request body admitted the main symptom as "Not covered". That line is now gone.
- The import probe (second review point) could not hold the samples it reads to any cap. The capped header read needs the same "was it the cap?" answer, so it is solved by the same type.

Rounds: this is the first finding on this point. The earlier "kinds mixed" pattern was a guess made at a call site. It is replaced by one rule in one place, a typed result.

Fix: the decision moves to where the cap is applied, as a type.
- `lightcraft_raw::decode_within` returns `Result<RawImage, WithinError>`, with `WithinError::{OverCap, Raw(RawError)}`.
- It is OverCap only when the file's header declares more samples than the cap and fits within the decoder's own limit (MAX_SAMPLES).
- craft-libs can't tell the two apart, so the header is checked after a refusal, never before a decode (a successful load still reads once):
  - Header within the cap: a limit only the decode checks failed. That is the decoder's own error.
  - Header refused at the cap: for a file whose header probe reads no samples, the header is also read without the cap. This costs nothing because no samples are unpacked. If it fails there too, the decoder's own limit refused it.
  - Which files read samples in their header probe: craft-raw's own planner of header reads says so (`sparse::header_plan` on the whole file: NEF, ORF, PEF, ERF, MEF, tiled ARW, and any file it can't plan). For those files, reading the header without the cap would unpack what the cap refused, so a header refused at the cap counts as over the cap.
- I chose "compare the wanted count with the cap", asked of the decoder itself rather than worked out a second time. A typed error isn't possible without craft-libs (see follow-up 1).
- Simpler designs and why they don't work:
  - Comparing before decoding: it adds a header read to every load, and for ERF/MEF/PEF that read unpacks the samples a second time.
  - Matching on the error message: that is guessing.

Two limits remain, and they need a typed error in craft-libs to remove:
- (a) A file whose header probe reads samples and whose header trips a structural limit while it is also over the cap counts as over the cap.
- (b) A tile or strip larger than the cap, inside an image within the cap, is the decoder's own error (its preview). With 256-px tiles this only happens below a ceiling of about 130 KB.

## Readers of RawError::Limit (every one)
- crates/engine/src/files/load.rs:174, the loader. Changed: it now matches WithinError.
- crates/engine/src/files/probe.rs:462, preview_reason ("limit exceeded: " notice). Not affected: it now receives only the decoder's own limits, as on main.
- probe.rs UNREADABLE_PREFIXES and preview_only_cause, which read reasons stored in catalogs. Not affected: no stored text changes.
- load.rs:164, decode_reduced_within(...).ok().flatten(). Not affected: any error falls back to the whole decode, as before.
- crates/raw/src/dngwrite.rs:204 and :338. These write the error; they don't read it. Not affected.
- Tests that read it: engine files/tests.rs:2625-2721 (preview_reason) and raw tests/it/robust.rs:114 (decode at default limits). Not affected.
- Searched the whole repo (code and tests, cfg(windows), cfg(target_os = "macos") and wasm32 included) for decode_within and probe_info. Only load.rs, probe.rs, frame.rs, sidecar.rs, merge and tests call them, and none of those calls is cfg-gated.

## Neighbour list
- Loader paths: open, preview, thumbnail, export, the CLI, MCP, the control channel and the web worker. All go through load_bytes_now. Covered.
- Smaller copy kept in the file (decode_reduced_within): any error falls back to the whole decode. Not affected.
- Import probe (probe.rs, probe_bytes). Changed: it uses probe_info_within with the process ceiling.
  - Over the cap: the memory error ("samples alone").
  - A file whose header probe reads no samples (DNG, CR2, CR3, RAF, ...) is probed as before at any size. It holds nothing, so an ordinary import never changes.
- Sidecar geometry probe (frame.rs:72, new on main) and the sidecar metadata read (sidecar.rs:1015): the same uncapped header read. They predate this fix and are not caused by it. Follow-up 2.
- Merge planning (probe_geometry): an existing follow-up.
- Web/wasm: the ceiling is 4 GB of address space, so the cap is never below MAX_SAMPLES and the behaviour is the same as main.
- Caches, undo and libraries: no stored data changes. preview_only reasons keep the same text.
- When the step fails part way: a refusal unpacks nothing past the cap; the extra header reads are held to the cap or read no samples.

## Ordinary cases whose result changes compared with the pull request's previous head
- Cap at or above MAX_SAMPLES (any computer with more than about 2-4 GB): no change. within_error requires cap < MAX_SAMPLES; probe_info_within with that cap uses the default limits.
- Low ceiling, a raw over the cap: the memory error as before, but with one or two more header reads (counted; no samples).
- Low ceiling, a structural limit: now the preview with its notice (main's path). This is the fix.
- Low ceiling, import of an ERF, MEF, PEF or other file whose header probe reads samples, over the cap: now a memory error instead of an unpack that may not fit. This is the second point.
- Import of every other raw: no change.

## Tests
New:
- raw convert::tests::only_the_cap_itself_is_a_refusal_by_the_cap
  - Three files: a header structural limit (tiles 4096 px), a structural limit only the decode sees (an LJ92 frame of 65535 rows), and a good DNG.
  - Each at four caps: unlimited, one tile, one below the samples, and 1.
  - Also checks that probe_info_within doesn't refuse a DNG at cap 1.
- raw convert::tests::a_decode_within_a_sample_cap_refuses_a_larger_file: updated to OverCap, plus probe_info_within of an MEF.
- engine files::tests::a_raw_over_a_limit_of_its_structure_shows_its_preview_on_a_small_computer: a DNG with a preview, structural limit, low ceiling → its preview. The same DNG without the fault → the "samples alone" memory error.
- engine files::tests::the_import_probe_holds_the_samples_it_reads_to_the_ceiling: a PEF over the ceiling → memory error; within it → the same as probe_bytes; a DNG at a 1-byte ceiling → the same as probe_bytes.
- Changed: engine a_raw_is_read_once_and_its_samples_held_to_the_ceiling_by_its_decoder. The refusal path now makes 2 reads, the decode and then its header within the cap (neither unpacks a sample past the cap). The successful loads still assert 1 read.

Each test run against a half-right version (each version applied, run, then reverted):
- V0, every Limit under a low cap counts as the cap (the old rule): raw only_the_cap fails; engine structure test fails.
- V1, never over the cap: both raw tests fail.
- V2, no second header read without the cap: raw only_the_cap fails (tiles).
- V3, no header read at the cap: raw only_the_cap fails (coded frame).
- V4, import probe left uncapped: engine import test fails.
- V5, probe_info_within caps every format: raw only_the_cap fails (DNG at cap 1).

## Checks (RUST_TEST_THREADS=2, Rust stable 1.101.0 after rustup update stable)
Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings.
- lightcraft-raw lib tests: 135 passed.
- lightcraft-engine lib tests with filters files:: memory:: import probe load admission: 1007 passed, 5 ignored (already ignored on main).
- cargo xtask wasm (stable, after adding the wasm32 target): passes. Its warnings are all in manifests and files this change doesn't touch.

Not run:
- clippy for the desktop app and ui-egui. Neither calls the changed functions (grep), and the ui-egui build runs out of memory here.
- The engine heif/heic and merge filters, the sysmem and codecs tests: those files are untouched since d11.
- cargo xtask ci --quick and the full engine and ui-egui suites (memory).
- The CLI and MCP end-to-end tests.
- Any run on macOS, Windows or FreeBSD.

## REVIEW
REVIEW: P3: you were right. The decoder reports its own limits and the cap with one error kind, and craft-libs can't tell them apart either. lightcraft_raw::decode_within now returns a typed WithinError::OverCap only when the header declares more than the cap. It checks the header after a refusal, never before a decode. A structural limit keeps main's path (the preview with its notice), and a test checks both kinds at four caps. Coverage: the import probe now uses probe_info_within, which holds the samples a header probe reads (ERF/MEF white balance, PEF borders) to the process ceiling and gives the memory error past it. A raw whose header probe reads no samples is probed exactly as before. Tested with a PEF and a DNG.

## Follow-ups
1. craft-libs issue text: "craft-raw reports the caller's Limits::max_samples refusal and its structural limits with the same RawError::Limit(&'static str). A caller that sets max_samples below MAX_SAMPLES to protect memory can't tell 'the file declares more samples than you allowed' from 'the file is malformed' (e.g. tiffraw.rs:38 vs tiffraw.rs:60, ljpeg.rs:772). Proposal: a distinct variant (say RawError::OverSamples { declared: u64, allowed: usize }) returned wherever the check is against limits.samples(). Callers could then drop their header re-reads. Until then, LightCraft treats a header refused at the cap as over it when that format's header probe reads samples."
2. crates/engine/src/files/frame.rs:72 (main's sidecar geometry probe) and crates/engine/src/sidecar.rs:1015 call lightcraft_raw::probe_info at default limits. Scenario: an ERF or MEF that declares about 30000 x 30000 with a short strip, read for its sidecar crop on a 1 GB container: about 1.8 GB is allocated in the header read. Fix: probe_info_within with Ceiling::of_process().raw_samples(), as the import probe now does.
3. From earlier rounds, still open: craft-raw cr2.rs:256 returns Corrupt over the cap; arw/arw6/coolpix don't check the cap; merge/plan.rs probe_geometry; the ORF header read; Windows reads the current commit limit.

## Pull request text (whole)
Title: Refuse a photo too large for this computer's memory instead of crashing

Fixes #4790

A photo whose file states a size this computer can never hold used to end the app when its decode's allocation failed. Unsaved work was lost. Now the loader refuses such a photo first, with an error that says how much memory it needs. This covers opening, previews, thumbnails and export, in the app, the CLI, automation and the web.

What is refused:
- Only what certainly can't fit. The need is a floor: the buffers every decode at that size holds at once. The working memory around them is not counted.
- It is compared with what the process can ever have, not with what is free now. That is the computer's memory and swap together, at least twice its memory unless a container limits both. Where the swap size isn't known (macOS grows it as needed), memory alone refuses nothing. FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, a 32-bit build, wasm) always counts.

How each kind of photo is priced:
- Every picture a decode may pick is priced before it is decoded, from the same choice the decoder makes:
  - a HEIF's thumbnail, which a small request reads first, is held to the ceiling whether or not its primary image fits; a thumbnail past it falls back to the primary, if that was admitted;
  - a TIFF at the page its decoder opens (its first full-resolution page, not a reduced copy stored before it).
- Images are priced from their header, as their decoder will read them:
  - a JPEG by its samples beside the decoder's coefficients, or by the picture it converts to (fitted for a small preview, also with a colour profile);
  - a HEIF or AVIF at the canvas its primary image is decoded on before its crop;
  - other formats at their full-size picture.
- A raw's samples are unpacked once, with no header read before its decode. The decoder's own sample cap holds them to the ceiling; it counts what the header declares before it unpacks anything. What is developed from them is then admitted from what was decoded:
  - binned;
  - or whole: a Bayer raw developed with AHD as the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower.
  Every raw read goes through one counted place (enforced by clippy.toml), and a test checks that a load reads once.
- Only a raw whose header declares more samples than the ceiling holds is refused for memory. The decoder reports its own limits on a file's structure with the same error, so after a refusal the raw's header is checked within the cap and, where that reads no samples, without it. A raw refused for its structure keeps its usual path.
- A damaged raw, or one of an unsupported variant, still shows its embedded preview with its notice. This includes one over a limit of the decoder's own. That preview is priced as an image of its own before it is decoded. A raw that decodes but can't be developed is a memory error for every caller, never its preview.
- The import probe holds the samples a raw's header read unpacks (the few formats whose description is measured from their samples) to the same ceiling. Past it, the import reports the memory error. Other raws import as before, whatever their size.
- A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is. A copy refused at its own price is an error, not traded for the larger picture.

Large raws, panoramas and scans that open today still open: a 200 MP raw needs under 3 GB.

Not covered:
- A photo that passes this check can still run out of memory later, while it is rendered.
- These are not checked:
  - merge frames;
  - a watermark image;
  - map tiles;
  - an embedded preview read on its own (quick previews, and the camera look's fit);
  - the sidecar geometry and metadata reads of a raw;
  - the raw decodes of DNG export, conversion and denoise.
- Under a ceiling below about 2 GB, a raw whose header read unpacks its samples, and whose header is both over the ceiling and damaged, reports memory rather than its preview. The decoder's error doesn't tell the two apart.

Checks: fmt; clippy -D warnings (Rust 1.101); lib tests of raw, and of engine (files, memory, import, probe, load and admission filters); the wasm check. Earlier rounds also ran the codecs (with heif), raster and sysmem lib tests, and the engine merge and HEIF filters. Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI and MCP end-to-end tests, and runs on macOS, Windows or FreeBSD.

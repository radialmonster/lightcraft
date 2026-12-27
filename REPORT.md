# 6942-d6

Branch claude/6942-d6, head e868aef8d2c80fa263adf1fcd38a7ef36dfdae46, base 6384dcbb0d55e22551b0af55939ab7b7155273dd (claude/6942-d5), plus one commit. No merge of main. Upstream PR state could not be read here (no GitHub access to storytold/lightcraft from this session), so nothing was checked against other open PRs.

## Root causes (findings of claude/report-6942-d5r-review)

1. Full-size Bayer raw with a small default crop. Admission priced a whole development as the demosaiced active area (12 B a pixel). At the pinned craft-libs, develop_full demosaics only the default crop (ahd_window) for a Bayer mosaic with AHD (the loader's method past 600 px) and no list 3 left. It holds the float copy of the active area (4 B) beside the window's picture (12 B x crop). Fix: raw_header sets Reads::Raw.window (crop pixels) under the developer's own conditions: not binned, edge > 600, no list 3 after lens corrections, cpp 1, Bayer CFA, area of at least 4 x 4, and the crop as develop_crop clips it. decode_floor takes the lower of active x 12 and active x 4 + crop x 12. The review's case (400 x 300, crop 100 x 75) is now priced at 0.81 MB, not 1.68 MB.
2. A damaged or unsupported raw lost its embedded preview. The whole development was admitted before the decode, from the header. Way taken: every raw is now decoded first and its development admitted after, from what was decoded (raw.info(), the ERF/MEF path generalized). Before the decode, only its samples are admitted (new admit_mosaic, from the new lightcraft_raw::probe_mosaic: the format's header read, no Exif parse). A decode error then goes through preview_reason to the embedded preview, as on main. What 3f20bc2 protects is kept: a raw that decodes but whose development can't be held returns the memory error to every caller (export, Smart Previews, measurements, caches), never its preview, and its samples are dropped first. This way was chosen over "fall back to the preview on a refusal", which would hand an export the preview of a good raw, and over guessing from the header which variants the decoder refuses. Remaining difference from main: a raw whose samples alone exceed memory and swap (over 2 GB of 16-bit samples at the decoder's cap, so only under a ceiling below that, e.g. a small container, ulimit or wasm) is refused before decoding, even if its variant is unsupported.
3. A merged DNG's reduced copy was priced at 16 B a sample and, when refused, traded for the larger full picture. Now the copy's decoder gets a sample cap at 5 B a sample (2 B + 12 B / 4: the least any copy holds, cpp is 1, 3 or 4). A copy past that can't be held whatever its samples per pixel. Once read, the copy is admitted like a whole raw from its own header (2 B a sample + its development, by its real cpp, binned or windowed as the loader will develop it). A copy refused at its own price is a memory error, and the full picture is not tried. The review's 200 MP example now loads its copy.
4. Unknown swap was invented as RAM (2 x RAM). Ceiling::reachable now returns only the hard limit on memory and swap together when the swap is unknown, so memory alone refuses nothing there. The address-space limit still counts. FreeBSD: sysmem reads `sysctl -n hw.physmem vm.swap_total` (FreeBSD sysctl(8), vm.swap_total in bytes) through the new parse_sysctl_installed. If either value is missing, the reading is None, not a swap of 0. macOS: no installed reading (swap grows on demand), so only address-space limits refuse there. Linux and Windows are unchanged. No new dependency.

## Item 12: header reads per load, compared with main
- Raw, any format except ERF/MEF (open, loupe, export, and a thumbnail with no reduced copy): one more read of the format's header (craft_raw::probe_info) than main, before the decode. That is less than at d5: probe_geometry also parsed the Exif metadata, and probe_mosaic does not. A compressed NEF's probe decodes its first 128 rows (MASK_ROWS, #708), and the decode reads them again. A PEF without crop tags reads its borders twice. Sharing them would need craft-raw to hand the probe's rows to the decoder, and it has no API for that. The decode must start at row 0 of the same Huffman stream anyway, so the repeat is about 128 / height of a decode (around 3% on a 4000-row NEF). This was not measured here, because there is no NEF in this environment. Follow-up below.
- ERF/MEF: no extra read. They are decoded once and admitted from what was decoded, as at d5.
- DNG thumbnail served by a reduced copy: no extra read. The copy is admitted from its decoded header. d5 read nothing extra here either.
- After the decode, admission reads raw.info(), which the loader already computed. It is now computed once and reused.
- JPEG (markers, then jpeg_info) and HEIF (two probes): unchanged from d5, not touched here.

## Converter nit
Not a one-line fix. On a CMS failure the decode falls through to the fitted conversion while jpeg::buffers priced the whole picture, so a JPEG with a broken profile is over-priced. Fixing it means either running the CMS during pricing or converting whole on that path, which changes what the decode holds. Left as a follow-up.

## Neighbour list
- load_bytes_now raw branch, the only caller of admission for raws: open, loupe, thumbnails, Smart Preview builds, export, CLI render, MCP, web worker. Changed: samples admitted before the decode, development after.
- Embedded-preview fallback (preview_reason, load_embedded_preview): covered. It is reachable again for damaged and unsupported raws under a small ceiling.
- ERF/MEF single decode: covered. admit_mosaic skips them (header_unpacks_samples), and they are admitted after the decode as before.
- Merged DNG reduced copy (decode_reduced_within, Ceiling::raw_copy_samples): changed.
- Denoised photos (denoise spec): no reduced copy, full path. Covered.
- Binned previews, opcode lists 1/2 (Normalizes), list 3: unchanged pricing. The window applies only where none of them does.
- merge/plan.rs PhotoSize::of_raw and from_header (merge planning, the per-frame check): not affected. It plans with estimates, not this floor. Its comment that there is no AHD window is stale (it was already on main; follow-up 2).
- Merge frames, watermark, map tiles, DNG export/convert/denoise mosaic decodes: not affected. Admission doesn't check them, as before.
- Ceiling on Linux (cgroup v1/v2, swap, ulimit) and Windows: unchanged. macOS: changed (no RAM-based refusal). FreeBSD: changed (swap read). wasm and 32-bit address space: unchanged. Other systems (no RAM known): unchanged, nothing refused.
- CPU, GPU, web worker wire: admission runs before the pipeline, and the same loader serves the web build (probe_mosaic is pure Rust; the wasm check is below). Caches and their keys, catalog and older libraries: nothing is stored or keyed by this. Undo/redo, a switch of photo: the loader error travels as before. A step that fails part way: a refused raw's samples are dropped before the error. Unsaved edits are untouched.
- JPEG, HEIF and other images: not affected (admit_file as at d5).

## Tests (RUST_TEST_THREADS=2; each fails with its fix reverted)
- engine memory::admission::tests::a_full_size_bayer_raw_is_priced_by_the_window_it_demosaics: the review's case on both sides of the true hold, at full size and at 4000 px. Loads at hold + 2 and is refused (memory) at hold - 2. A near-whole crop, X-Trans, and a 600 px whole development keep the area's price. Reverted (no window): fails at admission.rs:529. Half-right versions tried, each failing: no area copy in the window price (:529), no Bayer check (:542), no 600 px check (:545), the window price without taking the lower of the two (fails).
- engine files::tests::a_raw_that_cant_be_decoded_keeps_its_preview_where_it_couldnt_be_developed: a DNG with a preview, its raw IFD patched to VC-5 (header reads, decode refuses), under a ceiling that holds its samples only. The unsupported file gives its preview at full size and at 96 px. The good file is refused with a memory error there and loads as raw with room. With no room even for the samples, it is refused. Reverted (whole development admitted before the decode): fails at tests.rs:1506. Not covered by a fixture: a truncated (damaged) file. It takes the same decode-error path, and patching a strip offset in place was not reliable.
- engine files::tests::exports_never_develop_a_dngs_reduced_copy (changed): the 600 x 300 x 3 copy loads under 8 B a copy sample (the old 16 B price refused it) and at its own price + 2. At its price - 2 it is refused with an error that names the copy's size, not the full image's. Reverted to 16 B: fails at tests.rs:2010. Half-right (5 B cap but no pricing after the copy is read): fails. The earlier assertion "2 MB refuses the copy" was the over-price itself and was replaced.
- engine memory::admission::tests::an_unknown_swap_refuses_nothing_on_memory_alone: unknown swap admits 10.8 GB on 4 GB, while a memory-and-swap limit and an address-space limit still refuse. Ceiling::new leaves the swap unknown without an installed reading, and a FreeBSD reading binds both ways. Reverted (unknown swap as 0): fails at admission.rs:555.
- sysmem limits::tests::installed_memory_reads_freebsd_sysctl: new parser (memory and swap, missing swap is None). New API, so there is no reverted run.
- raw convert::tests::the_mosaic_probe_counts_the_decoded_samples: new API (probe_mosaic equals the decoded samples and developed size). No reverted run.
- Existing tests whose ceilings meant "no swap" now say swap: Some(0) (admission ram/holding helpers, three ceilings in files/tests.rs). Unknown swap no longer refuses, which is the point of finding 4.

## Regression pass over the whole PR diff (inputs whose result differs from main)
1. A photo whose floor is over the ceiling is refused with a memory error. For a raw: its samples before the decode, its development after (from the decoded header). Main tried it. Intended where the floor is a true floor.
2. A raw that doesn't decode (damaged, unsupported): main's answer (preview with its notice), except when its samples alone are over the ceiling (see root cause 2). Was a memory error at d5.
3. Merged DNG copy: read when under ceiling / 5 B a sample, then priced by its own cpp. A copy refused at its own price is a memory error. Main always read it. A copy over the 5 B cap tries the full picture, which admission prices on its own (both a copy and the full picture over the cap can't be held unless the full picture is binned small, and then it fits by its own floor).
4. Full-size Bayer AHD development: priced at the lower of the window and the whole area. Same or lower than d5, never higher.
5. macOS: nothing refused on memory alone (address space only). FreeBSD: memory and swap read. Linux, Windows: as d5.
6. HEIF too large for its primary: a small request takes its thumbnail, else a memory error (unchanged from d5, intended).
7. JPEG read_size via markers: arithmetic, truncated and odd-component JPEGs get a size for merge planning (unchanged from d5, intended).
8. bin_factor skips factors with no block (degenerate raws under 8 px a side, unchanged from d5, intended).
9. get_clamped on an empty image / zip_map of different sizes: no panic (unchanged from d5, intended).
10. A raw whose header probe fails but whose decode succeeds: d5 admitted it unpriced, now its development is priced from what was decoded. Refused only if that true floor is over the ceiling.
Cases checked just inside and outside the new limits: hold ± 2 B (window, copy), a 600 px vs 4000 px request, crop of the whole area vs a small crop, swap unknown vs 0 vs large, a ceiling equal to the samples alone.

## Checks
Run, all passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw -p lightcraft-raster -p lightcraft-sysmem --features lightcraft-codecs/heif --lib --tests -D warnings.
- cargo clippy -p lightcraft-engine -p lightcraft-raw -p lightcraft-sysmem --lib --tests -D warnings (no heif).
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw -p lightcraft-codecs: ok (only warnings in files this change doesn't touch).
- cargo clippy -p lightcraft-sysmem --lib -D warnings for x86_64-unknown-freebsd and x86_64-apple-darwin (compile and lint only, nothing run there): ok.
- Engine lib tests with heif, filters memory::, heic, binned, reduced, admit, opcode, merge, a_raw_, files::, preview: all passed (27, 12, 4, 2, 4, 3, 86 for merge, 14, 235 with 1 pre-existing ignore, 409 with 1 ignored).
- Lib tests of lightcraft-raw (132), lightcraft-sysmem (33, 1 ignored, pre-existing), lightcraft-raster (69), lightcraft-codecs with heif (134).

Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI/MCP e2e tests, GPU tests, any run on a real macOS, FreeBSD or Windows machine (findings 4 and 2's FreeBSD path are tested through the parser and Ceiling only), and timing of item 12.

## Follow-ups
1. crates/raw/src/lib.rs probe_mosaic / craft-raw: a compressed NEF's first 128 rows (and a PEF's border scan) are decoded by the probe and again by the decode. Scenario: thumbnails of a folder of NEFs, each paying about 3% extra. It needs a craft-raw API that returns the probe's rows, or the decode's own sample cap (Limits::max_samples) used in place of the probe.
2. crates/engine/src/merge/plan.rs:103 (on main): the comment says there is no AHD window, and PhotoSize.active prices the whole active area for full-size merges of Bayer raws with small crops. Merge planning then over-estimates. Scenario: a merge of DNGs with 1:1 crops planned as larger than it is.
3. crates/codecs/src/convert.rs:351: a JPEG whose CMS conversion fails is priced whole but converted fitted (over-price on a broken profile only).
4. Windows reads the current commit limit (ullTotalPageFile), not what a system-managed page file can grow to (review nit, unchanged).
5. AVIF crop vs canvas (d5 follow-up 2, unchanged).

## Replies
None of the review's four findings has a thread in this report's input. If threads are opened for them, use these:
- Finding 1: Fixed. A full-size Bayer raw developed with AHD and no list 3 is now priced as the developer holds it: the float copy of its active area plus the picture of its default crop, or the whole area's picture if that is lower. Your scratch case is a test on both sides of what it holds.
- Finding 2: Fixed. A raw is now decoded before its development is admitted, and only its samples are checked before the decode. A damaged or unsupported raw gets its embedded preview with its notice, as on main. A raw that decodes but can't be developed is still a memory error, never its preview.
- Finding 3: Fixed. A reduced copy is read when it is under the ceiling at 5 B a sample, then priced like a whole raw by its own samples per pixel. A copy refused at that price is an error, not traded for the full picture.
- Finding 4: Fixed. An unknown swap no longer stands in for twice the memory. FreeBSD's swap is read with sysctl. On macOS only address-space limits refuse.
REVIEW: The four findings of the whole-PR regression pass are fixed in one commit on 6384dcbb0, each with a test that fails without it. No photo that opens on main is now refused, except one whose samples alone can't fit.

## PR body: exact sentences to add or replace
- Replace the macOS/swap sentence with: "The ceiling is the computer's memory and swap together, at least twice its memory unless a container limits both; where the swap size isn't known (macOS grows it as needed) memory alone refuses nothing, and FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, 32-bit, wasm) always counts."
- "A raw's samples are admitted before they are decoded and its development after, from what was decoded, so a damaged raw or one of an unsupported variant still shows its embedded preview with its notice; a raw that decodes but can't be developed is a memory error for every caller, never its preview."
- "A full-size Bayer raw demosaiced with AHD is priced as the developer holds it: the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower."
- "A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is, by its own samples per pixel; a copy refused at its own price is an error, not traded for the larger picture."

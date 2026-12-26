Review of claude/6942-r1 at e41627351 (one commit on PR #6942's head 5b580bdc6, Fixes #4790)

Verdict: NOT CLEAN (one minor finding; nothing that opens today is refused, no crash path, builds clean on Linux, Windows, macOS and wasm)

All six threads are addressed in code and each has a test. The finding is a gap left in thread PRRT_kwDOU1ac_M7JDhXw (JPEG full-size buffers).

Findings
1. (minor) crates/codecs/src/jpeg.rs:25 (buffers) prices a 12-bit JPEG that takes the reduced path at its reduced samples only. But craft_jpeg::decode_reduced reads a progressive frame (SOF 0xC2) through decode_reduced_whole_image. That path first decodes every scan into the coefficients of the whole image (craft-libs ef61dfc crates/jpeg/src/lib.rs:360-372), at least 2 bytes per full-size sample. The same happens when craft_jpeg answers Unsupported and decode_for_fit falls back to a whole decode (jpeg.rs:154).
   Scenario: a 12-bit progressive 3-component 20000 x 15000 scan, previewed at 256 px. The floor counts about 28 MB of reduced samples plus their picture. The decode holds at least 0.9 GB of coefficients (4:2:0) to 1.8 GB (4:4:4). So under a 1 GB container limit it is admitted and the process is killed, which is the case the thread asked to cover. Nothing that opens today is refused: only too little is counted.
   Fix at the root: have the decoder report its own choice, i.e. whether the reduced path keeps whole-image coefficients. That needs a craft_jpeg query, because decoders live in craft-libs. Until then, buffers() can count w*h*components*2 bytes as samples when sof is 0xC2, which can't refuse a file that decodes today.
   Not measured: there is no 12-bit encoder here.

Nits
1. crates/codecs/src/heif.rs:78: when the primary is admitted, a thumbnail over image_copy_pixels (room/40) is skipped and the larger primary is decoded. This happens only for a thumbnail over about 30 % of the primary's pixels on a tiny ceiling, so it is harmless. The cap could apply only on the refused path (decode_copy).
2. docs/whats-new.md:7 (PR head): the line is still past the file's width (earlier review's nit 4). "at least twice its memory" is no longer true under a container's hard memory-and-swap limit, which this commit now honours. Suggested wording: "at least twice its memory, unless a container limits memory and swap together".
3. The earlier review's nits 1 (bin_need floor for X-Trans k=3) and 3 (double geometry probe) are resolved: the header uses the loader's own selector, and admit runs once on the raw path.

Measured with generated files (throwaway example, not committed)
These are floor and peak RSS during load_vec_reduced, at full size / 2560 / 1024 / 256 px.
- 8000x6000 RGB JPEG: 720/203/153/145 MB against 723/391/231/166 MB.
- Grey JPEG: 624/107/57/49 MB against 627/295/134/71 MB.
- 6000x4000 CMYK JPEG: 384 MB at every edge, against 771 MB.
- 8-bit PNG, 16-bit PNG and TIFF, 6000x4000: 288 MB against 362-538 MB.
- Bayer DNG, 6000x4000: 336/126/57/53 MB against 423/154/60/60 MB.
- X-Trans DNG, 6036x4020 (k = none/3/6/8): 340/84/57/54 MB against 496/61/61/61 MB.
The X-Trans 2560 row is not a breach. The loader drops the 42 MB file bytes before it bins, so the binned picture reuses them: 84 MB is under the 103 MB of peak plus file. Every other floor is under the measured peak.

Checked, no finding
- Refactors (reduction, fit_target, fitted_while_converted, converted_by_cms) behave as before. buffers() follows them: only U8 samples are fitted while converted (convert.rs linearize), CMYK and CMS-converted pictures are whole.
- The DNG copy limit binds only the selected IFD's read (craft_raw dng.rs:256-260, read_image_in). An oversized or broken copy falls back to admitting and decoding the whole raw.
- The HEIF thumbnail size is checked against max_pixels before decoding (craft_heif lib.rs:413-420). Without the heif feature, decode_copy errors and the memory reason is returned as before.
- The header's bin factor matches the loader's choice at load.rs:204 (lens ops removed; other list3 ops mean whole, as bin() refuses them).
- Ceiling::new: the v2 cap is ram plus the tightest memory.swap.max on the cgroup and its ancestors. macOS (no Installed) and Windows keep twice the RAM. The tests inject Ceiling, with no globals, so nothing races at RUST_TEST_THREADS=2.
- Hygiene: no CRLF, no scratch files, no vendor names in new prose. The commit message matches the diff. (jpeg.rs reads as binary to grep on main too.)

Checks run
- cargo fmt --check: ok.
- clippy -D warnings --all-targets with heif, for sysmem, raw, codecs and engine: ok on x86_64-linux, x86_64-pc-windows-gnu and aarch64-apple-darwin.
- Tests at RUST_TEST_THREADS=2, all ok:
  - lightcraft-raw, lightcraft-codecs (with heif) and lightcraft-sysmem, in full.
  - lightcraft-engine lib, filtered to files:: memory:: merge:: (305 passed, 1 ignored).
  - The admission tests: 9 passed.
- Revert checks, each failing at its own assert:
  - exports_never_develop_a_dngs_reduced_copy (tests.rs:1920), with the copy limit removed.
  - a_heic_thumbnail_is_admitted_on_its_own_size (admission.rs:411), with the HEIF fallback on refusal removed.
- cargo xtask wasm: ok. Its warnings are only in files this commit doesn't touch.

Not run
- clippy of lightcraft-cli for Windows and macOS: ring's build script needs a C cross compiler. Instead I checked by reading that every helper now gated is used only by the Linux-gated test at cli.rs:1660.
- The CLI integration tests.
- The full engine lib suite and the ui-egui suite.
- A real HEIC, ERF or 12-bit JPEG, and a real cgroup.
- The other reverts claimed in the fix report.

Reviewed: e4d699da26354fd8b8187ff3ab235cba17655b04
Verdict: NOT CLEAN

Review of pull request #6942 as a whole (claude/6942-d7, 11 commits on merge base e8d58db2d) against upstream main. The newest commit e4d699d (answers to the d6 review) was read line by line. For it I also read the pinned craft-libs (ef61dfc): every craft-raw sample-cap check (Limits::samples callers), the AVIF decoder (item_size, Canvas::new, parse_iprp/ipma) and the JPEG conversion fall-through in convert.rs rgb_or_gray. The older commits were checked against the d6 review's regression pass; the differences below are restated for the whole diff.

Neighbour list (mine, made before reading the author's report)
- load_bytes_now raw branch: reduced copy (decode_reduced_within), then decode_within under Ceiling::raw_samples, then the Limit-to-memory mapping, preview_reason fallback, admit_raw, outliers, lens, camera look, denoise twin.
- Every craft-raw decoder's sample-cap check: what it counts (w×h, ×cpp, ×3) against what it allocates; which ones ignore the cap (ARW2, packed12, ARW6, Coolpix); errors other than the cap that are also Limit (zero size, overflow, lossy tile cap); CR2 returning Corrupt.
- The embedded-preview fallback used as "the photo" by export, Smart Previews, caches.
- Other raw reads still on the load path: decode_reduced's own probe_info (DNG header), lightcraft_meta::extract, camera-look preview read.
- admission::header() raw arm (probe_geometry): who calls it now (admit_file is image-only in production).
- Merge planning (PhotoSize::from_header → probe_geometry), import probes (probe.rs, sidecar.rs): unchanged.
- AVIF: lightcraft's box reader vs the decoder's parse (several ipco/ipma, grid, alpha, ispe association order), sniff Avif vs Heif.
- JPEG: CMS success (whole), CMS failure (fitted fall-through), malformed profile.
- The read counter: what it counts and what it cannot see; threads (load on the calling thread).
- Ceiling: unknown memory (cap usize::MAX), wasm and 32-bit (4 GB address space, cap above 2^30), containers under 2 GB.
Compared with the author's list: theirs has no line for which reads the new counter can see, and no line for Limit errors from zero-size guards.

Findings

1. Low-medium, test proves less than it says: a_raw_is_read_once_and_its_samples_held_to_the_ceiling_by_its_decoder does not fail on the double read it was written for.
crates/engine/src/files/tests.rs:1543-1560 with crates/raw/src/convert.rs:31-40 (READS is bumped only in convert::decode_in). The d6 double read was lightcraft_raw::probe_mosaic calling craft_raw::probe_info directly, which never passes through decode_in; convert.rs:69 (decode_reduced) also reads through craft_raw directly and is not counted.
Run here: I added `pub fn header_d6(bytes) { let _ = craft_raw::probe_info(bytes); }` to crates/raw/src/lib.rs (d6's exact read, which for this untagged PEF fixture unpacks every sample: pef.rs:180) and called it in load.rs just before decode_within. The test still passes (1 passed). So the author's line "Reverted with a header read before the decode (as d6): fails at tests.rs:1559 (read twice)" holds only for a read through lightcraft_raw::probe_info, not for d6's form, and the reply "A test counts the reads of a PEF without crop tags" overstates what it guards.
Fix: count at every craft-raw read lightcraft_raw makes (one small helper around craft_raw::decode_with, probe_info, probe_info_with, decode_reduced; the engine has no craft-raw dependency, so every read it can reach is then counted), and re-run the test with d6's form reinstated to show it fails.

The code of e4d699d is otherwise sound on every point the d6 review raised:
- Decode once: the load path reads no header before decode_within for any raw format; ERF/MEF special case gone; nothing re-reads samples after the decode (meta::extract and the camera look read Exif and the embedded JPEG only).
- Floor of the raw cap: every craft-raw check against Limits::samples counts samples it then allocates as u16 or f32 (erf.rs:79, mef.rs:71, orf.rs:214, pef.rs:163, nef.rs:693/724/809, cr3.rs:206, raf.rs:201, rafc.rs:63, rw2.rs:588, srw.rs:98, kodak.rs:69, mrw.rs:127, tiffraw.rs:37/331, crw.rs:32), so cap = room / 2 B never refuses a raw whose samples fit. Unknown memory gives usize::MAX, wasm and 32-bit give a cap above 2^30, so the mapping only acts under a ceiling below about 2.1 GB.
- AVIF: craft-image-codecs avif_decode.rs:852-866 allocates Canvas::new(ispe w, h, Rgb or Rgba, u16) before any picture; w × h × 3 × 2 is a floor; grid returns None (priced at its displayed size, a floor).
- JPEG: with `!cms` gone the price is the fitted picture; rgb_or_gray falls through to the fitted conversion when cms_to_linear_rec2020 fails (convert.rs:351-367) and holds more when it succeeds, so it is the lower of two floors.

Nits
- crates/engine/src/files/load.rs:127 maps every RawError::Limit under a lowered cap to "its samples alone need more than ...". craft-raw also returns Limit for zero sizes (tiffraw.rs:37 `total == 0`, erf/mef/orf/srw/kodak `n > 0`) and overflow guards, so a damaged zero-width DNG under a ceiling below about 2 GB gets a false memory message and no preview. Disclosed in the PR body; the root fix is a distinct error in craft-raw (author's follow-up 2).
- crates/codecs/src/avif_decode.rs stored_size reads the first ipco and ipma only; the decoder concatenates every ipco and every ipma (craft avif_decode.rs:316-351). Only unusual or hostile files differ; the result is None (priced at its displayed size) or a different ispe.
- crates/engine/src/memory/admission.rs:233: the raw arm of header() (probe_geometry) is now reached only by tests; admit_file is image-only in production. A comment or removal would stop someone wiring it back before a decode.
- Reply wording "Every raw is now read once per load": a DNG thumbnail still parses its header in decode_reduced (convert.rs:67, :69) before falling back to the full decode. Headers only, no samples; say "its samples are unpacked once".

Regression pass, whole diff (inputs whose result differs from main)
- Any image whose floor is over the ceiling: refused with a memory error before decode (main tried and could abort). Intended.
- Any raw whose samples are over Ceiling::raw_samples: refused by its decoder before unpacking, memory error (main aborted). Intended. CR2 over the cap returns Corrupt, so it gets its embedded preview (craft-raw cr2.rs:255): only below about 100 MB for the largest CR2s; follow-up.
- A raw decoded and over its development floor: memory error, never the preview. Intended.
- A damaged or unsupported raw: main's embedded preview, also when its samples can't fit, if its decoder refuses before counting; under a ceiling below about 2.1 GB a Limit-guarded damaged raw becomes a memory error (nit 1). Disclosed.
- Untagged PEF, ORF, ERF, MEF, NEF: samples unpacked once (d6 twice; main once). Intended.
- ARW2 one-byte, packed12, ARW6, Coolpix CYGM: not held to the cap, as on main; development admitted after decode.
- Cropped AVIF: priced at its stored canvas; refused where only its displayed picture fits (main aborted). Intended. Uncropped AVIF: unchanged price. Grid AVIF: displayed size.
- JPEG with a CMS profile: priced fitted (d6 whole). Opens wherever main opened it.
- Merged DNG reduced copy: read within ceiling / 5 B a sample; comment now gives the reason (linear copies only, cpp 1 to 4: craft dng.rs reduced_ifd, validate_image_layout). Unchanged price from d6.
- Unchanged from d6 and checked there: HEIF coded canvas and thumbnail fallback, JPEG markers and coefficients, binned price from binned_area, AHD window, opcode-list normalization, bin_factor skipping factors with no block, raster get_clamped/zip_map no longer panic, Linux/Windows/FreeBSD/macOS ceilings, merge plan JPEG read_size.
- Unknown memory: nothing refused, identical to main.

Out-of-scope follow-ups
- craft-raw cr2.rs:255: return Limit, not Corrupt, over the caller's cap (otherwise a CR2 whose samples can't fit is served as its embedded preview to export and Smart Preview builds).
- craft-raw: a distinct error for "over the caller's max_samples" (nit 1).
- craft-raw arw.rs:676, :696, arw6.rs:530, coolpix.rs:49/99: check the caller's cap.
- merge/plan.rs:78 probe_geometry still unpacks an untagged PEF's, an ORF's and an ERF/MEF's samples to plan a merge, as on main.
- Windows reads the current commit limit, not what a system-managed page file can grow to (sysmem installed_memory).

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw -p lightcraft-raster -p lightcraft-sysmem --features lightcraft-codecs/heif --lib --tests -- -D warnings: ok.
- cargo test --lib: lightcraft-raw 132 passed; lightcraft-codecs (heif) 135 passed; lightcraft-engine (heif) filters memory:: files:: merge:: 318 passed, 1 ignored.
- Finding 1 experiment (d6-form header read before decode_within): the read-once test still passes. Patch reverted afterwards.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw -p lightcraft-codecs: ok.
- Diff hygiene: no CRLF, only .rs and .md files, no other vendors' names in added lines or commit messages.
Not run: codecs integration tests (float_tiff JPEG CMS test), raster and sysmem tests, the CLI/MCP e2e (ulimit) tests, full engine and ui-egui suites, cargo xtask ci, GPU tests, macOS/Windows/FreeBSD, the author's other revert runs, any timing with real PEF/NEF/ORF files.

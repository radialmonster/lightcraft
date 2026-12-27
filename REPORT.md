Reviewed: 7788e84df975e87ccabb548091aeb56b6e8c7b79
Verdict: NOT CLEAN

Review of pull request #6942 as a whole (claude/6942-d8, 12 commits on merge base e8d58db2d) against upstream main. The newest commit, 7788e84df (answers to the d7 review), was read line by line. For it I also read the pinned craft-libs (ef61dfc): craft-raw's public readers, and the AVIF decoder's parse_meta, parse_iprp and parse_ipma. The older commits were checked against the d7 review's regression pass. Its differences are restated below for the whole diff.

Neighbour list (mine, made before reading the author's report)
- Every craft-raw reader that lightcraft_raw calls: decode_with, probe_info, decode_reduced. Also every one it could call: decode, probe_info_with, orientation, and the public modules dng_lines, ljpeg_lines and opcode_raw. Plus re-exports used without a wrapper (embedded_preview*, bounded_preview, semantic_masks, ljpeg, probe).
- Other crates that depend on craft-raw directly: meta (mrw::parse, Exif only), catalog, gpu, pipeline, merge, ui-egui, web. The counter can't see them.
- The engine loader's raw branch after the decode. The camera look / starting colour and the DNG mattes run in a rayon::join and both are given the file's bytes. Lens metadata and the outlier pass also run there.
- Which thread each read runs on. The counter is thread-local. The test calls load_vec_within from a test thread that isn't in a pool, and production runs it inside rayon::scope.
- The source-scan test: forms it can't see (a `use craft_raw::probe_info` import, a function passed by value, a group import).
- admission::header() with its raw arm removed: every caller of admit_file, and whether a raw can still reach it (merge planning, import probes, export).
- AVIF stored_size compared with the decoder's join: several iprp, ipco and ipma boxes, property order, the 65,536 cap, a primary item listed twice in pitm, and grid images.
- Test-only header()/admit_header(): whether production pricing and the tests still agree.
Compared with the author's list: theirs has no line for the thread each read runs on, or for reads inside the rayon::join arms.

Findings

1. Low-medium: the read-once test proves less than its doc and the reply say. A second unpacking inside the loader's rayon::join passes it.
- Where: crates/engine/src/files/tests.rs:1555-1559 (the `reads` closure), with crates/raw/src/reads.rs:7-9 (the thread-local count) and crates/engine/src/files/load.rs:214-224 (rayon::join).
- Why: load_vec_within runs on the test thread, which isn't in a rayon pool. rayon::join from outside a pool hands both closures to pool workers, so every read in them is counted on another thread. Those closures are starting_colour_for_photo (the camera look) and dng_mattes, and both are given `bytes`.
- Run here: I changed the second arm to `|| { let _ = lightcraft_raw::probe_info(&bytes); dng_mattes(&bytes, &info) }`. That is d6's read: for this PEF without crop tags it unpacks every sample. The test still passed (1 passed).
- So these claims hold only for reads on the calling thread: the doc "every read craft-raw makes for the app is counted", and the reply "the read-once test fails if a second read comes back". The camera look is a plausible place for that read to come back, since it already reads the file for its embedded JPEG.
- Fix, checked here: run the measured calls on a one-thread pool, so join, scope and par_iter work stays on the thread being counted. In the test: `let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();` and `let reads = |read: &(dyn Fn() + Sync)| pool.install(|| { let before = ...; read(); ... - before });`. With the same probe_info in the join arm, it fails at tests.rs:1566 ("96: its samples are unpacked once", left 2, right 1). Both experiment changes were reverted afterwards. An alternative is a global atomic counter. It would race at RUST_TEST_THREADS=2, so the pool is the better fix.

Everything else in 7788e84df is sound on every point the d7 review raised:
- reads.rs wraps the only three craft-raw readers that lightcraft_raw calls. Nothing else in crates/raw/src, meta or engine calls decode*, probe_info* or orientation, or dng_lines, ljpeg_lines or opcode_raw (grep).
- convert::decode_reduced's header read of the whole picture is now counted. The thumbnail assertion (lookup + 1) matches.
- header() returns None for a raw. admit_file is called only in load.rs's image branch, after the raw branch has returned. merge/plan.rs prices raws with its own PhotoSize::of_raw, not header(). No production path loses a check.
- The test-only header() keeps the old raw pricing, so the admit_raw-against-header equality tests still compare the same things.
- AVIF stored_size now joins every ipco across every iprp into one property list, and searches every ipma in box order, with 1-based indices into the joined list. That is what craft image-codecs parse_meta and parse_iprp do (avif_decode.rs:210-222, :312-330), and Container::ispe takes the first ispe of the primary item in association order (:433). Over 65,536 properties it gives None, where the decoder refuses the file. Either way nothing is decoded at a size it didn't price.

Nits
- crates/raw/src/reads.rs:52-74 every_read_goes_through_here matches only the text `craft_raw::<name>(`. It misses `use craft_raw::probe_info;` then `probe_info(..)`, a group import, and `.map(craft_raw::probe_info)`. It is good enough as a tripwire. Matching `craft_raw::<name>` without the parenthesis, plus a scan for `use craft_raw::{`, would close it.
- crates/raw/src/reads.rs:38-48 each_read_is_counted tests wiring that a reader can verify: three one-line wrappers (AGENTS.md rule 27). It could go. The engine test, with finding 1 fixed, is the behavioural guard.
- crates/codecs/src/avif_decode.rs stored_size uses the first pitm box, while the decoder keeps the last one (parse_meta overwrites c.primary). Only a hostile file has two. The result is None or the wrong item's ispe. It is a floor either way, as the decoder refuses a mismatched size.

Regression pass, whole diff (inputs whose result differs from main)
- An image whose floor is over the ceiling (JPEG, PNG, TIFF, HEIF, AVIF, the rest): refused with a memory error before it is decoded. Main tried and could abort. Intended.
- A HEIF whose primary image is refused but which has a thumbnail within image_copy_pixels: a small request is served from the thumbnail; a large one gets the memory error. Intended.
- A raw whose samples are over Ceiling::raw_samples: its decoder refuses it before unpacking, with a memory error (main aborted). Intended. This acts only under a ceiling below about 2.1 GB. Unknown memory gives usize::MAX, which is identical to main.
- A raw that decoded but whose development floor is over the ceiling: a memory error, never its preview. Intended (export and Smart Previews take the result as the photo).
- A damaged or unsupported raw: its embedded preview, as on main. Under a ceiling below about 2.1 GB, one whose decoder returns Limit for a zero size or an overflow gets a memory error instead. Disclosed in the body; craft-raw follow-up.
- CR2 over the cap returns Corrupt, so it gets its embedded preview (craft-raw cr2.rs:255). Follow-up.
- ARW2 one-byte, packed12, ARW6 and Coolpix CYGM: not held to the cap, as on main. Development is admitted after the decode.
- Untagged PEF, ORF, ERF, MEF, NEF first rows: samples unpacked once (main once). Unchanged from main.
- Merged-DNG thumbnail: the reduced copy is read only within ceiling / 5 B a sample. Otherwise the whole raw is decoded under raw_samples and then priced. Identical to main when memory is unknown.
- Merge planning of an ERF or MEF: probe_geometry instead of probe_info. The size, active area, CFA and cpp are the same (raw test the_geometry_probe_estimates_no_white_balance), and the white balance it skips is unused by the plan. Intended.
- read_size of a JPEG: read from its markers, not read_header. An arithmetic-coded JPEG now has a size for merge planning (main: error, so no plan). Intended.
- JPEG conversion: fit_target, fitted_while_converted and converted_by_cms are behaviour-preserving extractions. The old and new conditions were compared line by line and give the same result for alpha / no alpha, CMS / matrix / none, grey / RGB, at and around tw = w / 2.
- binned: can_bin and binned_area are extracted unchanged. bin_factor now skips a factor whose binned_area is None. On main such a factor returned Ok(None) from develop_binned_masked and was developed whole. Now the next smaller factor, or a whole develop, is chosen up front. The same picture results, or a binned one where main developed whole. Intended (it is priced).
- raster get_clamped on an empty image, or a buffer shorter than its size: T::default() instead of a panic. zip_map of mismatched sizes: the overlap instead of a panic. Intended. No caller relied on the panic.
- Ceilings: Linux MemTotal and SwapTotal with cgroup v1/v2; Windows GlobalMemoryStatusEx, a new FFI call in sysmem, which AGENTS.md allows, with a SAFETY comment; FreeBSD sysctl; macOS memory only, so nothing is refused; 32-bit and wasm with 4 GB of address space.

Out-of-scope follow-ups (main or craft-libs, unchanged by this PR)
- craft-raw cr2.rs:255: return Limit, not Corrupt, over the caller's cap.
- craft-raw: a distinct error for "over the caller's max_samples", so that zero-size and overflow guards aren't read as memory.
- craft-raw arw.rs:676, :696, arw6.rs:530, coolpix.rs:49/99: check the caller's cap.
- merge/plan.rs:78 probe_geometry still unpacks an untagged PEF's and an ORF's samples to plan a merge, as main did with probe_info.
- Windows: the current commit limit, not what a system-managed page file can grow to.

Checks run (RUST_TEST_THREADS=2, at 7788e84df)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw --features lightcraft-codecs/heif --lib --tests -- -D warnings: ok.
- Lib tests:
  - lightcraft-raw: 134 passed;
  - lightcraft-codecs (heif): 136 passed;
  - lightcraft-engine (heif), filters read_once and memory::: 32 passed.
- Finding 1 experiments:
  - a probe_info read in the join arm: the test still passes;
  - the same read, with the test on a one-thread pool: it fails at tests.rs:1566.
  Both experiment changes were reverted.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw -p lightcraft-codecs: ok. Its 5 warnings are all in files this PR does not touch (import/job.rs, devices.rs, disk_space.rs, face_download.rs, preview pool.rs).
- Diff hygiene: no CRLF; only .rs and .md files; no other vendors' names in added lines or in commit messages.

Not run:
- the engine files:: and merge:: filters (the author ran them);
- codecs integration tests;
- raster and sysmem tests;
- the CLI and MCP e2e tests;
- the full engine and ui-egui suites;
- cargo xtask ci;
- GPU tests;
- macOS, Windows and FreeBSD;
- the author's half-right AVIF and read-scan runs.

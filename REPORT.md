Review of claude/report-4790 change: branch claude/4790-raster-alloc @ 29478fba5 against upstream main 22af65b4 (Fixes #4790)

Verdict: NOT CLEAN

Findings (most severe first)

1. The memory check covers only the first float copy, so the same photo still aborts a little later (crates/codecs/src/convert.rs:131-141, crates/raw/src/lib.rs:445-450, crates/raster/src/lib.rs:94-104).
   Scenario, run here with the release CLI on Linux and a 750 KB PNG claiming 16000x16000 (3.07 GB float picture), under a process address-space limit (ulimit -v):
   - 4.0 GB limit: "image too large: 16000×16000", exit 1. The check works.
   - 6.0 GB limit: the decode passes the check, then "memory allocation of 3072000000 bytes failed", SIGABRT (exit 134). The backtrace shows a Cow::into_owned copy of the full-size Rgb32f inside lightcraft_pipeline::render (crates/pipeline/src/lib.rs:999), under engine media::render::run_checked. catch_unwind there cannot catch an abort.
   - 11000x11000 at a 4.0 GB limit: the check passes, then a 484 MB (4 bytes a pixel, full-size Plane) allocation aborts later in the render.
   So the protected window is only "even one float buffer cannot be had". Every size between that and the render's peak working set (several full-size buffers: the render copy, develop planes, the resize, the export encode buffer) still aborts the process. Platform by platform:
   - Windows (commit limit, no overcommit): this window is wide, because every allocation commits.
   - Linux (heuristic overcommit): only a single request larger than RAM+swap is refused, and smaller pictures end with the OOM killer, not an abort. The check catches only the absurd case.
   - macOS: large allocations are almost never refused, so the check catches nothing short of an overflow.
   - wasm32: it does catch byte-count overflow (an integer overflow that otherwise panics) and memory.grow failure for the first buffer. The next full-size buffer still traps.
   Also unchecked at the same size: the CMS path's device_samples and output vectors (convert.rs rgb_or_gray, IccKind::NeedsCms), the CMYK path, the raw data clone in develop_balanced (raw/src/lib.rs:421) and the demosaic's own intermediate planes in craft-libs. Merge (panorama/HDR canvases) and export buffers are not touched at all.
   Cost: one mmap/munmap (or VirtualAlloc/VirtualFree) pair per decode, microseconds, no page touched. Cheap, but it buys little.
   Root-cause fix: decide admission once, before the decode, against the photo's peak working set and the engine's existing memory model (crates/engine/src/memory.rs, which already reads lightcraft_sysmem::effective_total/available and cgroup limits; crates/engine/src/prep.rs:82-119 already estimates 12 bytes a pixel for decodes). Refuse there with one error that names memory. Separately, build the buffers that stay alive with a fallible Image::try_new that keeps the reserved Vec (the pattern denoise-core/src/run.rs:37 and engine/src/print/compose.rs:272 already use), not a reserve-and-release probe. The probe also races with other threads that allocate between the probe and the real allocation.

2. No test fails without the codec/raw checks, and the added CLI sweep does not reach them (apps/lightcraft-cli/tests/it/cli.rs:1492-1570).
   All six sweep inputs are refused by the decoders' own pixel limits, before the changed code runs. The test passes on main too, as the draft says. A failing-without test is cheap on Linux, though: a ~750 KB PNG at 16000x16000, rendered by the CLI under a 4 GB RLIMIT_AS (for example `sh -c "ulimit -v 4000000; exec lightcraft-cli render ..."`), aborts without the fix and returns "image too large" with it. That runs in seconds. (Rule 29.)

3. zip_map now turns a size mismatch into a silently wrong picture instead of an error (crates/raster/src/lib.rs:187-210).
   The production callers (pipeline/src/masks.rs:1247 guided_coeffs, reached from the public guided_cross; merge/src/features.rs:124-126) always pass equal sizes today, so no user-visible crash is fixed. A future mismatch (for example a mask refined at preview size against a full-size guide) would yield zeroed guided-filter coefficients, a wrong mask with no message. Before, the assert was caught by the dispatch catch_unwind and shown as an error.
   Fix: give zip_map an equal-size precondition that returns Option/Result (callers propagate it), or debug_assert plus intersect sizes and document it. Don't invent pixels. get_clamped returning the default for a zero-size image is fine: there is no pixel to read.

Nits
- convert.rs:127-130 re-derives, by hand, when linearize reduces while reading ("reduced" = Jpeg + no alpha + U8 + !NeedsCms + not already_linear + not CMYK). It must stay in step with rgb_or_gray/linearize. Today a NeedsCms profile whose model does not match falls back to the reduced convert but is still checked at full size: a needless refusal, conservative. Better: let linearize/rgb_or_gray report or perform the allocation they make.
- The two error texts differ for the same cause. "image too large: W×H" (codecs) reads like a format limit, not memory; raw says "not enough memory to develop this raw". The whats-new entry quotes both. One memory-specific wording would tell the user what to do (close other work, use a 64-bit build).
- The draft PR body is accurate to the diff. "it ... panicked on wasm" holds for byte-count overflow only: an allocation failure on wasm is a trap (abort), not a panic.

Out of scope follow-ups
- pipeline::render has no error channel for an allocation failure (crates/pipeline/src/lib.rs:999, returns Rendered, not Result). Scenario: any picture whose render working set exceeds available commit aborts the app, as shown in finding 1.
- Merge canvases are sized from alignment output without an admission check (crates/merge). Scenario: a panorama whose projected canvas is huge allocates it infallibly.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-raster -p lightcraft-codecs -p lightcraft-raw --all-targets -D warnings: pass.
- Lib tests of raster (70), codecs (131) and raw (129): pass.
- Revert check: with get_clamped and zip_map restored to main, both new raster tests fail and check_alloc_refuses_a_size_that_overflows passes. The check_alloc test is not a regression test, since check_alloc is new.
- New CLI test (release build): pass. As noted above, it does not reach the change.
- cargo check --target wasm32-unknown-unknown for raster, codecs and raw: pass.
- The address-space experiment in finding 1 (release CLI, Linux).

Checks not run: cargo xtask ci, clippy/tests of lightcraft-cli as a whole, pipeline/merge/engine/ui-egui suites, the Windows and macOS legs. The GUI and MCP display of the new errors was not verified; the CLI prints them and exits 1.

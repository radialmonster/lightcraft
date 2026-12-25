# Report: storytold/lightcraft#4790, round 3

Branch: claude/4790-r3 (pushed to origin), one commit
Head: 41760f39ae8c81a77564c6133359495bb82a625c
Base: upstream/main cc863a3bbc2bb9f8e79f25f10393299d09614f2d
Built from claude/4790-r2 (97d8ccbed), smaller: 8 files, about 330 lines added, against 15 files and 610 in r2.

## Root cause
A header can state a picture within the decoders' pixel limits whose decode needs more memory than the process can ever get. The allocation that fails aborts the app (unsaved work lost). Nothing compared the photo's memory need with the machine before decoding.

## How each review finding was settled
1. Cost per decode. The Ceiling is now read once per process (a OnceLock in Ceiling::of_process). total_ram itself is not cached, so its other callers (budget, merge, export, faces) are unchanged.
   Measured, release build, Linux, 4 cores, 2000 calls each, three runs:
   - r2, per decode: 34 to 37 us (reads /proc/meminfo, the cgroup files and /proc/self/limits each time). On macOS and FreeBSD it also started a sysctl process each time. A process spawn measures about 1.0 to 1.1 ms here, so that is the macOS cost per decode (estimated, not measured on a Mac).
   - r3, per decode: about 0.5 us for the whole admit_file (header read included). The cached ceiling costs nothing measurable.
   - The codecs' extra write per buffer (r2's Image::try_new) is gone. Here, for a 24 MP float buffer allocated then filled, it cost 2 to 3 ms (69 to 71 ms against 72 to 73 ms, medians); the review measured 8 to 15 ms on its machine.
2. Windows. memory::total_ram is not changed: making it answer on Windows would change the cache budget on small machines (it is 1.5 GiB when unknown, a quarter of RAM when known), the merge room and the export memory check. So the figure is used for the ceiling only. sysmem gets installed_memory(): Windows GlobalMemoryStatusEx (one kernel32 call in sysmem's existing win32 module, with a SAFETY note; sysmem is one of the two crates allowed unsafe), Linux /proc/meminfo. No new dependency.
3. Swap. The ceiling is max(2 x RAM, RAM + swap). Swap is SwapTotal on Linux and the page file (commit limit less RAM) on Windows; macOS grows its swap, so 2 x RAM there. Unit test: 4 GB RAM refuses a 10.8 GB floor with 2 GB swap and admits it with 8 GB.
4. Image::try_new, AllocError and codecs Error::OutOfMemory are dropped. Nothing only they catch justified the write: with the admission in place, the CLI test passes without them.
5. zip_map keeps its signature and no caller changes. Images of different sizes are combined over their overlap (from the top-left), and a buffer shorter than its size counts only the rows it holds. It never invents a pixel. All callers pass equal sizes by construction, so nobody can hit this today. get_clamped on an image with no pixels reads the default. Rows and columns can be zero after a zero-size crop, so this one is reachable in principle, and it costs no signature change.
6. New CLI test render_refuses_pictures_past_the_address_space_limit (Linux): a valid 5 MB DNG (20000 x 20000, one Deflate strip) and a valid 2.5 MB PNG of the same size, rendered under ulimit -v 4000000. With the change both exit 1 with the memory message. With the admit_file call commented out of files/load.rs, both abort (SIGABRT, "memory allocation of 4800000000 bytes failed"). I ran each case first to check both. The r2 header-claim sweep is dropped: it passed with and without the change, so it guarded nothing new.
7. Coverage is stated in What's New, the module notes and the PR text. The co-author line uses Andrew Frahn <andrew@emmertex.com>, the address on that person's own commits in PR #3008 (all three non-merge commits).

## Tests, and which fail without the change
- cli render_refuses_pictures_past_the_address_space_limit: fails (abort) with the admission call removed, for both the DNG and the PNG.
- raster get_clamped_reads_a_default_from_an_image_with_no_pixels and zip_map_of_images_of_different_sizes_combines_their_overlap: both panic with the old function bodies restored.
- engine memory::admission (5 tests, injected ceilings): ordinary large photos are admitted on 8 GB; the swap rule; previews; the address-space limit; the floor's growth. They test new code.
- sysmem: parse_installed and parse_address_space_limit on synthetic text, and installed_memory_is_known on Linux and Windows. The last one also exercises the Windows call on the Windows CI leg.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy --all-targets -D warnings for raster, sysmem, engine and lightcraft-cli: clean. clippy -D warnings --all-targets for sysmem on x86_64-pc-windows-gnu: clean.
- cargo check --target x86_64-pc-windows-gnu -p lightcraft-engine: passes, with no warnings in the changed files. This checks it compiles only; nothing ran on Windows.
- Lib tests at RUST_TEST_THREADS=2: engine 4121 passed (12 ignored), raster 69 passed, sysmem 31 passed (1 ignored).
- lightcraft-cli --test it filtered to render_refuses: 3 passed.
- cargo xtask layers: OK. cargo xtask wasm: passes, with no warnings in the changed files.

## Checks not run
- The full cargo xtask ci and ci --quick, and the assets, parity and roots checks (no manifests, assets or crate roots changed).
- The full CLI integration suite, and the ui-egui, mcp and pipeline suites. pipeline and merge are not changed now.
- Any run on Windows or macOS. No GUI run.

## Follow-ups (not fixed here)
- The renderer has no error channel. An admitted photo can still abort in a full-size render on a machine short of memory: crates/pipeline/src/geometry.rs:430 (SampleMode::Copy, base.into_owned()), from pipeline/src/lib.rs:1056.
- Decodes outside files::load are not admitted:
  - merge frames (crates/merge/src/frame.rs:186);
  - the watermark image (export/watermark.rs:298);
  - map tiles (map/service.rs:226);
  - the raw embedded-preview quick path (files/fs.rs:41-47);
  - the mosaic-only raw decodes in export DNG (export/prepare.rs:578), cmd/convert.rs:255 and denoise/products.rs:211.
- total_ram starts a sysctl process on every call on macOS and FreeBSD (crates/engine/src/memory.rs:55-74). Its callers are export/prepare.rs:368, merge.rs:154, and available_ram via faces_index.rs:143. Caching it, and giving it a Windows figure, are behaviour changes of their own.
- Credit: confirm the contributor agrees to the co-author line, and whether docs/contributors.md should list them (AGENTS.md rule 20).

## Draft PR
Title: Refuse a photo too large for this computer's memory instead of crashing, and stop two raster panics

Body:
A file can state a picture size the decoders accept but whose decode needs more memory than the app can ever get. The allocation that failed closed the app, and unsaved work was lost. LightCraft now reads the photo's header before decoding it in the main loader. If the photo can't fit, it fails with an error that names memory and says how much the photo needs.

- engine, memory::admission: called from files::load, the loader used to open, preview, thumbnail and export a photo in the app, the command line, automation and the web.
  - The need is a floor: the full-size float picture, plus a raw's mosaic. A JPEG or binned raw preview is counted at its own size.
  - It is compared with the most the process can ever have, read once per process: memory (or a container's limit) plus swap, at least twice the memory, and any hard address-space limit (ulimit, 32-bit, the web).
  - Large raws, panoramas and scans that open today on an ordinary computer still open.
- sysmem: reads the installed memory and swap (Linux /proc/meminfo; Windows GlobalMemoryStatusEx) and the address-space limits (/proc/self/limits). Windows uses the figure only for this check. The memory budgets are unchanged.
- raster: get_clamped on an image with no pixels reads the default instead of panicking. zip_map of two different sizes combines their overlap instead of asserting; its signature and callers are unchanged.

Not covered:
- A photo that passes can still close the app later, while it is rendered, on a computer short of memory. The renderer has no way to report a failed allocation yet.
- Merge frames, a watermark image, map tiles, a raw's embedded preview read on its own, and the raw decodes of DNG export, conversion and denoise are not checked.
- Windows was checked by compiling only; nothing ran on Windows or macOS.

Tests: a command-line render of a valid 5 MB DNG and a 2.5 MB PNG, both 20000 × 20000, under a 4 GB address-space limit. Both aborted before this change and now exit with the memory error. Unit tests cover the admission rule with injected memory sizes, and the two raster fixes.

Checks:
- fmt;
- clippy -D warnings for raster, sysmem, engine and the CLI, and for sysmem on the Windows target;
- lib tests for raster, sysmem and engine;
- the CLI render_refuses tests;
- cargo xtask layers and wasm;
- cargo check for the engine on x86_64-pc-windows-gnu.
Not run: the full cargo xtask ci, the ui-egui, mcp and pipeline suites, and any run on Windows or macOS.

The ideas come from #3008 by Andrew Frahn (emmertex), credited as co-author.

Fixes #4790

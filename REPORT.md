Independent review: claude/4790-r3 (head 41760f39a, one commit on upstream main cc863a3bb), Fixes #4790

Verdict: CLEAN

No finding. I checked the admission rule against the loader and decoders it guards:
- Floor: a full-size raw holds its mosaic beside the demosaiced active area (load.rs take_develop_balanced_masked). Every non-JPEG codec turns its whole buffer into float before resampling (codecs convert.rs rgb_or_gray, then fit). A raw preview counts its mosaic plus the fitted size, and the real binned picture is that size or larger. A JPEG preview counts the fitted size, and the real DCT-scaled picture is that size or larger. A merged-DNG thumbnail counts no mosaic. Wherever the estimate is off it comes out low, so it admits more photos, never fewer.
- A photo that opens today is not refused on an ordinary computer. The decoders cap a picture at about 1 GP. At that cap the largest floor is about 15 GB, which is under twice the memory of an 8 GB machine. On Linux with no swap, any floor above twice the memory is a single allocation that the default overcommit heuristic refuses anyway. A raw whose header can't be read is admitted (from_header returns None), so the embedded-preview fallback is kept. A container uses memory.max only, plus the host's swap, which can only admit more. wasm and 32-bit builds are capped at 4 GB; anything over that could never be addressed.
- Ceiling read once per process: the memory figures don't change at runtime. A process can't raise its own rlimits past the hard limit. The cgroup directories are already cached for the life of the process (own_dirs).
- Windows: MEMORYSTATUSEX is 4+4+7*8 = 64 bytes with no padding and dwLength is set. A zero return or zero physical memory gives None, which refuses nothing. The page-file subtraction saturates. It compiles and passes clippy for x86_64-pc-windows-gnu.
- Coverage: all four entry points to load_bytes_now go through admit_file.

Nits
1. crates/raster/src/lib.rs:153 zip_map: a size mismatch was a panic. It now gives a silent, smaller result. In guided_coeffs (crates/pipeline/src/masks.rs:1247), cip would then be narrower than p, and its rows() helper would read the wrong rows or none. The mask would come out wrong with no error. No current caller passes mismatched sizes. A debug_assert_eq! on the sizes would keep the mismatch visible in tests and debug builds while still not crashing in release.
2. The "Not covered" list in whats-new and the draft PR leaves out a few other full raw decodes outside the main loader: building a camera profile (crates/engine/src/camera_profiles.rs:404), the DNG checks in import (crates/engine/src/import/job.rs:730, :863), and the grid's own camera-preview decode (crates/engine/src/files/fs.rs:47; it decodes an embedded preview, which is mostly covered by "a raw's embedded preview").
3. A HEIF preview with an embedded thumbnail decodes only that thumbnail (codecs heif.rs:64), but it is counted at full size. A refusal would need about 85 MP or more in a 512 MB container with no swap, so this is theoretical.
4. On Windows the swap figure is the current commit limit, and on macOS it is assumed to be as much again as the memory. Both can grow (a system-managed page file, dynamic swap). This could matter only for a picture over about 650 MP on a 4 GB machine, and the render of such a picture would almost certainly fail anyway. Swap added while the app runs is not seen until a restart.

Draft PR text vs diff: matches. The Checks list claims a cargo check for the engine on the Windows target; I did not repeat that and checked only sysmem. The commit names no other vendor's product. The diff has no CRLF and no scratch files.

Out-of-scope follow-ups: none new beyond nit 2, which the PR already partly lists as not covered.

Checks run (worktree at 41760f39a, RUST_TEST_THREADS=2):
- cargo fmt --all --check: pass
- cargo clippy -p lightcraft-raster -p lightcraft-sysmem -p lightcraft-engine -p lightcraft-cli --all-targets -D warnings: pass
- lib tests: raster 69 passed; sysmem 31 passed, 1 ignored; engine 4121 passed, 12 ignored
- cargo test -p lightcraft-cli --test it render_refuses: 3 passed
- cargo check and clippy -D warnings --all-targets for lightcraft-sysmem on x86_64-pc-windows-gnu: pass
- Revert check: with the admit_file call removed from load.rs, render_refuses_pictures_past_the_address_space_limit fails. The DNG render aborts with signal 6 ("memory allocation of 4800000000 bytes failed"). The call was then restored.
Not run: cargo xtask ci, layers, wasm, the engine check on the Windows target, the mcp, pipeline and ui-egui suites, and anything on Windows or macOS.

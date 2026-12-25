Independent review: claude/4790-r2 (97d8ccbed, on upstream main cc9751147), new PR "Fixes #4790"

Verdict: NOT CLEAN

Findings, most severe first:

1. Each decode spawns a process on macOS and FreeBSD (crates/engine/src/memory/admission.rs:52, called from files/load.rs:87).
   admit_file builds Ceiling::of_process() on every load, and that calls memory::total_ram(). On macOS and FreeBSD, total_ram runs /usr/sbin/sysctl (or /sbin/sysctl) as a child process each time (memory.rs:62 and :67).
   Scenario: scrolling a grid of PNG, TIFF or HEIC photos, or a batch export. Every thumbnail, preview and export decode now does a fork and exec before it starts.
   On Linux each decode also re-reads /proc/meminfo, the cgroup memory files and /proc/self/limits.
   Fix: compute the Ceiling once per process (a OnceLock, as sysmem's own_dirs already does). RAM, the cgroup limit and rlimits don't change under a running process.

2. Windows refuses nothing, but the release note says it does (docs/whats-new.md:5-9, admission.rs:51-54).
   On Windows, total_ram() is None and address_space_limit() is None (it reads Linux only). On a 64-bit build the ceiling is therefore empty and admit_decode always returns Ok.
   Scenario: a 30000 × 30000 PNG on an 8 GB Windows machine still ends the app with an allocation abort, as before. The codecs try_new can catch that one picture, but not raws, the u8 decode buffer or the render.
   The release note and the draft body say that a photo too large for memory is "an error, not a crash" and give no platform exception. The body lists only "Windows' commit limit" as not covered.
   Fix: either name Windows (and any platform where memory is unknown) as not covered in the release note and the body (AGENTS.md rule 15), or give Windows a RAM figure. The sysinfo crate is already in the dependency tree.

3. The end-to-end test does not guard the admission (apps/lightcraft-cli/tests/it/cli.rs: render_refuses_a_picture_past_the_address_space_limit).
   I removed the admit_file call in files/load.rs and kept the codecs try_new: the test still passes, because try_new refuses the 4.8 GB buffer. It fails (SIGABRT, "memory allocation of 4800000000 bytes failed") only when both the admission call and the codecs change are reverted. With only the admission (codecs reverted) it passes.
   So nothing checks that admit_file is wired into the loader, or that it covers a raw (which try_new never covers).
   Fix: add a test that only the admission can pass. Use a raw or DNG past the limit, or inject a Ceiling into load. Then decide whether try_new is still needed (see 4).

4. try_new makes every full-size codec decode slower for a guarantee the admission mostly already gives (crates/raster/src/lib.rs:477-494, codecs convert.rs:51, 80, 87, 100).
   Before, Rgb32f::new got pre-zeroed pages from the allocator at no write cost. try_new writes the whole buffer once more.
   My measurement for a 24 MP [f32;3] buffer, allocate and then fill, 4 cores: calloc 37-45 ms, try_new 46-53 ms (+8 to 15 ms, matching the body's 15 ms). That cost lands on every full-size JPEG, PNG or TIFF load and export.
   Simpler, with the same graceful failure: probe with try_reserve_exact, drop it, then allocate with vec![T::default(); n]. That measured 35-46 ms, no extra cost.
   Or drop try_new and Error::OutOfMemory entirely and rely on the admission, which does give the tested result on its own (see 3).

Nits:
- RAM_FACTOR = 2 ignores the real swap size (admission.rs:255, 313). On a small Linux machine with a large swap file, a photo whose floor lies between 2 × RAM and RAM + swap opens today (slowly) and is now refused. Examples: above about 330 MP non-raw on 2 GB of RAM, about 650 MP on 4 GB. macOS has dynamic swap, so the same applies there. /proc/meminfo SwapTotal is already read in the same place. max(2 × RAM, RAM + SwapTotal) would never refuse what swap could hold.
- A raw is judged by its sensor size even when its load ends up showing only the embedded preview (an unsupported compression). That only matters past 2 × RAM or a hard limit, for example on the web with about 4 GB.
- The header-claim sweep (render_refuses_files_whose_header_claims_a_huge_picture) also passes with the admission and the codecs change both reverted: main already refuses these as TooLarge or malformed. The inputs are fine as regression guards, but they are not inputs that crashed before.
- zip_map returning a Result changed five callers (masks.rs:531, :1337, :1486, haze.rs:86, merge features.rs:125). All of them get equal sizes by construction, and all of them swallow the error. The draft says the error is one "its callers pass on", which is not what the diff does. Reword the body. A non-panicking zip_map that kept its signature would have been less churn.
- Draft body against the diff: "checks every decode" is true for files::load. Decodes outside it are not covered: merge frames (crates/merge/src/frame.rs:186), the watermark image (export/watermark.rs:298), map tiles (map/service.rs:226) and the raw embedded-preview quick path (files/fs.rs:41-47). The body names raws outside the main loader but not these.
- The Co-authored-by trailer carries a contributor's e-mail address. Confirm they consented to that credit (AGENTS.md rule 20) and that docs/contributors.md should list them.

What I checked and found sound:
- No photo that opens today on a computer with 8 GB or more is refused. The floor counts only the full float picture plus a raw's mosaic. It uses the same header readers as the decoders, and an unreadable header admits the file. Underestimates (the JPEG reduce threshold, gain maps, the u8 buffer) only err towards admitting.
- Containers: the cgroup limit is the binding limit, and past 2 × limit the decode would be OOM-killed anyway. ulimit -v and -d are honoured. A 32-bit or wasm build is capped at 4 GB, which it could not exceed anyway.
- Reduced previews: a JPEG or a DNG with reduced copies is admitted at the preview size, and a binned raw keeps its mosaic in the floor.
- get_clamped on an empty image now returns the default instead of panicking.
- Every caller of zip_map and of the new codecs error compiles (clippy over all changed crates and the CLI). The refusal reaches the CLI as an error exit and the load error path elsewhere. I did not check it in the GUI.
- The change does not fix the deeper cause (infallible allocations in the decoders and the renderer). The body says so as a follow-up.

Out-of-scope follow-ups:
- "Memory facts are read per call": crates/engine/src/memory.rs:55-74 (total_ram) spawns sysctl on every call on macOS and FreeBSD. Its other per-call users are export/prepare.rs:343, merge.rs:142 and available_ram, which faces_index.rs:124 calls. Caching it would help them too.
- "Renderer has no allocation error channel": an admitted photo can still abort in a full-size render (the draft already names this).

Checks run (worktree at 97d8ccbed, its own target dir):
- cargo fmt --all --check: ok
- cargo clippy -D warnings --all-targets on raster, sysmem, codecs, pipeline, merge, engine and lightcraft-cli: ok
- RUST_TEST_THREADS=2 lib tests: raster, sysmem, codecs and merge ok (29 + 131 + 29 + 70 passed). Engine 4078 passed. Pipeline filtered to masks, guided and haze: 72 passed.
- lightcraft-cli integration filtered to render_refuses: 4 passed.
- wasm check (cargo check --target wasm32-unknown-unknown over the changed wasm crates): ok. One unused-import warning in engine face_download.rs, which is untouched by the PR and is on main.
- Revert experiments on the two new CLI tests, as reported in findings 3 and the header-claim nit above.
- Micro-benchmark of try_new against calloc in a scratch crate (not committed).
- No CRLF, no scratch files, and no other vendors' names in new prose.
Not run: the CLI integration suite in full, the full cargo xtask ci, the ui-egui and mcp suites, the Windows and macOS legs (findings 1 and 2 are from reading the code), and any GUI run.

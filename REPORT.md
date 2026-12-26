# 6901-r2: settle the review of claude/6901-fix

Branch: claude/6901-r2
Head: fb5009d51 (one commit)
Base (upstream/main): 47d9fef1b
Replaces: claude/6901-fix (29806cf95). The commit carries that change plus the fixes below.

## Findings, checked in the code first
All five held.
1. Start marker armed through the library open. Correct: the branch removed started() from the app creator, so the marker stayed armed through open_session and only a panic emptied it. Fixed: the creator calls started() again, as on main. The first painted pass arms the marker again (App::watch_painting) and the second empties it. The marker now covers only the first painted frame.
2. A close on a loss skipped saving typed text. Correct: logic() returned before frame.rs's close path. Fixed: on a loss, App::watch_window calls save_unfinished_edits before it sends Close. A refusal is logged and nothing is asked.
3. The photo renderer replaced the window device's lost callback. Correct: ctx.rs set wgpu's callback on the adopted device, which dropped egui-wgpu's wrapper and the watch's. Fixed at the root: Gpu::with_device sets no lost callback on the window's device. The host's callback is set through RenderState::set_device_lost_callback, so is_device_lost is set. It records the loss for the watch and forwards it to the photo renderer through the new gpu::window_device_was_lost, which acts only when renders run on that device. This also removes the review's out-of-scope follow-up: after adoption, a person's close on a lost Vulkan device no longer drops the surfaces.
4. macOS vanished silently. Correct: on_exit ends the process before main's handling. Fixed: App::start_again_after_loss runs in on_exit before exit(0). A loss before the first frame relaunches with the next renderer (relaunch_after_failure, with pending Finder opens). A later loss records gpu-lost.marker and restarts on the CPU. It does not restart over held launch files, Finder opens or a quit, or when the process was itself a GPU-loss restart. That last guard is stricter than the 120 s "too soon" check elsewhere, so the start time needs no plumbing.
5. Destroyed ignored. Correct. Fixed: every reason counts. install() also checks RenderState::is_device_lost(), which egui-wgpu keeps from device creation on, so a loss before the watch was set is noticed.

Nits
- Minimised start: the first frame is now counted in ui(), which runs only on painted passes (WindowWatch::painting), not in logic passes.
- What's New now matches: macOS restarts too, and typed text is kept.
- When retries are used up, or another copy holds the marker, a first-frame loss gets its own text: "its window could not draw its first frame (the GPU device was lost)". Before, it said "stopped drawing". The GPU-loss handling is otherwise unchanged.
- Remembering a fallback chosen after an out-of-memory loss: not changed. A small fix is not possible. started() writes window-renderer in a new process, so the child would need a new relaunch variable or a marker format change. Stated in the PR body and in docs/gpu-pipeline.md, with LIGHTCRAFT_GPU_BACKEND=dx12 as the way back.
- The macOS path has no test: the host tests are cfg(not(macos)), and it calls exit(0) paths. Stated below.

## Tests (RUST_TEST_THREADS=2)
- window_gpu::tests::a_lost_window_device_is_told_from_a_failed_start: logic-only passes paint nothing, a first-frame loss, a later loss through the renderer's flag, and Destroyed counted as a loss. With the Destroyed filter put back it FAILS (window_gpu.rs:849, Run != Lost).
- tests::a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start: started() empties the marker before the first pass, and the first painted pass arms it. With the re-arm removed it FAILS (tests.rs:1824, "the first frame is covered").
- tests::a_window_closed_on_a_lost_device_saves_the_text_being_typed: types into Settings > Import > Copyright, records a loss and checks that the text is saved. With the save call removed it FAILS (tests.rs:1875, "" != "Example Name").
- Finding 3 has no automated test: it needs a real device to lose, and the photo renderer's DEVICE_LOST flag is a process global that other tests share.

## Checks
Ran:
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft-gpu -p lightcraft --all-targets -- -D warnings: ok (Linux)
- cargo test -p lightcraft --bins: 198 passed
- cargo test -p lightcraft-gpu --lib: 75 passed, 8 ignored (need a GPU)
- cargo check and clippy -D warnings, lightcraft-gpu, wasm32-unknown-unknown: ok
Not run:
- macOS and Windows builds. The macOS-only start_again_after_loss was never compiled here: CI's macOS leg is its first compile.
- A real device loss on DX12, Vulkan or Metal (no hardware; a software adapter cannot report one).
- cargo xtask ci --quick, parity, layers (no dependency change), and lightcraft-ui-egui tests (not changed).

## Follow-ups (unchanged from the first report)
- Why the first frame needs so much memory: kernel adoption on the window's device during the first frame (ui-egui app/prefs.rs:73, then gpu/src/lib.rs adopt_window_device), the CJK font atlas, and first-frame thumbnail uploads. Delaying warm_up by a few frames is the cheapest thing to measure.
- LIGHTCRAFT_GPU_BACKEND=gl: wgpu-hal "Could not lock adapter context" panics on the lc-gpu threads. Separate issue.
- Not remembering a fallback chosen after a short out-of-memory loss: see the nit above.

## Draft PR
Title: Close a window whose GPU device is lost instead of leaving it blank

Body:
On Windows with DX12, a graphics card with little free memory can run out of memory while LightCraft records its first frame. wgpu counts that as a lost device. The window renderer then drops every frame with a validation error and never panics, so the window stayed blank white and LightCraft never noticed. The start was also marked as done before any frame was painted, so the existing retry with the next renderer could not run.

This change watches the window's own device:
- The app owns the window device's lost callback. It is set through egui-wgpu, so the painter hears the loss too, and passed on to the photo renderer, which no longer replaces it when it renders on the window's device. Every loss reason counts, and so does a device that was lost before the callback was set.
- The start marker is emptied once the window is up, as before. It is armed again only while the first frame is painted, counted in painted passes, so a slow library open or a minimised start is not blamed on the renderer.
- When the device is lost, text being typed is saved and the window closes. The library and settings are saved as on any quit.
- A loss before the first painted frame counts as a failed start: LightCraft starts again at once and tries that renderer last. This uses the existing retry and its limit of 4 relaunches.
- A later loss goes through the existing GPU-loss restart, which renders on the CPU and says why. This now also covers a device the photo renderer never adopted.
- macOS does the same from the app's exit handler, because the process ends there.

Known limit: after an out-of-memory loss on the first frame, the renderer that starts next is remembered, even if the memory was short only for a moment. Fixing that needs a new relaunch flag, so it is left as a decision for maintainers. `LIGHTCRAFT_GPU_BACKEND=dx12` brings DX12 back.

Tests: a unit test for the watch, plus two host tests. One drives painted frames with a start marker and forces the loss the way wgpu reports it. The other types text and checks it is saved on the loss. Each fails without its part of the change. Ran fmt, clippy -D warnings --all-targets for lightcraft and lightcraft-gpu, the lightcraft tests (198 passed), the lightcraft-gpu lib tests, and the wasm check and clippy for lightcraft-gpu. Not tested without hardware: a real device loss on DX12, Vulkan or Metal. The macOS-only path was not compiled here, and the Windows leg was not run; CI covers both builds.

Fixes #6901

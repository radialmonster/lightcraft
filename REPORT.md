Review of claude/6901-r2 at fb5009d51 (one commit, Fixes #6901), against upstream/main 47d9fef1b. Prior review: claude/report-6901-review. PR text: claude/report-6901-r2.

Verdict: NOT CLEAN (one finding, macOS only; the rest holds)

All five findings from the first review are fixed in the code as the r2 report says. I checked each one in the diff. The macOS-only code now compiles: cargo check and clippy -D warnings --all-targets pass for aarch64-apple-darwin (see Checks). There is no unbounded restart loop. On Linux and Windows, a first-frame loss uses relaunch_after_failure, and a later loss uses restart_after_gpu_lost. Both count against the same MAX_RETRIES bound (window_gpu.rs respawn), and then the "stopped while running" dialog shows. A later loss is also stopped by the 120 s too_soon guard. On macOS, the relaunched_after_gpu_lost guard is stricter, so it cannot loop either. Exit and unsaved work: typed text is saved in watch_window, before Close. on_exit then saves the library and settings on every platform. The library lock is released before any child starts: on macOS by release_library_lock (main.rs, before start_again_after_loss); elsewhere eframe drops the app before main relaunches. The window marker lock is handed on by release_for_relaunch. The photo renderer no longer replaces the window device's lost callback. The only other lost callback (nn.rs:111) is on denoise's own device.

Findings

1. macOS: when the app does not restart after a loss, the window still vanishes without a word. Main shows a dialog in the panicking case.
   apps/lightcraft/src/main.rs:312-317 (start_again_after_loss returns, or ignores restart_after_gpu_lost's false), then on_exit main.rs:433 exit(0).
   Scenario: a Mac whose Metal device is lost twice. The first loss restarts on the CPU. The restarted process is a GPU-loss restart, so relaunched_after_gpu_lost() is true for its whole life. On the next window loss, even hours later, start_again_after_loss records gpu-lost.marker and returns. on_exit then calls exit(0), and the window disappears with no message. The same happens with a quit, a Finder open waiting, or launch files held by the library chooser. It also happens when relaunch_after_failure and restart_after_gpu_lost have both used up the retry bound. On Linux and Windows, every one of these cases ends in stopped_while_running ("LightCraft stopped: … the GPU device was lost") with the log path. On main, a macOS loss that panicked went through the came_up path to the same dialog. Now the watch closes the window first, so that path is never reached.
   Fix: when start_again_after_loss does not restart (any early return after the loss is recorded, or restart_after_gpu_lost returns false), call stopped_while_running(&stopped_text("its window stopped drawing (the GPU device was lost)", Some(&reason)), log_file) before exit(0). A quit request is the exception: leave that one silent. The log path would have to be kept in WindowStart. Do the same for the first-frame case when relaunch_after_failure returns false and no restart follows.

Nits
- The first painted frame is counted per ui() call, not per painted frame (window_gpu.rs:433 painting, main.rs:274 watch_painting). eframe's run_ui calls logic() and ui() up to max_passes (2) times per painted frame when anything requests a discard, for example the library-problem shield on its creation frame (crates/ui-egui/src/app/frame.rs:700). If the first frame has two passes, the second pass empties the marker before anything is painted. A DX12 out-of-memory loss on that paint then counts as a later loss: the GPU-loss restart runs on the same renderer, not the next one. I measured with a throwaway test (not committed) that drives the real App on a demo library. Frame 0 had one pass and frame 1 had two, so the common start is fine. Fix: count only pass 0 (ctx.current_pass_index() == 0) or use ctx.cumulative_frame_nr().
- window_gpu.rs:403: install() checks rs.is_device_lost() for a device lost before the watch. On Windows the window's device is handed to eframe as WgpuSetup::Existing, and egui-wgpu then sets no callback (egui-wgpu lib.rs:351-355 in fork f911a07), so the check cannot fire there. The loss is still heard, because a callback set on a lost device is called with Destroyed, which now counts. The r2 report's line "which egui-wgpu keeps from device creation on" is true only for devices egui-wgpu creates.
- macOS start_again_after_loss drains only the Finder intake. Paths the Finder struct already took but had not opened (finder.rs:21-26, paths/files) are not passed to the relaunch. Main's retry paths have the same gap, so this is a follow-up, not caused by this change.

Out-of-scope follow-ups
- No new ones. The first report's follow-ups still apply: first-frame memory (warm_up adoption during the first frame), GL "Could not lock adapter context", and not remembering a fallback chosen after a short out-of-memory loss.

Checks
Ran on fb5009d51:
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft-gpu -p lightcraft --all-targets -- -D warnings (Linux): ok
- cargo check -p lightcraft --bins and cargo clippy -p lightcraft --all-targets -- -D warnings, both for --target aarch64-apple-darwin: ok. ring's C build needed clang plus stub headers (TargetConditionals.h, string.h, stdlib.h, assert.h) in place of the Apple SDK. This is a type-check only: nothing was linked or run on macOS.
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bins: 198 passed
- RUST_TEST_THREADS=2 cargo test -p lightcraft-gpu --lib: 75 passed, 8 ignored (need a GPU)
- The throwaway multi-pass probe described above (reverted)
Not run: the revert checks of the three tests (the r2 report has them, and I did not repeat them), the wasm check (wasm32 target not installed here), cargo xtask ci, lightcraft-ui-egui tests (not changed), Windows builds, a real device loss on any backend, and a macOS run or link.
Hygiene: no CRLF, no scratch files, no other vendors' names in new text. The commit message and PR text match the diff, except the is_device_lost wording in the nit above.

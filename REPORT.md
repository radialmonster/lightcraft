# 7015-d1 report

Branch claude/7015-d1, head 4cd1ac0ab7f10798cd96ade99a96482b091f697b = PR head 948c4d911236e3d5db2a5cf3d4b993cdce1d2ad0 plus one commit (no merge, no rebase).

## What changed, per finding

1. Maintainer P2, first presented frame (window_gpu.rs:435). eframe has no hook after a present, so the watch now decides "first frame or not" when the loss is heard, not when the next pass counts frames. wgpu-core calls the lost callback synchronously on the thread whose submit failed (Device::lose), so: a loss heard on the UI thread before the next frame's first pass came from painting the first frame (the DX12 case, failed start); a loss heard on another thread (the photo renderer's poll, a reset while the window waits) once the first frame went to the painter is a loss while running. A working device at the next frame's first pass (check now takes egui's pass index) marks the first frame presented. The renderer-lost flag read in check counts as heard off the UI thread. lost() and closed_on_loss() both use this one value. Host regression extended: one frame painted, then the device lost on another thread before the next pass gives closed_on_loss Some(false).
2. Maintainer P3, rapid-repeat guard before both recovery branches (main.rs:315, 1101). New window_gpu::after_loss(Loss) -> AfterLoss is the one place that decides what follows a loss, used by both main's post-run path and macOS App::start_again_after_loss. too_soon now blocks the renderer retry as well as the restart. Tested as a table of 12 cases (what_happens_after_a_loss), including "too soon on the first frame".
3. Thread: time taken before the exit work (main.rs:333). The watch stores when the loss was heard; both paths measure lost_again_too_soon to that instant (lost_after), falling back to elapsed only when the loss came from a panic with no recorded loss.
4. Thread: Finder paths already taken (finder.rs:107). Finder::retry_requests now also returns opens read but not handed to the app (self.paths, the batch being checked, checked files waiting behind a notice). Files the app already holds (chooser or import queue) stop the renderer retry on macOS (held_for_retry), as do LAUNCH_FILES_HELD on the panic path; the creator now sets LAUNCH_FILES_HELD right after Finder::launch so a panic before the first pass sees them.
5. Thread: Quit in the native-menu queue (main.rs:314). NativeMenu::take_quit empties the queue on a loss, drops the other commands and reports Quit; watch_window then calls WindowWatch::ask_quit, which feeds Loss.quit on both paths.
6. Bot 1 / thread: device lost before the watch is set (window_gpu.rs:415). install now sets the callback first, then reads egui-wgpu's flag, then polls the device once (wgpu delivers Destroyed for a lost, idle device in a poll). Doc comments in window_gpu.rs and crates/gpu/src/ctx.rs no longer say setting a callback calls it.
7. Bot 2: macOS quit still shows the stop message after a renderer panic (main.rs:1155). After a loss with a quit (Finder intake, a quit Finder took, now shared with main through Finder::quit_flag, or a menu Quit), AfterLoss.quiet: the Nightly record is finished, the error logged and main returns Ok without the dialog.
8. Bot 3 / thread: allow(dead_code) on WindowStart (main.rs:156). The three fields and their initialisers are #[cfg(target_os = "macos")]; the allow attributes are gone; the non-macOS tests no longer set them.
9. Bot 4 / thread: refused typed text (main.rs:273). Not changed in code: a refused save is a value the engine rejected; writing it elsewhere would bypass that check, and nobody can answer a question on a lost device. docs/gpu-pipeline.md now says text is saved as the close button does and a refused value is named in the log, not kept.

## Tests and checks
- New/changed tests: window_gpu::tests::a_loss_after_one_presented_frame_is_not_a_failed_start, a_loss_is_timed_when_it_is_heard, what_happens_after_a_loss, a_lost_window_device_is_told_from_a_failed_start (updated); tests::a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start (third case added); finder::tests::a_window_closing_keeps_the_opens_it_took.
- Reverted run: with the old first-frame rule (painted < 2) and the old retry_requests (intake only) put back, a_loss_after_one_presented_frame_is_not_a_failed_start, a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start and a_window_closing_keeps_the_opens_it_took FAILED; all pass with the fix. The decision table fails without the too_soon term on next_renderer by reading (not run reverted).
- cargo test -p lightcraft --bin lightcraft (filters window_gpu:: finder:: a_window_ a_loss what_happens_after), RUST_TEST_THREADS=2: 32 passed, 0 failed.
- cargo test -p lightcraft-gpu --lib: 75 passed, 8 ignored.
- cargo clippy -p lightcraft -p lightcraft-gpu --bins --lib --tests -D warnings: clean (Linux).
- cargo fmt --check: clean.
- Not run: macOS build. Most of findings 4, 5 and 7 is macOS-only code (start_again_after_loss, take_quit, quit_flag, the LAUNCH_FILES_HELD store); cargo check --target aarch64-apple-darwin failed twice in ring's C build (no macOS SDK headers here), so it is checked only by reading. CI's macOS job must confirm it compiles.
- Not run: wasm check (crates/gpu changed only a comment), full ui-egui suite, cargo xtask ci, a real device loss on hardware, install()'s poll on a real lost device (no GPU here).

## Replies
PRRT_kwDOU1ac_M7JGYSl: Finder::retry_requests now returns opens taken from the intake but not handed to the app (being checked or waiting behind a notice), so both retry paths pass them on; files the app already holds stop the macOS renderer retry instead, and a test covers the taken batches.
PRRT_kwDOU1ac_M7JGYSn: On a loss the window empties the native-menu queue (NativeMenu::take_quit), drops the other commands and records a queued Quit on the watch, which the shared after-loss decision reads as a quit on both exit paths.
PRRT_kwDOU1ac_M7JGYSp: The watch now records when the loss was heard, and both paths measure the rapid-repeat interval to that moment instead of to the end of the exit work.
PRRT_kwDOU1ac_M7JH2Dv: install now sets the callback first, then reads egui-wgpu's flag, then polls the device once so wgpu reports a device already lost and idle; the doc comments here and in crates/gpu no longer say setting a callback calls it.
PRRT_kwDOU1ac_M7JH2D1: The three fields and their initialisers are now compiled on macOS only and the allow attributes are gone.
PRRT_kwDOU1ac_M7JH2D6: Left as is: a refused save is a value the engine rejected, and keeping it elsewhere would bypass that check with nobody able to answer; the docs now say a refused value is named in the log, not kept.
REVIEW: First-frame success is now decided when the loss is heard (a loss heard off the UI thread once the first frame went to the painter is a running loss; a working device at the next frame's first pass marks it presented), with the one-frame-then-loss case in the host test; one function, window_gpu::after_loss, decides what follows a loss on both paths, applies the rapid-repeat guard before the renderer retry too, keeps a quit silent after a renderer panic, and is tested as a table of cases.

## PR text
Suggested paragraph to add to the PR description: "What happens after a loss is decided in one place (window_gpu::after_loss) for every platform: a quit asked for through Finder or the menu bar ends quietly; a loss within two minutes of a GPU-loss restart starts nothing again, not even the next renderer; Finder opens the window had taken go to the renderer retry. A loss heard on another thread after the first frame went to the painter counts as a loss while running." Title and What's New stay correct.

## Follow-ups
- apps/lightcraft/src/window_gpu.rs (WindowWatch::record): a loss heard off the UI thread while the first frame is still being painted counts as a running loss, so that start restarts on the CPU instead of trying the next renderer. Needs a present hook in eframe to close.
- apps/lightcraft/src/main.rs (macOS start_again_after_loss): files the app already holds could be handed to the renderer retry as Finder paths instead of stopping it.
- A real lost-device test for WindowWatch::install (software adapter plus Device::destroy) would cover the poll.

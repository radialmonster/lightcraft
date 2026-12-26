# review-7015-d1

Commit 4cd1ac0ab7f10798cd96ade99a96482b091f697b (claude/7015-d1, last commit) against its parent 948c4d9112, PR #7015.

Verdict: CLEAN

Each review item is settled, nothing that worked before is broken, and every macOS block reads as compiling. Every loss path ends in one of: next renderer, CPU restart, quiet quit or the "LightCraft stopped" message.

## Findings
None that block.

## Nits
1. apps/lightcraft/src/main.rs:271-273 and the reply to PRRT_kwDOU1ac_M7JGYSn. A menu-bar Quit is drained (take_quit) only when check() reports Check::Lost. If the renderer panics after the loss but before the next check (the egui-wgpu panic of #1337), the queue is never read. The receiver goes down with the unwound App, so main's post-run path sees quit = false and restarts or tries the next renderer instead of quitting. Finder's quit has the same need and now shares an Arc (finder.rs quit_flag). Fix: have the menu's Quit handler set a shared AtomicBool that main reads too. Or reword the reply: it now says "on both exit paths", which is true only when a check ran after the loss.
2. docs/gpu-pipeline.md:252 is one 176-character line where the paragraph wraps at about 105. Wrap it.
3. window_gpu.rs install: when the callback fires between set_device_lost_callback and the is_device_lost() read, record_loss runs twice. The is_none guard keeps the first record, but "device was lost" is logged twice. Cosmetic.

## Item by item
- P2, first presented frame: settled as far as eframe allows. The loss is classified when it is heard (Lost.first_frame), using the thread and the presented mark in check(pass_index 0, painted > 0). Checked against wgpu-core 30.0.1. handle_hal_error calls Device::lose for OutOfMemory, Lost and Unexpected, and lose() calls the closure synchronously on the failing thread, so a DX12 close() OOM inside egui-wgpu's paint is heard on the UI thread. eframe (storytold fork f911a07) calls App::logic inside run_ui, so current_pass_index() in check is the real pass index. Remaining gap, which the author listed: an OOM on another thread while frame 1 is still being painted, such as photo kernels built on the window's device during warm_up, is now a running loss (CPU restart) rather than the next renderer. Both recover. A present hook in the storytold egui fork would close it at the presenter boundary, which is the root the maintainer named.
- P3, rapid-repeat guard: after_loss gates next_renderer and restart on !too_soon. Both paths use it (main.rs:328, 1134). The decision table covers every combination.
- Time measured after cleanup: Lost.at is set when the loss is recorded and lost_after is used on both paths. When the loss arrives through the renderer flag, the time is the check that saw it, not the poll. That is a negligible difference.
- Finder opens already taken: retry_requests now adds self.paths, the probe batch and self.files. That set equals has_files(), so HostImport::Pending is covered. app_holds plus finder_paths reproduces what note_for_restart counts for LAUNCH_FILES_HELD, so the macOS restart condition did not lose a term. Files the app holds block the retry (held_for_retry) and the restart, so the person gets the message. Before, they were dropped silently.
- Menu Quit: works on the closing path; see nit 1.
- Device lost before the watch: install now sets the callback, then reads egui-wgpu's flag, then calls poll(Poll). Checked: maintain() builds a Destroyed invocation when !valid && queue_empty, and device_poll fires the closures after the device locks are released. The callback runs on the creator's UI thread with no egui or wgpu lock held. ui_thread is not set yet and painted == 0, so it counts as first_frame. Locks held during the callback: lose() keeps wgpu's device_lost_closure lock (if-let temporary). The callback takes only leaf locks: WatchState.lost, gpu BROKEN_REASON, egui's repaint, and no wgpu call. No path takes WatchState.lost around a wgpu call. In check(), the lock temporary in the if condition is dropped before record() locks again, so it cannot deadlock.
- Bot 2, quit after a renderer panic: the AfterLoss.quiet branch finishes the Nightly record and returns Ok without stopped_while_running. The marker is recorded before it.
- Bot 3, allow(dead_code): gone. The fields and their initialisers are cfg(macos), and the three tests that build WindowStart are cfg(not(macos)).
- Bot 4, refused typed text: not changed in code. The docs now say a refused value is named in the log. Reasonable.

## macOS blocks read as the compiler would
- watch_window: `start` borrows self.2 shared while take_quit borrows self.4 mutably. These are disjoint tuple fields of &mut self, so it compiles. is_some_and(NativeMenu::take_quit) matches FnOnce(&mut NativeMenu) -> bool. `key == QUIT` is String == &str. ask_quit is used only here, under the same cfg.
- start_again_after_loss: every name is in scope (lost_again_too_soon, relaunched_after_gpu_lost, MEMORY_SESSION, RESTART_LIBRARY). Instant is Copy. All locals are used (in_memory feeds recorded, before_first_frame feeds the message). No moves out of &self.
- main: finder.quit_flag() is taken before `finder` moves into the creator closure. LAUNCH_FILES_HELD.store sits after `files` is rebound by finder.launch. The cfg'd WindowStart initialisers match the cfg'd fields. started_at is Copy and still used after the closure on every platform. finder.rs: the AtomicBool and Ordering imports are used outside cfg (the module builds for macOS or test); quit_flag is cfg(macos) and used in main.
- Non-macOS: Loss, AfterLoss, lost_after and quit_asked are all used by main's post-run path, so nothing is dead. The Linux test build of the lightcraft bin produced no compiler warnings.

## Restart loops and dead ends
Traced both paths: the macOS on_exit path and main's post-run path, the latter for a panic or, outside macOS, a close. A failed relaunch falls through to recording the loss, then a quiet quit, a restart or the message. With window_lost Some, `stopped` is always Err, so the message is reached. A loss within RAPID_REPEAT of a GPU-loss restart now starts nothing, the renderer retry included, and the four-relaunch cap still applies. I found no loop and no silent end.

## Follow-ups (out of scope)
- Present hook in the egui fork, for the first-frame boundary (window_gpu.rs WindowWatch::record).
- A lost-device test of WindowWatch::install with a software adapter and Device::destroy. This would exercise the poll.

## Checks
Run (Linux, at 4cd1ac0ab):
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bin lightcraft with filters window_gpu:: finder:: a_window_ a_loss what_happens_after: 32 passed, 0 failed, no compiler warnings.
- cargo fmt --check -p lightcraft -p lightcraft-gpu: clean.
- wgpu-core 30.0.1 and egui fork f911a07 sources read for the callback, poll and pass ordering.

Not run:
- clippy (the author reports it clean on Linux).
- A macOS build (no SDK here; read by hand, as above).
- The wasm check (crates/gpu changed only a comment).
- The tests with the change reverted.
- The full ui-egui suite.
- A real device loss.

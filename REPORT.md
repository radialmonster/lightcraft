Fix round c1 for PR #7015 (issue #6901)

Branch: claude/7015-c1, head 948c4d911236e3d5db2a5cf3d4b993cdce1d2ad0. This is the PR head f9024d28bef59f896ec8d0ec0af4de293657da8b plus one commit. It is not rebased and main is not merged.

What was decided
All five threads are real. They are settled as one rule on every system:
- A loss is a failed start when no frame has been painted yet. That holds whether it happens before the first pass or during the first frame, and whether the window closes on it or the renderer panics first. The start marker is armed, and the next renderer is tried unless a quit is waiting.
- A later loss goes through the GPU-loss restart. It does not restart within RAPID_REPEAT (120 s) of a GPU-loss restart, and the existing relaunch cap still applies.
- A clean exit empties the marker.
- A quit request stops any restart, whether the window had read it or not.
macOS now follows the same rule from on_exit. A macOS renderer panic still lands in main's path, which now runs the renderer retry there too: the old not-macOS gate is removed, because on macOS main only reaches that code after a panic.

Threads
PRRT_kwDOU1ac_M7JFVtF (main.rs 261): Fixed. When the Lost branch closes on a loss before the first frame, it now arms the start marker. main also arms it right before relaunch_after_failure. A device lost as the window came up now retries the next renderer. A slow library open without a loss stays unmarked. New host test.
PRRT_kwDOU1ac_M7JFVtG (main.rs 299): Fixed. When no loss closed the window, start_again_after_loss now empties the marker. A Quit between the first frame's passes no longer makes the next macOS start skip Metal. A renderer retry still keeps the marker, because relaunch_after_failure hands it on first.
PRRT_kwDOU1ac_M7JFVtI (main.rs 300): Fixed. Finder::retry_requests adds the quit that launch() already took (Finder.quit) to the unread intake. start_again_after_loss uses it, so a quit is honoured even when the first update was skipped. New finder test.
PRRT_kwDOU1ac_M7JFVtK (main.rs 322): Fixed. macOS now uses lost_again_too_soon with the process start time, which is kept in WindowStart.started_at, as main does elsewhere. A loss hours after a GPU-loss restart restarts again. The 4-relaunch cap is unchanged.
PRRT_kwDOU1ac_M7JFVtN (main.rs 1067): Fixed. The new WindowWatch::lost() returns how the window closed, or, when a loss was recorded but not yet checked, whether a frame had been painted. main uses it when the renderer panicked. A plain close keeps closed_on_loss, so a window the person closed is not restarted. New watch test.

Tests (each fails without its part; I reverted each part, ran the test, saw FAILED, then restored it)
- tests::a_window_device_lost_before_the_first_pass_closes_the_window_as_a_failed_start (thread F)
- finder::tests::a_window_closing_before_its_first_update_keeps_the_quit_request (thread I)
- window_gpu::tests::a_lost_window_device_is_told_from_a_failed_start, extended with a recorded loss that was never checked (thread N)
Threads G and K change code that only exists on macOS. They have no runnable test here and were checked only by the macOS type check and lint below.

Checks run
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft --all-targets -- -D warnings (Linux): ok
- cargo clippy -p lightcraft --all-targets --target aarch64-apple-darwin -- -D warnings: ok. ring's C build used clang, -ffreestanding and stub headers. This is a type check and lint only: nothing was linked or run on macOS.
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bins: 202 passed
- The revert checks above
Not run: cargo xtask ci, the wasm check (the change is only in apps/lightcraft), lightcraft-gpu tests (that crate is unchanged), Windows builds, and a real device loss on any backend.

Follow-ups (were on main before this PR)
- After a renderer panic, the Finder struct is dropped. Its retained quit and the paths it took but had not opened (finder.rs:21-26) are lost to main's retry and restart decision. Scenario: Quit arrives, the renderer panics before the first update, and main restarts.
- The stop text promises CPU rendering when nothing was recorded (launch.rs stopped_text with an in-memory session or a failed record write), as noted in claude/report-6901-r3-review.

PR title: unchanged.
PR body: add these bullets after the "A loss before the first painted frame" bullet, and change the test line as shown below. Full new body:

On Windows with DX12, a graphics card with little free memory can run out of memory while LightCraft records its first frame. wgpu counts that as a lost device. The window renderer then drops every frame with a validation error and never panics, so the window stayed blank white and LightCraft never noticed. The start was also marked as done before any frame was painted, so the existing retry with the next renderer could not run.

This change watches the window's own device:
- The app owns the window device's lost callback. It is set through egui-wgpu, so the painter hears the loss too, and it is passed on to the photo renderer, which no longer replaces it when it renders on the window's device. Every loss reason counts, and so does a device that was lost before the callback was set.
- The start marker is emptied once the window is up, as before. It is armed again only while the first frame is painted, so a slow library open or a minimised start is not blamed on the renderer. A frame is counted once, even when it takes more than one pass. A clean quit empties it.
- When the device is lost, text being typed is saved and the window closes. The library and settings are saved as on any quit.
- A loss before the first painted frame counts as a failed start: LightCraft starts again at once and tries that renderer last. This includes a device already lost when the window came up. This uses the existing retry and its limit of 4 relaunches.
- A loss followed by a renderer panic is handled as that loss, not as a generic stop.
- A later loss goes through the existing GPU-loss restart, which renders on the CPU and says why. This now also covers a device the photo renderer never adopted. A loss within two minutes of such a restart is not restarted again.
- When LightCraft does not start again (retries used up, a second loss right after a restart, files waiting to open), it shows the "LightCraft stopped" message with the log path. A quit request, read or not, stays silent.
- macOS does the same from the app's exit handler, because the process ends there.

Known limit: after an out-of-memory loss on the first frame, the renderer that starts next is remembered, even if the memory was short only for a moment. Fixing that needs a new relaunch flag, so it is left as a decision for maintainers. `LIGHTCRAFT_GPU_BACKEND=dx12` brings DX12 back.

Tests: a unit test for the watch, a Finder test, and three host tests. They drive painted frames (one with two passes) with a start marker, force the loss the way wgpu reports it (also before the first pass), and check that typed text is saved on the loss. Each fails without its part of the change. Ran fmt, clippy -D warnings --all-targets for lightcraft (Linux, plus a type check and lint for aarch64-apple-darwin) and lightcraft-gpu, the lightcraft tests (202 passed), the lightcraft-gpu lib tests, and the wasm check and clippy for lightcraft-gpu. Not tested without hardware: a real device loss on DX12, Vulkan or Metal. The macOS build was checked but not linked or run, and the Windows leg was not run; CI covers both builds.

Fixes #6901

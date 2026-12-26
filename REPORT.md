# 6901-r3: settle the review of claude/6901-r2

Branch: claude/6901-r3
Head: e70660e6a (fb5009d51 plus one commit)
Base: fb5009d51 on upstream/main 47d9fef1b (upstream/main is now 2c204b43b; nothing there touches this area, and the branch was not rebased)
Review settled: claude/report-6901-r2-review

## Finding (macOS: a stop without a restart said nothing)
Correct. Before this fix, App::start_again_after_loss returned without a word, and on_exit then called exit(0), in these cases: after a loss the restart was not made (a process that was itself a GPU-loss restart, launch files held, Finder opens waiting), the library was in memory, or restart_after_gpu_lost / relaunch_after_failure returned false.
Fixed (main.rs start_again_after_loss): every one of those cases now ends in stopped_while_running(stopped_text(..., Some(reason)), log_file), as main does on Linux and Windows. A quit request is the only silent case. WindowStart keeps the log path. The loss is recorded in gpu-lost.marker first, except for an in-memory library, as elsewhere. The message text is now one function, window_gpu::lost_window_stop(first_frame), used both by main's stop and by the macOS path. A first-frame loss that is not relaunched says "could not draw its first frame", and a later loss says "stopped drawing".
Root cause: the macOS path copied main's restart decision, but not its fallback, which shows the dialog.

## Nits
- First painted frame counted per pass: correct. WindowWatch::painting now takes egui's pass index and counts only pass 0. A later pass of the first frame returns Later and leaves the marker armed until the next frame's first pass, by which time the first frame was painted.
- install() doc about is_device_lost: reworded. egui-wgpu's flag applies only to a device that egui-wgpu created. A device handed to it (Windows) is covered by the callback, which wgpu calls with Destroyed when it is set on a device that is already lost.
- macOS Finder paths the Finder struct had taken but not opened: not changed (main's retry paths have the same gap). Follow-up below.

## Tests (RUST_TEST_THREADS=2)
- window_gpu::tests::a_lost_window_device_is_told_from_a_failed_start: now also checks that a second pass of the first frame is not counted, and that a loss after it is still a first-frame loss. With the pass-index guard disabled it FAILS (window_gpu.rs:845).
- tests::a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start: the first frame now takes two passes (its first pass requests a discard, as the library-problem shield does). The marker must stay armed. With the guard disabled it FAILS (tests.rs:1832, "the first frame is covered, through all its passes").
- The macOS dialog path has no test: it is cfg(macos), it shows a native dialog and it ends in exit(0). It was type-checked and linted for aarch64-apple-darwin.

## Checks
Ran on e70660e6a:
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft --all-targets -- -D warnings (Linux): ok
- cargo clippy -p lightcraft --all-targets --target aarch64-apple-darwin -- -D warnings: ok. ring's C build used clang -ffreestanding with stub headers in place of the Apple SDK. This is a type check and lint only: nothing was linked or run on macOS.
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bins: 198 passed
- Revert check of both tests: as above
Not run: lightcraft-gpu tests and the wasm check (this commit changes only apps/lightcraft), cargo xtask ci, Windows builds, a real device loss on any backend, a macOS run or link.

## Follow-ups
- macOS: paths that finder.rs:21-26 had taken but not yet opened are not passed to a relaunch or restart. main's retry paths have the same gap.
- Still open from the earlier reports: first-frame memory (warm_up adoption during the first frame), the GL "Could not lock adapter context" panic, and a fallback renderer remembered after a short out-of-memory loss.

## Draft PR
Title: Close a window whose GPU device is lost instead of leaving it blank

Body:
On Windows with DX12, a graphics card with little free memory can run out of memory while LightCraft records its first frame. wgpu counts that as a lost device. The window renderer then drops every frame with a validation error and never panics, so the window stayed blank white and LightCraft never noticed. The start was also marked as done before any frame was painted, so the existing retry with the next renderer could not run.

This change watches the window's own device:
- The app owns the window device's lost callback. It is set through egui-wgpu, so the painter hears the loss too, and it is passed on to the photo renderer, which no longer replaces it when it renders on the window's device. Every loss reason counts, and so does a device that was lost before the callback was set.
- The start marker is emptied once the window is up, as before. It is armed again only while the first frame is painted, so a slow library open or a minimised start is not blamed on the renderer. A frame is counted once, even when it takes more than one pass.
- When the device is lost, text being typed is saved and the window closes. The library and settings are saved as on any quit.
- A loss before the first painted frame counts as a failed start: LightCraft starts again at once and tries that renderer last. This uses the existing retry and its limit of 4 relaunches.
- A later loss goes through the existing GPU-loss restart, which renders on the CPU and says why. This now also covers a device the photo renderer never adopted.
- When LightCraft does not start again (retries used up, a second loss right after a restart, files waiting to open), it shows the "LightCraft stopped" message with the log path. A quit stays silent.
- macOS does the same from the app's exit handler, because the process ends there.

Known limit: after an out-of-memory loss on the first frame, the renderer that starts next is remembered, even if the memory was short only for a moment. Fixing that needs a new relaunch flag, so it is left as a decision for maintainers. `LIGHTCRAFT_GPU_BACKEND=dx12` brings DX12 back.

Tests: a unit test for the watch, plus two host tests. One drives painted frames, one of them with two passes, with a start marker and forces the loss the way wgpu reports it. The other types text and checks that it is saved on the loss. Each fails without its part of the change. Ran fmt, clippy -D warnings --all-targets for lightcraft (Linux, plus a type check and lint for aarch64-apple-darwin) and lightcraft-gpu, the lightcraft tests (198 passed), the lightcraft-gpu lib tests, and the wasm check and clippy for lightcraft-gpu. Not tested without hardware: a real device loss on DX12, Vulkan or Metal. The macOS build was checked but not linked or run, and the Windows leg was not run; CI covers both builds.

Fixes #6901

## Diff of the new commit (e70660e6a)
```diff
diff --git a/apps/lightcraft/src/main.rs b/apps/lightcraft/src/main.rs
index dfa05791b..6ca97919f 100644
--- a/apps/lightcraft/src/main.rs
+++ b/apps/lightcraft/src/main.rs
@@ -155,6 +155,9 @@ struct WindowStart {
     /// `App::on_exit` starts the retry itself.
     #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
     cpu_only: bool,
+    /// Named in the message when the window stopped and did not start again (macOS).
+    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
+    log_file: Option<std::path::PathBuf>,
 }
 
 /// What the exit path must finish: the Nightly session record (if this window owns it) and whether
@@ -271,9 +274,9 @@ impl App {
     /// Each pass that paints a frame: the start marker is armed again while the first frame is
     /// painted, and emptied once it was (issue #6901). Not the library open before it: a slow open
     /// ended by the person is not the renderer's failure.
-    fn watch_painting(&self) {
+    fn watch_painting(&self, ctx: &egui::Context) {
         let Some(start) = self.2.as_ref().and_then(|w| w.start.as_ref()) else { return };
-        match start.watch.painting() {
+        match start.watch.painting(ctx.current_pass_index()) {
             window_gpu::Paint::First => start.files.arm(start.renderer),
             window_gpu::Paint::FirstDrawn => start.files.disarm(),
             window_gpu::Paint::Later => {}
@@ -288,6 +291,7 @@ impl App {
     /// macOS, where [`eframe::App::on_exit`] ends the process: a window closed on a lost device
     /// starts again as `main` does elsewhere. Lost before the first frame, the next renderer is
     /// tried; later, the loss is recorded (the next start renders on the CPU) and the app restarts.
+    /// When it does not start again, it says why, as `main` does elsewhere; a quit stays silent.
     #[cfg(target_os = "macos")]
     fn start_again_after_loss(&self) {
         let Some(window) = &self.2 else { return };
@@ -302,19 +306,27 @@ impl App {
             }
         }
         start.files.disarm();
-        if MEMORY_SESSION.load(std::sync::atomic::Ordering::Relaxed) {
+        let in_memory = MEMORY_SESSION.load(std::sync::atomic::Ordering::Relaxed);
+        let reason = gpu_lost_reason().or_else(|| start.watch.reason()).unwrap_or_else(|| "the window's GPU device was lost".into());
+        // recorded first: the next start (the restart below, or the user's) renders on the CPU
+        let recorded = !in_memory && record_gpu_lost(gpu_lost_marker_path().as_deref(), &reason);
+        // the person asked to quit: they expect the window to go
+        if quit {
             return;
         }
-        let reason = gpu_lost_reason().or_else(|| start.watch.reason()).unwrap_or_else(|| "the window's GPU device was lost".into());
-        let recorded = record_gpu_lost(gpu_lost_marker_path().as_deref(), &reason);
-        // not over launch files, Finder opens or a quit the window had not taken, nor again
-        // after a restart made for a lost GPU
-        if quit || !finder_paths.is_empty() || LAUNCH_FILES_HELD.load(std::sync::atomic::Ordering::Relaxed) || window_gpu::relaunched_after_gpu_lost()
+        // not over launch files or Finder opens the window had not taken, nor again after a
+        // restart made for a lost GPU
+        if !in_memory
+            && finder_paths.is_empty()
+            && !LAUNCH_FILES_HELD.load(std::sync::atomic::Ordering::Relaxed)
+            && !window_gpu::relaunched_after_gpu_lost()
         {
-            return;
+            let library = RESTART_LIBRARY.lock().ok().and_then(|l| l.clone());
+            if restart_after_gpu_lost(library.as_deref(), !recorded, || {}) {
+                return;
+            }
         }
-        let library = RESTART_LIBRARY.lock().ok().and_then(|l| l.clone());
-        restart_after_gpu_lost(library.as_deref(), !recorded, || {});
+        stopped_while_running(&stopped_text(window_gpu::lost_window_stop(before_first_frame), Some(&reason)), start.log_file.as_deref());
     }
 
     /// The app settings (`ui.json`) as the app quits: with what the session changed since the last logic pass, and the
@@ -376,7 +388,7 @@ impl eframe::App for App {
         if self.closing_on_loss() {
             return;
         }
-        self.watch_painting();
+        self.watch_painting(ui.ctx());
         self.0.perf.host_frame_ms = frame.info().cpu_usage.map(|s| f64::from(s) * 1000.0);
         // the GPU renderer adopted the window's device: its renders can be drawn as they are
         if lightcraft_engine::gpu::on_window_device()
@@ -1022,6 +1034,7 @@ fn main() -> eframe::Result {
                             files: win_files_app,
                             renderer: window_renderer,
                             cpu_only: gpu_off_unsaved,
+                            log_file: app_log_file.clone(),
                         }),
                         #[cfg(target_os = "macos")]
                         finder,
@@ -1053,8 +1066,7 @@ fn main() -> eframe::Result {
         // memory while it records a frame, and the window then stays blank without a panic)
         let closed_on_loss = window_watch.closed_on_loss();
         let stopped = match (stopped, closed_on_loss) {
-            (Ok(()), Some(true)) => Err(eframe::Error::AppCreation("its window could not draw its first frame (the GPU device was lost)".into())),
-            (Ok(()), Some(false)) => Err(eframe::Error::AppCreation("its window stopped drawing (the GPU device was lost)".into())),
+            (Ok(()), Some(first)) => Err(eframe::Error::AppCreation(window_gpu::lost_window_stop(first).into())),
             (stopped, _) => stopped,
         };
         if closed_on_loss.is_some() {
diff --git a/apps/lightcraft/src/tests.rs b/apps/lightcraft/src/tests.rs
index 552232c56..784911c2e 100644
--- a/apps/lightcraft/src/tests.rs
+++ b/apps/lightcraft/src/tests.rs
@@ -1799,21 +1799,29 @@ fn a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start()
         assert!(!files.armed(), "the library open is not covered");
         let watch = window_gpu::WindowWatch::default();
         let ctx = egui::Context::default();
-        let start = WindowStart { watch: watch.clone(), files: files.clone(), renderer: WindowRenderer::Glow, cpu_only: false };
+        let start = WindowStart { watch: watch.clone(), files: files.clone(), renderer: WindowRenderer::Glow, cpu_only: false, log_file: None };
         let mut app = App(
             LightcraftApp::new(Session::new(), Services::default()),
             PrefsWriter::default(),
             Some(HostWindow { ctx: ctx.clone(), textures: None, start: Some(start) }),
             NightlyExit::none(),
         );
-        // one painted pass, as eframe runs it; `true`: it asked to close the window
-        let pass = |app: &mut App| {
+        // one painted frame, as eframe runs it; `true`: it asked to close the window. The first
+        // frame takes two passes (its first asks to be discarded, as the library-problem shield
+        // does on the frame it is made): the frame is painted only after the second.
+        let mut frames = 0;
+        let mut pass = |app: &mut App| {
+            let first_frame = frames == 0;
+            frames += 1;
             let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                 if app.watch_window(ui.ctx()) {
                     app.0.logic(ui.ctx());
                 }
                 if !app.closing_on_loss() {
-                    app.watch_painting();
+                    app.watch_painting(ui.ctx());
+                }
+                if first_frame && ui.ctx().current_pass_index() == 0 {
+                    ui.ctx().request_discard("a first pass discarded");
                 }
             });
             let closes = out.viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|v| v.commands.contains(&egui::ViewportCommand::Close));
@@ -1821,7 +1829,7 @@ fn a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start()
             closes
         };
         assert!(!pass(&mut app));
-        assert!(files.armed(), "the first frame is covered");
+        assert!(files.armed(), "the first frame is covered, through all its passes");
         if !lost_on_first_frame {
             assert!(!pass(&mut app));
             assert!(!files.armed(), "a painted frame ends the start");
@@ -1867,7 +1875,8 @@ fn a_window_closed_on_a_lost_device_saves_the_text_being_typed() {
     let ctx = h.view.ctx.clone();
     let watch = window_gpu::WindowWatch::default();
     let files = std::sync::Arc::new(window_gpu::Files::new(None));
-    let start = WindowStart { watch: watch.clone(), files, renderer: lightcraft_engine::gpu::backend::WindowRenderer::Glow, cpu_only: false };
+    let start =
+        WindowStart { watch: watch.clone(), files, renderer: lightcraft_engine::gpu::backend::WindowRenderer::Glow, cpu_only: false, log_file: None };
     let inner = std::mem::replace(&mut h.app, LightcraftApp::new(Session::new(), Services::default()));
     let mut app = App(inner, PrefsWriter::default(), Some(HostWindow { ctx: ctx.clone(), textures: None, start: Some(start) }), NightlyExit::none());
     watch.record_loss(eframe::wgpu::DeviceLostReason::Unknown, "out of memory");
diff --git a/apps/lightcraft/src/window_gpu.rs b/apps/lightcraft/src/window_gpu.rs
index ab527e5a1..ea4489107 100644
--- a/apps/lightcraft/src/window_gpu.rs
+++ b/apps/lightcraft/src/window_gpu.rs
@@ -378,10 +378,20 @@ pub enum Paint {
     First,
     /// The first frame was painted on a device that still works: the start is done.
     FirstDrawn,
-    /// Any later frame.
+    /// Any later frame, or a frame's later pass (which changes nothing).
     Later,
 }
 
+/// Why the window stopped when its device was lost: `first_frame`, before its first frame was
+/// painted.
+pub fn lost_window_stop(first_frame: bool) -> &'static str {
+    if first_frame {
+        "its window could not draw its first frame (the GPU device was lost)"
+    } else {
+        "its window stopped drawing (the GPU device was lost)"
+    }
+}
+
 impl WindowWatch {
     /// Record a loss of the window's device. Every reason counts: nothing destroys the window's
     /// device while the window is open, so `Destroyed` means a device lost before its callback
@@ -398,7 +408,9 @@ impl WindowWatch {
     /// set through egui-wgpu, so its painter knows too (it then keeps the surfaces of the lost
     /// device instead of dropping them, which Vulkan can fault on), and passed on to the photo
     /// renderer, which sets none on the window's device when it adopts it. A device lost before
-    /// this ran counts too.
+    /// this ran counts too: through egui-wgpu's flag on a device egui-wgpu created, and otherwise
+    /// (a device handed to it, as on Windows) through the callback, which wgpu calls with
+    /// `Destroyed` when it is set on a device already lost.
     pub fn install(&self, rs: &eframe::egui_wgpu::RenderState, ctx: egui::Context) {
         if rs.is_device_lost() {
             self.record_loss(wgpu::DeviceLostReason::Unknown, "lost before the window's watch was set");
@@ -428,9 +440,14 @@ impl WindowWatch {
     }
 
     /// Called in each pass that paints a frame (not in the logic-only passes of a minimised
-    /// window). The first pass paints the first frame; by the second it has been painted, so a
-    /// device still working then means the start came up.
-    pub fn painting(&self) -> Paint {
+    /// window), with egui's pass index. Only a frame's first pass counts: a frame can take more
+    /// than one pass (a pass asked to be discarded), and it is painted only after its last. The
+    /// first frame is painted after the first counted pass; by the second it has been painted, so
+    /// a device still working then means the start came up.
+    pub fn painting(&self, pass_index: usize) -> Paint {
+        if pass_index != 0 {
+            return Paint::Later;
+        }
         match self.0.painted.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
             0 => Paint::First,
             1 => Paint::FirstDrawn,
@@ -824,7 +841,8 @@ mod tests {
         let first = WindowWatch::default();
         assert_eq!(first.check(false), Check::Run, "a logic-only pass");
         assert_eq!(first.check(false), Check::Run, "and another: nothing painted yet");
-        assert_eq!(first.painting(), Paint::First);
+        assert_eq!(first.painting(0), Paint::First);
+        assert_eq!(first.painting(1), Paint::Later, "a second pass of the first frame, not painted yet");
         first.record_loss(wgpu::DeviceLostReason::Unknown, "GraphicsCommandList::close failed: out of memory");
         assert_eq!(first.check(false), Check::Lost);
         assert_eq!(first.closed_on_loss(), Some(true), "no frame was painted");
@@ -832,10 +850,10 @@ mod tests {
         assert!(first.reason().is_some_and(|r| r.contains("out of memory")));
 
         let later = WindowWatch::default();
-        assert_eq!(later.painting(), Paint::First);
+        assert_eq!(later.painting(0), Paint::First);
         assert_eq!(later.check(false), Check::Run);
-        assert_eq!(later.painting(), Paint::FirstDrawn);
-        assert_eq!(later.painting(), Paint::Later);
+        assert_eq!(later.painting(0), Paint::FirstDrawn);
+        assert_eq!(later.painting(0), Paint::Later);
         assert_eq!(later.closed_on_loss(), None);
         // the photo renderer runs on the window's device and its poll found it lost
         assert_eq!(later.check(true), Check::Lost);
```

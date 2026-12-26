# Issue 6901: blank white window after a GPU out-of-memory error on the first frame

Branch: claude/6901-fix
Head: 29806cf9540d9c3bb712aefa24e887c8c119085b
Base (upstream/main): c652b3c1184ce43b6fe732079e085d4a545ceb46

## Recheck
No commit on main since the issue touches the window renderer start (last change to window_gpu.rs / gpu_crash.rs: 9f1206d96, Finder retry paths). No other open fix was found in the issue data.

## Root cause
1. wgpu-core treats an out-of-memory error while a command list is closed as a lost device: `CommandEncoder::close` -> `Device::handle_hal_error` -> `lose()` for `OutOfMemory` (wgpu-core 30.0.1 src/command/mod.rs:731, src/device/resource.rs:701). From then on `Surface::get_current_texture` fails `check_is_valid` (src/present.rs:169) with a device error whose WebGPU type is Validation, so wgpu returns `CurrentSurfaceTexture::Validation` on every frame.
2. egui-wgpu's default `on_surface_status` logs "Dropped frame with error: Validation" and returns `SkipFrame` (egui fork f911a07, crates/egui-wgpu/src/lib.rs:522), and its staging-buffer failure only logs (renderer.rs:1072). Nothing panics, so eframe keeps running a window that can't draw.
3. LightCraft heard about a lost device only two ways: a renderer panic after `run_native` (the #1337 / #5566 path in apps/lightcraft/src/main.rs), and the photo renderer's device-lost callback (crates/gpu/src/ctx.rs:612), which only marks the photo renderer broken. No panic came, so the window stayed blank.
4. The start marker was emptied in eframe's app creator (`win_files_app.started(window_renderer)`, main.rs), before any frame was painted. So even a failure the app did see on the first frame was not a failed start, and the existing renderer retry (`window_gpu::relaunch_after_failure`) could not run.

Deeper cause: the app had no watch on the window's own device. The same gap leaves the window blank whenever the device is lost later and nothing panics, for example when the photo renderer runs on its own device (`LIGHTCRAFT_GPU_WINDOW=0`, or a window device it declined).

On Vulkan the path is the same in wgpu-core: a lost device gives `Validation` frames, and there is no panic unless something drops a surface of the lost device. egui-wgpu now leaks those surfaces when told about the loss through `RenderState::set_device_lost_callback`, and this change uses that.

## What changed
- `window_gpu::WindowWatch` (apps/lightcraft/src/window_gpu.rs): set through egui-wgpu's `RenderState::set_device_lost_callback`, so the painter also knows about the loss. It ignores `Destroyed`, which is wgpu dropping the device at quit. Each pass, `pass()` says what to do: carry on; the first frame was painted (pass 2 or later on a working device); lost (close); or closing.
- Host (`App::watch_window`, main.rs): runs before the app's logic. On the first painted frame it empties the start marker, so `started()` no longer runs in the creator. On a loss it sends `ViewportCommand::Close` and skips the app's logic and UI, so no unsaved-text question can cancel the close behind a window nobody can see. `on_exit` saves the library and settings as on any quit. The photo renderer's own loss flag (`gpu::window_device_lost()`) counts too, because once it adopts the window's device its callback replaces ours.
- After `run_native` (main.rs): a window closed on a loss becomes an error. If the loss came before the first painted frame, `relaunch_after_failure` runs, so the next start tries that renderer last. That is the existing retry, bounded by the same 4 relaunches. Otherwise (a later loss, or retries used up) the existing GPU-loss path runs: it records `gpu-lost.marker`, restarts once with GPU rendering off, or shows the "stopped" dialog. The marker is emptied after any other came-up stop, so an app panic is not blamed on the renderer.
- Docs: docs/gpu-pipeline.md (marker wording plus a troubleshooting paragraph) and a What's New entry.

## Tests
- `window_gpu::tests::a_lost_window_device_is_told_from_a_failed_start`: a loss before the first painted frame, a loss after it (through the photo renderer's flag), and `Destroyed` ignored.
- `tests::a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start`: drives the host with a real start marker and headless egui passes. It forces the error as wgpu reports it (device lost, reason Unknown, "out of memory"). It checks that the window asks to close, that the marker stays armed only for a first-frame loss, and that the close is asked for once.
- Run without the fix: I put the old behaviour back in `App::watch_window` (empty the marker at once, never close). The host test then FAILED ("the window closes instead of staying blank"). The window_gpu unit test needs the new type, so it can't be run without the change.
- I could not force a real DX12 out-of-memory loss here: there is no Windows machine, and `Device::destroy` reports `Destroyed`, which is deliberately ignored.

## Checks
Ran:
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft --all-targets -D warnings: ok
- cargo test -p lightcraft --bins at RUST_TEST_THREADS=2: 197 passed
- cargo xtask layers, assets, roots: ok

Did not run or did not finish:
- cargo xtask ci --quick: stopped at clippy on the known drop_non_drop errors in lightcraft-ui-egui test files. That crate is not changed here, and all 40 error sites are in its *_tests.rs files.
- cargo xtask parity: timed out here at 100 s. The tracker is not touched.
- wasm check: not run; no shared crate changed.
- Windows CI leg and a real DX12 or Vulkan run: not run, no hardware here.

## Follow-ups
- Why the first frame needs so much memory (places):
  - The photo renderer adopts the window's device at start. `prefs.rs:73` (crates/ui-egui/src/app/prefs.rs) calls `gpu::warm_up()` on the first pass when the library has photos. The `lc-gpu-init` thread (crates/gpu/src/lib.rs:535) then runs `adopt_window_device` (lib.rs:892), which builds the 61 kernels and their pipelines (crates/gpu/src/ctx.rs) on the same DX12 device while the first frame is recorded. On the reporter's card that took 8.8 to 15.8 s, against 1.8 s on Vulkan. Delaying the adoption until the first frames are painted, or skipping it when free video memory is low, would leave the window its memory. Measure on hardware first.
  - The first frame's meshes and textures: 43,320 indices in the log, the font atlas with the embedded CJK fonts (`lightcraft_engine::CRAFT_FONTS`, crates/ui-egui/src/theme.rs:517), and the grid's thumbnail textures, all uploaded in one frame.
  - Other programs held 1.5 GB of the 2 GB card. The app can't change that, but it could log the adapter's free memory where the backend reports it.
- macOS: `App::on_exit` ends the process (main.rs, #1331), so a window closed on a lost device quits without the restart and without `gpu-lost.marker`. Scenario: the Metal device is lost after start, the window closes and the app is gone. Record the loss in `on_exit` before `exit(0)`.
- `LIGHTCRAFT_GPU_BACKEND=gl` from the same issue: wgpu-hal's GLES `Could not lock adapter context` panics on the lc-gpu-kernels and lc-gpu-init threads (crates/gpu/src/lib.rs warm-up while the window's GL context is current). That is a separate issue.
- egui-wgpu's default `on_surface_status` skips `Validation` frames silently forever. An upstream change could report it once.

## Draft PR
Title: Close a window whose GPU device is lost instead of leaving it blank

Body:
On Windows with DX12, a graphics card with little free memory can run out of memory while LightCraft records its first frame. wgpu counts that as a lost device. The window renderer then drops every frame with a validation error and never panics, so the window stayed blank white and LightCraft never noticed. The start was also marked as done before any frame was painted, so the existing retry with the next renderer could not run.

This change watches the window's own device from the first frame:
- The start marker is emptied only once a frame has been painted.
- When the device is lost, the window closes. The library and settings are saved as on any quit.
- A loss before the first painted frame counts as a failed start: LightCraft starts again at once and tries that renderer last. This uses the existing retry and its limit of 4 relaunches.
- A later loss goes through the existing GPU-loss restart, which renders on the CPU and says why. This now also covers a device the photo renderer never adopted.
- On macOS the app quits as the window closes, as on any quit there.

Tests: a unit test for the watch, and a host test that drives headless frames with a start marker and forces the loss the way wgpu reports it. With the old behaviour the host test fails. Ran fmt, clippy -D warnings --all-targets for lightcraft, the lightcraft tests (197 passed), and xtask layers, assets and roots. Not run: the Windows CI leg and a real DX12 run (no hardware), the parity and wasm checks (nothing they cover changed). `xtask ci --quick` stops at the known clippy errors in lightcraft-ui-egui test files, which also fail on main.

Fixes #6901

## Exact diff
```diff
diff --git a/apps/lightcraft/src/main.rs b/apps/lightcraft/src/main.rs
index 85c77a7ed..11bb2f8be 100644
--- a/apps/lightcraft/src/main.rs
+++ b/apps/lightcraft/src/main.rs
@@ -140,10 +140,19 @@ struct App(LightcraftApp, PrefsWriter, Option<HostWindow>, NightlyExit, #[cfg(ta
 struct HostWindow {
     ctx: egui::Context,
     textures: Option<WindowTextures>,
+    /// The window's renderer start, watched until the window closes (`None` in tests).
+    start: Option<WindowStart>,
     #[cfg(target_os = "macos")]
     finder: finder::Finder,
 }
 
+/// The start marker and the watch on the window's device ([`window_gpu::WindowWatch`]).
+struct WindowStart {
+    watch: window_gpu::WindowWatch,
+    files: std::sync::Arc<window_gpu::Files>,
+    renderer: lightcraft_engine::gpu::backend::WindowRenderer,
+}
+
 /// What the exit path must finish: the Nightly session record (if this window owns it) and whether
 /// the window ever showed its owner the interruption notice.
 struct NightlyExit {
@@ -234,6 +243,32 @@ fn offer_window_device(rs: &eframe::egui_wgpu::RenderState, ctx: &egui::Context)
 }
 
 impl App {
+    /// Each pass, before the app's logic (issue #6901): the start is done once a frame was
+    /// painted, and a lost window device closes the window instead of leaving it blank; `main`
+    /// then starts again. `false`: closing on a lost device, so the app's logic is not run (it
+    /// could hold the window open behind a question nobody can see).
+    fn watch_window(&mut self, ctx: &egui::Context) -> bool {
+        let Some(start) = self.2.as_ref().and_then(|w| w.start.as_ref()) else { return true };
+        match start.watch.pass(lightcraft_engine::gpu::window_device_lost()) {
+            window_gpu::Pass::Drawing => true,
+            window_gpu::Pass::FirstFrameDrawn => {
+                start.files.started(start.renderer);
+                true
+            }
+            window_gpu::Pass::Lost => {
+                log::error!("window: the window's GPU device was lost; closing the window to start again");
+                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
+                false
+            }
+            window_gpu::Pass::Closing => false,
+        }
+    }
+
+    /// The window is closing on a lost device ([`Self::watch_window`]).
+    fn closing_on_loss(&self) -> bool {
+        self.2.as_ref().and_then(|w| w.start.as_ref()).is_some_and(|s| s.watch.closed_on_loss().is_some())
+    }
+
     /// The app settings (`ui.json`) as the app quits: with what the session changed since the last logic pass, and the
     /// window's last size.
     fn save_settings_at_exit(&mut self) {
@@ -253,6 +288,9 @@ impl eframe::App for App {
         egui::Color32::from_rgb(12, 12, 12).to_normalized_gamma_f32()
     }
     fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
+        if !self.watch_window(ctx) {
+            return;
+        }
         remember_incomplete_image(MEMORY_SESSION.load(std::sync::atomic::Ordering::Relaxed), false);
         self.0.drain_ui_completions(ctx);
         #[cfg(target_os = "macos")]
@@ -287,6 +325,9 @@ impl eframe::App for App {
         self.0.raw_input_hook(ctx, raw);
     }
     fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
+        if self.closing_on_loss() {
+            return;
+        }
         self.0.perf.host_frame_ms = frame.info().cpu_usage.map(|s| f64::from(s) * 1000.0);
         // the GPU renderer adopted the window's device: its renders can be drawn as they are
         if lightcraft_engine::gpu::on_window_device()
@@ -679,6 +720,9 @@ fn main() -> eframe::Result {
     let window_gpu::Chosen { renderer, wgpu_options, which: window_renderer, notice: window_notice } = window_gpu::choose(&win_files, compose_window);
     win_files.arm(window_renderer);
     let win_files_app = win_files.clone();
+    // the window's device, watched from its first frame (issue #6901)
+    let window_watch = window_gpu::WindowWatch::default();
+    let window_watch_app = window_watch.clone();
     // the window came up: a failure after this is LightCraft stopping, not a start that failed
     let came_up = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
     let came_up_app = came_up.clone();
@@ -766,9 +810,10 @@ fn main() -> eframe::Result {
                 // frame and windows the compute renderer never adopts (#2826).
                 if let Some(rs) = &cc.wgpu_render_state {
                     window_gpu::install_error_handler(&rs.device);
+                    window_watch_app.install(rs, cc.egui_ctx.clone());
                 }
-                // the window's renderer is up (eframe calls this after creating it)
-                win_files_app.started(window_renderer);
+                // the window's renderer is up (eframe calls this after creating it); the start is
+                // done once its first frame is painted (`App::watch_window`)
                 came_up_app.store(true, std::sync::atomic::Ordering::Relaxed);
                 // Register the window device before opening the session or starting any workers.
                 // LIGHTCRAFT_GPU_WINDOW=0 keeps photo compute on a device of its own.
@@ -919,6 +964,7 @@ fn main() -> eframe::Result {
                     Some(HostWindow {
                         ctx: cc.egui_ctx.clone(),
                         textures: window_textures,
+                        start: Some(WindowStart { watch: window_watch_app, files: win_files_app, renderer: window_renderer }),
                         #[cfg(target_os = "macos")]
                         finder,
                     }),
@@ -945,6 +991,33 @@ fn main() -> eframe::Result {
                 Err(eframe::Error::AppCreation("its window stopped drawing (the renderer panicked)".into()))
             }
         };
+        // closed on a lost window device (issue #6901: wgpu loses a DX12 device that runs out of
+        // memory while it records a frame, and the window then stays blank without a panic)
+        let closed_on_loss = window_watch.closed_on_loss();
+        let stopped = match (stopped, closed_on_loss) {
+            (Ok(()), Some(_)) => Err(eframe::Error::AppCreation("its window stopped drawing (the GPU device was lost)".into())),
+            (stopped, _) => stopped,
+        };
+        if closed_on_loss.is_some() {
+            window_lost = window_lost.or_else(|| window_watch.reason()).or_else(|| Some("the window's GPU device was lost".into()));
+        }
+        // lost before its first frame was painted: the renderer failed to start, so the next one
+        // is tried, as for any start that fails (the library was saved as the window closed).
+        // (Not on macOS, whose `App::on_exit` ends the process as the window closes.)
+        #[cfg(not(target_os = "macos"))]
+        if closed_on_loss == Some(true) {
+            let finish = || nightly_session::finish_once(&session_state, notice_shown.load(std::sync::atomic::Ordering::Relaxed));
+            let args: Vec<_> = std::env::args_os().skip(1).collect();
+            if window_gpu::relaunch_after_failure(&win_files, &args, &[], gpu_off_unsaved, finish) {
+                log::error!(
+                    "LightCraft could not draw its window with {}: the GPU device was lost; trying the next renderer",
+                    window_renderer.name()
+                );
+                return Ok(());
+            }
+        }
+        // not the renderer's failure (or not retried): the next start does not blame it
+        win_files.disarm();
         if let Err(e) = &stopped {
             let lost = gpu_lost_reason().or(window_lost.clone());
             // recorded first: the next start (the restart below, or the user's) renders on the CPU
@@ -1066,7 +1139,7 @@ fn native_exit_drains_the_final_owned_output_before_shutdown() {
         let ctx = egui::Context::default();
         let inner = LightcraftApp::new(Session::new(), Services::default());
         inner.install_framework(&ctx);
-        let mut app = App(inner, PrefsWriter::default(), Some(HostWindow { ctx: ctx.clone(), textures: None }), NightlyExit::none());
+        let mut app = App(inner, PrefsWriter::default(), Some(HostWindow { ctx: ctx.clone(), textures: None, start: None }), NightlyExit::none());
         for _ in 0..3 {
             ctx.run_ui(egui::RawInput::default(), |ui| {
                 app.0.logic(ui.ctx());
diff --git a/apps/lightcraft/src/tests.rs b/apps/lightcraft/src/tests.rs
index d2b7bc37c..00cafffc7 100644
--- a/apps/lightcraft/src/tests.rs
+++ b/apps/lightcraft/src/tests.rs
@@ -1779,3 +1779,53 @@ fn quit_warns_when_an_ordinary_render_outlasts_the_deadline() {
     assert!(out.status.success(), "{}\n{stderr}", String::from_utf8_lossy(&out.stdout));
     assert_eq!(stderr.matches("quit: background work was still running past the exit wait").count(), 1, "{stderr}");
 }
+
+/// #6901: a window whose device is lost on its first frame (DX12 out of memory) is closed with
+/// its start marker still armed, so `main` tries the next renderer; a window that painted a frame
+/// first empties the marker, and a loss after that still closes it instead of leaving it blank.
+/// (Not on macOS, whose host window also holds the Apple-event intake.)
+#[cfg(not(target_os = "macos"))]
+#[test]
+fn a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start() {
+    use lightcraft_engine::gpu::backend::WindowRenderer;
+    for lost_on_first_frame in [true, false] {
+        let dir = std::env::temp_dir().join(format!("app-window-watch-{lost_on_first_frame}-{}", std::process::id()));
+        let _ = std::fs::remove_dir_all(&dir);
+        let files = std::sync::Arc::new(window_gpu::Files::new(Some(dir.clone())));
+        files.arm(WindowRenderer::Glow);
+        let watch = window_gpu::WindowWatch::default();
+        let ctx = egui::Context::default();
+        let start = WindowStart { watch: watch.clone(), files: files.clone(), renderer: WindowRenderer::Glow };
+        let mut app = App(
+            LightcraftApp::new(Session::new(), Services::default()),
+            PrefsWriter::default(),
+            Some(HostWindow { ctx: ctx.clone(), textures: None, start: Some(start) }),
+            NightlyExit::none(),
+        );
+        // one pass; `true`: it asked to close the window
+        let pass = |app: &mut App| {
+            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
+                if app.watch_window(ui.ctx()) {
+                    app.0.logic(ui.ctx());
+                }
+            });
+            let closes = out.viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|v| v.commands.contains(&egui::ViewportCommand::Close));
+            out.drop_without_applying_deltas();
+            closes
+        };
+        assert!(!pass(&mut app));
+        if !lost_on_first_frame {
+            assert!(!pass(&mut app));
+            assert!(!files.armed(), "a painted frame ends the start");
+        }
+        // what wgpu does when a frame can't be recorded for want of memory
+        watch.record_loss(eframe::wgpu::DeviceLostReason::Unknown, "out of memory");
+        assert!(pass(&mut app), "the window closes instead of staying blank");
+        assert_eq!(files.armed(), lost_on_first_frame, "only a loss before the first frame is a failed start");
+        assert_eq!(watch.closed_on_loss(), Some(lost_on_first_frame));
+        assert!(!pass(&mut app), "asked once");
+        drop(app);
+        files.disarm();
+        let _ = std::fs::remove_dir_all(&dir);
+    }
+}
diff --git a/apps/lightcraft/src/window_gpu.rs b/apps/lightcraft/src/window_gpu.rs
index ac5c9d51d..44f8c8680 100644
--- a/apps/lightcraft/src/window_gpu.rs
+++ b/apps/lightcraft/src/window_gpu.rs
@@ -340,6 +340,98 @@ pub fn install_error_handler(device: &wgpu::Device) {
     device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("window: wgpu error: {e}")));
 }
 
+/// Watches the window's own device from its first frame on (issue #6901). wgpu counts an
+/// out-of-memory error while it records a frame (DX12's `GraphicsCommandList::close`) as a lost
+/// device; egui-wgpu then logs "Dropped frame with error: Validation" for every later frame and
+/// nothing panics, so the window stayed blank, forever. Each pass, before the app's logic,
+/// [`Self::pass`] says what the host does: mark the start as done once one frame was painted, or
+/// close the window on a lost device, after which `main` tries the next renderer (lost before
+/// the first frame was painted) or restarts as after any lost device. Clones share one state.
+#[derive(Clone, Default)]
+pub struct WindowWatch(std::sync::Arc<WatchState>);
+
+#[derive(Default)]
+struct WatchState {
+    lost: Mutex<Option<String>>,
+    passes: std::sync::atomic::AtomicU32,
+    drawn: std::sync::atomic::AtomicBool,
+    lost_before_first_frame: std::sync::atomic::AtomicBool,
+    closing: std::sync::atomic::AtomicBool,
+}
+
+/// What the host does in this pass ([`WindowWatch::pass`]).
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Pass {
+    /// Run the app as usual.
+    Drawing,
+    /// The first frame was painted on a device that still works: the start is done.
+    FirstFrameDrawn,
+    /// The device is lost: close the window (the app's own logic is not run; it could keep the
+    /// window open behind a question nobody can see).
+    Lost,
+    /// Closing after a loss: nothing more to do.
+    Closing,
+}
+
+impl WindowWatch {
+    /// Record a loss of the window's device. `Destroyed` is wgpu dropping or destroying the
+    /// device itself (the app quitting), not a failure.
+    pub fn record_loss(&self, reason: wgpu::DeviceLostReason, message: &str) {
+        if reason == wgpu::DeviceLostReason::Destroyed {
+            return;
+        }
+        log::error!("window: the window's GPU device was lost ({reason:?}): {message}");
+        let mut lost = self.0.lost.lock().unwrap_or_else(PoisonError::into_inner);
+        if lost.is_none() {
+            *lost = Some(if message.is_empty() { format!("device lost ({reason:?})") } else { format!("device lost ({reason:?}): {message}") });
+        }
+    }
+
+    /// Be told when the window's device is lost, through egui-wgpu so its painter knows too
+    /// (it then keeps the surfaces of the lost device instead of dropping them, which Vulkan can
+    /// fault on). The photo renderer replaces this callback when it adopts the window's device and
+    /// reports the loss itself: pass that to [`Self::pass`] as `renderer_lost`.
+    pub fn install(&self, rs: &eframe::egui_wgpu::RenderState, ctx: egui::Context) {
+        let watch = self.clone();
+        rs.set_device_lost_callback(move |reason, message| {
+            watch.record_loss(reason, &message);
+            ctx.request_repaint();
+        });
+    }
+
+    /// Called once per pass before the app's logic; `renderer_lost`: the photo renderer runs on
+    /// the window's device and saw it lost. The first pass paints the first frame; by the second
+    /// it has been painted, so a device still working then means the start came up.
+    pub fn pass(&self, renderer_lost: bool) -> Pass {
+        use std::sync::atomic::Ordering::Relaxed;
+        let s = &self.0;
+        if s.closing.load(Relaxed) {
+            return Pass::Closing;
+        }
+        if renderer_lost || s.lost.lock().unwrap_or_else(PoisonError::into_inner).is_some() {
+            s.lost_before_first_frame.store(!s.drawn.load(Relaxed), Relaxed);
+            s.closing.store(true, Relaxed);
+            return Pass::Lost;
+        }
+        let passes = s.passes.fetch_add(1, Relaxed);
+        if passes >= 1 && !s.drawn.swap(true, Relaxed) {
+            return Pass::FirstFrameDrawn;
+        }
+        Pass::Drawing
+    }
+
+    /// The window was closed because its device was lost; `true` when no frame had been painted.
+    pub fn closed_on_loss(&self) -> Option<bool> {
+        use std::sync::atomic::Ordering::Relaxed;
+        self.0.closing.load(Relaxed).then(|| self.0.lost_before_first_frame.load(Relaxed))
+    }
+
+    /// Why the device was lost, when the callback said.
+    pub fn reason(&self) -> Option<String> {
+        self.0.lost.lock().unwrap_or_else(PoisonError::into_inner).clone()
+    }
+}
+
 /// Run `build` inside validation, internal and out-of-memory error scopes: the first error is
 /// returned instead of reaching the uncaptured-error handler.
 pub fn check_pipeline(device: &wgpu::Device, build: impl FnOnce(&wgpu::Device)) -> Result<(), String> {
@@ -706,6 +798,32 @@ mod tests {
         let _ = std::fs::remove_dir_all(&d);
     }
 
+    /// #6901: a device lost before the first frame was painted is a failed start; one lost later
+    /// is a loss while running; wgpu dropping the device as the app quits is neither.
+    #[test]
+    fn a_lost_window_device_is_told_from_a_failed_start() {
+        let first = WindowWatch::default();
+        first.record_loss(wgpu::DeviceLostReason::Unknown, "GraphicsCommandList::close failed: out of memory");
+        assert_eq!(first.pass(false), Pass::Lost);
+        assert_eq!(first.closed_on_loss(), Some(true), "no frame was painted");
+        assert_eq!(first.pass(false), Pass::Closing, "the close is asked for once");
+        assert!(first.reason().is_some_and(|r| r.contains("out of memory")));
+
+        let later = WindowWatch::default();
+        assert_eq!(later.pass(false), Pass::Drawing, "the first pass paints the first frame");
+        assert_eq!(later.pass(false), Pass::FirstFrameDrawn);
+        assert_eq!(later.pass(false), Pass::Drawing);
+        assert_eq!(later.closed_on_loss(), None);
+        // the photo renderer adopted the window's device and saw it lost
+        assert_eq!(later.pass(true), Pass::Lost);
+        assert_eq!(later.closed_on_loss(), Some(false), "a frame was painted");
+
+        let quitting = WindowWatch::default();
+        quitting.record_loss(wgpu::DeviceLostReason::Destroyed, "");
+        assert_eq!(quitting.pass(false), Pass::Drawing);
+        assert_eq!(quitting.closed_on_loss(), None);
+    }
+
     /// #1624: a renderer skipped by the probe (DX12 → Vulkan) is no pop-up; a died start or a
     /// failed forced renderer still is.
     #[test]
diff --git a/docs/gpu-pipeline.md b/docs/gpu-pipeline.md
index 7c52b890f..01fc9d425 100644
--- a/docs/gpu-pipeline.md
+++ b/docs/gpu-pipeline.md
@@ -196,7 +196,7 @@ pipeline inside wgpu error scopes, so a driver that cannot compile egui's shader
 incorrect. (0x80070057)" in `egui_pipeline`) is logged and skipped instead of killing the app; no pop-up
 unless that renderer was forced (#1624). The renderer
 that worked is remembered in the settings folder (`window-renderer`); a start that dies before the window is up
-leaves the renderer's name in `window-init.marker` (emptied once the window is up), and the next start
+leaves the renderer's name in `window-init.marker` (emptied once the window has painted its first frame), and the next start
 (relaunched automatically, at most 4 times) tries that renderer last. Where the file system supports locks, the
 starting copy holds an
 operating-system lock on the marker until its window is up, so a second copy started on the same settings folder
@@ -238,6 +238,15 @@ restart, or launch files still waiting for the library chooser, end in the "Ligh
 dialog instead, and the next start renders on the CPU; a `--memory` session also stops, but records
 nothing. Turn the GPU back on in Settings ▸ Performance after a driver update.
 
+**The window stays blank after "Out of Memory" in the log (Windows DX12, a card with little free memory; issue #6901).**
+wgpu counts an out-of-memory error while it records a frame (`GraphicsCommandList::close failed`) as a
+lost device. egui-wgpu does not panic then: it logs "Dropped frame with error: Validation" for every frame.
+LightCraft now watches the window's own device (`window_gpu::WindowWatch`) and closes the window when it is
+lost, saving the library as on any quit. Lost before the first frame was painted, that is a failed start:
+the next start is relaunched at once and tries that renderer last. Lost later, it is the GPU loss above. On
+macOS the app quits as the window closes. `LIGHTCRAFT_GPU_BACKEND=vulkan` (or `gl`) picks another renderer
+by hand.
+
 **The whole Mac freezes or restarts while photos render (macOS, older AMD cards; issues #5813, #5951).**
 On Radeon cards driven by `AMDRadeonX4000` (a MacBook Pro with a Radeon Pro 4xx/5xx or R9 M-series,
 an iMac or Mac Pro with an older Radeon or FirePro) the driver can hang in GPU rendering and take
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..f1fee1056 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,11 @@
 
 ## Unreleased
 
+### A window whose graphics memory runs out no longer stays blank
+- On Windows with DX12, a graphics card with little free memory could fail on LightCraft's first frame and leave a
+  blank white window. LightCraft now closes such a window and starts again with the next renderer. If the GPU
+  fails later, LightCraft restarts and renders photos on the CPU, as after other GPU failures (#6901).
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

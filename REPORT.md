Report for #6792, round 2 (fixes the three findings of claude/report-6792-review)

Branch: claude/6792-r2, head f1f15beba833635de3947915623543c8223e5091
Base: 93528fe16 (claude/6792-fix, one commit on upstream main 47d9fef1b).
Two commits on the base, not one: 6ecbaa5f3 (the change) was pushed before the build finished,
and its new stand-in test had a wrong setup; f1f15beba fixes only that test. Without force-push
they stay two; squash them into one when the PR is made.

Root cause of the findings
Renderer::leave_detail (render.rs) called forget() on Before, Hover and QuickFull, which drops
their textures as well as their work, and look_ahead::clear called look_ahead(Vec::new()), whose
settle_ahead removes finished QuickAhead textures. Only the work and the stage caches had to go.

What changed (the one commit)
- render.rs leave_detail: removes the stage caches of Main, Before and Hover; for Before, Hover and
  QuickFull drops a still queued job (drop_queued, gated on pending so it is cheap per frame) and
  then clears quick_tried so the dropped request is asked for again on return. Textures stay:
  the loupe, Before, Hover and the full-size camera preview. A running job finishes and its
  picture lands, without bringing its stage cache back (same mechanism as Main in round 1).
- render.rs new drop_ahead_work: for QuickAhead slots WITHOUT a texture, drops queued work,
  orphans running work (its memory stays counted until done, result thrown away) and clears
  quick_tried/pending/requests. Slots with a finished texture are kept with their ahead_cost,
  so they stay inside the look-ahead budget.
- look_ahead.rs new leave(): like clear() but calls drop_ahead_work instead of
  look_ahead(Vec::new()); retain_ahead_thumbnails(&[]) and retain_prefetches(&[]) unchanged
  (queued thumbnails and prepared decodes still go). made_for is cleared, so on return the
  next plan runs settle_ahead, which keeps stand-ins whose keys it still wants.
- detail.rs leave(): uses look_ahead::leave.
- docs/gpu-pipeline.md and docs/whats-new.md: say what is freed and what is kept, add
  Reference to the list of views, and note that GPU stage buffers go back to the device pool,
  which shrinks only when idle and not on the web.

What is still freed on leaving
Stage caches of Main, Before and Hover (round 1 measured 122 MB for Main at Fit, 24 MP, 1400x900;
Before's stages are of the same order when Before/After is on); queued Before/Hover/QuickFull jobs;
queued and running look-ahead stand-ins, ahead thumbnails and prepared decodes. Kept, and not
measured here: the QuickFull texture (up to 96 MB, a full-size camera JPEG, only at 1:1 on raws),
the Before and Hover textures (window size), finished stand-ins (inside the look-ahead budget).
No new measurement was taken.

Tests (RUST_TEST_THREADS=2, release)
- tests/preview_limit.rs leaving_detail_keeps_the_before_picture: edited photo, Side by Side,
  settle, grid, Detail: Before texture key unchanged, still current, not pending; stage bytes 0
  in the grid. Passes; with render.rs, detail.rs and look_ahead.rs reverted to 93528fe16 it FAILS
  ("Before's picture is kept").
- render/thumbnail_tests.rs leaving_the_loupe_keeps_its_finished_stand_ins: look-ahead, queue run
  until one stand-in is made with the rest still queued, leave: queue empty, finished stand-ins
  unchanged; back in Detail the plan keeps them and asks for nothing in their slots. Passes;
  reverted it FAILS ("the finished stand-ins stay").
- cargo test -p lightcraft-ui-egui --lib --release -- leaving_ : 17 passed (all leaving_* tests
  incl. round 1's two and both new ones; the stand-in test was then still mis-set-up and was
  rerun alone after the fix: leaving_the_loupe filter, 4 passed).
- No test for QuickFull (finding 2): needs a raw with an embedded JPEG at 1:1; covered by
  reading only (leave_detail no longer touches its texture).

Checks run: cargo fmt --all (clean); the tests above; the revert run above.
Checks NOT run: the full ui-egui lib suite, wasm check, xtask ci, the app, GPU.
cargo clippy -p lightcraft-ui-egui --release --all-targets -D warnings: only the 20 known drop_non_drop errors in test files this change does not touch (icon_button_tests.rs, tests_text_button.rs, etc.); none in changed files.

Follow-ups
- QuickFull test on a raw fixture with a camera JPEG, and a memory number for what is kept.
- trim_when_idle is compiled out on wasm (render.rs, cfg(not(wasm32))): GPU stage buffers of a
  dropped cache stay in the device pool on the web.

Draft PR title
Free Detail's working images when another view is shown, keep its pictures

Draft PR body
Fixes #6792

When Detail is left for the grid, Compare, Reference, Survey, Map or People, the working images
Detail keeps for quick slider changes (often over 100 MB for a 24 MP photo) were kept until a
minute without renders, and never on the web, and the preparation of the neighbouring photos
kept running ahead of the grid's thumbnails.

Now leaving Detail frees at once the stage caches of the loupe, Before and Hover, and drops the
queued or running preparation work (stand-ins, prepared decodes, thumbnails). Every finished
picture stays: the photo, its Before view, the full-size camera preview and finished stand-ins of
the neighbours. Going back shows them at once; only the first edit there redoes every stage.

On the GPU a freed stage cache returns its buffers to the device pool, which is trimmed when the
app is idle; that trim does not run on the web yet.

Tests: leaving Detail frees the stage cache but keeps the picture; Before/After keeps its Before
picture across grid and back; queued look-ahead work is dropped; finished stand-ins are kept.

Diff of the change (93528fe16..f1f15beba)
diff --git a/crates/ui-egui/src/panels/detail.rs b/crates/ui-egui/src/panels/detail.rs
index 959a7d139..c92c62f18 100644
--- a/crates/ui-egui/src/panels/detail.rs
+++ b/crates/ui-egui/src/panels/detail.rs
@@ -192,12 +192,12 @@ pub enum Gesture {
 }
 
 /// Outside the Detail view (every frame; cheap once done): let go of what only it uses, see
-/// [`crate::render::Renderer::leave_detail`], and drop its look-ahead (stand-ins, prepared decodes
-/// and thumbnails of the photos next to the open one), whose queued jobs would otherwise run before
-/// the view now shown gets its own. Running ones finish and their results are thrown away.
+/// [`crate::render::Renderer::leave_detail`], and drop its look-ahead's work (stand-ins, prepared
+/// decodes and thumbnails of the photos next to the open one), whose queued jobs would otherwise run
+/// before the view now shown gets its own; finished stand-ins stay for a quick return.
 pub(crate) fn leave(app: &mut LightcraftApp) {
     app.renderer.leave_detail();
-    look_ahead::clear(app);
+    look_ahead::leave(app);
 }
 
 /// Draw the Develop loupe: the optional filmstrip, the fitted or zoomed photo (before/after and
diff --git a/crates/ui-egui/src/panels/detail/look_ahead.rs b/crates/ui-egui/src/panels/detail/look_ahead.rs
index 3410435c6..7a5bc4d74 100644
--- a/crates/ui-egui/src/panels/detail/look_ahead.rs
+++ b/crates/ui-egui/src/panels/detail/look_ahead.rs
@@ -256,6 +256,17 @@ pub(super) fn clear(app: &mut LightcraftApp) {
     app.renderer.retain_prefetches(&[]);
 }
 
+/// The Detail view is no longer shown: drop the look-ahead's queued and running work (stand-ins,
+/// prepared decodes, thumbnails) but keep the finished stand-ins, so a quick return and a step to a
+/// neighbour shows it at once; the next plan keeps those it still wants.
+pub(super) fn leave(app: &mut LightcraftApp) {
+    if app.look_ahead.made_for.take().is_some() {
+        app.renderer.drop_ahead_work();
+        app.renderer.retain_ahead_thumbnails(&[]);
+    }
+    app.renderer.retain_prefetches(&[]);
+}
+
 /// Speculation can resume on the same photo once headroom recovers. Finished plans need no tick.
 pub(super) fn room(app: &mut LightcraftApp, ctx: &egui::Context, foreground: u64) -> u64 {
     let budget = lightcraft_engine::memory::budget() as u64;
diff --git a/crates/ui-egui/src/render.rs b/crates/ui-egui/src/render.rs
index 4e652b46f..4b53172e7 100644
--- a/crates/ui-egui/src/render.rs
+++ b/crates/ui-egui/src/render.rs
@@ -1311,27 +1311,41 @@ impl Renderer {
         self.free_native(slot);
     }
 
-    /// The Detail view is no longer shown: let go of what only it uses. The loupe's stage cache goes
-    /// (a slider drag's intermediate images, often over 100 MB) but its picture stays, so going back
-    /// shows the photo at once and only the first edit there redoes every stage. Before, Hover and the
-    /// full-size camera preview go with their pending jobs. A job still queued or running keeps the
-    /// cache it was given and drops it when done: its result never brings the cache back. Cheap when
-    /// there is nothing to let go of (it runs every frame outside Detail).
+    /// The Detail view is no longer shown: let go of what only it uses. The stage caches of the
+    /// loupe, Before and Hover go (a slider drag's intermediate images, often over 100 MB), and so does
+    /// the queued work of Before, Hover and the full-size camera preview, but every finished picture
+    /// stays (the loupe, Before, Hover, the camera preview), so going back shows them at once and only
+    /// the first edit there redoes every stage. A job already running finishes: its picture is kept,
+    /// but it never brings its stage cache back. Cheap when there is nothing to let go of (it runs
+    /// every frame outside Detail).
     pub fn leave_detail(&mut self) {
-        self.stages.remove(&Slot::Main);
+        for slot in [Slot::Main, Slot::Before, Slot::Hover] {
+            self.stages.remove(&slot);
+        }
         for slot in [Slot::Before, Slot::Hover, Slot::QuickFull] {
-            if self.textures.contains_key(&slot)
-                || self.stages.contains_key(&slot)
-                || self.pending.contains_key(&slot)
-                || self.requests.contains_key(&slot)
-                || self.quick_tried.contains_key(&slot)
-                || self.natives.contains_key(&slot)
-            {
-                self.forget(slot);
+            // (a dropped stand-in is asked for again on return: it no longer counts as asked for)
+            if self.pending.contains_key(&slot) && self.drop_queued(slot) {
+                self.quick_tried.remove(&slot);
             }
         }
     }
 
+    /// The Detail view is no longer shown: drop the look-ahead's stand-ins still queued or running
+    /// (a running one's result is thrown away when it arrives), but keep the finished ones, which
+    /// stay inside the look-ahead's budget: going back and stepping to a neighbour shows it at once.
+    pub(crate) fn drop_ahead_work(&mut self) {
+        for s in (0..AHEAD_SLOTS).map(Slot::QuickAhead) {
+            if self.textures.contains_key(&s) || !(self.pending.contains_key(&s) || self.quick_tried.contains_key(&s)) {
+                continue;
+            }
+            self.drop_queued(s);
+            self.orphan_ahead(s);
+            self.quick_tried.remove(&s);
+            self.pending.remove(&s);
+            self.requests.remove(&s);
+        }
+    }
+
     /// Let go of `slot`'s GPU-resident texture: its registration with the window, and the frame
     /// kept for headless screenshots.
     fn free_native(&mut self, slot: Slot) {
diff --git a/crates/ui-egui/src/render/thumbnail_tests.rs b/crates/ui-egui/src/render/thumbnail_tests.rs
index acca58332..1561e4da7 100644
--- a/crates/ui-egui/src/render/thumbnail_tests.rs
+++ b/crates/ui-egui/src/render/thumbnail_tests.rs
@@ -2981,6 +2981,34 @@ fn a_stand_in_made_ahead_shows_after_the_loupes_own_request_failed() {
     assert_eq!(app.renderer.pending.get(&Slot::Preview).map(|p| p.0), Some(key3), "photo 3's request is kept");
 }
 
+// Given the loupe's look-ahead with one stand-in finished and others still queued, when another
+// view is shown, then the queued ones leave the queue but the finished one stays, so a quick return
+// and a step to that neighbour shows it at once (#6792)
+#[test]
+fn leaving_the_loupe_keeps_its_finished_stand_ins() {
+    let (mut app, ctx) = raw_loupe(9);
+    app.ui.view = crate::state::ViewMode::Detail;
+    crate::panels::detail::update_look_ahead(&mut app, PhotoId(2), 64, true, ALL, 384 << 20);
+    let finished = |r: &Renderer| r.textures.iter().filter(|(s, _)| matches!(s, Slot::QuickAhead(_))).map(|(s, t)| (*s, t.key)).collect::<Vec<_>>();
+    // (run the queue one job at a time until the first stand-in is made; the rest stays queued)
+    while finished(&app.renderer).is_empty() && app.renderer.pool.run_inline(1) == 1 {
+        app.renderer.poll(&ctx, &mut app.session);
+    }
+    assert!(app.renderer.pool.queued() > 0, "some of the look-ahead is still queued");
+    let before = finished(&app.renderer);
+    assert!(!before.is_empty(), "a stand-in is finished");
+    app.ui.view = crate::state::ViewMode::PhotoGrid;
+    crate::panels::compare::prepare(&mut app);
+    assert_eq!(app.renderer.pool.queued(), 0, "nothing queued is left to run");
+    assert_eq!(finished(&app.renderer), before, "the finished stand-ins stay");
+    app.ui.view = crate::state::ViewMode::Detail;
+    crate::panels::detail::update_look_ahead(&mut app, PhotoId(2), 64, true, ALL, 384 << 20);
+    for (slot, key) in &before {
+        assert_eq!(app.renderer.textures.get(slot).map(|t| t.key), Some(*key), "back in Detail, the stand-in is kept, not made again");
+        assert!(!app.renderer.pending.contains_key(slot), "and not asked for again");
+    }
+}
+
 /// A stand-in made ahead for a smaller loupe isn't taken over when the loupe has grown: the
 /// larger one is made (CodeRabbit on #3077).
 #[test]
diff --git a/crates/ui-egui/src/tests/preview_limit.rs b/crates/ui-egui/src/tests/preview_limit.rs
index 528420cfa..1dec00633 100644
--- a/crates/ui-egui/src/tests/preview_limit.rs
+++ b/crates/ui-egui/src/tests/preview_limit.rs
@@ -472,6 +472,26 @@ mod in_the_loupe {
         m["stageCaches"]["cpuBytes"].as_u64().unwrap_or(0) + m["stageCaches"]["gpuBytes"].as_u64().unwrap_or(0)
     }
 
+    // Given an edited photo in Detail with Before and After side by side, when the grid is shown and
+    // then Detail again, then the Before picture is still there and current: no empty pane and no
+    // new render on return; only Before's stage cache was let go of (#6792)
+    #[test]
+    fn leaving_detail_keeps_the_before_picture() {
+        let (_fx, mut h, _) = detail();
+        h.request("engine.execute", json!({"command": "develop.set", "params": {"control": "light.exposure", "value": 0.5}}), T);
+        h.app.ui.before_after = crate::state::BeforeAfter::SideBySide;
+        h.settle(SETTLE);
+        let key = h.app.renderer.textures.get(&Slot::Before).map(|t| t.key).expect("Before is shown");
+        h.request("ui.set", json!({"view": "photoGrid"}), T);
+        h.step();
+        assert_eq!(stage_bytes(&h), 0, "nothing of the loupe's or Before's stages is kept in the grid");
+        h.request("ui.set", json!({"view": "detail"}), T);
+        h.step();
+        assert_eq!(h.app.renderer.textures.get(&Slot::Before).map(|t| t.key), Some(key), "Before's picture is kept");
+        assert_eq!(h.app.renderer.wanted(Slot::Before), Some(key), "and still current");
+        assert!(!h.app.renderer.is_pending(Slot::Before), "no new Before render to go back");
+    }
+
     // Given a photo open in Detail with an edit still rendering, when the grid is shown, then the
     // loupe's stage cache is let go of at once (not after a minute idle) and the late render does
     // not bring it back; its picture stays, so going back shows the photo with no new render (#6792)
diff --git a/docs/gpu-pipeline.md b/docs/gpu-pipeline.md
index 8d63bafd6..d93e0d9a5 100644
--- a/docs/gpu-pipeline.md
+++ b/docs/gpu-pipeline.md
@@ -648,11 +648,13 @@ A view's stages keep an uploaded source only up to 96 MB (a Preview-level source
   caches and frees any buffers they return to the pool. The displayed textures stay on screen.
   The next edit rebuilds the stages. Pending work or a zoom window (including Before and
   Compare) prevents both idle trims so the next pan can reuse the uploaded original.
-- Leaving the Detail view (for the grid, Compare, Survey, Map, People) lets go at once of the
-  loupe's stage cache, its Before and Hover renders, its full-size camera preview and its
-  look-ahead (queued stand-ins, prepared decodes and thumbnails are dropped; running ones finish
-  and are thrown away). The loupe's picture stays: going back shows the photo with no new render,
-  and only the first edit there rebuilds the stages (issue #6792).
+- Leaving the Detail view (for the grid, Compare, Reference, Survey, Map, People) lets go at once
+  of the stage caches of the loupe, Before and Hover, the queued work of Before, Hover and the
+  full-size camera preview, and the look-ahead's work (queued and running stand-ins, prepared
+  decodes and thumbnails). Finished pictures stay (the loupe, Before, Hover, the camera preview and
+  finished look-ahead stand-ins): going back shows them with no new render, and only the first
+  edit there rebuilds the stages (issue #6792). On the GPU a dropped stage cache returns its
+  buffers to the device pool, which shrinks only when idle (not on the web).
 - Decodes free the file's bytes and the raw samples as soon as they are consumed and colour /
   crop / orient in place. macOS keeps freed large blocks resident ("reusable") until the system
   is short of memory, so the resident size climbed with every photo decoded; the apps install
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 444925086..080dc178c 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -3,10 +3,10 @@
 ## Unreleased
 
 ### Leaving Detail frees its memory at once
-- Going from Detail to the grid (or Compare, Survey, Map, People) now frees the working images Detail keeps for
+- Going from Detail to the grid (or Compare, Reference, Survey, Map, People) now frees the working images Detail keeps for
   quick slider changes, often over 100 MB, at once instead of after a minute without renders, and stops preparing
-  the photos next to the open one, so the grid's own thumbnails no longer wait behind them. The photo stays ready:
-  going back to Detail shows it at once, and only the first edit there takes the time of a fresh render (#6792).
+  the photos next to the open one, so the grid's own thumbnails no longer wait behind them. The pictures stay ready:
+  going back to Detail shows the photo, its Before view and the prepared next photos at once, and only the first edit there takes the time of a fresh render (#6792).
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks

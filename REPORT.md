# PR #6933, review round c1

Branch: claude/6933-c1, head 983c8d601f7c7c2fbc9de31fa39fe29e99dbbd00 = PR head d7d399eb49731d4be53944d43a12e3f90f8ac8d0 plus one commit. Not rebased, main not merged (merge base with upstream/main: cc863a3bbc2b).

## Decisions

Thread PRRT_kwDOU1ac_M7I_6Li (render.rs, face demand aged by hidden ticks): real. Renderer::poll runs on a hidden window's logic ticks and advanced the counter that variant demand ages by; evict_variants dropped a queued Slot::Variant job after more than two such ticks, so first_view_waiting fell to Some(0) and note_startup_tick ended startup with the face missing. Fix: a drawn-frame counter advanced in frame_drawn (the same place thumbnail asks age), used by variant() and evict_variants; evict_variants runs only once per drawn frame, so hidden ticks neither drop the views' asks nor reset the variant budget the views set. The old poll counter had no other user and is removed. Test a_queued_face_outlasts_hidden_ticks_and_holds_startup_open (thumbnail_tests.rs): a People face held queued behind a busy offload, one drawn frame, six hidden polls; the face must still be pending and startup waiting, then it is released and startup reaches Some(0). It fails on the PR head ("the face is still asked for after hidden ticks") and passes with the fix.

Thread PRRT_kwDOU1ac_M7JDhP_ (startup_stages.rs, cleanup restricted to journal-owned files): real. take_leftovers emptied and deleted any *.marker and removed any old *.new in the startup folder. Fix: is_journal_file accepts only the names create_marker makes (<pid>-<16 hex>.marker/.new); a nonempty marker is emptied only if its text starts with the journal's word ("lightcraft-startup ", any marker version) and fits the marker size cap; otherwise it is left alone. The existing staging test used names the journal never makes (1-a.new); it now uses real-format names, same assertions. New test files_the_journal_did_not_make_are_left_alone: an unrelated nonempty backup.marker, an old draft.new, a journal-named marker with foreign text, next to a real died-start marker and a stale journal .new. It fails without the fix (backup.marker emptied) and passes with it.

Whole-PR look for the same mistakes: thumbnail asks already age in frame_drawn; no other startup-counted slot is dropped by poll-based aging; no other file deletion in the PR.

## Replies

PRRT_kwDOU1ac_M7I_6Li: Fixed. Variant demand now ages by drawn frames (counter advanced in frame_drawn), and variant eviction runs only after a drawn frame, so hidden logic ticks keep a queued face and the views' budget. Added a test holding a People face job queued across six hidden polls: startup stays open until the face arrives. It fails without the change.

PRRT_kwDOU1ac_M7JDhP_: Fixed. Cleanup now touches only files named like the journal's own (<pid>-<16 hex>.marker/.new) and empties a nonempty marker only when its text is a stage marker. Added a test with an unrelated backup.marker, an old draft.new and a foreign-text marker beside real leftovers; only the real leftovers go.

PR title/body: no change needed.

## Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check: clean. cargo test -p lightcraft-ui-egui --lib filtered on first_view, a_queued_face, variant, face, people, thumbnail_memory: 131 passed. cargo test -p lightcraft --bins startup_stages: 14 passed. Reverted-fix runs: both new tests fail as described. cargo clippy -D warnings: -p lightcraft-ui-egui -p lightcraft --lib --bins clean; -p lightcraft --tests clean; ui-egui --all-targets shows only the known drop_non_drop errors in test files.
Not run: full ui-egui suite (memory), cargo xtask ci, wasm check (the change is target-independent code in render.rs but was not built for wasm32).

## Follow-ups
None found beyond the threads.

## Diff
```diff
diff --git a/apps/lightcraft/src/startup_stages.rs b/apps/lightcraft/src/startup_stages.rs
index 1ac85a5b3..4f257fd00 100644
--- a/apps/lightcraft/src/startup_stages.rs
+++ b/apps/lightcraft/src/startup_stages.rs
@@ -91,6 +91,8 @@ impl Stage {
 }
 
 const MAGIC: &str = "lightcraft-startup 1";
+/// The start of [`MAGIC`] every version of the marker keeps.
+const MAGIC_WORD: &str = "lightcraft-startup ";
 /// A marker is a few short lines; anything longer is not one of ours.
 const MAX_MARKER_BYTES: u64 = 1024;
 /// Leftover markers looked at per launch (each is one process that died while starting).
@@ -447,11 +449,11 @@ fn take_leftovers(dir: &Path) -> Vec<Leftover> {
         if !entry.file_type().is_ok_and(|t| t.is_file()) {
             continue;
         }
-        if path.extension().is_some_and(|e| e == "new") {
+        if is_journal_file(&path, "new") {
             remove_stale_new(&path);
             continue;
         }
-        if path.extension().is_none_or(|e| e != "marker") {
+        if !is_journal_file(&path, "marker") {
             continue;
         }
         let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
@@ -463,7 +465,13 @@ fn take_leftovers(dir: &Path) -> Vec<Leftover> {
         }
         let mut text = String::new();
         // through the locked handle: on Windows a lock refuses reads through any other
-        let _ = (&mut file).take(MAX_MARKER_BYTES).read_to_string(&mut text);
+        let _ = (&mut file).take(MAX_MARKER_BYTES + 1).read_to_string(&mut text);
+        // a name like ours but text that isn't a marker (too long, or another program's): not ours
+        // to empty; a marker any version wrote starts with the journal's word
+        let empty = text.is_empty();
+        if !empty && (text.len() as u64 > MAX_MARKER_BYTES || !text.starts_with(MAGIC_WORD)) {
+            continue;
+        }
         if let Some(leftover) = Leftover::parse(&text) {
             found.push(leftover);
         }
@@ -475,6 +483,16 @@ fn take_leftovers(dir: &Path) -> Vec<Leftover> {
     found
 }
 
+/// A file this journal names: `<process id>-<16 hex digits>.<extension>` (see [`create_marker`]).
+/// Anything else in the folder, whatever its extension, was put there by someone else and stays.
+fn is_journal_file(path: &Path, extension: &str) -> bool {
+    if path.extension().is_none_or(|e| e != extension) {
+        return false;
+    }
+    let Some((pid, key)) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.split_once('-')) else { return false };
+    !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) && key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit())
+}
+
 /// A `.new` file a copy died with before renaming it: removed once it is old and nobody holds it.
 fn remove_stale_new(path: &Path) {
     let old = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > STALE_NEW);
@@ -639,9 +657,9 @@ mod tests {
         let d = dir("staging");
         let folder = d.join("startup");
         std::fs::create_dir_all(&folder).unwrap();
-        let fresh = folder.join("1-a.new");
+        let fresh = folder.join("1-00000000000000a1.new");
         std::fs::write(&fresh, "").unwrap();
-        let stale = folder.join("2-b.new");
+        let stale = folder.join("2-00000000000000b2.new");
         let old = std::fs::File::create(&stale).unwrap();
         old.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
         drop(old);
@@ -651,6 +669,38 @@ mod tests {
         let _ = std::fs::remove_dir_all(&d);
     }
 
+    /// The folder may hold files the journal did not make. Only its own names are cleared, and a
+    /// marker is emptied only when its text is a marker: another program's files stay as they are.
+    #[test]
+    fn files_the_journal_did_not_make_are_left_alone() {
+        let d = dir("foreign");
+        let folder = d.join("startup");
+        std::fs::create_dir_all(&folder).unwrap();
+        let old = |path: &Path, text: &str| {
+            std::fs::write(path, text).unwrap();
+            let file = std::fs::File::options().write(true).open(path).unwrap();
+            file.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
+        };
+        let backup = folder.join("backup.marker");
+        old(&backup, "someone else's notes");
+        let unrelated_new = folder.join("draft.new");
+        old(&unrelated_new, "");
+        let not_a_marker = folder.join("3-00000000000000c3.marker");
+        old(&not_a_marker, "someone else's notes");
+        let died = folder.join("4-00000000000000d4.marker");
+        old(&died, &marker_text("1", 4, Stage::OpeningLibrary, Duration::from_secs(1)));
+        let stale = folder.join("5-00000000000000e5.new");
+        old(&stale, "");
+        let left = take_leftovers(&folder);
+        assert_eq!(left.len(), 1, "the start that died is reported: {left:?}");
+        assert!(!died.exists() && !stale.exists(), "the journal's own leftovers are cleared");
+        for kept in [&backup, &not_a_marker] {
+            assert_eq!(std::fs::read_to_string(kept).unwrap(), "someone else's notes", "{kept:?} is untouched");
+        }
+        assert!(unrelated_new.exists(), "an old .new file the journal did not name stays");
+        let _ = std::fs::remove_dir_all(&d);
+    }
+
     /// A quit, a closed window or a relaunch during startup is an end LightCraft controls: no
     /// leftover; and nothing written after it.
     #[test]
diff --git a/crates/ui-egui/src/render.rs b/crates/ui-egui/src/render.rs
index 40dd226ed..c9f2703c3 100644
--- a/crates/ui-egui/src/render.rs
+++ b/crates/ui-egui/src/render.rs
@@ -754,12 +754,15 @@ pub struct Renderer {
     /// Look-ahead jobs no longer wanted while their worker was still running: request id → estimated
     /// working memory, held until that worker's result arrives (see [`Self::ahead_orphaned`]).
     ahead_orphans: HashMap<u64, u64>,
-    /// Variant key → frame it was last asked for (LRU of [`Slot::Variant`] textures).
+    /// Variant key → drawn frame it was last asked for (LRU of [`Slot::Variant`] textures).
     variant_used: HashMap<u64, u64>,
     /// How many variants the last frame's views showed at once (see [`Self::want_variants`]).
     variant_want: usize,
-    /// Frames polled so far.
-    frame: u64,
+    /// Frames drawn so far ([`Self::frame_drawn`]). Variant demand ages by these, not by polls: a
+    /// hidden window's logic ticks poll but draw no view, so they ask for nothing.
+    frames_drawn: u64,
+    /// [`Self::frames_drawn`] when variant demand was last aged ([`Self::evict_variants`]).
+    variants_aged: u64,
     /// Slideshow slides may be held ([`Self::release_slides`] has something to do).
     slides_live: bool,
     /// The [`Slot::SecondTile`] index each photo shown in the second window keeps while it stays.
@@ -949,7 +952,8 @@ impl Renderer {
             ahead_orphans: HashMap::new(),
             variant_used: HashMap::new(),
             variant_want: 0,
-            frame: 0,
+            frames_drawn: 0,
+            variants_aged: 0,
             slides_live: false,
             second_tiles: HashMap::new(),
             second_grid: Default::default(),
@@ -2327,7 +2331,7 @@ impl Renderer {
     pub fn variant(&mut self, job: RenderJob) -> Option<&Tex> {
         let key = job.key;
         let slot = Slot::Variant(key);
-        self.variant_used.insert(key, self.frame);
+        self.variant_used.insert(key, self.frames_drawn);
         if !self.textures.contains_key(&slot) {
             self.request(slot, job, VARIANT_PRIORITY);
         }
@@ -2352,10 +2356,16 @@ impl Renderer {
         self.textures.keys().filter(|s| matches!(s, Slot::Variant(_))).count()
     }
 
-    /// Drop variant jobs nobody asked for in the last frames, and the least recently used
-    /// variant textures beyond the budget.
+    /// Drop variant jobs nobody asked for in the last drawn frames, and the least recently used
+    /// variant textures beyond the budget. Only once a frame has been drawn since the last time:
+    /// a hidden window's logic ticks draw no view, so they neither age the views' asks away nor
+    /// reset the budget the views set (issue #260).
     fn evict_variants(&mut self) {
-        let now = self.frame;
+        if self.variants_aged == self.frames_drawn {
+            return;
+        }
+        self.variants_aged = self.frames_drawn;
+        let now = self.frames_drawn;
         let stale = |used: Option<&u64>| used.is_none_or(|f| now.saturating_sub(*f) > 2);
         let used = &self.variant_used;
         let dropped = self.pool.reprioritize(|s, p| match s {
@@ -2452,7 +2462,6 @@ impl Renderer {
         self.preview_generation = Some((Arc::downgrade(cache), generation));
         self.follow_catalog(&session.catalog, &session.media.availability);
         self.follow_profiles(&session.media.imported_profiles, &session.media.camera_profiles);
-        self.frame += 1;
         self.trim_stages();
         // before the results are collected: one that comes later wakes the window
         #[cfg(not(target_arch = "wasm32"))]
@@ -3277,6 +3286,7 @@ impl Renderer {
     /// ticks of a hidden window, where no view draws, and counting those would age the asks away
     /// before the first frame drawn after the window comes back.
     pub fn frame_drawn(&mut self) {
+        self.frames_drawn = self.frames_drawn.saturating_add(1);
         std::mem::swap(&mut self.thumbs_asked, &mut self.thumbs_asked_last);
         self.thumbs_asked.clear();
     }
diff --git a/crates/ui-egui/src/render/thumbnail_tests.rs b/crates/ui-egui/src/render/thumbnail_tests.rs
index c751b1e55..8f0fe9fc4 100644
--- a/crates/ui-egui/src/render/thumbnail_tests.rs
+++ b/crates/ui-egui/src/render/thumbnail_tests.rs
@@ -3823,3 +3823,38 @@ fn the_first_view_waits_for_any_missing_thumbnail_and_its_faces() {
     finish(&mut app, &work, &ctx, slot, j.run());
     assert_eq!(app.renderer.first_view_waiting(), Some(0), "the face is in");
 }
+
+/// Issue #260: a hidden window still runs the logic ticks, which poll the renderer but draw no view.
+/// A People face queued behind other work must stay asked for across those ticks: dropping it would
+/// let startup end while the face is still missing.
+#[test]
+fn a_queued_face_outlasts_hidden_ticks_and_holds_startup_open() {
+    struct Busy;
+    impl RenderOffload for Busy {
+        fn try_start(&mut self, _: Slot, job: RenderJob) -> Option<RenderJob> {
+            Some(job)
+        }
+        fn finished(&mut self) -> Vec<(Slot, RenderResult, f64)> {
+            Vec::new()
+        }
+    }
+    let (mut app, work, ctx) = fixture();
+    app.renderer.set_offload(Box::new(Busy));
+    app.renderer.note_view_drawn(&ctx, ctx.content_rect());
+    let face = app.session.thumb_job(PhotoId(1), 256).unwrap();
+    let key = face.key;
+    assert!(app.renderer.variant(face).is_none());
+    app.renderer.frame_drawn();
+    for _ in 0..6 {
+        app.renderer.poll(&ctx, &mut app.session);
+    }
+    assert!(app.renderer.is_pending(Slot::Variant(key)), "the face is still asked for after hidden ticks");
+    assert!(app.renderer.first_view_waiting().is_some_and(|n| n > 0), "startup waits for the face");
+
+    app.renderer.set_offload(Box::new(Manual(work.clone())));
+    app.renderer.poll(&ctx, &mut app.session);
+    let (slot, j) = take_job(&work);
+    assert_eq!(slot, Slot::Variant(key));
+    finish(&mut app, &work, &ctx, slot, j.run());
+    assert_eq!(app.renderer.first_view_waiting(), Some(0), "the face is in");
+}
```

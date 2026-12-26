# 6209: Paste, Paste from Previous and Sync measure pasted negatives on the UI thread

Fix branch: claude/6209-fix (one commit)
Head: 9dcb5c6ef26f7f6d1756abf5e18963dad4dc3a22
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Root cause
develop.paste / develop.pastePrevious (Session::paste_settings) and develop.sync (paste_ops) called
negative::measure_unmeasured, which ran measure_each -> Session::sources_with for every target that got the
conversion without a measurement. That is a raw decode per photo on the calling thread, and in the app the
calling thread is the UI thread (menus/run.rs only routed develop.negative and develop.negativeRoll to a worker).
Deeper: the shared stale-result guard (negative.rs `Unchanged`) said "the commit count (an undo moves it)", but
undo and redo do not move Session::commits, so an undo that did not touch the targets let a background result
land anyway (true for the batch conversion and the roll too).

## What changed
- engine cmd/negative.rs: measure_unmeasured/measure_each replaced by MeasurePlan (new: snapshot frame reads;
  run: read and measure off the session via the existing read_batches, cancellable, with progress;
  Measured::fill: put measurements on the items, learn facts, list failures). `Unchanged` now also compares the
  undo and redo depths.
- engine cmd/paste.rs (new, pub): PastePlan::new(session, command, params) parses each of the three commands,
  readies AI masks (paste only), builds the items unmeasured and the MeasurePlan, snapshots the targets;
  PastePlan::run (no session); PasteRun::apply refuses with "the selection changed ... nothing was changed" when
  library/commits/undo/redo/target settings moved, else fills the measurements and commits. The three engine
  commands are now PastePlan::new(..)?.run_here(s): CLI and MCP stay synchronous with the same results.
- engine segment/paste.rs: paste_settings split into paste_prepare (AI-mask readying, bounds, queue check) and
  paste_commit (the old tail; re-checks the AI paste queue). paste_settings stays as a test helper.
- ui-egui negative_task.rs: paste/pastePrevious/sync from the app that must read scans start a tracked task
  ("Measuring pasted negatives", kind pasteNegatives, per-frame progress, cancellable) and answer
  {pending: true, frames}. On finish: one undo step through execute_fn + after_command (same toasts), and the
  call is journaled. Stop -> toast, nothing written. A paste that measures nothing, `wait: true`, or a refused
  plan go to the engine in place (typed errors and the SAM download offer keep working).
- Decisions: undo/redo/edit/library change while measuring -> nothing written, toast says to paste again.
  A second paste or sync while one measures -> refused ("A paste is still measuring its frames ..."), also with
  `wait: true`, since it would change what the first is about to write. No photo is ever written converted
  without its measurement: nothing is committed until every frame has been measured.
- Docs: convert-negative.md, background-tasks.md, activity kinds list, develop.paste params text.

## Tests
New in crates/ui-egui/src/tests/negative.rs (each loops over all three commands):
- pasting_a_conversion_measures_in_the_background_and_commits_once
- a_paste_that_is_stopped_or_overtaken_writes_nothing (edit, undo, row cancel)
- a_second_paste_is_refused_and_wait_pastes_in_place
Changed: the_bottom_bar_paste_keeps_the_not_measured_toast now waits for the job before reading the toast.
Run without the fix (upstream/main + the test file + the PASTE_LABEL const only): all three new tests FAIL;
with the fix they pass. The undo case failed with the fix before the `Unchanged` change (the paste landed after
an undo), which is how the deeper cause was found.

## Checks run
- cargo fmt --all: clean.
- cargo clippy -D warnings: lightcraft-engine --all-targets (default and --features sam) clean;
  lightcraft-ui-egui --lib clean; lightcraft-ui-egui --all-targets fails only on the known drop_non_drop errors
  in untouched test files (icon_button_tests.rs, tests_text_button.rs, ...).
- cargo test (RUST_TEST_THREADS=2): lightcraft-engine --lib filtered paste|sync|negative: 282 passed; same with
  --features sam: 304 passed. lightcraft-ui-egui --lib filtered tests::negative, tests::kept_profile,
  tests::paste_feedback, bottombar::copy_paste: all pass except 5 tests::paste_feedback tests, which fail the same
  way on upstream/main (the known failure when ui-egui is tested alone; verified on main in this run).
- cargo xtask wasm: passed.
Not run: full cargo xtask ci / ci --quick (the ui-egui full suite runs out of memory here), full engine lib suite,
mcp and lightcraft-cli e2e tests, the windowed app.

## Follow-ups
- crates/engine/src/cmd/negative.rs `Unchanged`: the batch conversion and the roll now also discard their result
  after an undo or redo that did not touch their frames (before, it was written). No test covers that for those
  two commands yet: a_paste_that_is_stopped_or_overtaken_writes_nothing covers it for paste.
- The background path reads scans through FrameRead (as the batch conversion does), so the decoded scans are not
  kept in the session source cache the way sources_with kept them; a loupe visit after a big paste decodes again.

## Draft PR
Title: Measure pasted negative conversions in the background

Body:
Fixes #6209

Paste, Paste from Previous and Sync that bring a negative conversion without its measurement onto photos that
have none measure each photo on its own scan. That read every raw on the UI thread, so the window froze with no
progress and no way to stop.

The three commands are now split into plan, run and apply, as the batch conversion is. In the app, a paste that
has scans to read runs them on a worker with an activity row ("Measuring pasted negatives") that counts the
frames and can be stopped, answers `{pending: true, frames}`, and writes the paste as one undo step when the last
frame is measured. Nothing is written if it is stopped, or if an edit, an undo, a redo or another library
happened meanwhile, so a photo is never left converted without its measurement; a toast says to paste again.
Another paste or sync is refused while one measures. A paste that measures nothing, a call with `wait: true`,
the CLI and MCP still run in place and return the result.

The stale-result check shared with the batch conversion and the roll now also compares the undo and redo depths:
an undo does not change the commit count it relied on, so a result could land right after an undo.

Tests: three new headless tests cover the background paste, sync and paste from previous (one undo step, stop,
edit and undo meanwhile, a second paste, `wait: true`); they fail on main. Ran fmt, clippy -D warnings on the
engine (with and without AI masks) and the ui-egui library, the engine paste/sync/negative tests, the ui-egui
negative and paste tests, and the wasm check. Not run: the full ci, the CLI and MCP end-to-end tests.

## Diff
```diff
diff --git a/crates/engine/src/activity.rs b/crates/engine/src/activity.rs
index 24081fe18..60fa5d2e7 100644
--- a/crates/engine/src/activity.rs
+++ b/crates/engine/src/activity.rs
@@ -144,7 +144,7 @@ impl Unit {
 pub struct TaskInfo {
     pub id: u64,
     /// A stable id: `import`, `export`, `scan`, `previews`, `smartPreviews`, `lightroom`, `merge`, `download`,
-    /// `faces`, `facesGpu`, `denoise`, `findMissing`, `applePhotos`, `cache`, `focus`, `geocode`, `move`, `sync`, `recheck`, `reload`, `revealFiles`, `convertNegatives`, `measureRoll`, `saveMetadata`, `readMetadata`, `segment`, `lensLookup`, `trash`.
+    /// `faces`, `facesGpu`, `denoise`, `findMissing`, `applePhotos`, `cache`, `focus`, `geocode`, `move`, `sync`, `recheck`, `reload`, `revealFiles`, `convertNegatives`, `measureRoll`, `pasteNegatives`, `saveMetadata`, `readMetadata`, `segment`, `lensLookup`, `trash`.
     pub kind: &'static str,
     /// English; the frontend translates it.
     pub label: String,
diff --git a/crates/engine/src/cmd.rs b/crates/engine/src/cmd.rs
index 85a3998e4..c7eef4aa3 100644
--- a/crates/engine/src/cmd.rs
+++ b/crates/engine/src/cmd.rs
@@ -16,7 +16,8 @@ pub mod curves;
 pub mod dcp_profiles;
 pub(crate) mod denoise;
 mod develop;
-pub(crate) use develop::{paste_items, pasted, prepare_photo_for_wb_partial, preset_keeps_wb_numbers, wb_partial_names_one_field};
+pub mod paste;
+pub(crate) use develop::{PasteItems, paste_items, pasted, prepare_photo_for_wb_partial, preset_keeps_wb_numbers, wb_partial_names_one_field};
 mod edit;
 mod export;
 pub(crate) mod face_detect;
diff --git a/crates/engine/src/cmd/develop.rs b/crates/engine/src/cmd/develop.rs
index 2f1cee57e..2734f7f85 100644
--- a/crates/engine/src/cmd/develop.rs
+++ b/crates/engine/src/cmd/develop.rs
@@ -22,7 +22,7 @@ fn size_param(p: &Value, c: &str) -> Result<usize> {
 /// Strokes one Lens Blur refinement brush keeps (a document can't grow without bound).
 const MAX_LENS_BLUR_STROKES: usize = 2000;
 
-fn active(s: &Session, c: &str) -> Result<PhotoId> {
+pub(super) fn active(s: &Session, c: &str) -> Result<PhotoId> {
     s.active().ok_or_else(|| bad(c, "no active photo"))
 }
 
@@ -104,7 +104,7 @@ fn section_param(p: &Value, c: &str) -> Result<Section> {
     serde_json::from_value(v).map_err(|e| bad(c, e.to_string()))
 }
 
-fn groups_param(p: &Value, c: &str) -> Result<Option<Vec<SettingsGroup>>> {
+pub(super) fn groups_param(p: &Value, c: &str) -> Result<Option<Vec<SettingsGroup>>> {
     match p.get("groups") {
         None | Some(Value::Null) => Ok(None),
         // (the old single Convert Negative group names both of the groups that replaced it)
@@ -118,15 +118,17 @@ pub(crate) struct PasteItems {
     pub(crate) settings: Vec<(PhotoId, DevelopSettings)>,
     /// Photos that kept their own profile in this carry.
     pub(crate) kept_profiles: HashSet<PhotoId>,
+    /// The photos a conversion could not be measured on ([`super::negative::MeasurePlan`]), once it has run.
     pub(crate) failed: super::negative::NotMeasured,
 }
 
-/// Prepare the settings `partial` gives each of `ids` for a paste or sync.
+/// Prepare the settings `partial` gives each of `ids` for a paste or sync. A conversion that comes without its
+/// measurement onto a photo with none is not measured here: [`super::paste::PastePlan`] does that.
 pub(crate) fn paste_items(s: &mut Session, ids: &[PhotoId], source: Option<&str>, partial: &Value) -> PasteItems {
     // (a profile made for another camera than a photo's stays off it: `source` is the profile of the photo the
     // settings come from, when known, [`Session::carried_onto`])
     let mut kept_profiles = HashSet::new();
-    let mut settings: Vec<_> = ids
+    let settings: Vec<_> = ids
         .iter()
         .filter_map(|id| {
             let current = s.develop_of(*id)?;
@@ -137,19 +139,7 @@ pub(crate) fn paste_items(s: &mut Session, ids: &[PhotoId], source: Option<&str>
             Some((*id, d))
         })
         .collect();
-    let failed = super::negative::measure_unmeasured(s, &mut settings, partial);
-    PasteItems { settings, kept_profiles, failed }
-}
-
-/// The ops that put the settings `partial` names on `ids` (a paste or a sync). A conversion that comes without its
-/// measurement onto a photo with none is measured on that photo's own scan ([`super::negative::measure_unmeasured`]);
-/// the photos that could not be measured are returned with the reason.
-fn paste_ops(s: &mut Session, ids: &[PhotoId], source: Option<&str>, partial: &Value, label: &str) -> (Vec<Op>, super::negative::NotMeasured) {
-    let PasteItems { settings, kept_profiles, failed } = paste_items(s, ids, source, partial);
-    let supplied = crate::Supplied::of_partial(partial);
-    // (a photo the camera rule leaves as it was, its own profile kept by this carry, gets no History entry)
-    let ops = settings.into_iter().filter_map(|(id, d)| s.develop_op_carried(id, d, label, supplied, kept_profiles.contains(&id))).collect();
-    (ops, failed)
+    PasteItems { settings, kept_profiles, failed: Default::default() }
 }
 
 /// For a Convert Negative group the preset holds (`conversion`: the film, tone and sliders, `measurement`: the
@@ -1774,39 +1764,16 @@ pub fn specs() -> Vec<CommandSpec> {
             Some("Cmd+Alt+V"),
             "{ids?, groups?: [settingsGroup] (default: the copy groups)} → {changed, from, notMeasured?: [{id, reason}], keptOwnProfile?: photos that kept their own profile and Amount, the carried one being made for another camera} (as develop.paste) — from the photo that was active before this one; copied AI masks are recomputed on each destination (SAM 3 required)",
             has_active,
-            |s, p| {
-                let c = "develop.pastePrevious";
-                let prev =
-                    s.previous_active.filter(|id| s.catalog.photo(*id).is_some_and(|ph| !ph.deleted)).ok_or_else(|| bad(c, "no previous photo"))?;
-                let groups = groups_param(p, c)?.unwrap_or_else(|| s.copy_groups.clone());
-                let prev_settings = s.develop_of(prev).unwrap_or_default();
-                let partial = lightcraft_develop::extract_groups(&prev_settings, &groups);
-                let prev_profile = prev_settings.profile.id.clone();
-                let ids: Vec<PhotoId> = s.targets(p)?.into_iter().filter(|id| *id != prev).collect();
-                let mut out = s.paste_settings(&ids, Some(&prev_profile), partial, "Paste from Previous")?;
-                out["from"] = json!(prev.0);
-                Ok(out)
-            }
+            |s, p| super::paste::PastePlan::new(s, "develop.pastePrevious", p)?.run_here(s)
         ),
         cmd!(
             "develop.paste",
             "Paste Edit Settings",
             ["Edit"],
             Some("Cmd+V"),
-            "{ids?, groups?: [settingsGroup] (paste only these of the copied groups)} → {changed, notMeasured?: [{id, reason}], keptOwnProfile?: photos that kept their own profile and Amount, the carried one being made for another camera} (a Convert Negative pasted without Negative Measurement measures a target that has none on its own scan; one that can't be measured is listed); copied Object/Describe masks are recomputed on each destination (SAM 3 required); successive app pastes queue captured targets/settings and return {pending, changed: 0, targets, queued, task}",
+            "{ids?, groups?: [settingsGroup] (paste only these of the copied groups)} → {changed, notMeasured?: [{id, reason}], keptOwnProfile?: photos that kept their own profile and Amount, the carried one being made for another camera} (a Convert Negative pasted without Negative Measurement measures a target that has none on its own scan; one that can't be measured is listed; the app reads those scans in the background and answers {pending: true, frames} unless `wait: true`); copied Object/Describe masks are recomputed on each destination (SAM 3 required); successive app pastes queue captured targets/settings and return {pending, changed: 0, targets, queued, task}",
             has_clipboard,
-            |s, p| {
-                let c = "develop.paste";
-                let mut clip = s.clipboard.clone().unwrap_or_default();
-                if let Some(only) = groups_param(p, c)? {
-                    // the clipboard holds whole groups: rebuild it with just the chosen (copied) ones
-                    let only: Vec<_> = only.into_iter().filter(|g| s.copy_groups.contains(g)).collect();
-                    let full = lightcraft_develop::apply_partial(&DevelopSettings::default(), &clip, 1.0);
-                    clip = lightcraft_develop::extract_groups(&full, &only);
-                }
-                let ids = s.targets(p)?;
-                s.paste_settings(&ids, None, clip, "Paste Settings")
-            }
+            |s, p| super::paste::PastePlan::new(s, "develop.paste", p)?.run_here(s)
         ),
         cmd!(
             "develop.sync",
@@ -1815,22 +1782,7 @@ pub fn specs() -> Vec<CommandSpec> {
             None,
             "{groups?} — copy the active photo's settings to all selected photos → {changed, notMeasured?: [{id, reason}], keptOwnProfile?: photos that kept their own profile and Amount, the carried one being made for another camera} (as develop.paste)",
             has_selection,
-            |s, p| {
-                let c = "develop.sync";
-                let id = active(s, c)?;
-                let groups = groups_param(p, c)?.unwrap_or_else(SettingsGroup::default_copy);
-                let d = s.develop_of(id).unwrap_or_default();
-                let partial = lightcraft_develop::extract_groups(&d, &groups);
-                let ids: Vec<PhotoId> = s.selection.ids.clone().into_iter().filter(|x| *x != id).collect();
-                let (ops, failed) = paste_ops(s, &ids, Some(&d.profile.id), &partial, "Sync Settings");
-                let n = ops.len();
-                // nothing to change: no empty undo step, which would clear the redo history
-                if n > 0 {
-                    s.commit("Sync Settings", Op::Batch { ops })?;
-                }
-                failed.remember(s);
-                Ok(pasted(n, &failed.listed))
-            }
+            |s, p| super::paste::PastePlan::new(s, "develop.sync", p)?.run_here(s)
         ),
         cmd!(
             "develop.quickAdjust",
diff --git a/crates/engine/src/cmd/negative.rs b/crates/engine/src/cmd/negative.rs
index 6e80cdd32..df40241a6 100644
--- a/crates/engine/src/cmd/negative.rs
+++ b/crates/engine/src/cmd/negative.rs
@@ -390,29 +390,6 @@ pub(crate) fn measure_read(src: &std::sync::Arc<lightcraft_raster::Rgb32f>, d: &
     }
 }
 
-/// Measures each photo of `asked` on its own scan, with its own settings (crop, orientation, border and balance
-/// choice). The scans are read and measured in parallel, a few at a time. A photo that can't be measured (its scan
-/// doesn't load, the crop has no pixels, the frame is flat) has the reason instead, with `flat` telling the last from
-/// the others.
-pub(crate) fn measure_each(s: &mut Session, asked: &[(crate::PhotoId, std::sync::Arc<DevelopSettings>)], c: &str) -> Vec<(crate::PhotoId, Found)> {
-    use rayon::prelude::*;
-    let mut out = Vec::with_capacity(asked.len());
-    for chunk in asked.chunks(read_batch()) {
-        let wanted: Vec<_> = chunk.iter().map(|(id, d)| (*id, Some(d.clone()))).collect();
-        let reads = s.sources_with(&wanted, SCAN);
-        let found: Vec<Found> = reads
-            .into_par_iter()
-            .zip(chunk.par_iter())
-            .map(|((_, read), (_, d))| {
-                let (src, _) = read.map_err(|why| Unmeasured { why, flat: None })?;
-                measure_read(&src, d, c)
-            })
-            .collect();
-        out.extend(chunk.iter().map(|(id, _)| *id).zip(found));
-    }
-    out
-}
-
 /// The photos a command acts on: `photos` (photo ids, each once), else the active photo.
 fn photos_param(s: &Session, p: &Value, c: &str) -> Result<Vec<crate::PhotoId>> {
     match p.get("photos") {
@@ -454,31 +431,90 @@ impl NotMeasured {
     }
 }
 
-/// The settings `items` of a paste or sync that came with the conversion on and no measurement, when the paste
-/// `partial` named none (the conversion was copied without it): each such photo is measured on its own scan. The photos that
-/// could not be measured, with the reason, are returned; they convert from the preset's levels.
-pub(crate) fn measure_unmeasured(s: &mut Session, items: &mut [(crate::PhotoId, DevelopSettings)], partial: &Value) -> NotMeasured {
-    // only a paste that brings the conversion (a key of `negative` that is not part of the measurement) without a
-    // measurement of its own measures; one of other settings leaves an unmeasured photo as it is
-    let named = partial.get("negative").and_then(Value::as_object);
-    let converts = named.is_some_and(|n| n.keys().any(|k| !lightcraft_develop::presets::MEASUREMENT_KEYS.contains(&k.as_str())));
-    let carries = named.is_some_and(|n| n.contains_key("measured"));
-    if !converts || carries {
-        return NotMeasured::default();
+/// The frames a paste or sync must measure: the settings `items` that came with the conversion on and no measurement,
+/// when the paste `partial` named none (the conversion was copied without it). Each such photo is measured on its own
+/// scan. Split as [`ConvertPlan`] is, so that the app can read the scans on a worker thread: [`Self::new`] (the session),
+/// [`Self::run`] (no session) and [`Measured::fill`] (the session).
+pub(crate) struct MeasurePlan {
+    /// The indexes in `items` of the photos to measure, each with the settings it will have.
+    asked: Vec<(usize, std::sync::Arc<DevelopSettings>)>,
+    reads: Vec<crate::media::FrameRead>,
+}
+
+/// What [`MeasurePlan::run`] found: one result per photo asked.
+pub(crate) struct Measured {
+    asked: Vec<(usize, std::sync::Arc<DevelopSettings>)>,
+    found: Vec<Found>,
+    learned: Vec<LearnedFacts>,
+}
+
+impl MeasurePlan {
+    pub(crate) fn new(s: &mut Session, items: &[(crate::PhotoId, DevelopSettings)], partial: &Value) -> MeasurePlan {
+        // only a paste that brings the conversion (a key of `negative` that is not part of the measurement) without a
+        // measurement of its own measures; one of other settings leaves an unmeasured photo as it is
+        let named = partial.get("negative").and_then(Value::as_object);
+        let converts = named.is_some_and(|n| n.keys().any(|k| !lightcraft_develop::presets::MEASUREMENT_KEYS.contains(&k.as_str())));
+        let carries = named.is_some_and(|n| n.contains_key("measured"));
+        if !converts || carries {
+            return MeasurePlan::none();
+        }
+        let asked: Vec<_> = items
+            .iter()
+            .enumerate()
+            .filter(|(_, (_, d))| d.negative.enabled && d.negative.measured.is_none())
+            .map(|(i, (_, d))| (i, std::sync::Arc::new(d.clone())))
+            .collect();
+        let wanted: Vec<_> = asked.iter().filter_map(|(i, d)| Some((items.get(*i)?.0, Some(d.clone())))).collect();
+        let reads = s.frame_reads(&wanted, SCAN);
+        MeasurePlan { asked, reads }
+    }
+
+    /// A plan that reads nothing.
+    pub(crate) fn none() -> MeasurePlan {
+        MeasurePlan { asked: Vec::new(), reads: Vec::new() }
+    }
+
+    /// How many scans are read.
+    pub(crate) fn frames(&self) -> usize {
+        self.reads.len()
     }
-    let needy: Vec<usize> = (0..items.len()).filter(|i| items[*i].1.negative.enabled && items[*i].1.negative.measured.is_none()).collect();
-    let asked: Vec<_> = needy.iter().map(|i| (items[*i].0, std::sync::Arc::new(items[*i].1.clone()))).collect();
-    let mut failed = NotMeasured::default();
-    for (i, (id, found)) in needy.into_iter().zip(measure_each(s, &asked, "paste")) {
-        match found {
-            Ok(m) => items[i].1.negative.measured = Some(m),
-            Err(u) => {
-                failed.flat.extend(u.flat.map(|scan| (id, NegativeFrame::from(&items[i].1), scan)));
-                failed.listed.push((id, u.why));
+
+    /// Reads and measures each scan, `progress(done, total)` after each. `None` when `cancel` was set.
+    pub(crate) fn run(self, cancel: &std::sync::atomic::AtomicBool, progress: &(dyn Fn(u64, u64) + Sync)) -> Option<Measured> {
+        let MeasurePlan { asked, reads } = self;
+        let mut found = Vec::with_capacity(reads.len());
+        let learned = read_batches(
+            &reads,
+            cancel,
+            progress,
+            |i, src| match asked.get(i) {
+                Some((_, d)) => measure_read(src, d, "paste"),
+                None => Err(Unmeasured { why: "the photo is no longer part of the paste".into(), flat: None }),
+            },
+            |_, got| found.push(got.unwrap_or_else(|why| Err(Unmeasured { why, flat: None }))),
+        )?;
+        Some(Measured { asked, found, learned })
+    }
+}
+
+impl Measured {
+    /// Puts each measurement on its photo in `items` (the items the plan was made from). The photos that could not be
+    /// measured, with the reason, are returned; they convert from the preset's levels.
+    pub(crate) fn fill(self, s: &mut Session, items: &mut [(crate::PhotoId, DevelopSettings)]) -> NotMeasured {
+        s.learn_from_reads(&self.learned);
+        let mut failed = NotMeasured::default();
+        for ((i, _), found) in self.asked.into_iter().zip(self.found) {
+            let Some((id, d)) = items.get_mut(i) else { continue };
+            match found {
+                Ok(m) => d.negative.measured = Some(m),
+                Err(u) => {
+                    failed.flat.extend(u.flat.map(|scan| (*id, NegativeFrame::from(&*d), scan)));
+                    failed.listed.push((*id, u.why));
+                }
             }
         }
+        failed
     }
-    failed
 }
 
 /// `[{id, reason}]` for the photos that could not be measured.
@@ -608,23 +644,26 @@ fn refuse_during_drag(s: &Session, ids: &[crate::PhotoId], c: &str) -> Result<()
     }
 }
 
-/// What a batch conversion or a roll checks before it writes, as it was when the command was planned: the library, the
-/// commit count (an undo moves it) and each target's settings (a live edit changes them without a commit).
-struct Unchanged {
+/// What a batch conversion, a roll or a paste checks before it writes, as it was when the command was planned: the
+/// library, the commit count, the undo and redo depths (an undo or a redo leaves the commit count as it was) and each
+/// target's settings (a live edit changes them without a commit).
+pub(crate) struct Unchanged {
     library: u64,
     commits: u64,
+    history: (usize, usize),
     settings: Vec<(crate::PhotoId, std::sync::Arc<DevelopSettings>)>,
 }
 
 impl Unchanged {
-    fn of(s: &Session, settings: Vec<(crate::PhotoId, std::sync::Arc<DevelopSettings>)>) -> Unchanged {
-        Unchanged { library: s.library_generation(), commits: s.commits(), settings }
+    pub(crate) fn of(s: &Session, settings: Vec<(crate::PhotoId, std::sync::Arc<DevelopSettings>)>) -> Unchanged {
+        Unchanged { library: s.library_generation(), commits: s.commits(), history: (s.undo.len(), s.redo.len()), settings }
     }
 
     /// An error that says nothing was changed when the library, the history or a target's settings moved since the plan.
-    fn check(&self, s: &Session, c: &str) -> Result<()> {
+    pub(crate) fn check(&self, s: &Session, c: &str) -> Result<()> {
         let moved = self.settings.iter().any(|(id, before)| s.develop_of(*id).is_none_or(|now| now != *before));
-        if s.library_generation() != self.library || s.commits() != self.commits || moved {
+        let history = (s.undo.len(), s.redo.len());
+        if s.library_generation() != self.library || s.commits() != self.commits || history != self.history || moved {
             return Err(bad(c, "the selection changed while its frames were read, so nothing was changed; try again"));
         }
         Ok(())
diff --git a/crates/engine/src/cmd/paste.rs b/crates/engine/src/cmd/paste.rs
new file mode 100644
index 000000000..80ec240e5
--- /dev/null
+++ b/crates/engine/src/cmd/paste.rs
@@ -0,0 +1,137 @@
+//! Paste, Paste from Previous and Sync. A conversion pasted without its measurement onto photos that have none is
+//! measured on each photo's own scan, which reads a raw per photo. So the commands are split as Convert Negative's is
+//! ([`super::negative::ConvertPlan`]), for the app to read the scans on a worker thread: [`PastePlan::new`] (the session:
+//! the parameters and the settings each photo will have), [`PastePlan::run`] (no session: reads and measures, stoppable,
+//! with progress) and [`PasteRun::apply`] (the session: refuses when the targets, the library or the history moved
+//! meanwhile, else writes one undo step). The commands do the three at once. No photo is ever written converted without
+//! the measurement it was waiting for: a paste that stops or is refused writes nothing.
+
+use lightcraft_catalog::PhotoId;
+use lightcraft_develop::{DevelopSettings, SettingsGroup};
+use serde_json::{Value, json};
+
+use super::develop::{active, groups_param};
+use super::negative::{MeasurePlan, Measured, Unchanged};
+use super::{PasteItems, bad};
+use crate::{EngineError, Result, Session};
+
+/// A paste or sync ready to measure and write.
+pub struct PastePlan {
+    command: &'static str,
+    label: String,
+    partial: Value,
+    copied_ai: usize,
+    /// The photo Paste from Previous takes the settings from.
+    from: Option<PhotoId>,
+    items: PasteItems,
+    measure: MeasurePlan,
+    unchanged: Unchanged,
+}
+
+/// What [`PastePlan::run`] found.
+pub struct PasteRun {
+    plan: PastePlan,
+    measured: Measured,
+}
+
+impl PastePlan {
+    /// The plan of `develop.paste`, `develop.pastePrevious` or `develop.sync` (`command`) called with `p`.
+    pub fn new(s: &mut Session, command: &str, p: &Value) -> Result<PastePlan> {
+        let spec = super::find_command(command).ok_or_else(|| EngineError::UnknownCommand(command.to_string()))?;
+        // (as the dispatcher checks it: the app runs the plan without it)
+        if !(spec.explicit_targets && super::names_photos(command, p)) {
+            (spec.enabled)(s).map_err(|why| EngineError::Disabled(command.to_string(), why))?;
+        }
+        match command {
+            "develop.paste" => {
+                let mut clip = s.clipboard.clone().unwrap_or_default();
+                if let Some(only) = groups_param(p, command)? {
+                    // the clipboard holds whole groups: rebuild it with just the chosen (copied) ones
+                    let only: Vec<_> = only.into_iter().filter(|g| s.copy_groups.contains(g)).collect();
+                    let full = lightcraft_develop::apply_partial(&DevelopSettings::default(), &clip, 1.0);
+                    clip = lightcraft_develop::extract_groups(&full, &only);
+                }
+                let ids = s.targets(p)?;
+                Self::of(s, spec.id, ids, None, clip, "Paste Settings", true)
+            }
+            "develop.pastePrevious" => {
+                let prev = s
+                    .previous_active
+                    .filter(|id| s.catalog.photo(*id).is_some_and(|ph| !ph.deleted))
+                    .ok_or_else(|| bad(command, "no previous photo"))?;
+                let groups = groups_param(p, command)?.unwrap_or_else(|| s.copy_groups.clone());
+                let prev_settings = s.develop_of(prev).unwrap_or_default();
+                let partial = lightcraft_develop::extract_groups(&prev_settings, &groups);
+                let ids: Vec<PhotoId> = s.targets(p)?.into_iter().filter(|id| *id != prev).collect();
+                let mut plan = Self::of(s, spec.id, ids, Some(&prev_settings.profile.id), partial, "Paste from Previous", true)?;
+                plan.from = Some(prev);
+                Ok(plan)
+            }
+            "develop.sync" => {
+                let id = active(s, command)?;
+                let groups = groups_param(p, command)?.unwrap_or_else(SettingsGroup::default_copy);
+                let d = s.develop_of(id).unwrap_or_default();
+                let partial = lightcraft_develop::extract_groups(&d, &groups);
+                let ids: Vec<PhotoId> = s.selection.ids.clone().into_iter().filter(|x| *x != id).collect();
+                Self::of(s, spec.id, ids, Some(&d.profile.id), partial, "Sync Settings", false)
+            }
+            _ => Err(bad(command, "not a paste")),
+        }
+    }
+
+    /// The plan that puts `partial` on `ids`, as `command` with the undo step `label`. `source` is the profile of the
+    /// photo the settings come from, when known ([`Session::carried_onto`]); `ai`: copied AI selections are recomputed
+    /// on each photo (a paste; a sync copies them as they are).
+    pub(crate) fn of(
+        s: &mut Session,
+        command: &'static str,
+        ids: Vec<PhotoId>,
+        source: Option<&str>,
+        mut partial: Value,
+        label: &str,
+        ai: bool,
+    ) -> Result<PastePlan> {
+        let copied_ai = if ai { s.paste_prepare(&ids, &mut partial)? } else { 0 };
+        let items = super::paste_items(s, &ids, source, &partial);
+        let measure = MeasurePlan::new(s, &items.settings, &partial);
+        let targets = items.settings.iter().filter_map(|(id, _)| Some((*id, s.develop_of(*id)?))).collect();
+        let unchanged = Unchanged::of(s, targets);
+        Ok(PastePlan { command, label: label.to_string(), partial, copied_ai, from: None, items, measure, unchanged })
+    }
+
+    /// How many scans the paste reads to measure a conversion it brings: none for most pastes.
+    pub fn frames(&self) -> usize {
+        self.measure.frames()
+    }
+
+    /// Reads and measures the scans, `progress(done, total)` after each. `None` when `cancel` was set: nothing is left to
+    /// apply.
+    pub fn run(mut self, cancel: &std::sync::atomic::AtomicBool, progress: &(dyn Fn(u64, u64) + Sync)) -> Option<PasteRun> {
+        let measure = std::mem::replace(&mut self.measure, MeasurePlan::none());
+        let measured = measure.run(cancel, progress)?;
+        Some(PasteRun { plan: self, measured })
+    }
+
+    /// The command in place: [`Self::run`] on this thread, then [`PasteRun::apply`].
+    pub(crate) fn run_here(self, s: &mut Session) -> Result<Value> {
+        let c = self.command;
+        let never = std::sync::atomic::AtomicBool::new(false);
+        self.run(&never, &|_, _| {}).ok_or_else(|| bad(c, "stopped"))?.apply(s)
+    }
+}
+
+impl PasteRun {
+    /// Writes the paste, or changes nothing and says so when the library, the history or a target's settings moved
+    /// since the plan.
+    pub fn apply(self, s: &mut Session) -> Result<Value> {
+        let PasteRun { plan, measured } = self;
+        let PastePlan { command, label, partial, copied_ai, from, mut items, unchanged, .. } = plan;
+        unchanged.check(s, command)?;
+        items.failed = measured.fill(s, &mut items.settings);
+        let mut out = s.paste_commit(items, &partial, copied_ai, &label)?;
+        if let Some(prev) = from {
+            out["from"] = json!(prev.0);
+        }
+        Ok(out)
+    }
+}
diff --git a/crates/engine/src/segment/paste.rs b/crates/engine/src/segment/paste.rs
index 0299c83d3..67726d826 100644
--- a/crates/engine/src/segment/paste.rs
+++ b/crates/engine/src/segment/paste.rs
@@ -4,7 +4,7 @@
 
 use lightcraft_catalog::{Op, PhotoId};
 use lightcraft_develop::{DevelopSettings, MaskShape};
-use serde_json::{Value, json};
+use serde_json::Value;
 
 use crate::{Result, Session};
 
@@ -39,13 +39,19 @@ impl Session {
     /// Paste `partial` onto `ids`. `source` is the profile of the photo the settings come from, when known
     /// ([`Session::carried_onto`]). The reply is `{changed}` with the photos a conversion could not be measured on
     /// (`notMeasured`).
-    pub(crate) fn paste_settings(&mut self, ids: &[PhotoId], source: Option<&str>, mut partial: Value, label: &str) -> Result<Value> {
+    #[cfg(test)]
+    pub(crate) fn paste_settings(&mut self, ids: &[PhotoId], source: Option<&str>, partial: Value, label: &str) -> Result<Value> {
+        crate::cmd::paste::PastePlan::of(self, "develop.paste", ids.to_vec(), source, partial, label, true)?.run_here(self)
+    }
+
+    /// Readies `partial` for a paste onto `ids`: the AI selections it copies are left to be recomputed on each photo
+    /// (their count is returned) and are bounded. A build without the AI model (the web build, the CLI and MCP) cannot
+    /// recompute selections: its paste keeps the copied shapes, which render without the model.
+    pub(crate) fn paste_prepare(&mut self, ids: &[PhotoId], partial: &mut Value) -> Result<usize> {
         if ids.is_empty() {
-            return Ok(json!({"changed": 0}));
+            return Ok(0);
         }
-        // A build without the AI model (the web build, the CLI and MCP) cannot recompute selections: its paste keeps
-        // the copied shapes, which render without the model, and applies everything immediately.
-        let copied_ai = if super::Segmenter::AVAILABLE { prepare_paste_partial(&mut partial)? } else { 0 };
+        let copied_ai = if super::Segmenter::AVAILABLE { prepare_paste_partial(partial)? } else { 0 };
         // Bound inference work before expanding the settings to every target.
         if copied_ai.saturating_mul(ids.len()) > MAX_SELECTIONS {
             return Err(crate::EngineError::Other(TOO_MANY.into()));
@@ -54,8 +60,13 @@ impl Session {
         if copied_ai > 0 {
             self.check_paste_queue(ids, copied_ai)?;
         }
-        let paste = crate::cmd::paste_items(self, ids, source, &partial);
-        let supplied = crate::Supplied::of_partial(&partial);
+        Ok(copied_ai)
+    }
+
+    /// Writes the paste `paste` of `partial` (readied by [`Session::paste_prepare`], which found `copied_ai` AI
+    /// selections in it, and measured): one undo step, or a pending paste while the AI selections are recomputed.
+    pub(crate) fn paste_commit(&mut self, paste: crate::cmd::PasteItems, partial: &Value, copied_ai: usize, label: &str) -> Result<Value> {
+        let supplied = crate::Supplied::of_partial(partial);
         // Settings that did not include Masking must not recompute or discard existing masks.
         if copied_ai == 0 || paste.settings.is_empty() {
             // (a photo the camera rule leaves as it was, its own profile kept, gets no History entry)
@@ -72,6 +83,12 @@ impl Session {
             paste.failed.remember(self);
             return Ok(crate::cmd::pasted(changed, &paste.failed.listed));
         }
+        // (the queue may have moved while the frames of a conversion were measured)
+        #[cfg(feature = "sam")]
+        {
+            let ids: Vec<PhotoId> = paste.settings.iter().map(|(id, _)| *id).collect();
+            self.check_paste_queue(&ids, copied_ai)?;
+        }
         self.segmenter.require_model()?;
         #[cfg(feature = "sam")]
         {
@@ -92,7 +109,7 @@ impl Session {
                     pending.submit_next(self).map_err(crate::EngineError::Other)?;
                     self.segmenter.paste = Some(pending);
                 }
-                let mut out = json!({"pending": true, "changed": 0, "targets": targets, "queued": queued, "task": task});
+                let mut out = serde_json::json!({"pending": true, "changed": 0, "targets": targets, "queued": queued, "task": task});
                 if !listed.is_empty() {
                     out["notMeasured"] = crate::cmd::negative::not_measured_json(&listed);
                 }
diff --git a/crates/engine/src/segment/paste/tests.rs b/crates/engine/src/segment/paste/tests.rs
index 91b3e7770..08fa01487 100644
--- a/crates/engine/src/segment/paste/tests.rs
+++ b/crates/engine/src/segment/paste/tests.rs
@@ -1,6 +1,7 @@
 use super::*;
 use lightcraft_develop::{Mask, MaskComponent, MaskOp, SegMask};
 use lightcraft_geom::Point;
+use serde_json::json;
 
 fn settings() -> DevelopSettings {
     let source = SegMask::from_logits(2, &[8.0, -8.0, -8.0, -8.0]);
diff --git a/crates/ui-egui/src/menus/run.rs b/crates/ui-egui/src/menus/run.rs
index 113a16306..f427e8ca3 100644
--- a/crates/ui-egui/src/menus/run.rs
+++ b/crates/ui-egui/src/menus/run.rs
@@ -616,7 +616,7 @@ pub fn run_ui_command(app: &mut LightcraftApp, id: &str, p: &Value) -> Option<Re
     if id == "develop.autoFix" {
         return Some(crate::auto_settings::command(app, p, true));
     }
-    if matches!(id, "develop.negative" | "develop.negativeRoll")
+    if matches!(id, "develop.negative" | "develop.negativeRoll" | "develop.paste" | "develop.pastePrevious" | "develop.sync")
         && let Some(r) = crate::negative_task::command(app, id, p)
     {
         // the frames are read in the background
diff --git a/crates/ui-egui/src/negative_task.rs b/crates/ui-egui/src/negative_task.rs
index 0ce5e6821..4ab39c0be 100644
--- a/crates/ui-egui/src/negative_task.rs
+++ b/crates/ui-egui/src/negative_task.rs
@@ -2,10 +2,13 @@
 //! raws used to freeze the window), with a row in the activity stack that counts the frames and can stop. The
 //! result is written back on the UI thread as one undo step, unless the library, the history or a frame's
 //! settings moved meanwhile. Agents get the same with `wait: true`, which runs the engine's command in place.
+//! Paste, Paste from Previous and Sync do the same when they bring a conversion without its measurement onto photos
+//! that have none, which measures each photo's scan.
 
 use std::sync::{Arc, atomic::AtomicBool};
 
 use lightcraft_engine::cmd::negative::{ConvertPlan, RollPlan};
+use lightcraft_engine::cmd::paste::PastePlan;
 use serde_json::{Value, json};
 
 use crate::{CommandError, LightcraftApp};
@@ -16,12 +19,18 @@ const CONVERT_KIND: &str = "convertNegatives";
 /// The activity row of a roll measurement, and its kind.
 pub const ROLL_LABEL: &str = "Measuring the roll";
 const ROLL_KIND: &str = "measureRoll";
+/// The activity row of a paste or sync that measures the conversion it brings, and its kind.
+pub const PASTE_LABEL: &str = "Measuring pasted negatives";
+const PASTE_KIND: &str = "pasteNegatives";
 
 /// `develop.negative` of several photos and `develop.negativeRoll` from the app: the frames are read in the
 /// background → `{pending: true, photos, frames}` for a conversion, `{pending: true, frames}` for a roll. `None` hands
 /// the command to the engine, which answers it in place: with `wait: true`, when the call is not a conversion of
 /// several photos, or when its list names one photo more than once (a single photo).
 pub(crate) fn command(app: &mut LightcraftApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
+    if let Some(id) = ["develop.paste", "develop.pastePrevious", "develop.sync"].into_iter().find(|c| *c == id) {
+        return paste(app, id, p);
+    }
     let roll = id == "develop.negativeRoll";
     if !(roll || id == "develop.negative") || p.get("wait").and_then(Value::as_bool) == Some(true) {
         return None;
@@ -49,7 +58,9 @@ fn start(app: &mut LightcraftApp, id: &'static str, p: &Value, roll: bool) -> Op
         let frames = plan.frames();
         let work = move |task: lightcraft_engine::activity::TaskHandle| plan.run(&flag, &|done, total| task.progress(done, total));
         let done = move |app: &mut LightcraftApp, ctx: &egui::Context, run: Option<lightcraft_engine::cmd::negative::RollRun>| match run {
-            Some(run) if !is_set(&stopped) => finish(app, ctx, id, &params, |s| run.apply(s)),
+            Some(run) if !is_set(&stopped) => {
+                finish(app, ctx, id, &params, |s| run.apply(s));
+            }
             _ => app.toast(ctx, crate::i18n::tr("Measuring the roll stopped, nothing was changed")),
         };
         return Some(
@@ -67,7 +78,9 @@ fn start(app: &mut LightcraftApp, id: &'static str, p: &Value, roll: bool) -> Op
     let (photos, frames) = (plan.photos(), plan.reads());
     let work = move |task: lightcraft_engine::activity::TaskHandle| plan.run(&flag, &|done, total| task.progress(done, total));
     let done = move |app: &mut LightcraftApp, ctx: &egui::Context, run: Option<lightcraft_engine::cmd::negative::ConvertRun>| match run {
-        Some(run) if !is_set(&stopped) => finish(app, ctx, id, &params, |s| run.apply(s)),
+        Some(run) if !is_set(&stopped) => {
+            finish(app, ctx, id, &params, |s| run.apply(s));
+        }
         _ => app.toast(ctx, crate::i18n::tr("Converting negatives stopped, nothing was changed")),
     };
     Some(
@@ -76,6 +89,37 @@ fn start(app: &mut LightcraftApp, id: &'static str, p: &Value, roll: bool) -> Op
     )
 }
 
+/// A paste or sync from the app that measures scans: they are read in the background → `{pending: true, frames}`.
+/// `None` hands the command to the engine, which answers it in place: with `wait: true`, when it measures nothing, or
+/// when it is refused (the engine says why, with the kind of error). A second paste or sync while one measures is
+/// refused: it would change what the first one is about to write.
+fn paste(app: &mut LightcraftApp, id: &'static str, p: &Value) -> Option<Result<Value, String>> {
+    if app.tasks.is_running(PASTE_LABEL) {
+        return Some(Err(crate::i18n::tr("A paste is still measuring its frames: wait for it, or stop it in the activity list").to_string()));
+    }
+    if p.get("wait").and_then(Value::as_bool) == Some(true) {
+        return None;
+    }
+    let plan = PastePlan::new(&mut app.session, id, p).ok()?;
+    let frames = plan.frames();
+    if frames == 0 {
+        return None;
+    }
+    let cancel = Arc::new(AtomicBool::new(false));
+    let (flag, stopped, params) = (cancel.clone(), cancel.clone(), p.clone());
+    let work = move |task: lightcraft_engine::activity::TaskHandle| plan.run(&flag, &|done, total| task.progress(done, total));
+    let done = move |app: &mut LightcraftApp, ctx: &egui::Context, run: Option<lightcraft_engine::cmd::paste::PasteRun>| match run {
+        Some(run) if !is_set(&stopped) => {
+            if finish(app, ctx, id, &params, |s| run.apply(s)) {
+                // (the call the engine would have recorded, had it run in place)
+                app.session.record_call(id, params);
+            }
+        }
+        _ => app.toast(ctx, crate::i18n::tr("Measuring the pasted negatives stopped, nothing was changed")),
+    };
+    Some(crate::tasks::spawn_tracked(app, PASTE_LABEL, PASTE_KIND, cancel, work, done).map(|()| json!({"pending": true, "frames": frames})))
+}
+
 /// Whether the row's ✕ (or `activity.cancel`) was used: a job stopped after its last frame writes nothing either.
 fn is_set(flag: &AtomicBool) -> bool {
     flag.load(std::sync::atomic::Ordering::Relaxed)
@@ -89,10 +133,14 @@ fn finish(
     id: &str,
     params: &Value,
     apply: impl FnOnce(&mut lightcraft_engine::Session) -> lightcraft_engine::Result<Value>,
-) {
+) -> bool {
     let r = app.session.execute_fn(id, apply).map_err(CommandError::from);
     app.after_command(id, params, &r);
-    if let Err(e) = r {
-        app.toast_error(ctx, e.message);
+    match r {
+        Ok(_) => true,
+        Err(e) => {
+            app.toast_error(ctx, e.message);
+            false
+        }
     }
 }
diff --git a/crates/ui-egui/src/tests/negative.rs b/crates/ui-egui/src/tests/negative.rs
index 4bfd0f79c..cb353c0a7 100644
--- a/crates/ui-egui/src/tests/negative.rs
+++ b/crates/ui-egui/src/tests/negative.rs
@@ -617,6 +617,8 @@ fn the_bottom_bar_paste_keeps_the_not_measured_toast() {
     h.app.run("library.select", json!({"ids": [ids[1]], "active": ids[1]})).unwrap();
     h.settle(SETTLE);
     click_unsettled(&mut h, "button:copySettings");
+    // (the frame is measured in the background)
+    finish_job(&mut h.app, crate::negative_task::PASTE_LABEL);
     let toast = toast_text(&h);
     assert!(toast.contains("could not be measured"), "{toast}");
     // one frame: the reason, not a count
@@ -823,3 +825,108 @@ fn wait_runs_the_negative_commands_in_place() {
     assert!(r.get("pending").is_none() && r["measured"].as_array().is_some_and(|p| p.len() == 3), "{r}");
     assert!(job_rows(&app).is_empty() && app.tasks.is_empty());
 }
+
+// Paste, Paste from Previous and Sync that bring a conversion without its measurement read the targets' scans on a
+// worker thread too.
+
+/// The paste commands, each readied on three small frames: the first converted and measured, the other two the
+/// targets → (the frames, the call that pastes the conversion without the measurement onto the targets).
+fn paste_ready(command: &str) -> (LightcraftApp, Vec<u64>, serde_json::Value) {
+    let mut app = bare();
+    let ids = small_frames(&mut app, 3);
+    app.run("library.select", json!({"ids": [ids[0]], "active": ids[0]})).unwrap();
+    app.run("develop.negative", json!({"wait": true})).unwrap();
+    assert!(app_negative_of(&app, ids[0]).measured.is_some());
+    let only = json!({"groups": ["convertNegative"]});
+    match command {
+        "develop.paste" => {
+            app.run("develop.copy", only.clone()).unwrap();
+            app.run("library.select", json!({"ids": [ids[1], ids[2]], "active": ids[1]})).unwrap();
+        }
+        "develop.pastePrevious" => {
+            app.run("library.select", json!({"ids": [ids[1], ids[2]], "active": ids[1]})).unwrap();
+        }
+        _ => {
+            app.run("library.select", json!({"ids": ids, "active": ids[0]})).unwrap();
+        }
+    }
+    (app, ids, only)
+}
+
+const PASTES: [&str; 3] = ["develop.paste", "develop.pastePrevious", "develop.sync"];
+
+/// A paste that measures answers at once, shows one row while it reads, leaves the targets as they were until it ends,
+/// and then writes each target converted and measured as one undo step.
+#[test]
+fn pasting_a_conversion_measures_in_the_background_and_commits_once() {
+    use crate::negative_task::PASTE_LABEL;
+    for command in PASTES {
+        let (mut app, ids, params) = paste_ready(command);
+        let commits = app.session.commits();
+        let reply = app.run(command, params).unwrap();
+        assert_eq!((reply["pending"].clone(), reply["frames"].clone()), (json!(true), json!(2)), "{command}: {reply}");
+        assert_eq!(app.session.commits(), commits, "{command}: reading does not change the session");
+        assert!(ids[1..].iter().all(|id| !app_negative_of(&app, *id).enabled), "{command}: no target is converted unmeasured");
+        assert_eq!(job_rows(&app), [("pasteNegatives", PASTE_LABEL.to_string(), true)], "{command}");
+        finish_job(&mut app, PASTE_LABEL);
+        assert!(job_rows(&app).is_empty(), "{command}: the row goes with the job");
+        assert_eq!(app.session.commits(), commits + 1, "{command}: one undo step");
+        assert!(ids[1..].iter().all(|id| app_negative_of(&app, *id).enabled && app_negative_of(&app, *id).measured.is_some()), "{command}");
+        assert_eq!(app.session.journal.last().map(|(id, _)| id.as_str()), Some(command), "{command}: the call is journaled");
+        app.run("edit.undo", json!({})).unwrap();
+        assert!(ids[1..].iter().all(|id| !app_negative_of(&app, *id).enabled), "{command}: one undo takes all of them back");
+    }
+}
+
+/// An edit or an undo while the paste reads, or its row's ✕: nothing is written, so no target is left converted
+/// without its measurement, and the toast says why.
+#[test]
+fn a_paste_that_is_stopped_or_overtaken_writes_nothing() {
+    use crate::negative_task::PASTE_LABEL;
+    for command in PASTES {
+        for (meanwhile, toast) in [("edit", "selection changed"), ("undo", "selection changed"), ("stop", "stopped")] {
+            let (mut app, ids, params) = paste_ready(command);
+            app.run(command, params).unwrap();
+            match meanwhile {
+                "edit" => {
+                    app.run("develop.set", json!({"control": "light.exposure", "value": 1.0})).unwrap();
+                }
+                "undo" => {
+                    app.run("edit.undo", json!({})).unwrap();
+                }
+                _ => {
+                    let row = app.session.activity.list().into_iter().find(|t| t.label == PASTE_LABEL).expect("its row");
+                    app.session.activity.cancel(row.id).unwrap();
+                }
+            }
+            let commits = app.session.commits();
+            finish_job(&mut app, PASTE_LABEL);
+            assert_eq!(app.session.commits(), commits, "{command} {meanwhile}: nothing is written");
+            assert!(ids[1..].iter().all(|id| !app_negative_of(&app, *id).enabled), "{command} {meanwhile}");
+            assert!(app_toast(&app).contains(toast), "{command} {meanwhile}: {}", app_toast(&app));
+        }
+    }
+}
+
+/// Another paste or sync while one reads is refused; `wait: true` runs the command in place, and so does a paste that
+/// measures nothing.
+#[test]
+fn a_second_paste_is_refused_and_wait_pastes_in_place() {
+    use crate::negative_task::PASTE_LABEL;
+    let (mut app, ids, params) = paste_ready("develop.paste");
+    app.run("develop.paste", params.clone()).unwrap();
+    for command in PASTES {
+        let e = app.run(command, params.clone()).unwrap_err();
+        assert!(e.contains("still measuring"), "{command}: {e}");
+    }
+    finish_job(&mut app, PASTE_LABEL);
+    app.run("edit.undo", json!({})).unwrap();
+    let r = app.run("develop.paste", json!({"wait": true})).unwrap();
+    assert!(r.get("pending").is_none() && r["changed"] == 2, "{r}");
+    assert!(job_rows(&app).is_empty() && app.tasks.is_empty());
+    assert!(ids[1..].iter().all(|id| app_negative_of(&app, *id).measured.is_some()));
+    // (the targets have their measurement now: a second paste of the conversion has nothing to read)
+    let r = app.run("develop.paste", json!({})).unwrap();
+    assert!(r.get("pending").is_none(), "{r}");
+    assert!(app.tasks.is_empty());
+}
diff --git a/docs/background-tasks.md b/docs/background-tasks.md
index 6d78f9d26..9d5a0073d 100644
--- a/docs/background-tasks.md
+++ b/docs/background-tasks.md
@@ -102,6 +102,7 @@ and contact sheets are refused while an export runs or waits.
 | Reading focus points | `crates/engine/src/focus_scan.rs` | a worker paced by the UI's per-frame pump (`focus.pump {pace}`); `Cancel::Flag`; commits in batches without undo steps |
 | Pasted AI masks | `crates/engine/src/segment/paste.rs` | one session-held guard per click (`kind: "segment"`), FIFO waiting rows, selection-count progress and independent cancellation; commit each paste atomically only after every result succeeds and destination settings remain unchanged |
 | Auto Settings | `crates/ui-egui/src/auto_settings.rs`, `crates/engine/src/cmd/develop.rs` | a command split into prepare / run / apply: the app reads each target's thumbnail source and runs `auto_tone` on a worker (`tasks::spawn_tracked`: progress per photo, `Cancel::Flag`; a cancel applies nothing); the result is refused when the library, the commit count or a target's settings changed meanwhile (an undo or a live edit changes settings without a commit), else committed as one "Auto" `Op::Batch` through `Session::execute_fn` (undo step, save, XMP auto-write); a photo that can't be read is left out and counted in the toast; CLI, MCP and scripts run the engine's inline command |
+| Paste, Paste from Previous and Sync that measure a pasted conversion | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/paste.rs` | split as below (`PastePlan`, `PasteRun`; kind `pasteNegatives`) when the paste brings a conversion without its measurement onto photos that have none; a paste that measures nothing runs in place. A second paste or sync is refused while one measures |
 | Convert Negative of several photos, Measure Selection as a Roll | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/negative.rs` | a command split into plan / run / apply (`ConvertPlan`, `RollPlan`): the app snapshots each frame's read and settings, reads and measures the scans on a worker (`tasks::spawn_tracked`: kinds `convertNegatives` and `measureRoll`, progress per frame, `Cancel::Flag` checked between frames; a stop writes nothing); `apply` refuses when the library, the commit count or a frame's settings changed meanwhile, else commits one undo step through `Session::execute_fn`; `wait: true` and the CLI and scripts without a window run the command in place (an MCP call to an open window gets the pending answer: it adds no `wait`) |
 
 ## Testing
diff --git a/docs/convert-negative.md b/docs/convert-negative.md
index 6a1552e39..ec2b59459 100644
--- a/docs/convert-negative.md
+++ b/docs/convert-negative.md
@@ -92,7 +92,10 @@ copy, paste, sync and preset checklists, both ticked by default:
 
 With only **Convert Negative** ticked, each target keeps its own measurement, and a target that has none is
 measured on its own scan (one that can't be measured converts from the preset's levels, and the paste says so in
-`notMeasured`). With both ticked the targets convert with the source's measurement, as a lab scans a roll. A
+`notMeasured`). In the app those scans are read in the background, as for the conversion of several photos below:
+an activity row (**Measuring pasted negatives**, kind `pasteNegatives`) counts them and stops with its ✕, and the paste
+is written as one undo step when the last scan is measured. Stopping writes nothing, and so does an edit, an undo or
+another library meanwhile (a toast says so: paste again). Another paste or sync is refused until it is done. With both ticked the targets convert with the source's measurement, as a lab scans a roll. A
 saved selection, preset or command that names the old group, `negative`, means both. A copy states the whole
 conversion: copied from a photo that isn't a negative, it switches the conversion off; copied without picks, it
 clears the photo's own.
@@ -211,7 +214,7 @@ are their makers' trademarks and only say which stock a recipe takes after.
 | `develop.negativePick` | `{x, y, target?}`: the film base (`target: "base"`, the default) or the gray point (`"gray"`) from the scan at a normalized point (outside 0 … 1: the nearest edge). Switches the conversion on and to Advanced, and measures it first if it has no measurement. If the scan has no tonal range to measure, the pick is kept with no measurement and `notMeasured` holds the reason on the first failed attempt only (see the paragraph below the `develop.negative` parameter table). A photo that can't be read, or a crop with no scan pixels, is still an error. |
 | `crop.toFilmFrame` | Crop to Frame: `{margin?, method?, format?}`. `margin` is 0 … 10 % of the shorter side (default 1). `method` is `auto` (default: the holder method, then the picture method when the holder method finds no film structure), `holder` (the film's geometry only, declines when unsure) or `picture` (the picture's content only). `format` is `auto` (default), `35mm`, `half`, `pano`, `6x4.5`, `6x6`, `6x7`, `6x8` or `6x9` and applies to the holder detector. Finds the exposed frame of the scan and sets the crop and its angle; measures again when the conversion is on, in the same step. It changes the active photo only, also with Auto Sync on (the frame belongs to one scan). Returns `rect` (normalized in the straightened frame), `angle` (degrees), `measured`, `method` (`holder` or `picture`: the detector that found the frame), and `format` and `confidence` (0 … 1) when the holder detector found it (the keys are left out otherwise). A picked film base that finds no frame is dropped for the base the scan shows, and `note` says so. A crop that can't be measured keeps the frame found and drops the old measurement (the preset's levels apply), with `notMeasured` giving the reason. The panel shows both in its toast. No clear frame: an error that names the method tried, nothing changes. An unknown `method` or `format` is an error. |
 | `develop.negativeRoll` | `{photos?, ids?, id?, balance?}`: Measure Selection as a Roll. Measures the frames `photos` names (or `ids`, or one `id`; default: the selection) together and stores that one measurement, with the balance choice (`neutral` or `scene`; default the active photo's when it is one of the frames, else the first frame's), on every frame that has pixels to contribute, in one undo step (an error while a slider drag is in progress on one of them: end or cancel the drag first). Returns `{measured: [ids], skipped: [{id, reason}], measurement, balance}` (the app reads the frames in the background and answers `{pending: true}` unless `wait: true`). It fails when no frame can contribute or the pooled samples have no tonal range. It is a command of its own, not a mode of `develop.negative`, because it changes no setting but the measurement and its balance. |
-| `develop.copy`, `develop.paste`, `develop.sync` | `groups` may name `convertNegative` and `negativeMeasurement` (see above). A paste or sync that brings the conversion without the measurement to a photo with none measures that photo, and returns `notMeasured: [{id, reason}]` for the ones it could not. |
+| `develop.copy`, `develop.paste`, `develop.sync` | `groups` may name `convertNegative` and `negativeMeasurement` (see above). A paste or sync that brings the conversion without the measurement to a photo with none measures that photo, and returns `notMeasured: [{id, reason}]` for the ones it could not. The app reads those scans in the background and answers `{pending: true, frames}` unless `wait: true`; the CLI and scripts that run without a window answer with the result. |
 | `develop.set` | The sliders above, by id. |
 
 `develop.negative` parameters (each optional; an unknown name or a wrong type is an error, and then
```

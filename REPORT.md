# 6209-r2: Paste, Paste from Previous and Sync measure pasted negatives off the UI thread (review settled)

Fix branch: claude/6209-r2 (one commit on upstream/main)
Head: c711098a2
Base: ed55d2f8d (upstream/main, "Merge #6973 into main")
Previous: claude/6209-fix 9dcb5c6ef, reviewed on claude/report-6209-review

The r1 commit was cherry-picked onto current main (one conflict: the activity kinds list in
crates/engine/src/activity.rs, which main had extended with `camera`; both kept), and the review's findings and
nits were settled on top, squashed into one commit. Root cause and the plan/run/apply split are as in
claude/report-6209.

## Review findings
1. Medium, an unrelated change threw the paste away with a "selection changed"/invalid-parameters message.
   Root cause: the shared stale-result guard (crates/engine/src/cmd/negative.rs `Unchanged`) compared the commit
   count and the undo/redo depths, which any commit to any photo moves. Now it compares only what invalidates a
   result: the library generation, a new `Session::rewinds()` counter (crates/engine/src/lib.rs: bumped by every
   undo and redo, those that fail part-way too; commits leave it alone, an undo leaves `commits()` alone), and each
   target's settings (an edit of a target, committed or live). Ratings, edits of other photos, imports and an
   AI-mask paste finishing meanwhile let the result land. The refusal is now EngineError::Other (not BadParams)
   and says what happened: "<command label>: another library was opened / an undo or a redo happened / one of its
   photos was edited while the frames were read, so nothing was changed; try again". Being shared, this also fixes
   the out-of-scope follow-up for Convert Negative of a selection and Measure Selection as a Roll.
   Why undo/redo still refuse: writing the paste after an undo would clear the redo history the user just made.
2. Low, journal order. The app now journals a background paste when it starts (in order, as the engine does for an
   AI-mask paste that answers pending), so a replay pastes onto the same selection; when the job is stopped or
   refused it is taken out again by a new `Session::forget_call(id, params)` (removes the last matching entry).
   A second paste/sync cannot be journaled meanwhile (refused while one measures), so the match is unambiguous.

## Nits
- AI masks without the model: `paste_prepare` (crates/engine/src/segment/paste.rs) now calls
  `segmenter.require_model()` when it found copied AI selections, so the refusal (and download offer) comes before
  any scan is read; `paste_commit` keeps its own check.
- Plan built twice: an ordinary Cmd+V no longer builds a plan in the app. `PastePlan::may_measure(session, command,
  params)` resolves targets and settings only (new private `What` step that `PastePlan::new` now also uses) and
  says whether the paste brings a conversion without its measurement (`MeasurePlan::may_measure`, the check
  `MeasurePlan::new` used inline). Only a paste of an unmeasured conversion whose targets all have a measurement
  still builds the plan twice (no reads either time).
- PR text now says control-channel scripts and `mcp --connect` get `{pending: true, frames}`; docs/convert-negative.md
  says so in the `develop.paste` row.
- docs/convert-negative.md: the added sentences are wrapped and split from the next paragraph.

## Tests
New in crates/ui-egui/src/tests/negative.rs:
- a_paste_lands_after_changes_to_other_photos (each of the three commands: rate and edit a non-target meanwhile;
  the paste lands and the other photo keeps its edit)
- a_background_paste_keeps_its_place_in_the_journal (each command, finished and stopped: journal tail is
  [command, library.select]; a stopped paste is not journaled)
Changed: a_paste_that_is_stopped_or_overtaken_writes_nothing now edits a target explicitly (for sync the active
photo is the source, which is not a target and now rightly lets the paste land) and checks the new toast words;
an_edit_while_a_negative_job_reads_discards_its_result checks the new words ("photos was edited") instead of
"selection changed".
Revert run: with the r1 non-test code (2f23be375, the cherry-pick) and the r2 tests, both new tests FAIL
(paste refused with "selection changed"; journal tail [library.select, develop.paste]); the two changed tests fail
only on the message words. With the fix all pass.

## Checks run
- cargo fmt --all: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo test -p lightcraft-engine --lib filtered paste|sync|negative|undo (RUST_TEST_THREADS=2): 423 passed.
- cargo test -p lightcraft-ui-egui --lib filtered tests::negative, tests::kept_profile, bottombar::copy_paste
  (RUST_TEST_THREADS=2): 60 passed.
- cargo xtask wasm: passed (after installing the wasm32 target here; its warnings are all in untouched files).
- Revert run described above.
Not run: cargo xtask ci / ci --quick, the full engine and ui-egui suites (ui-egui runs out of memory here),
clippy for ui-egui --all-targets and for the engine with --features sam, the mcp and lightcraft-cli e2e tests, the
windowed app.

## Follow-ups
- crates/ui-egui/src/tasks.rs:150 (poll, Disconnected): if the worker of a background paste panics, its `done` never
  runs, so the call journaled at start stays in the journal although nothing was written. Rare (the read is guarded
  per frame); the fix would be a hook on the dead-task path.
- From the review, still open: read_batches (crates/engine/src/cmd/negative.rs) has no re-read when camera profiles
  change during a read, unlike Session::sources_with; scans decoded in the background are not kept in the source
  cache.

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
frame is measured. That answer also goes to control-channel scripts and `mcp --connect`, which drive the app;
`wait: true` runs the command in place. The CLI and `mcp` without a window run in place and return the result, as
does a paste that measures nothing (the app checks that cheaply, without building the paste). Another paste or
sync is refused while one measures.

Nothing is written if the paste is stopped, or if another library was opened, an undo or a redo was made, or one
of its photos was edited meanwhile, so a photo is never left converted without its measurement; the toast says
which happened. Rating or editing other photos does not stop it. This check is shared with Convert Negative of a
selection and Measure Selection as a Roll: it used to compare the commit count, so any unrelated edit threw their
result away, while an undo (which leaves the count as it was) let it through. It now counts undos and redos on
their own.

The command journal lists a background paste where it was asked for, so a replay pastes onto the same photos, and
drops it when it writes nothing. A paste of AI masks without the model is refused before any scan is read.

Tests: new headless tests cover the background paste, sync and paste from previous (one undo step; stop, a target
edit and an undo meanwhile; edits of other photos meanwhile; the journal order; a second paste; `wait: true`); they
fail on main. Ran fmt, clippy -D warnings on the engine (all targets) and the ui-egui library, the engine
paste/sync/negative/undo tests, the ui-egui negative and paste tests, and the wasm check. Not run: the full ci, the
CLI and MCP end-to-end tests.

## Diff against 9dcb5c6ef (as cherry-picked onto main, 2f23be375..c711098a2)
```diff
diff --git a/crates/engine/src/cmd/negative.rs b/crates/engine/src/cmd/negative.rs
index df40241a6..1182002ac 100644
--- a/crates/engine/src/cmd/negative.rs
+++ b/crates/engine/src/cmd/negative.rs
@@ -450,12 +450,7 @@ pub(crate) struct Measured {
 
 impl MeasurePlan {
     pub(crate) fn new(s: &mut Session, items: &[(crate::PhotoId, DevelopSettings)], partial: &Value) -> MeasurePlan {
-        // only a paste that brings the conversion (a key of `negative` that is not part of the measurement) without a
-        // measurement of its own measures; one of other settings leaves an unmeasured photo as it is
-        let named = partial.get("negative").and_then(Value::as_object);
-        let converts = named.is_some_and(|n| n.keys().any(|k| !lightcraft_develop::presets::MEASUREMENT_KEYS.contains(&k.as_str())));
-        let carries = named.is_some_and(|n| n.contains_key("measured"));
-        if !converts || carries {
+        if !Self::may_measure(partial) {
             return MeasurePlan::none();
         }
         let asked: Vec<_> = items
@@ -469,6 +464,15 @@ impl MeasurePlan {
         MeasurePlan { asked, reads }
     }
 
+    /// Whether pasting `partial` can measure: only a paste that brings the conversion (a key of `negative` that is not
+    /// part of the measurement) without a measurement of its own measures; one of other settings leaves an unmeasured
+    /// photo as it is.
+    pub(crate) fn may_measure(partial: &Value) -> bool {
+        let named = partial.get("negative").and_then(Value::as_object);
+        let converts = named.is_some_and(|n| n.keys().any(|k| !lightcraft_develop::presets::MEASUREMENT_KEYS.contains(&k.as_str())));
+        converts && !named.is_some_and(|n| n.contains_key("measured"))
+    }
+
     /// A plan that reads nothing.
     pub(crate) fn none() -> MeasurePlan {
         MeasurePlan { asked: Vec::new(), reads: Vec::new() }
@@ -645,31 +649,41 @@ fn refuse_during_drag(s: &Session, ids: &[crate::PhotoId], c: &str) -> Result<()
 }
 
 /// What a batch conversion, a roll or a paste checks before it writes, as it was when the command was planned: the
-/// library, the commit count, the undo and redo depths (an undo or a redo leaves the commit count as it was) and each
-/// target's settings (a live edit changes them without a commit).
+/// library, the undos and redos made ([`Session::rewinds`]: writing after an undo would drop the redo history the user
+/// just made) and each target's settings (an edit, committed or live, changes them). Edits, ratings and imports of other
+/// photos meanwhile leave the result as valid as it was, so they let it through.
 pub(crate) struct Unchanged {
     library: u64,
-    commits: u64,
-    history: (usize, usize),
+    rewinds: u64,
     settings: Vec<(crate::PhotoId, std::sync::Arc<DevelopSettings>)>,
 }
 
 impl Unchanged {
     pub(crate) fn of(s: &Session, settings: Vec<(crate::PhotoId, std::sync::Arc<DevelopSettings>)>) -> Unchanged {
-        Unchanged { library: s.library_generation(), commits: s.commits(), history: (s.undo.len(), s.redo.len()), settings }
+        Unchanged { library: s.library_generation(), rewinds: s.rewinds(), settings }
     }
 
-    /// An error that says nothing was changed when the library, the history or a target's settings moved since the plan.
+    /// An error that says what moved and that nothing was changed, when the library, the history or a target's
+    /// settings moved since the plan of `c`.
     pub(crate) fn check(&self, s: &Session, c: &str) -> Result<()> {
-        let moved = self.settings.iter().any(|(id, before)| s.develop_of(*id).is_none_or(|now| now != *before));
-        let history = (s.undo.len(), s.redo.len());
-        if s.library_generation() != self.library || s.commits() != self.commits || history != self.history || moved {
-            return Err(bad(c, "the selection changed while its frames were read, so nothing was changed; try again"));
-        }
-        Ok(())
+        let what = if s.library_generation() != self.library {
+            "another library was opened"
+        } else if s.rewinds() != self.rewinds {
+            "an undo or a redo happened"
+        } else if self.settings.iter().any(|(id, before)| s.develop_of(*id).is_none_or(|now| now != *before)) {
+            "one of its photos was edited"
+        } else {
+            return Ok(());
+        };
+        Err(crate::EngineError::Other(format!("{}: {what} while the frames were read, so nothing was changed; try again", label_of(c))))
     }
 }
 
+/// The menu label of the command `c`, for a message (its id when it has none).
+fn label_of(c: &str) -> &str {
+    super::find_command(c).map_or(c, |spec| spec.label)
+}
+
 /// Reads the frames of `reads` a few at a time, `each(index, scan)` on every frame that loaded (the frames of a batch in
 /// parallel) and `sink(index, what each made, or why the frame has none)` on the calling thread in order. `progress(done,
 /// total)` follows each frame, a frame that failed to load too, from the calling thread, so the counts arrive in order
diff --git a/crates/engine/src/cmd/paste.rs b/crates/engine/src/cmd/paste.rs
index 80ec240e5..a03b40629 100644
--- a/crates/engine/src/cmd/paste.rs
+++ b/crates/engine/src/cmd/paste.rs
@@ -34,14 +34,28 @@ pub struct PasteRun {
     measured: Measured,
 }
 
-impl PastePlan {
-    /// The plan of `develop.paste`, `develop.pastePrevious` or `develop.sync` (`command`) called with `p`.
-    pub fn new(s: &mut Session, command: &str, p: &Value) -> Result<PastePlan> {
+/// What a paste or sync puts on which photos, read from the session and the call: cheap, nothing is built yet.
+struct What {
+    command: &'static str,
+    ids: Vec<PhotoId>,
+    /// The profile of the photo the settings come from, when known.
+    source: Option<String>,
+    partial: Value,
+    label: &'static str,
+    /// Copied AI selections are recomputed on each photo (a paste; a sync copies them as they are).
+    ai: bool,
+    /// The photo Paste from Previous takes the settings from.
+    from: Option<PhotoId>,
+}
+
+impl What {
+    fn of(s: &Session, command: &str, p: &Value) -> Result<What> {
         let spec = super::find_command(command).ok_or_else(|| EngineError::UnknownCommand(command.to_string()))?;
         // (as the dispatcher checks it: the app runs the plan without it)
         if !(spec.explicit_targets && super::names_photos(command, p)) {
             (spec.enabled)(s).map_err(|why| EngineError::Disabled(command.to_string(), why))?;
         }
+        let what = |ids, source, partial, label, ai, from| What { command: spec.id, ids, source, partial, label, ai, from };
         match command {
             "develop.paste" => {
                 let mut clip = s.clipboard.clone().unwrap_or_default();
@@ -51,8 +65,7 @@ impl PastePlan {
                     let full = lightcraft_develop::apply_partial(&DevelopSettings::default(), &clip, 1.0);
                     clip = lightcraft_develop::extract_groups(&full, &only);
                 }
-                let ids = s.targets(p)?;
-                Self::of(s, spec.id, ids, None, clip, "Paste Settings", true)
+                Ok(what(s.targets(p)?, None, clip, "Paste Settings", true, None))
             }
             "develop.pastePrevious" => {
                 let prev = s
@@ -63,21 +76,36 @@ impl PastePlan {
                 let prev_settings = s.develop_of(prev).unwrap_or_default();
                 let partial = lightcraft_develop::extract_groups(&prev_settings, &groups);
                 let ids: Vec<PhotoId> = s.targets(p)?.into_iter().filter(|id| *id != prev).collect();
-                let mut plan = Self::of(s, spec.id, ids, Some(&prev_settings.profile.id), partial, "Paste from Previous", true)?;
-                plan.from = Some(prev);
-                Ok(plan)
+                Ok(what(ids, Some(prev_settings.profile.id.clone()), partial, "Paste from Previous", true, Some(prev)))
             }
             "develop.sync" => {
                 let id = active(s, command)?;
                 let groups = groups_param(p, command)?.unwrap_or_else(SettingsGroup::default_copy);
                 let d = s.develop_of(id).unwrap_or_default();
                 let partial = lightcraft_develop::extract_groups(&d, &groups);
-                let ids: Vec<PhotoId> = s.selection.ids.clone().into_iter().filter(|x| *x != id).collect();
-                Self::of(s, spec.id, ids, Some(&d.profile.id), partial, "Sync Settings", false)
+                let ids: Vec<PhotoId> = s.selection.ids.iter().copied().filter(|x| *x != id).collect();
+                Ok(what(ids, Some(d.profile.id.clone()), partial, "Sync Settings", false, None))
             }
             _ => Err(bad(command, "not a paste")),
         }
     }
+}
+
+impl PastePlan {
+    /// The plan of `develop.paste`, `develop.pastePrevious` or `develop.sync` (`command`) called with `p`.
+    pub fn new(s: &mut Session, command: &str, p: &Value) -> Result<PastePlan> {
+        let What { command, ids, source, partial, label, ai, from } = What::of(s, command, p)?;
+        let mut plan = Self::of(s, command, ids, source.as_deref(), partial, label, ai)?;
+        plan.from = from;
+        Ok(plan)
+    }
+
+    /// Whether `command` called with `p` may read scans: it brings a conversion without its measurement. Cheap (no
+    /// plan is built), so a frontend can leave every other paste to the command. `false` too when the call is refused:
+    /// the command says why.
+    pub fn may_measure(s: &Session, command: &str, p: &Value) -> bool {
+        What::of(s, command, p).is_ok_and(|what| !what.ids.is_empty() && MeasurePlan::may_measure(&what.partial))
+    }
 
     /// The plan that puts `partial` on `ids`, as `command` with the undo step `label`. `source` is the profile of the
     /// photo the settings come from, when known ([`Session::carried_onto`]); `ai`: copied AI selections are recomputed
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index 0dd59ebc3..f7985f002 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -735,6 +735,8 @@ pub struct Session {
     /// Undo steps committed in this session, ever (the history drops its oldest past 1000, so
     /// its length can't tell how many steps a command just made; see [`Session::commits`]).
     commits: u64,
+    /// Undos and redos made in this session, ever (see [`Session::rewinds`]).
+    rewinds: u64,
     pub redo: Vec<UndoEntry>,
     /// Exact filesystem repairs from discarded history; catalog inverses stay discarded.
     pub(crate) pending_sidecar_repairs: Vec<rename::SidecarMove>,
@@ -1075,6 +1077,7 @@ impl Session {
             total: None,
             undo: Vec::new(),
             commits: 0,
+            rewinds: 0,
             redo: Vec::new(),
             pending_sidecar_repairs: Vec::new(),
             pending_trash_restores: Arc::default(),
@@ -1325,6 +1328,15 @@ impl Session {
         }
     }
 
+    /// Take back the last call [`Session::record_call`] put into the journal as `id` with `params`, for a frontend that
+    /// recorded a command when it started it (so that it keeps its place among the calls around it) and then wrote
+    /// nothing: it was stopped or refused. A call that is not there any more is left alone.
+    pub fn forget_call(&mut self, id: &str, params: &Value) {
+        if let Some(at) = self.journal.iter().rposition(|(c, p)| c == id && p == params) {
+            self.journal.remove(at);
+        }
+    }
+
     fn run_command(&mut self, id: &str, journal: Option<&Value>, f: impl FnOnce(&mut Session) -> Result<Value>) -> Result<Value> {
         let sequence = |s: &Session| s.library.as_ref().map(|lib| lib.journal().seq());
         let before = sequence(self);
@@ -1872,6 +1884,13 @@ impl Session {
         self.commits
     }
 
+    /// How many undos and redos were made in this session so far, those that failed part-way too: what a background
+    /// job compares to learn the history moved while it ran (a commit leaves this as it was, and an undo leaves
+    /// [`Session::commits`] as it was).
+    pub fn rewinds(&self) -> u64 {
+        self.rewinds
+    }
+
     /// Fold the last `n` undo steps into one, labelled `label` (commands that commit step by step because each op
     /// depends on the state the previous one left). They stay apart when one of them moved a folder or was applied in
     /// part, or when the files they moved can't each be moved back by one move as undoing them one by one would
@@ -2190,6 +2209,7 @@ impl Session {
     pub(crate) fn undo_step_with(&mut self, fs: &dyn rename::MoveFs) -> Result<String> {
         self.refuse_while_trashing("edit.undo")?;
         let mut e = self.undo.pop().ok_or_else(|| EngineError::Other("nothing to undo".into()))?;
+        self.rewinds = self.rewinds.wrapping_add(1);
         let album_order = self.album_removal_order(&e.op);
         let redo = match self.apply_with_files(&mut e, fs) {
             Ok(r) => r,
@@ -2318,6 +2338,7 @@ impl Session {
 
     fn redo_checked_step(&mut self, fs: &dyn rename::MoveFs) -> Result<String> {
         let mut e = self.redo.pop().ok_or_else(|| EngineError::Other("nothing to redo".into()))?;
+        self.rewinds = self.rewinds.wrapping_add(1);
         match e.label.as_str() {
             cmd::missing::RELINK_LABEL => e.op = cmd::missing::redo_relink(&self.catalog, e.op),
             cmd::missing::FIND_LABEL => cmd::missing::redo_find(&self.catalog, &mut e.op),
diff --git a/crates/engine/src/segment/paste.rs b/crates/engine/src/segment/paste.rs
index 67726d826..9a34584e5 100644
--- a/crates/engine/src/segment/paste.rs
+++ b/crates/engine/src/segment/paste.rs
@@ -60,6 +60,10 @@ impl Session {
         if copied_ai > 0 {
             self.check_paste_queue(ids, copied_ai)?;
         }
+        // (refused before any scan is read for a conversion the paste brings: the commit checks again)
+        if copied_ai > 0 {
+            self.segmenter.require_model()?;
+        }
         Ok(copied_ai)
     }
 
diff --git a/crates/ui-egui/src/negative_task.rs b/crates/ui-egui/src/negative_task.rs
index 4ab39c0be..e1a682dc5 100644
--- a/crates/ui-egui/src/negative_task.rs
+++ b/crates/ui-egui/src/negative_task.rs
@@ -92,12 +92,14 @@ fn start(app: &mut LightcraftApp, id: &'static str, p: &Value, roll: bool) -> Op
 /// A paste or sync from the app that measures scans: they are read in the background → `{pending: true, frames}`.
 /// `None` hands the command to the engine, which answers it in place: with `wait: true`, when it measures nothing, or
 /// when it is refused (the engine says why, with the kind of error). A second paste or sync while one measures is
-/// refused: it would change what the first one is about to write.
+/// refused: it would change what the first one is about to write. The call is journaled when it starts, in its place
+/// among the calls around it (they may change the selection it pastes onto), and taken out again when it writes nothing.
 fn paste(app: &mut LightcraftApp, id: &'static str, p: &Value) -> Option<Result<Value, String>> {
     if app.tasks.is_running(PASTE_LABEL) {
         return Some(Err(crate::i18n::tr("A paste is still measuring its frames: wait for it, or stop it in the activity list").to_string()));
     }
-    if p.get("wait").and_then(Value::as_bool) == Some(true) {
+    // (most pastes bring no conversion to measure: they go to the engine without a plan built here first)
+    if p.get("wait").and_then(Value::as_bool) == Some(true) || !PastePlan::may_measure(&app.session, id, p) {
         return None;
     }
     let plan = PastePlan::new(&mut app.session, id, p).ok()?;
@@ -110,14 +112,21 @@ fn paste(app: &mut LightcraftApp, id: &'static str, p: &Value) -> Option<Result<
     let work = move |task: lightcraft_engine::activity::TaskHandle| plan.run(&flag, &|done, total| task.progress(done, total));
     let done = move |app: &mut LightcraftApp, ctx: &egui::Context, run: Option<lightcraft_engine::cmd::paste::PasteRun>| match run {
         Some(run) if !is_set(&stopped) => {
-            if finish(app, ctx, id, &params, |s| run.apply(s)) {
-                // (the call the engine would have recorded, had it run in place)
-                app.session.record_call(id, params);
+            if !finish(app, ctx, id, &params, |s| run.apply(s)) {
+                app.session.forget_call(id, &params);
             }
         }
-        _ => app.toast(ctx, crate::i18n::tr("Measuring the pasted negatives stopped, nothing was changed")),
+        _ => {
+            app.session.forget_call(id, &params);
+            app.toast(ctx, crate::i18n::tr("Measuring the pasted negatives stopped, nothing was changed"));
+        }
     };
-    Some(crate::tasks::spawn_tracked(app, PASTE_LABEL, PASTE_KIND, cancel, work, done).map(|()| json!({"pending": true, "frames": frames})))
+    let started = crate::tasks::spawn_tracked(app, PASTE_LABEL, PASTE_KIND, cancel, work, done);
+    if started.is_ok() {
+        // (the call the engine would have recorded, had it run in place)
+        app.session.record_call(id, p.clone());
+    }
+    Some(started.map(|()| json!({"pending": true, "frames": frames})))
 }
 
 /// Whether the row's ✕ (or `activity.cancel`) was used: a job stopped after its last frame writes nothing either.
diff --git a/crates/ui-egui/src/tests/negative.rs b/crates/ui-egui/src/tests/negative.rs
index cb353c0a7..c01e4924a 100644
--- a/crates/ui-egui/src/tests/negative.rs
+++ b/crates/ui-egui/src/tests/negative.rs
@@ -776,7 +776,7 @@ fn a_second_negative_job_is_refused_while_one_runs() {
     finish_job(&mut app, CONVERT_LABEL);
 }
 
-/// A frame edited while the job reads: nothing is written, and the toast says the selection changed.
+/// A frame edited while the job reads: nothing is written, and the toast says a frame was edited.
 #[test]
 fn an_edit_while_a_negative_job_reads_discards_its_result() {
     use crate::negative_task::{CONVERT_LABEL, ROLL_LABEL};
@@ -790,7 +790,7 @@ fn an_edit_while_a_negative_job_reads_discards_its_result() {
         assert_eq!(app.session.commits(), commits, "{command}: nothing is written");
         assert!(ids.iter().all(|id| !app_negative_of(&app, *id).enabled && app_negative_of(&app, *id).measured.is_none()), "{command}");
         let toast = app_toast(&app);
-        assert!(toast.contains("selection changed"), "{command}: {toast}");
+        assert!(toast.contains("photos was edited"), "{command}: {toast}");
     }
 }
 
@@ -884,12 +884,13 @@ fn pasting_a_conversion_measures_in_the_background_and_commits_once() {
 fn a_paste_that_is_stopped_or_overtaken_writes_nothing() {
     use crate::negative_task::PASTE_LABEL;
     for command in PASTES {
-        for (meanwhile, toast) in [("edit", "selection changed"), ("undo", "selection changed"), ("stop", "stopped")] {
+        for (meanwhile, toast) in [("edit", "photos was edited"), ("undo", "an undo or a redo"), ("stop", "stopped")] {
             let (mut app, ids, params) = paste_ready(command);
             app.run(command, params).unwrap();
             match meanwhile {
                 "edit" => {
-                    app.run("develop.set", json!({"control": "light.exposure", "value": 1.0})).unwrap();
+                    // (a target: the active photo of a sync is its source)
+                    app.run("develop.set", json!({"control": "light.exposure", "value": 1.0, "ids": [ids[1]]})).unwrap();
                 }
                 "undo" => {
                     app.run("edit.undo", json!({})).unwrap();
@@ -908,6 +909,50 @@ fn a_paste_that_is_stopped_or_overtaken_writes_nothing() {
     }
 }
 
+/// Rating and editing photos that are not targets while the paste reads leave its result as it was: it lands, and
+/// the photos keep their own changes.
+#[test]
+fn a_paste_lands_after_changes_to_other_photos() {
+    use crate::negative_task::PASTE_LABEL;
+    for command in PASTES {
+        let (mut app, ids, params) = paste_ready(command);
+        app.run(command, params).unwrap();
+        app.run("photo.rate", json!({"ids": [ids[0]], "rating": 3})).unwrap();
+        app.run("develop.set", json!({"control": "light.exposure", "value": 0.5, "ids": [ids[0]]})).unwrap();
+        let commits = app.session.commits();
+        finish_job(&mut app, PASTE_LABEL);
+        assert!(commits < app.session.commits(), "{command}: the paste is written: {}", app_toast(&app));
+        assert!(ids[1..].iter().all(|id| app_negative_of(&app, *id).enabled && app_negative_of(&app, *id).measured.is_some()), "{command}");
+        let other = app.session.develop_of(lightcraft_catalog::PhotoId(ids[0])).map(|d| d.light.exposure).unwrap_or_default();
+        assert!(other > 0.0, "{command}: the other photo keeps its edit");
+    }
+}
+
+/// The journal lists the paste where it was asked for, before what came while it read (a replay then pastes onto the
+/// same photos); a paste that wrote nothing is not listed.
+#[test]
+fn a_background_paste_keeps_its_place_in_the_journal() {
+    use crate::negative_task::PASTE_LABEL;
+    for command in PASTES {
+        for stop in [false, true] {
+            let (mut app, ids, params) = paste_ready(command);
+            app.run(command, params).unwrap();
+            app.run("library.select", json!({"ids": [ids[0]], "active": ids[0]})).unwrap();
+            if stop {
+                let row = app.session.activity.list().into_iter().find(|t| t.label == PASTE_LABEL).expect("its row");
+                app.session.activity.cancel(row.id).unwrap();
+            }
+            finish_job(&mut app, PASTE_LABEL);
+            let tail: Vec<&str> = app.session.journal.iter().rev().take(2).rev().map(|(c, _)| c.as_str()).collect();
+            if stop {
+                assert!(app.session.journal.iter().all(|(c, _)| c != command), "{command}: {tail:?}");
+            } else {
+                assert_eq!(tail, [command, "library.select"], "{command}");
+            }
+        }
+    }
+}
+
 /// Another paste or sync while one reads is refused; `wait: true` runs the command in place, and so does a paste that
 /// measures nothing.
 #[test]
diff --git a/docs/background-tasks.md b/docs/background-tasks.md
index 9d5a0073d..348025356 100644
--- a/docs/background-tasks.md
+++ b/docs/background-tasks.md
@@ -102,8 +102,8 @@ and contact sheets are refused while an export runs or waits.
 | Reading focus points | `crates/engine/src/focus_scan.rs` | a worker paced by the UI's per-frame pump (`focus.pump {pace}`); `Cancel::Flag`; commits in batches without undo steps |
 | Pasted AI masks | `crates/engine/src/segment/paste.rs` | one session-held guard per click (`kind: "segment"`), FIFO waiting rows, selection-count progress and independent cancellation; commit each paste atomically only after every result succeeds and destination settings remain unchanged |
 | Auto Settings | `crates/ui-egui/src/auto_settings.rs`, `crates/engine/src/cmd/develop.rs` | a command split into prepare / run / apply: the app reads each target's thumbnail source and runs `auto_tone` on a worker (`tasks::spawn_tracked`: progress per photo, `Cancel::Flag`; a cancel applies nothing); the result is refused when the library, the commit count or a target's settings changed meanwhile (an undo or a live edit changes settings without a commit), else committed as one "Auto" `Op::Batch` through `Session::execute_fn` (undo step, save, XMP auto-write); a photo that can't be read is left out and counted in the toast; CLI, MCP and scripts run the engine's inline command |
-| Paste, Paste from Previous and Sync that measure a pasted conversion | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/paste.rs` | split as below (`PastePlan`, `PasteRun`; kind `pasteNegatives`) when the paste brings a conversion without its measurement onto photos that have none; a paste that measures nothing runs in place. A second paste or sync is refused while one measures |
-| Convert Negative of several photos, Measure Selection as a Roll | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/negative.rs` | a command split into plan / run / apply (`ConvertPlan`, `RollPlan`): the app snapshots each frame's read and settings, reads and measures the scans on a worker (`tasks::spawn_tracked`: kinds `convertNegatives` and `measureRoll`, progress per frame, `Cancel::Flag` checked between frames; a stop writes nothing); `apply` refuses when the library, the commit count or a frame's settings changed meanwhile, else commits one undo step through `Session::execute_fn`; `wait: true` and the CLI and scripts without a window run the command in place (an MCP call to an open window gets the pending answer: it adds no `wait`) |
+| Paste, Paste from Previous and Sync that measure a pasted conversion | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/paste.rs` | split as below (`PastePlan`, `PasteRun`; kind `pasteNegatives`) when the paste brings a conversion without its measurement onto photos that have none; a paste that measures nothing runs in place. The call is journaled when it starts, and taken out when it writes nothing. A second paste or sync is refused while one measures |
+| Convert Negative of several photos, Measure Selection as a Roll | `crates/ui-egui/src/negative_task.rs`, `crates/engine/src/cmd/negative.rs` | a command split into plan / run / apply (`ConvertPlan`, `RollPlan`): the app snapshots each frame's read and settings, reads and measures the scans on a worker (`tasks::spawn_tracked`: kinds `convertNegatives` and `measureRoll`, progress per frame, `Cancel::Flag` checked between frames; a stop writes nothing); `apply` refuses when the library changed, an undo or a redo was made (`Session::rewinds`) or a frame's settings changed meanwhile (edits of other photos let it through), else commits one undo step through `Session::execute_fn`; `wait: true` and the CLI and scripts without a window run the command in place (an MCP call to an open window gets the pending answer: it adds no `wait`) |
 
 ## Testing
 
diff --git a/docs/convert-negative.md b/docs/convert-negative.md
index ec2b59459..51ba357bb 100644
--- a/docs/convert-negative.md
+++ b/docs/convert-negative.md
@@ -94,8 +94,11 @@ With only **Convert Negative** ticked, each target keeps its own measurement, an
 measured on its own scan (one that can't be measured converts from the preset's levels, and the paste says so in
 `notMeasured`). In the app those scans are read in the background, as for the conversion of several photos below:
 an activity row (**Measuring pasted negatives**, kind `pasteNegatives`) counts them and stops with its ✕, and the paste
-is written as one undo step when the last scan is measured. Stopping writes nothing, and so does an edit, an undo or
-another library meanwhile (a toast says so: paste again). Another paste or sync is refused until it is done. With both ticked the targets convert with the source's measurement, as a lab scans a roll. A
+is written as one undo step when the last scan is measured. Stopping writes nothing, and so does an edit of one of the
+targets, an undo, a redo or another library meanwhile (a toast says which: paste again); rating or editing other photos
+does not. Another paste or sync is refused until it is done.
+
+With both ticked the targets convert with the source's measurement, as a lab scans a roll. A
 saved selection, preset or command that names the old group, `negative`, means both. A copy states the whole
 conversion: copied from a photo that isn't a negative, it switches the conversion off; copied without picks, it
 clears the photo's own.
@@ -214,7 +217,7 @@ are their makers' trademarks and only say which stock a recipe takes after.
 | `develop.negativePick` | `{x, y, target?}`: the film base (`target: "base"`, the default) or the gray point (`"gray"`) from the scan at a normalized point (outside 0 … 1: the nearest edge). Switches the conversion on and to Advanced, and measures it first if it has no measurement. If the scan has no tonal range to measure, the pick is kept with no measurement and `notMeasured` holds the reason on the first failed attempt only (see the paragraph below the `develop.negative` parameter table). A photo that can't be read, or a crop with no scan pixels, is still an error. |
 | `crop.toFilmFrame` | Crop to Frame: `{margin?, method?, format?}`. `margin` is 0 … 10 % of the shorter side (default 1). `method` is `auto` (default: the holder method, then the picture method when the holder method finds no film structure), `holder` (the film's geometry only, declines when unsure) or `picture` (the picture's content only). `format` is `auto` (default), `35mm`, `half`, `pano`, `6x4.5`, `6x6`, `6x7`, `6x8` or `6x9` and applies to the holder detector. Finds the exposed frame of the scan and sets the crop and its angle; measures again when the conversion is on, in the same step. It changes the active photo only, also with Auto Sync on (the frame belongs to one scan). Returns `rect` (normalized in the straightened frame), `angle` (degrees), `measured`, `method` (`holder` or `picture`: the detector that found the frame), and `format` and `confidence` (0 … 1) when the holder detector found it (the keys are left out otherwise). A picked film base that finds no frame is dropped for the base the scan shows, and `note` says so. A crop that can't be measured keeps the frame found and drops the old measurement (the preset's levels apply), with `notMeasured` giving the reason. The panel shows both in its toast. No clear frame: an error that names the method tried, nothing changes. An unknown `method` or `format` is an error. |
 | `develop.negativeRoll` | `{photos?, ids?, id?, balance?}`: Measure Selection as a Roll. Measures the frames `photos` names (or `ids`, or one `id`; default: the selection) together and stores that one measurement, with the balance choice (`neutral` or `scene`; default the active photo's when it is one of the frames, else the first frame's), on every frame that has pixels to contribute, in one undo step (an error while a slider drag is in progress on one of them: end or cancel the drag first). Returns `{measured: [ids], skipped: [{id, reason}], measurement, balance}` (the app reads the frames in the background and answers `{pending: true}` unless `wait: true`). It fails when no frame can contribute or the pooled samples have no tonal range. It is a command of its own, not a mode of `develop.negative`, because it changes no setting but the measurement and its balance. |
-| `develop.copy`, `develop.paste`, `develop.sync` | `groups` may name `convertNegative` and `negativeMeasurement` (see above). A paste or sync that brings the conversion without the measurement to a photo with none measures that photo, and returns `notMeasured: [{id, reason}]` for the ones it could not. The app reads those scans in the background and answers `{pending: true, frames}` unless `wait: true`; the CLI and scripts that run without a window answer with the result. |
+| `develop.copy`, `develop.paste`, `develop.sync` | `groups` may name `convertNegative` and `negativeMeasurement` (see above). A paste or sync that brings the conversion without the measurement to a photo with none measures that photo, and returns `notMeasured: [{id, reason}]` for the ones it could not. The app reads those scans in the background and answers `{pending: true, frames}` unless `wait: true`, also to control-channel scripts and `mcp --connect`; the CLI and `mcp` without a window answer with the result. |
 | `develop.set` | The sliders above, by id. |
 
 `develop.negative` parameters (each optional; an unknown name or a wrong type is an error, and then
```

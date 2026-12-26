# Report: issue 5729 (Export with Previous answers automation)

Branch: claude/5729-fix
Head: 2a686cc5856526c7cca7c584ef12e2c1ad6f0a31
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## State on main before the change
Already done on main (as the issue comments say): a second call during the folder check is refused ("already being checked"), and "no photo selected" is answered before the check starts. Still missing: in the desktop app (not the headless host), a control or MCP --connect caller got `{"background": true}` at once (crates/ui-egui/src/menus/run.rs:2625 on main), errors found by or after the check reached only a toast (run.rs:2604-2622), and the export's own result was thrown away. No open PR covers it (searched PRs for 5729 and "Export with Previous").

## Root cause
`export_previous` checks a saved folder on a worker task, and the control server answers every command the moment `app.run` returns. The server already has a way to hand a request's reply to work that ends later (`Tasks::reply_later`, used by undo and redo), but it was only offered to `edit.undo`/`edit.redo`, and the folder-check task never took it. Looked once more for a deeper cause: the reply plumbing itself is fine (the DNG redo and trash history use it the same way); the gap is only that this command did not use it.

## What changed
- control.rs `execute`: `app.exportPrevious` also gets `reply_later`; if the command took it, the request is answered later (`Outcome::Later`), else at once as before (headless host, no saved folder, errors before the check, "already being checked").
- menus/run.rs `export_previous`: takes the reply before spawning the check. The done closure builds one result (changed settings/library, the check error, or what `finish_export_previous` returned: files, `{dialog: "export"}`, or a background export's own `{background, total}`) and sends it to the caller. Errors are toasted as before, whoever asked, so the window looks the same. A caller that stopped waiting is ignored.
- tasks.rs: doc comment of `reply_later` names the new user.
- docs/control-protocol.md: new `app.exportPrevious` row (reply contents, 60 s reply limit, refusal during a check).
- docs/whats-new.md: one Unreleased entry.

## Tests
New: `headless::tests::export_previous_answers_a_control_caller_when_the_folder_check_ends` drives `control::handle` in a non-headless app with an existing folder (answer lists the written file, same path the writer saw), settings changed during the check (error answered and the same text toasted, nothing written), the folder replaced by a file (error answered and toasted, nothing written), and a missing folder (answered `{dialog: "export"}`, dialog open).
Reverted run.rs and control.rs to main and ran it: it fails at the first `Outcome::Later` assertion (main answers at once). Passes with the change.

## Checks
Ran (RUST_TEST_THREADS=2):
- cargo fmt -p lightcraft-ui-egui --check: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: only the 20 known drop_non_drop errors in ui-egui test files (none in changed files).
- cargo test -p lightcraft-ui-egui --lib with filters `export_previous` (3 passed) and `export dng_redo control::` (140 passed, 1 ignored, 0 failed).
- cargo xtask wasm: passes; its warnings are pre-existing and in untouched code.
Not run: the full ui-egui suite (runs out of memory here), `cargo xtask ci --quick`, other crates' tests (no other crate changed), a live app run with the control server.

## Limits and follow-ups
- When the last export came from the Export dialog it was a background export (the dialog sends `background: true`, crates/ui-egui/src/dialogs/confirm.rs:363), so Export with Previous answers `{background: true, total}` after the check, exactly what `app.export` answers for a background export; the files then come in `ui.inspect` → `export.last`. Waiting for the whole batch would hit the 60 s reply limit on large exports, so this change does not. Documented in the new protocol row.
- A check slower than 60 s gets `timeout`, though the export may still run afterwards (same as the DNG redo; documented).

## Draft PR
Title: Export with Previous answers automation with its result

Body:
In the desktop app, Export with Previous to a saved folder checks the folder in the background first. A control or MCP client was answered at once with only `{"background": true}`, and what happened after the check reached only the window as a toast: the files written, the Export dialog opened because the folder is gone, or an error such as a path that is not a folder or export settings that changed during the check.

The control server now hands the request's reply to the command, as it already does for Undo and Redo, and the folder check answers it when it and the export after it are done: with what `app.export` returns, `{dialog: "export"}`, or the error. Errors are still shown in the window as before. Calls answered at once before (the headless host, no saved folder, no photo selected, a second call during the check) are unchanged.

When the previous settings came from the Export dialog the export itself runs in the background, so the answer is `{background: true, total}` as for `app.export`, and the files are in `export.last`.

Tests: a new test drives the control handler through a written export, settings changed during the check, a folder that became a file, and a missing folder. It fails on main at the first answer.

Docs: `app.exportPrevious` row in docs/control-protocol.md and a What's New entry.

Fixes #5729

## Exact diff
```diff
diff --git a/crates/ui-egui/src/control.rs b/crates/ui-egui/src/control.rs
index a38296123..630ff51e1 100644
--- a/crates/ui-egui/src/control.rs
+++ b/crates/ui-egui/src/control.rs
@@ -590,14 +590,15 @@ fn execute(app: &mut LightcraftApp, ctx: &egui::Context, req: &ControlRequest) -
     }
     // a Redo of Convert to DNG that must read the DNG again first is answered when the redo is done or refused,
     // not with `pending` before the catalog has changed (the task that checks the DNG takes the reply). So is an Undo
-    // or Redo of Move Files to Trash, once its files have moved
-    let history = matches!(id, "edit.undo" | "edit.redo");
-    if history {
+    // or Redo of Move Files to Trash, once its files have moved. Export with Previous to a saved folder is answered
+    // when the folder has been checked, with what the export then gave or the error
+    let later = matches!(id, "edit.undo" | "edit.redo" | "app.exportPrevious");
+    if later {
         app.tasks.reply_later = Some(req.reply.clone());
     }
     let r = app.run(id, params);
     ctx.request_repaint();
-    if app.tasks.reply_later.take().is_none() && history && r.is_ok() {
+    if app.tasks.reply_later.take().is_none() && later && r.is_ok() {
         return Outcome::Later;
     }
     wrap(r)
diff --git a/crates/ui-egui/src/headless/tests.rs b/crates/ui-egui/src/headless/tests.rs
index 104499691..861320b8b 100644
--- a/crates/ui-egui/src/headless/tests.rs
+++ b/crates/ui-egui/src/headless/tests.rs
@@ -2368,6 +2368,81 @@ fn a_renamed_export_folder_prompts_for_a_replacement() {
     assert!(matches!(&app.ui.dialog, Some(Dialog::Export { dir, photos: None, .. }) if std::path::Path::new(dir) == replacement));
 }
 
+/// A control caller of Export with Previous to a saved folder is answered once the folder has been checked: with the
+/// files written, the Export dialog it opened, or the error, which the window still shows (issue #5729).
+#[cfg(not(target_arch = "wasm32"))]
+#[test]
+fn export_previous_answers_a_control_caller_when_the_folder_check_ends() {
+    use crate::control::{ControlRequest, Outcome};
+    use std::sync::{Arc, Mutex};
+
+    let base = tempfile::tempdir().unwrap();
+    let previous = base.path().join("exports");
+    std::fs::create_dir(&previous).unwrap();
+    let written = Arc::new(Mutex::new(Vec::<String>::new()));
+    let writer = written.clone();
+    let services = crate::Services {
+        write: Some(Box::new(move |path, _| {
+            writer.lock().unwrap().push(path.to_owned());
+            Ok(())
+        })),
+        ..Default::default()
+    };
+    let mut app = LightcraftApp::new(lightcraft_engine::Session::with_demo(), services);
+    let last = json!({"dir": previous.to_str().unwrap(), "format": "png", "width": 32});
+    app.session.last_export = Some(last.clone());
+    let first = app.session.visible_cloned()[0];
+    app.run("library.select", json!({"ids": [first.0]})).unwrap();
+    let ctx = egui::Context::default();
+    let t = Duration::from_secs(10);
+    let ask = |app: &mut LightcraftApp| {
+        let (request, reply) = ControlRequest::new("engine.execute", json!({"command": "app.exportPrevious"}));
+        let outcome = crate::control::handle(app, &ctx, &request);
+        assert!(matches!(outcome, Outcome::Later), "answered when the check ends, not with a background marker");
+        reply
+    };
+
+    // the folder is there: the answer names the files written
+    let reply = ask(&mut app);
+    assert!(crate::tasks::wait(&mut app, &ctx, t));
+    let answer = reply.try_recv().unwrap();
+    assert_eq!(answer["ok"], true, "{answer}");
+    let files = answer["result"]["files"].as_array().cloned().unwrap_or_default();
+    assert_eq!(files.len(), 1, "{answer}");
+    assert!(written.lock().unwrap().iter().any(|w| Some(w.as_str()) == files[0]["path"].as_str()), "{answer}");
+
+    // the settings change during the check: the caller gets the refusal, and the window still says it
+    written.lock().unwrap().clear();
+    app.ui.toast = None;
+    let reply = ask(&mut app);
+    app.session.last_export = Some(json!({"dir": previous.to_str().unwrap(), "format": "jpeg"}));
+    assert!(crate::tasks::wait(&mut app, &ctx, t));
+    let answer = reply.try_recv().unwrap();
+    assert_eq!(answer["ok"], false, "{answer}");
+    let toast = app.ui.toast.take().map(|t| t.0).unwrap_or_default();
+    assert!(!toast.is_empty() && answer["error"].as_str() == Some(toast.as_str()), "{answer} / {toast}");
+    assert!(written.lock().unwrap().is_empty());
+
+    // the saved folder is now a file: the caller gets the error, and the window still says it
+    std::fs::remove_dir(&previous).unwrap();
+    std::fs::write(&previous, b"not a folder").unwrap();
+    app.session.last_export = Some(last.clone());
+    let reply = ask(&mut app);
+    assert!(crate::tasks::wait(&mut app, &ctx, t));
+    let answer = reply.try_recv().unwrap();
+    assert_eq!(answer["ok"], false, "{answer}");
+    assert!(app.ui.toast.take().is_some_and(|t| answer["error"].as_str() == Some(t.0.as_str())), "{answer}");
+    assert!(written.lock().unwrap().is_empty());
+
+    // the folder is gone: the caller is told the Export dialog opened to choose another
+    std::fs::remove_file(&previous).unwrap();
+    let reply = ask(&mut app);
+    assert!(crate::tasks::wait(&mut app, &ctx, t));
+    let answer = reply.try_recv().unwrap();
+    assert_eq!(answer["result"]["dialog"], "export", "{answer}");
+    assert!(app.ui.dialog.is_some());
+}
+
 /// The Export dialog hands its batch to a worker thread: the UI keeps drawing frames, shows
 /// progress, and reports the result when the files are written.
 #[test]
diff --git a/crates/ui-egui/src/menus/run.rs b/crates/ui-egui/src/menus/run.rs
index 113a16306..ea5d692dd 100644
--- a/crates/ui-egui/src/menus/run.rs
+++ b/crates/ui-egui/src/menus/run.rs
@@ -2603,23 +2603,30 @@ fn export_previous(app: &mut LightcraftApp, ctx: &egui::Context, previous: Value
     if app.tasks.is_running(TASK) {
         return Err(crate::i18n::tr("The previous export folder is already being checked. Try again when the check finishes.").to_string());
     }
+    // a control request waiting for this command is answered when the check and the export after it are done,
+    // with what the export gave (its files, the Export dialog it opened, or its own background export) or the error
+    let reply = app.tasks.reply_later.take();
     crate::tasks::spawn(
         app,
         TASK,
         Some("export"),
         move || check_export_folder(&dir),
         move |app, ctx, checked| {
-            if app.session.library_generation() != library || app.session.last_export.as_ref() != Some(&previous) {
-                app.toast_error(
-                    ctx,
-                    crate::i18n::tr(
-                        "The export settings or library changed while the previous export folder was being checked. Nothing was exported.",
-                    ),
-                );
-                return;
-            }
-            if let Err(err) = checked.and_then(|missing| finish_export_previous(app, ctx, &previous, params, missing, Some((library, photos)))) {
-                app.toast_error(ctx, err);
+            let r = if app.session.library_generation() != library || app.session.last_export.as_ref() != Some(&previous) {
+                Err(crate::i18n::tr(
+                    "The export settings or library changed while the previous export folder was being checked. Nothing was exported.",
+                )
+                .to_string())
+            } else {
+                checked.and_then(|missing| finish_export_previous(app, ctx, &previous, params, missing, Some((library, photos))))
+            };
+            // the window says it as before, whoever asked
+            if let Err(err) = &r {
+                app.toast_error(ctx, err.clone());
+            }
+            // (a caller that stopped waiting is not told)
+            if let Some(reply) = reply {
+                let _ = reply.send(r.map_or_else(crate::control::failure, crate::control::success));
             }
         },
     )?;
diff --git a/crates/ui-egui/src/tasks.rs b/crates/ui-egui/src/tasks.rs
index 54bb3fa7c..5e8e5f59a 100644
--- a/crates/ui-egui/src/tasks.rs
+++ b/crates/ui-egui/src/tasks.rs
@@ -34,7 +34,8 @@ pub struct Tasks {
     /// The Smart Preview status queries in flight, as (library generation, photo id).
     pub(crate) smart_status: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<(u64, lightcraft_catalog::PhotoId)>>>,
     /// The control request whose command is being run, for a command that finishes in a task (a Redo of Convert to
-    /// DNG that reads the DNG again first): the task takes it and answers it when it ends.
+    /// DNG that reads the DNG again first, Export with Previous checking its folder): the task takes it and answers
+    /// it when it ends.
     pub(crate) reply_later: Option<std::sync::mpsc::Sender<serde_json::Value>>,
 }
 
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index da03195f2..bcdc72e13 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -143,6 +143,7 @@ filmstrip is visible.
 | `ui.zoomFactor` | `{factor}` | Set the interface scale (0.5–3; egui's zoom keys are off, Cmd+= / Cmd+- zoom the photo) |
 | `ui.screenshot` | `{path?, headless?}` | `{path, width, height}` once the frame (with finished renders) is captured. A `path` that did not exist when the request was admitted is written with create-new semantics and is never replaced if a file (including a newly imported original) appears there while the capture is queued; an existing ordinary file may be refreshed. `headless: true` draws the UI on the CPU (no compositor needed); a windowed capture that gets no frame within 2 s falls back to headless automatically. While the loupe still waits for a render, `ui.widgets {filter: "loupe:rendering"}` lists its "Rendering…" pill; `loupe:renderFailed` is the pill saying a render failed behind a stand-in; Compare and Reference panes have their own (`compare:rendering:<pane>`, `compare:renderFailed:<pane>`) |
 | `engine.execute {command: "app.export", params}` | export params (see `docs/mcp.md`), plus `preset`, `dir` / `path`, `ids`, `background`; `destinationMode: "sameAsOriginal"` writes each photo into its original's folder (+ `subfolder`) instead of `dir` | Writes the files and returns `{files}` (one `{path, width, height, bytes, sidecars}` per file, plus `gpuFallback` — why that render fell back from the GPU to the CPU — when it did; see `docs/gpu-pipeline.md` — and `locationRemoved` — why the location was taken out of that file when the saved locations may be missing entries, so which are private isn't known; see `docs/map.md`), `quality` — the JPEG quality a `limitKb` size limit settled on — on each JPEG written with one, `transparencyWarning` on an SDR PNG, TIFF or WebP written from a Smart Preview when the original could carry transparency, and `warning` when the subfolder's `{album}` comes out empty (no album is shown, or the album's name has nothing usable in a folder name; not for one photo to an exact `path`), saying where the files go instead. A batch continues after a photo that fails while it is exported (a missing original, for one) and lists it as `{photo, file, error}` in `files`, and a batch where every photo fails is an error; a photo that can't be prepared (a generated demo photo exported as Original, an export too large for the computer's memory) makes the whole request an error before anything is written; a failed single-photo export is an error. With `background: true` (what the Export dialog and menus use) it returns `{background: true, total}` (plus that `warning`) at once and the batch runs on a worker thread — poll `ui.inspect` → `export`, whose `last` repeats the `warning` and whose finish toast shows it. There a photo that fails while it is exported (even the only one, or every one) does not make the request fail: `export.last.files` lists each as `{photo, file, error}`. Asked for while another export runs or waits, it waits its turn (a "Waiting to export" row; ✕ drops it) and returns `{background: true, total, queued}` (plus that `warning`), `queued` being the exports now waiting, this one included (`ui.inspect` → `export.queued`); at most 100 wait, and one more is refused. One that can't start when its turn comes says why in `export.last` (`error`) |
+| `engine.execute {command: "app.exportPrevious"}` | — | Exports the selection with the last export's settings (as `app.export`, so `background: true` when they came from the Export dialog). When those settings name a folder, the desktop app first checks it on a worker thread and answers once the check and the export are done: with what `app.export` returns, with `{dialog: "export"}` when the folder is gone and the Export dialog opened to choose another, or with the error (the folder is not a folder or can't be read, or the export settings or library changed during the check; the window toasts it too). A check that takes longer than the 60 s reply limit is answered `timeout` although the export may still run afterwards. Asked again while the check runs, it is refused |
 | `engine.execute {command: "activity.list"}` | — | The long-running tasks in flight (imports, exports, preview builds, downloads, the face scan…), oldest first: `{tasks: [{id, kind, label, done, total, unit, detail, cancellable, cancelling, ageMs, waiting, place, lane}]}`, then the tasks waiting in line for one of their lane (`waiting: true`, `place` 1 = next in its lane, `lane: "previews"`, `done` and `total` 0; `queue: true` on `library.buildPreviews` / `library.smartPreviews` puts a build there instead of refusing it); `total` 0 = not known yet; `unit` is `count`, `bytes` or `percent`; `label` is English (the app shows it translated). An image export waiting its turn is not in a lane: it is an ordinary row (`kind: "export"`, label "Waiting to export", `waiting: false`, `done` 0 of its photo count) that the activity stack shows with ✕ (see `docs/background-tasks.md`) |
 | `engine.execute {command: "map.tileSource"}` | `{}`, `{id: "osm"\|"opentopomap"\|"esri-streets"\|"esri-topo"\|"offline"}`, `{offline: true\|false}` or `{urlTemplate, attribution, maxZoom?, id?}` | The map's tile source (OpenStreetMap by default; custom `https://` templates with `{z}/{x}/{y}` only; the Esri styles need an ArcGIS API key (`map.setEsriKey`) and are refused without one, see `docs/map.md`), saved with the library preferences → `{id, label, urlTemplate, attribution, maxZoom, userAgent, offline, custom, saved, notice, esriKeySet}`; `saved`/`notice` name a stored source the map can't use (it shows OpenStreetMap) |
 | `engine.execute {command: "map.setEsriKey"}` | `{key}` (`""` or null removes it) | The ArcGIS Location Platform API key for the Esri map styles, kept in the config folder (`map-keys.json`), never journaled; shape-checked only (no network call) → `{esriKeySet, notice}`. The key itself is never reported, by this or any command |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..f61fdde97 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,11 @@
 
 ## Unreleased
 
+### Export with Previous tells automation how it went
+- In the desktop app, a control or MCP client that runs Export with Previous to a saved folder now gets the files
+  written, the Export dialog that opened to choose another folder, or the error, once the folder has been checked.
+  It no longer gets only a "running in the background" answer. The window shows the same messages as before.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

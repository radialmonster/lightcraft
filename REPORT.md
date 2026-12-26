# #4609 round 2: Edit In from the Flatpak, review settled

Branch claude/4609-r2, head a43fac40ba2f2a91f11fe8899fd1ec72829fbc9e, base upstream/main c652b3c1184ce43b6fe732079e085d4a545ceb46. One commit: the change of
claude/4609-flatpak (7bcf45797) on current main, with the review's points settled. It applied without conflicts;
editors.rs, files.rs, services.rs, lib.rs and masking.rs had no upstream commits since 7bcf45797's base.

## Root cause (unchanged)
In LightCraft's Flatpak, find_photocraft looked in the sandbox's own PATH, desktop entries and home, and ran
flatpak info inside it, so Edit in PhotoCraft always said PhotoCraft isn't installed. 7bcf45797 asks the host with
flatpak-spawn --host. The review found that every photo repeated the whole host lookup on the interface thread.
Deeper cause: the ui-egui services API had no way to carry what the check found to the opening, so
open_with(path, app) had to look the editor up again for each copy (and open_all_with once more after the check).

## What changed against 7bcf45797
1. One lookup per action. CheckEditorFn now returns Option<Box<dyn FoundEditor>> (new trait in
   crates/ui-egui/src/services.rs, re-exported): open(path) and open_all(paths). Edit In and Open Original
   (crates/ui-egui/src/menus/files.rs) open every file through what the check found; None keeps the old
   open_with/open_all_with path (web and test fakes). The desktop's editors::check returns Found(Launcher), which
   opens with that launcher without asking the host again. It lives only for the one command, so an editor installed
   later is found. Edit In still starts the editor once per copy and Open Original once for all, so nothing changes
   outside a Flatpak. Lookups for 50 photos: 1, was 51 (Edit In); Open Original: 1, was 2.
   Longest stall now: one photo and fifty both stall at most the one lookup's 3 s limit (HOST_LOOKUP_BUDGET, polled
   every 10 ms), plus starting one flatpak-spawn per copy, which isn't waited on. Before: up to 2 x 3 s for one photo,
   51 x 3 s for fifty.
   Off the interface thread: not with little code. The check runs before photo.editExternal renders the copies, which
   needs the session on the UI thread, and the control channel/MCP result is synchronous (copies, failed). Doing it
   on a worker means turning Edit In and Open Original into deferred commands: start the lookup on a worker, keep the
   request (params, selection, editor) in UI state, finish render and open on the frame that receives the result
   (an activity-stack task, docs/background-tasks.md), and make the command's result report "started" with the
   outcome in a toast/event. That is a ui-egui restructuring of a separate size; left as a follow-up.
2. Lookups run as flatpak-spawn --host --watch-bus, so when the deadline kills flatpak-spawn the program outside
   ends too (a find stuck on a dead mount no longer runs on, holding the output pipe). Not used for starting the
   editor, which must outlive nothing.
3. first_host_file asks find for / as well (find -L / CANDIDATES -maxdepth 0 ( -type f -o -path / ) -print); an
   answer without / is a host that couldn't be asked. A flatpak-spawn that runs but fails outright (permission
   removed by an override) is now "the computer couldn't be asked" for an absolute path too, not "wasn't found".
   / itself is never a candidate.
4. New test fixtures use neutral names (pixeltool, /opt/studio/retoucher, nosuchedit). Older tests on main keep
   theirs (not this change's).
5. whats-new: the time limit is stated as it is: one lookup per Edit In/Open Original, 3 s.

## Tests
- crates/ui-egui/src/tests/masking.rs several_photos_look_for_the_editor_once: Edit In of 3 photos, then Open
  Original of 2, with a check_editor that counts lookups and returns a recording FoundEditor (open_with and
  open_all_with also count as lookups, as the desktop's do). Asserts 1 lookup and every copy opened through the found
  editor, then 2 lookups after Open Original. With files.rs reverted to ignore what the check found (the old flow:
  open_with per copy) it fails: "every copy opens in what the check found, left: 0, right: 3" (the old flow makes
  4 lookups for 3 photos).
- apps/lightcraft/src/editors.rs a_failed_flatpak_spawn_is_not_a_missing_editor: a runner that answers every command
  with failure and no output; absolute path, bare name and PhotoCraft must all say "couldn't be asked". With the /
  check removed it fails (editors.rs:793, the absolute path reads as not found).
- in_a_flatpak_other_editors_are_found_on_the_host now also checks that a missing absolute path says "wasn't found"
  and that / is not an editor.
- --watch-bus has no test: it is an argument a reader can check, and no flatpak-spawn exists here.
Both reverts were restored byte-identical from backups before the final checks.

## Checks
Ran and passed: cargo fmt --all --check; cargo clippy -p lightcraft --all-targets -D warnings; cargo clippy
-p lightcraft-ui-egui --lib -D warnings; RUST_TEST_THREADS=2 cargo test -p lightcraft --bin lightcraft (202 passed);
RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- edit_in external files
several_photos_look_for_the_editor_once open_original (169 passed, 2 ignored, 0 failed); cargo xtask layers, assets,
roots, parity.
Not run: clippy on ui-egui test targets (known drop_non_drop failure on main), the full ui-egui suite, cargo xtask ci,
the wasm check (apps/lightcraft-web untouched; it sets check_editor: None, whose type changed but compiles the same),
Windows/macOS builds. No real Flatpak, flatpak-spawn or session helper is available here: nothing of this round
was tried in a sandbox.

## Follow-ups
- Edit In / Open Original lookup on a worker (see 1): crates/ui-egui/src/menus/files.rs edit_in_inner and the Open
  Original command; scenario: a host whose session helper is slow freezes the window up to 3 s per action.
- Host PATH comes from printenv under the session helper, which may lack a login shell's ~/.local/bin; non-UTF-8 PATH
  entries are lost (apps/lightcraft/src/editors.rs host_env). From the review, not changed.
- A Settings editor that is itself a Flatpak app id can't be named in the Flatpak; only host programs.

## Draft PR
Title: Edit In: find and start PhotoCraft and other editors from LightCraft's Flatpak

Body:
When LightCraft runs as a Flatpak, Edit in PhotoCraft always said PhotoCraft isn't installed: the lookup searched the
sandbox's own PATH, desktop entries and home folders and ran `flatpak info` inside it, where none of them exist.

Now, inside a Flatpak, LightCraft asks the computer outside it with `flatpak-spawn --host` (already permitted by
org.freedesktop.Flatpak in both manifests): PhotoCraft's Flatpak in either installation first, then the PATH, its
desktop entries and an AppImage, as natively. It starts PhotoCraft there, forwarding the edit copy into PhotoCraft's
sandbox with `--file-forwarding`. The editor set in Settings and Open Original are started outside the sandbox too,
and one that isn't there is reported. Arguments only, no shell. Files only the sandbox has (/tmp, /var/tmp, /app) are
refused with why. Nothing changes outside a Flatpak.

The editor check now hands what it found to the opening (a small FoundEditor trait in ui-egui's services), so one
Edit In or Open Original looks for the editor once, however many photos it opens; nothing is kept after the action,
so an editor installed later is found. That lookup runs on the interface thread and has a 3 s limit, for one photo or
fifty. Lookups use `--watch-bus`, so a host program cut off at the limit ends outside too. A `flatpak-spawn` that
fails outright is reported as the computer not answering, not as a missing editor.

Tests: a fake host runner covers finding and command building; a ui-egui test counts lookups for several photos
(one, where the old flow made one per photo plus the check), and a failed spawn must not read as a missing editor.
Both fail with their part reverted.

Not tried in a real Flatpak: running inside LightCraft's sandbox, a PhotoCraft Flatpak receiving a forwarded file, or
a document-portal path. If you can, please try Edit in PhotoCraft from the LightCraft Flatpak with PhotoCraft
installed as a Flatpak and as an AppImage, and say what happens.

Checks: fmt; clippy (lightcraft all targets, lightcraft-ui-egui lib); lightcraft bin tests; ui-egui lib tests filtered
to edit_in, external, files and open_original; xtask layers, assets, roots, parity. Not run: full ui-egui suite, wasm,
Windows/macOS builds.

Part of #4609

## Exact diff against 7bcf45797, apart from the rebase
packaging/*.yml, docs/parity-checklist.md and docs/user/getting-started/install.md: identical to 7bcf45797.
docs/whats-new.md, in the entry 7bcf45797 added:
-- If the computer doesn't answer within a few seconds, LightCraft says so instead of waiting.
+- Edit In and Open Original look for the editor once, however many photos they open. If the computer doesn't answer
+  within 3 seconds, LightCraft says so instead of waiting.
Code (these files had no upstream changes, so this is git diff 7bcf45797 HEAD):

```diff
diff --git a/apps/lightcraft/src/editors.rs b/apps/lightcraft/src/editors.rs
index 58dbbba02..554cdc420 100644
--- a/apps/lightcraft/src/editors.rs
+++ b/apps/lightcraft/src/editors.rs
@@ -30,14 +30,35 @@ enum Launcher {
 }
 
 /// Whether `app` can be started (Settings ▸ External Editing names it; "" = the system default):
-/// for PhotoCraft, that it is installed. The error says what to do instead.
-pub fn check(app: &str) -> Result<(), String> {
-    launcher(app).map(|_| ())
+/// for PhotoCraft, that it is installed. The error says what to do instead. What it found opens
+/// the action's files, so one Edit In or Open Original looks for the editor once, however many
+/// photos it opens (in a Flatpak each lookup asks the computer outside the sandbox); nothing is
+/// kept after the action, so an editor installed later is found.
+pub fn check(app: &str) -> Result<Option<Box<dyn lightcraft_ui_egui::FoundEditor>>, String> {
+    Ok(Some(Box::new(Found(launcher(app)?))))
+}
+
+/// An editor [`check`] found, for one action.
+struct Found(Launcher);
+
+impl lightcraft_ui_egui::FoundEditor for Found {
+    fn open(&mut self, path: &str) -> Result<(), String> {
+        open_in(&self.0, path)
+    }
+
+    fn open_all(&mut self, paths: &[String]) -> Result<(), String> {
+        open_all_in(&self.0, paths)
+    }
 }
 
 /// Open `path` in `app` (see [`check`]). Spawned, never waited for: the editor runs alongside.
 pub fn open_with(path: &str, app: &str) -> Result<(), String> {
-    let mut c = match launcher(app)? {
+    open_in(&launcher(app)?, path)
+}
+
+/// Open `path` with `launcher`.
+fn open_in(launcher: &Launcher, path: &str) -> Result<(), String> {
+    let mut c = match launcher {
         Launcher::Default if cfg!(target_os = "macos") => return run_open(&[path]),
         Launcher::Default if cfg!(target_os = "windows") => windows_default_command(path),
         Launcher::Default => {
@@ -45,7 +66,7 @@ pub fn open_with(path: &str, app: &str) -> Result<(), String> {
             c.arg(path);
             c
         }
-        Launcher::MacApp(app) => return run_open(&["-a", &app, path]),
+        Launcher::MacApp(app) => return run_open(&["-a", app, path]),
         Launcher::Program(p) => {
             let mut c = Command::new(p);
             c.arg(path);
@@ -57,7 +78,7 @@ pub fn open_with(path: &str, app: &str) -> Result<(), String> {
             c
         }
         l @ (Launcher::HostProgram(_) | Launcher::HostFlatpak) => {
-            host_command(&l, &[path.to_string()])?.ok_or("the editor couldn't be started outside the Flatpak sandbox")?
+            host_command(l, &[path.to_string()])?.ok_or("the editor couldn't be started outside the Flatpak sandbox")?
         }
     };
     crate::window_gpu::strip_relaunch_env(&mut c);
@@ -87,25 +108,29 @@ fn open_result(ok: bool, stderr: &str) -> Result<(), String> {
 /// still starting when it is started once per file. The system default opens them one by one
 /// (Explorer and `xdg-open` take one file).
 pub fn open_all_with(paths: &[String], app: &str) -> Result<(), String> {
-    let launcher = launcher(app)?;
+    open_all_in(&launcher(app)?, paths)
+}
+
+/// Open every file in `paths` with `launcher` (see [`open_all_with`]).
+fn open_all_in(launcher: &Launcher, paths: &[String]) -> Result<(), String> {
     if matches!(launcher, Launcher::HostProgram(_) | Launcher::HostFlatpak) {
-        let mut c = host_command(&launcher, paths)?.ok_or("the editor couldn't be started outside the Flatpak sandbox")?;
+        let mut c = host_command(launcher, paths)?.ok_or("the editor couldn't be started outside the Flatpak sandbox")?;
         crate::window_gpu::strip_relaunch_env(&mut c);
         return c.spawn().map(|_| ()).map_err(|e| e.to_string());
     }
     match all_command(launcher, paths) {
         Some(mut c) => c.spawn().map(|_| ()).map_err(|e| e.to_string()),
-        None => paths.iter().try_for_each(|p| open_with(p, app)),
+        None => paths.iter().try_for_each(|p| open_in(launcher, p)),
     }
 }
 
 /// The one command that opens all of `paths` in `launcher` (none for the system default).
-fn all_command(launcher: Launcher, paths: &[String]) -> Option<Command> {
+fn all_command(launcher: &Launcher, paths: &[String]) -> Option<Command> {
     let mut c = match launcher {
         Launcher::Default => return None,
         Launcher::MacApp(app) => {
             let mut c = Command::new("open");
-            c.args(["-a", &app]).args(paths);
+            c.args(["-a", app]).args(paths);
             c
         }
         Launcher::Program(p) => {
@@ -272,16 +297,22 @@ fn on_host_path(env: &std::collections::HashMap<String, String>, name: &Path) ->
 /// The first of `candidates` (absolute paths) that is a file on the host, in their order.
 /// `Some(None)` = none is; `None` = the host couldn't be asked.
 fn first_host_file(run: &mut HostRunner, candidates: &[PathBuf]) -> Option<Option<PathBuf>> {
-    let candidates: Vec<&PathBuf> = candidates.iter().filter(|p| p.starts_with("/")).collect();
+    // `/` is the answer's mark below, never an editor
+    let candidates: Vec<&PathBuf> = candidates.iter().filter(|p| p.starts_with("/") && p.file_name().is_some()).collect();
     if candidates.is_empty() {
         return Some(None);
     }
-    // `find` lists those that exist (and fails for the rest, so its status doesn't count)
-    let mut argv = vec!["find".to_string(), "-L".to_string()];
+    // `find` lists those that exist, and fails for the rest, so its status can't tell a missing
+    // editor from a `flatpak-spawn` that failed: it also lists `/`, which the host always has, so
+    // an answer without it is no answer
+    let mut argv = strings(&["find", "-L", "/"]);
     argv.extend(candidates.iter().map(|p| p.to_string_lossy().into_owned()));
-    argv.extend(strings(&["-maxdepth", "0", "-type", "f"]));
+    argv.extend(strings(&["-maxdepth", "0", "(", "-type", "f", "-o", "-path", "/", ")", "-print"]));
     let out = run(&argv)?;
     let listed: Vec<&str> = out.stdout.lines().collect();
+    if !listed.contains(&"/") {
+        return None;
+    }
     Some(candidates.into_iter().find(|p| listed.contains(&p.to_string_lossy().as_ref())).cloned())
 }
 
@@ -289,8 +320,10 @@ fn first_host_file(run: &mut HostRunner, candidates: &[PathBuf]) -> Option<Optio
 /// `org.freedesktop.Flatpak`), giving up at `deadline`.
 fn run_on_host(argv: &[String], deadline: Instant) -> Option<HostOutput> {
     let mut c = Command::new("flatpak-spawn");
-    // `/` exists on the host, whatever the sandbox's working folder is
-    c.args(["--host", "--directory=/"]).args(argv);
+    // `/` exists on the host, whatever the sandbox's working folder is. `--watch-bus`: the
+    // program outside ends when `flatpak-spawn` does, so one killed at the deadline (a `find` on
+    // a mount that doesn't answer) doesn't run on, holding its output open
+    c.args(["--host", "--watch-bus", "--directory=/"]).args(argv);
     crate::window_gpu::strip_relaunch_env(&mut c);
     run_until(c, deadline)
 }
@@ -522,17 +555,17 @@ mod tests {
     fn several_files_go_to_one_start_of_the_editor() {
         let paths = [r"D:\Pictures\a.dng".to_string(), r"D:\Pictures\b c.dng".to_string()];
         let args = |c: &Command| c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
-        let c = all_command(Launcher::Program(PathBuf::from(r"C:\DxO\DxO.PhotoLab.exe")), &paths).unwrap();
+        let c = all_command(&Launcher::Program(PathBuf::from(r"C:\DxO\DxO.PhotoLab.exe")), &paths).unwrap();
         assert_eq!(c.get_program(), r"C:\DxO\DxO.PhotoLab.exe");
         assert_eq!(args(&c), paths);
-        let c = all_command(Launcher::MacApp("DxO PhotoLab 8".into()), &paths).unwrap();
+        let c = all_command(&Launcher::MacApp("DxO PhotoLab 8".into()), &paths).unwrap();
         assert_eq!(
             (c.get_program().to_string_lossy().into_owned(), args(&c)),
             ("open".into(), vec!["-a".into(), "DxO PhotoLab 8".into(), paths[0].clone(), paths[1].clone()])
         );
-        let c = all_command(Launcher::Flatpak, &paths).unwrap();
+        let c = all_command(&Launcher::Flatpak, &paths).unwrap();
         assert_eq!(args(&c), ["run", "--file-forwarding", PHOTOCRAFT_ID, "@@", &paths[0], &paths[1], "@@"]);
-        assert!(all_command(Launcher::Default, &paths).is_none(), "the system default opens them one by one");
+        assert!(all_command(&Launcher::Default, &paths).is_none(), "the system default opens them one by one");
     }
 
     #[test]
@@ -652,7 +685,9 @@ mod tests {
                     let (operands, expr) = rest.split_at(at);
                     assert!(operands.iter().all(|o| o.starts_with('/')), "no operand may read as an option: {operands:?}");
                     let found: Vec<&str> = if expr[1] == "0" {
-                        operands.iter().copied().filter(|o| self.files.contains(o)).collect()
+                        // files, and `/` as asked
+                        let root = expr.contains(&"/");
+                        operands.iter().copied().filter(|o| self.files.contains(o) || (root && *o == "/")).collect()
                     } else {
                         assert_eq!(expr.last(), Some(&"*photocraft*.appimage"));
                         let inside = |f: &&str| operands.iter().any(|d| Path::new(f).parent() == Some(Path::new(d)));
@@ -729,19 +764,38 @@ mod tests {
     /// path; one missing there is an error, not a silent no-op.
     #[test]
     fn in_a_flatpak_other_editors_are_found_on_the_host() {
-        let mut host = FakeHost::new(&["/usr/bin/gimp", "/opt/dxo/photolab"]);
-        assert_eq!(host.launcher("gimp").unwrap(), Launcher::HostProgram("/usr/bin/gimp".into()));
-        assert_eq!(host.launcher("/opt/dxo/photolab").unwrap(), Launcher::HostProgram("/opt/dxo/photolab".into()));
-        assert!(host.launcher("/opt/missing/editor").is_err());
-        assert!(host.launcher("darkroom").is_err());
-        assert!(host.launcher("bin/gimp").is_err(), "a relative path means nothing outside the sandbox");
+        let mut host = FakeHost::new(&["/usr/bin/pixeltool", "/opt/studio/retoucher"]);
+        assert_eq!(host.launcher("pixeltool").unwrap(), Launcher::HostProgram("/usr/bin/pixeltool".into()));
+        assert_eq!(host.launcher("/opt/studio/retoucher").unwrap(), Launcher::HostProgram("/opt/studio/retoucher".into()));
+        let missing = host.launcher("/opt/missing/editor").unwrap_err();
+        assert!(missing.contains("wasn't found"), "{missing}");
+        assert!(host.launcher("nosuchedit").is_err());
+        assert!(host.launcher("bin/pixeltool").is_err(), "a relative path means nothing outside the sandbox");
         assert!(host.launcher("-rf").is_err());
+        assert!(host.launcher("/").is_err(), "the root folder is no editor");
 
         let paths = ["/home/sam/Pictures/a b.tif".to_string(), "/run/user/1000/doc/1a2b/c;d.tif".to_string()];
-        let c = host_command(&Launcher::HostProgram("/usr/bin/gimp".into()), &paths).unwrap().unwrap();
+        let c = host_command(&Launcher::HostProgram("/usr/bin/pixeltool".into()), &paths).unwrap().unwrap();
         let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
-        assert_eq!(&args[args.len() - 3..], ["/usr/bin/gimp", &paths[0], &paths[1]], "each file one argument, no shell");
-        assert!(all_command(Launcher::HostProgram("/usr/bin/gimp".into()), &paths).is_none(), "only host_command starts it");
+        assert_eq!(&args[args.len() - 3..], ["/usr/bin/pixeltool", &paths[0], &paths[1]], "each file one argument, no shell");
+        assert!(all_command(&Launcher::HostProgram("/usr/bin/pixeltool".into()), &paths).is_none(), "only host_command starts it");
+    }
+
+    /// A `flatpak-spawn` that runs but fails outright (the permission taken away by an override)
+    /// prints nothing and fails, as `find` does for a missing file: that is reported as a host
+    /// that couldn't be asked, never as an editor that isn't there, whichever way it is named.
+    #[test]
+    fn a_failed_flatpak_spawn_is_not_a_missing_editor() {
+        for app in ["/opt/studio/retoucher", "pixeltool", "PhotoCraft"] {
+            let mut calls = 0;
+            let e = host_launcher(app, &mut |_: &[String]| {
+                calls += 1;
+                Some(HostOutput { ok: false, stdout: String::new() })
+            })
+            .unwrap_err();
+            assert!(e.contains("couldn't be asked"), "{app}: {e}");
+            assert!(calls <= 2, "{app}: it stops at the first unanswered question");
+        }
     }
 
     /// A file only the sandbox has can't reach an editor outside it: refused with why.
diff --git a/crates/ui-egui/src/lib.rs b/crates/ui-egui/src/lib.rs
index 4fb1942b5..223b47bdd 100644
--- a/crates/ui-egui/src/lib.rs
+++ b/crates/ui-egui/src/lib.rs
@@ -115,8 +115,8 @@ pub use clock::{monotonic_ms, now_ms};
 #[cfg(target_os = "linux")]
 pub use services::OpenModelFolderFn;
 pub use services::{
-    CheckEditorFn, HostAction, KeepAwakeFn, OpenAllWithFn, OpenUrlFn, OpenWithFn, PickFiles, PickFolder, PngEncode, RevealFn, RevealManyFn, Revealed,
-    SaveFile, ScreenProfile, ScreenProfileWatch, Services, SharedWrite, SystemReduceMotionFn, SystemThemeFn, WriteFn,
+    CheckEditorFn, FoundEditor, HostAction, KeepAwakeFn, OpenAllWithFn, OpenUrlFn, OpenWithFn, PickFiles, PickFolder, PngEncode, RevealFn,
+    RevealManyFn, Revealed, SaveFile, ScreenProfile, ScreenProfileWatch, Services, SharedWrite, SystemReduceMotionFn, SystemThemeFn, WriteFn,
 };
 use state::{GestureFrame, InjectedPress};
 
diff --git a/crates/ui-egui/src/menus/files.rs b/crates/ui-egui/src/menus/files.rs
index 0c715d738..1849add75 100644
--- a/crates/ui-egui/src/menus/files.rs
+++ b/crates/ui-egui/src/menus/files.rs
@@ -287,9 +287,8 @@ fn edit_in_inner(app: &mut LightcraftApp, ctx: &egui::Context, p: &Value, photoc
     let (file, configured) =
         if photocraft { (settings.photocraft_file, self::photocraft(settings)) } else { (settings.external_file, settings.external_editor.clone()) };
     let editor = requested_editor(p, configured, settings)?;
-    if let Some(check) = app.services.check_editor.as_ref() {
-        check(&editor)?;
-    }
+    // looked for once: every copy opens in what this found
+    let mut found = app.services.check_editor.as_ref().map(|check| check(&editor)).transpose()?.flatten();
     let mut params = file.params();
     if let (Some(o), Some(given)) = (params.as_object_mut(), p.as_object()) {
         for (k, v) in given.iter().filter(|(k, _)| k.as_str() != "app") {
@@ -323,7 +322,11 @@ fn edit_in_inner(app: &mut LightcraftApp, ctx: &egui::Context, p: &Value, photoc
         match lightcraft_engine::open_path::openable(path, "") {
             Err(e) => failed = Some(e),
             Ok(absolute) => {
-                if let Some(Err(e)) = app.services.open_with.as_mut().map(|f| f(&absolute, &editor)) {
+                let opened = match found.as_mut() {
+                    Some(found) => Some(found.open(&absolute)),
+                    None => app.services.open_with.as_mut().map(|f| f(&absolute, &editor)),
+                };
+                if let Some(Err(e)) = opened {
                     failed = Some(e);
                 }
             }
@@ -436,14 +439,18 @@ fn open_originals(app: &mut LightcraftApp, p: &Value) -> Result<Value, String> {
         });
     }
     let editor = requested_editor(p, app.ui.settings.external_editor.clone(), &app.ui.settings)?;
-    if let Some(check) = app.services.check_editor.as_ref() {
-        check(&editor)?;
-    }
+    // looked for once: the files open in what this found
+    let found = app.services.check_editor.as_ref().map(|check| check(&editor)).transpose()?.flatten();
     // all at once where the host can: an editor that keeps one window (DxO PhotoLab) loses the
     // files that arrive while it is still starting
-    if let Some(open_all) = app.services.open_all_with.as_mut() {
-        let paths: Vec<String> = files.iter().map(|(_, path)| path.clone()).collect();
-        open_all(&paths, &editor).map_err(|e| format!("Couldn't open the editor: {e}"))?;
+    let paths: Vec<String> = files.iter().map(|(_, path)| path.clone()).collect();
+    let all = match (found, app.services.open_all_with.as_mut()) {
+        (Some(mut found), _) => Some(found.open_all(&paths)),
+        (None, Some(open_all)) => Some(open_all(&paths, &editor)),
+        (None, None) => None,
+    };
+    if let Some(all) = all {
+        all.map_err(|e| format!("Couldn't open the editor: {e}"))?;
         let opened: Vec<Value> = files.iter().map(|(id, path)| json!({"id": id.0, "path": path})).collect();
         return Ok(json!({"opened": opened, "skipped": skipped, "app": editor, "failed": null}));
     }
diff --git a/crates/ui-egui/src/services.rs b/crates/ui-egui/src/services.rs
index 5680ff26d..66767783e 100644
--- a/crates/ui-egui/src/services.rs
+++ b/crates/ui-egui/src/services.rs
@@ -75,8 +75,21 @@ pub type KeepAwakeFn = Box<dyn FnMut(Option<&str>) -> bool>;
 pub type SystemReduceMotionFn = Box<dyn FnMut() -> Option<bool>>;
 
 /// Whether an external editor can be started (its name as in [`Services::open_with`]); the
-/// error says why not and what to do (e.g. PhotoCraft isn't installed).
-pub type CheckEditorFn = Box<dyn Fn(&str) -> Result<(), String>>;
+/// error says why not and what to do (e.g. PhotoCraft isn't installed). `Some` is the editor it
+/// found, which then opens that action's files; `None` leaves them to [`Services::open_with`] and
+/// [`Services::open_all_with`].
+pub type CheckEditorFn = Box<dyn Fn(&str) -> Result<Option<Box<dyn FoundEditor>>, String>>;
+
+/// An editor [`CheckEditorFn`] found, kept for one action (Edit In, Open Original) so its files
+/// open without looking for the editor again, however many there are: a lookup can be slow (in
+/// LightCraft's Flatpak it asks the computer outside the sandbox). Not kept longer, so an editor
+/// installed later is found.
+pub trait FoundEditor {
+    /// Open one file in it (as [`Services::open_with`]).
+    fn open(&mut self, path: &str) -> Result<(), String>;
+    /// Open several files with one start of it (as [`Services::open_all_with`]).
+    fn open_all(&mut self, paths: &[String]) -> Result<(), String>;
+}
 
 /// Something the host does with the session (web: back up or restore the library in browser
 /// storage); the work may finish asynchronously.
diff --git a/crates/ui-egui/src/tests/masking.rs b/crates/ui-egui/src/tests/masking.rs
index 0ef55800d..fe923895c 100644
--- a/crates/ui-egui/src/tests/masking.rs
+++ b/crates/ui-egui/src/tests/masking.rs
@@ -1864,7 +1864,7 @@ fn edit_in_photocraft_opens_a_psd_copy() {
             if app == crate::state::PHOTOCRAFT && !i.load(std::sync::atomic::Ordering::SeqCst) {
                 Err("PhotoCraft isn't installed".into())
             } else {
-                Ok(())
+                Ok(None)
             }
         })),
         ..Default::default()
@@ -1904,6 +1904,79 @@ fn edit_in_photocraft_opens_a_psd_copy() {
     h.settle(SETTLE);
 }
 
+/// An editor the check found, recording what it opens.
+struct RecordingEditor(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
+
+impl crate::services::FoundEditor for RecordingEditor {
+    fn open(&mut self, path: &str) -> Result<(), String> {
+        self.0.lock().unwrap().push(path.to_string());
+        Ok(())
+    }
+
+    fn open_all(&mut self, paths: &[String]) -> Result<(), String> {
+        self.0.lock().unwrap().extend_from_slice(paths);
+        Ok(())
+    }
+}
+
+/// Edit In and Open Original with several photos look for the editor once (#4609: in the Flatpak
+/// each lookup asks the computer outside the sandbox, on the interface thread): what the check
+/// found opens every file. `open_with` and `open_all_with` count as lookups, as the desktop's do.
+#[test]
+fn several_photos_look_for_the_editor_once() {
+    use lightcraft_catalog::{Op, Photo, Source};
+    use std::sync::atomic::{AtomicUsize, Ordering};
+    let dir = std::env::temp_dir().join(format!("lc-ui-once-{}", std::process::id()));
+    let _ = std::fs::remove_dir_all(&dir);
+    std::fs::create_dir_all(&dir).unwrap();
+    let lookups = std::sync::Arc::new(AtomicUsize::new(0));
+    let opened: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
+    let (l1, l2, l3, o) = (lookups.clone(), lookups.clone(), lookups.clone(), opened.clone());
+    let services = Services {
+        png: None,
+        open_with: Some(Box::new(move |_: &str, _: &str| {
+            l1.fetch_add(1, Ordering::SeqCst);
+            Ok(())
+        })),
+        open_all_with: Some(Box::new(move |_: &[String], _: &str| {
+            l2.fetch_add(1, Ordering::SeqCst);
+            Ok(())
+        })),
+        check_editor: Some(Box::new(move |_: &str| {
+            l3.fetch_add(1, Ordering::SeqCst);
+            Ok(Some(Box::new(RecordingEditor(o.clone()))))
+        })),
+        ..Default::default()
+    };
+    let mut session = lightcraft_engine::Session::with_demo().with_fs();
+    let demos: Vec<u64> = session.catalog.photos().map(|p| p.id.0).take(3).collect();
+    let mut file = |name: &str| {
+        let path = dir.join(name);
+        std::fs::write(&path, b"raw sensor data").unwrap();
+        let id = session.catalog.alloc_photo_id();
+        let p = Photo::new(id, Source::File { path: path.to_string_lossy().into_owned() }, name, "NEF", 60, 40, "2026-01-01T10:00:00");
+        session.catalog.apply(Op::AddPhoto { photo: Box::new(p) }).unwrap();
+        id.0
+    };
+    let originals = [file("DSC_0001.NEF"), file("DSC_0002.NEF")];
+    let app = LightcraftApp::new(session, services);
+    let mut h = Headless::new(app, [1200.0, 800.0], 1.0);
+    h.app.ui.settings.external_editor = "/opt/studio/retoucher".into();
+
+    let r = exec(&mut h, "photo.editInExternal", json!({"ids": demos, "dir": dir.to_string_lossy()}));
+    let copies = r["copies"].as_array().map_or(0, Vec::len);
+    assert!(copies > 1, "{r}");
+    assert_eq!(opened.lock().unwrap().len(), copies, "every copy opens in what the check found");
+    assert_eq!(lookups.load(Ordering::SeqCst), 1, "one lookup for {copies} copies");
+
+    let r = exec(&mut h, "photo.openOriginalInExternal", json!({"ids": originals}));
+    assert_eq!(r["opened"].as_array().map(Vec::len), Some(2), "{r}");
+    assert_eq!(opened.lock().unwrap().len(), copies + 2);
+    assert_eq!(lookups.load(Ordering::SeqCst), 2, "one more lookup for both originals");
+    let _ = std::fs::remove_dir_all(&dir);
+    h.settle(SETTLE);
+}
+
 /// Open Original in Other Editor: each selected photo's own file (a raw stays a raw) goes to the
 /// configured editor, untouched and without a copy; demo photos and missing files say why.
 #[test]
@@ -1920,7 +1993,7 @@ fn open_original_in_external_editor_hands_over_the_raw_itself() {
             o.lock().unwrap().push((path.to_string(), app.to_string()));
             Ok(())
         })),
-        check_editor: Some(Box::new(|_: &str| Ok(()))),
+        check_editor: Some(Box::new(|_: &str| Ok(None))),
         ..Default::default()
     };
     let mut session = lightcraft_engine::Session::with_demo().with_fs();
@@ -2014,7 +2087,7 @@ fn open_original_refuses_anything_that_is_not_a_photo_file() {
             bt.lock().unwrap().push(paths.to_vec());
             Ok(())
         })),
-        check_editor: Some(Box::new(|_: &str| Ok(()))),
+        check_editor: Some(Box::new(|_: &str| Ok(None))),
         ..Default::default()
     };
     let mut session = lightcraft_engine::Session::with_demo().with_fs();
@@ -2078,7 +2151,7 @@ fn edit_in_starts_only_the_editor_set_in_settings() {
             bt.lock().unwrap().push((paths.to_vec(), app.to_string()));
             Ok(())
         })),
-        check_editor: Some(Box::new(|_: &str| Ok(()))),
+        check_editor: Some(Box::new(|_: &str| Ok(None))),
         ..Default::default()
     };
     let mut session = lightcraft_engine::Session::with_demo().with_fs();
```

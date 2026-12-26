# PR #6988 review round c1 (claude/6988-c1)

Head: 3b225e90f1ac20abd53f5116e36d05e5b10f27eb. Base: 90bccfa3b42293ac73294617931f6fc82abf4254 (the PR head named by the thread file). The PR head plus one commit, not rebased.

## Decisions
1. PRRT_kwDOU1ac_M7JEzWU (editors.rs:270, unanswered desktop-entry read). Real. A `cat` that got no answer (None) was skipped, and the lookup went on to the AppImage search and could end in "isn't installed". Looking deeper, the same mistake had a second form: a flatpak-spawn that runs but fails prints nothing and fails, exactly like `cat` with every entry file missing, so even checking `None` would not have told them apart. Fix: the entries are read with `head -v -c <limit> /dev/null <entries>`; the header head prints for /dev/null (always on the host) marks an answer, as the `/` operand does for `find`. No answer, or an answer without the mark, is Err (host couldn't be asked); missing entry files are still tolerated (head prints the others and the mark). Also left out entry folders that aren't absolute (a relative XDG_DATA_DIRS or HOME), so no operand can read as an option, as on_host_path already does.
2. PRRT_kwDOU1ac_M7JEzWW (editors.rs:381, duplicate find operands). Real. PATH=/opt/studio:/opt/studio (or /opt/studio and /opt/studio/, which host_join makes equal), or two desktop entries with the same Exec, gave find the same operand twice; it lists it twice, which read as "not executable". first_host_file now dedups the candidates in first-occurrence order; a non-executable file is still told.

Looked over the whole host lookup for the same kinds of mistakes: flatpak info / printenv / AppImage find already treat a failed or empty answer correctly (printenv needs ok, AppImage find needs the / mark); the AppImage folders can't repeat. Nothing else found.

## Tests (RUST_TEST_THREADS=2)
- in_a_flatpak_an_unanswered_desktop_entry_read_is_not_a_missing_editor: no answer, and a failed spawn with empty output, at the entry read give "couldn't be asked" and stop before the AppImage search; an entry found among missing ones still works.
- in_a_flatpak_a_program_named_twice_is_still_executable: duplicate PATH folder, duplicate desktop entries, and a duplicate non-executable file still told.
- The fake host now answers `head -v` like GNU head (checked against real head: header per opened file, missing files skipped with status 1) and takes printenv text per test.
- Reverted the fix (marker check and dedup) with the new tests kept: both new tests fail; with the fix all 23 editors tests and all 208 lightcraft tests pass.

## Checks
Ran: cargo fmt --check, cargo clippy -p lightcraft --all-targets -D warnings, cargo test -p lightcraft (all). Not run: cargo xtask ci, wasm check (only apps/lightcraft changed, a desktop-only binary), no real Flatpak host here.

## Follow-ups
None new.

## Replies
- PRRT_kwDOU1ac_M7JEzWU: Fixed. Desktop entries are now read with `head -v` and /dev/null first; its header marks an answer, so no answer or a failed flatpak-spawn (which prints nothing, like all files missing) stops the lookup as "couldn't be asked". Missing entry files are still tolerated. Test: in_a_flatpak_an_unanswered_desktop_entry_read_is_not_a_missing_editor.
- PRRT_kwDOU1ac_M7JEzWW: Fixed. first_host_file deduplicates candidates in first-occurrence order before building the find command, so a repeated PATH folder or desktop Exec no longer reads as not executable; a non-executable file is still reported. Test: in_a_flatpak_a_program_named_twice_is_still_executable.

## PR title/body
No change needed.

## Diff
```diff
diff --git a/apps/lightcraft/src/editors.rs b/apps/lightcraft/src/editors.rs
index 634689605..af3e966f4 100644
--- a/apps/lightcraft/src/editors.rs
+++ b/apps/lightcraft/src/editors.rs
@@ -263,19 +263,25 @@ fn find_photocraft_on_host(run: &mut HostRunner) -> Result<OnHost<Launcher>, ()>
         OnHost::NotExecutable(p) => Some(p),
         OnHost::Missing => None,
     };
-    // then the programs of PhotoCraft's desktop entries (one `cat` for all of them: each file is
-    // one `[Desktop Entry]` group)
+    // then the programs of PhotoCraft's desktop entries (one `head` for all of them: each file is
+    // one `[Desktop Entry]` group). `head` fails for a missing file and prints the others, and a
+    // failed `flatpak-spawn` fails and prints nothing: the header it prints for `/dev/null`, which
+    // the host always has, marks an answer. Only absolute paths, so none can read as an option.
     let mut candidates = Vec::new();
-    let entries = desktop_entry_dirs(lookup).into_iter().map(|d| host_join(&d, &format!("{PHOTOCRAFT_ID}.desktop")));
-    if let Some(out) = run(&std::iter::once("cat".to_string()).chain(entries).collect::<Vec<_>>()) {
-        for entry in out.stdout.split("[Desktop Entry]") {
-            // a wrapper (`Exec=env VAR=1 …`) would be started with the photo only, as natively
-            let Some(p) = desktop_exec(entry).map(|p| p.to_string_lossy().into_owned()) else {
-                continue;
-            };
-            if host_file_name(&p).is_some_and(|n| n.to_lowercase().contains("photocraft")) {
-                candidates.extend(on_host_path(&env, &p));
-            }
+    let entries = desktop_entry_dirs(lookup).into_iter().filter(|d| d.starts_with('/')).map(|d| host_join(&d, &format!("{PHOTOCRAFT_ID}.desktop")));
+    let mut argv = strings(&["head", "-v", "-c", &HOST_OUTPUT_LIMIT.to_string(), ENTRIES_MARK_FILE]);
+    argv.extend(entries);
+    let out = run(&argv).ok_or(())?;
+    if !out.stdout.lines().any(|l| l == ENTRIES_MARK) {
+        return Err(());
+    }
+    for entry in out.stdout.split("[Desktop Entry]") {
+        // a wrapper (`Exec=env VAR=1 …`) would be started with the photo only, as natively
+        let Some(p) = desktop_exec(entry).map(|p| p.to_string_lossy().into_owned()) else {
+            continue;
+        };
+        if host_file_name(&p).is_some_and(|n| n.to_lowercase().contains("photocraft")) {
+            candidates.extend(on_host_path(&env, &p));
         }
     }
     match first_host_file(run, &candidates).ok_or(())? {
@@ -318,6 +324,11 @@ fn find_photocraft_on_host(run: &mut HostRunner) -> Result<OnHost<Launcher>, ()>
     })
 }
 
+/// A file every host has, read first with the desktop entries to mark an answer, and the header
+/// `head -v` prints for it.
+const ENTRIES_MARK_FILE: &str = "/dev/null";
+const ENTRIES_MARK: &str = "==> /dev/null <==";
+
 /// The end of a `find` expression that lists each match it reaches once, and again when the
 /// user can't execute it (`-executable` asks the system, so a `noexec` mount counts too).
 const LIST_TWICE_IF_NOT_EXECUTABLE: &[&str] = &["-print", "!", "-executable", "-print"];
@@ -361,7 +372,14 @@ fn on_host_path(env: &std::collections::HashMap<String, String>, name: &str) ->
 /// `None` = the host couldn't be asked.
 fn first_host_file(run: &mut HostRunner, candidates: &[String]) -> Option<OnHost<String>> {
     // `/` is the answer's mark below, never an editor
-    let candidates: Vec<&String> = candidates.iter().filter(|p| p.starts_with('/') && host_file_name(p).is_some()).collect();
+    // each once, in order: `find` lists a repeated operand again, as if it weren't executable
+    let mut unique: Vec<&String> = Vec::new();
+    for p in candidates.iter().filter(|p| p.starts_with('/') && host_file_name(p).is_some()) {
+        if !unique.contains(&p) {
+            unique.push(p);
+        }
+    }
+    let candidates = unique;
     if candidates.is_empty() {
         return Some(OnHost::Missing);
     }
@@ -742,12 +760,21 @@ mod tests {
         noexec: Vec<&'static str>,
         entries: Vec<(&'static str, &'static str)>,
         photocraft_flatpak: bool,
+        /// What `printenv` prints.
+        env: &'static str,
         calls: Vec<Vec<String>>,
     }
 
     impl FakeHost {
         fn new(files: &[&'static str]) -> Self {
-            FakeHost { files: files.to_vec(), noexec: Vec::new(), entries: Vec::new(), photocraft_flatpak: false, calls: Vec::new() }
+            FakeHost {
+                files: files.to_vec(),
+                noexec: Vec::new(),
+                entries: Vec::new(),
+                photocraft_flatpak: false,
+                env: "HOME=/home/sam\nPATH=/home/sam/bin:/usr/bin:relative\nXDG_DATA_DIRS=/usr/share:/home/sam/.local/share/flatpak/exports/share\n",
+                calls: Vec::new(),
+            }
         }
 
         fn run(&mut self, argv: &[String]) -> Option<HostOutput> {
@@ -758,14 +785,13 @@ mod tests {
             let args: Vec<&str> = argv.iter().map(String::as_str).collect();
             match args.as_slice() {
                 ["flatpak", "info", id] => out(self.photocraft_flatpak && *id == PHOTOCRAFT_ID, String::new()),
-                ["printenv"] => out(
-                    true,
-                    "HOME=/home/sam\nPATH=/home/sam/bin:/usr/bin:relative\nXDG_DATA_DIRS=/usr/share:/home/sam/.local/share/flatpak/exports/share\n"
-                        .into(),
-                ),
-                ["cat", files @ ..] => {
-                    let text: String = files.iter().filter_map(|f| self.entries.iter().find(|(p, _)| p == f).map(|(_, t)| *t)).collect();
-                    out(!text.is_empty(), text)
+                ["printenv"] => out(true, self.env.into()),
+                ["head", "-v", "-c", _, files @ ..] => {
+                    assert!(files.iter().all(|f| f.starts_with('/')), "no operand may read as an option: {files:?}");
+                    // a header and the text of each file there; `/dev/null` is always there, empty
+                    let read = |f: &&str| if *f == "/dev/null" { Some("") } else { self.entries.iter().find(|(p, _)| p == f).map(|(_, t)| *t) };
+                    let text: String = files.iter().filter_map(|f| read(f).map(|t| format!("==> {f} <==\n{t}\n"))).collect();
+                    out(files.iter().all(|f| read(f).is_some()), text)
                 }
                 ["find", "-L", rest @ ..] => {
                     let at = rest.iter().position(|a| *a == "-maxdepth")?;
@@ -847,7 +873,7 @@ mod tests {
     fn in_a_flatpak_the_path_is_asked_before_desktop_entries() {
         let mut host = FakeHost::new(&["/usr/bin/photocraft"]);
         assert_eq!(host.launcher("PhotoCraft").unwrap(), Launcher::HostProgram("/usr/bin/photocraft".into()));
-        assert!(host.calls.iter().all(|c| c[0] != "cat"), "{:?}", host.calls);
+        assert!(host.calls.iter().all(|c| c[0] != "head"), "{:?}", host.calls);
     }
 
     /// `flatpak-spawn` returns once it has asked, before the host starts the program, so a file
@@ -892,6 +918,56 @@ mod tests {
         assert_eq!(one_folder.launcher("PhotoCraft").unwrap(), Launcher::HostProgram("/home/sam/.local/bin/photocraft.AppImage".into()));
     }
 
+    /// A desktop-entry read that gets no answer (no time left, a `flatpak-spawn` that fails and
+    /// prints nothing) is a host that couldn't be asked: never read as no entry, which would end
+    /// in "isn't installed" when an entry not read names PhotoCraft.
+    #[test]
+    fn in_a_flatpak_an_unanswered_desktop_entry_read_is_not_a_missing_editor() {
+        // no answer in time, then a `flatpak-spawn` that fails and prints nothing
+        for timed_out in [true, false] {
+            let mut host = FakeHost::new(&[]);
+            let mut appimage_asked = false;
+            let e = host_launcher("PhotoCraft", &mut |argv: &[String]| {
+                if argv[0] == "head" {
+                    return if timed_out { None } else { Some(HostOutput { ok: false, stdout: String::new() }) };
+                }
+                appimage_asked |= argv[0] == "find" && argv.iter().any(|a| a == "1");
+                host.run(argv)
+            })
+            .unwrap_err();
+            assert!(e.contains("couldn't be asked"), "{e}");
+            assert!(!appimage_asked, "it stops at the unanswered question");
+        }
+        // while missing entries, with the others read, are an answer
+        let mut host = FakeHost::new(&["/opt/pc/photocraft"]);
+        host.entries.push(("/usr/share/applications/ai.storyteller.photocraft.desktop", "[Desktop Entry]\nExec=/opt/pc/photocraft %F"));
+        assert_eq!(host.launcher("PhotoCraft").unwrap(), Launcher::HostProgram("/opt/pc/photocraft".into()));
+        let mut none = FakeHost::new(&[]);
+        assert!(none.launcher("PhotoCraft").unwrap_err().contains("isn't installed"));
+    }
+
+    /// A folder twice on the host's PATH, or two desktop entries with the same program, name an
+    /// executable file twice: `find` lists it once per operand, which must not read as a file
+    /// that can't be executed.
+    #[test]
+    fn in_a_flatpak_a_program_named_twice_is_still_executable() {
+        let mut path = FakeHost::new(&["/opt/studio/pixeltool"]);
+        path.env = "HOME=/home/sam\nPATH=/opt/studio:/opt/studio/\n";
+        assert_eq!(path.launcher("pixeltool").unwrap(), Launcher::HostProgram("/opt/studio/pixeltool".into()));
+
+        let mut entries = FakeHost::new(&["/opt/pc/photocraft"]);
+        let entry = "[Desktop Entry]\nExec=/opt/pc/photocraft %F\n";
+        entries.entries.push(("/usr/share/applications/ai.storyteller.photocraft.desktop", entry));
+        entries.entries.push(("/home/sam/.local/share/flatpak/exports/share/applications/ai.storyteller.photocraft.desktop", entry));
+        assert_eq!(entries.launcher("PhotoCraft").unwrap(), Launcher::HostProgram("/opt/pc/photocraft".into()));
+
+        // a file named twice that can't be executed is still told as such
+        let mut blocked = FakeHost::new(&["/opt/studio/pixeltool"]);
+        blocked.env = "PATH=/opt/studio:/opt/studio\n";
+        blocked.noexec = blocked.files.clone();
+        assert!(blocked.launcher("pixeltool").unwrap_err().contains("isn't executable"));
+    }
+
     /// A host that can't be asked (no `flatpak-spawn`, no answer in time) is said, and the lookup
     /// stops at the first unanswered question instead of waiting on each.
     #[test]
```

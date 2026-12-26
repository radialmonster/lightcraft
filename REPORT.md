Report for storytold/lightcraft#2683, round 3 (after the review on claude/report-2683-r2-review)

Branch: claude/2683-r3b, head 385e3e884, one commit on upstream/main 2c204b43b.
Not on claude/2683-r3 as the brief asked. That branch holds 87f2ea392, a bad squash: I squashed onto a stale upstream/main ref (e50f7bf73), so its tree is c652b3c11 + the change and it undoes everything upstream merged after c652b3c11 (the cameras crate and more). The rules forbid force-pushing, so the correct commit went to claude/2683-r3b. Do not use claude/2683-r3: delete it or force it to 385e3e884 (an operator step).
Replaces claude/2683-r2 (0f46f3c8f). 218 lines added and 27 removed against upstream/main. Against 0f46f3c8f: 130 added, 32 removed (the full diff is at the end of this report).

Root cause of the review finding: a refused open decided "held by this process" only from the owner note's token. The note can be missing or unreadable while this process holds the lock: not yet written (another thread is between try_lock and the note write), already removed (Drop removes it before the unlock), or never written (something at the note's name create_staging can't remove). In each case the second open said "already open in another LightCraft program". Looking deeper: the InUse(None) text itself called any unnamed holder "another LightCraft", although any program that locks catalog.lock gets the same refusal.

What changed (against 0f46f3c8f)
- lock.rs: Held now also keeps the folder the lock was taken in (the LibraryLock's OpenedFolder, listed right after try_lock as before). A refused open compares the folder its path leads to now with each held folder (OpenedFolder::same_folder). Only where a folder has no identity (Windows, for now, or a folder that couldn't be looked at) does the note's token decide, as in r2. The note is then needed only to name another process. The list is copied out of the mutex before comparing, so no file system access happens under HELD.
- A note that names this process (its pid on this computer) when this process doesn't hold the lock: InUse(None), logged as before ("this process doesn't hold the lock; who does is unknown").
- InUse(None) text: "This library is already open in a program that can't be identified. Close that program first." It no longer claims another LightCraft. InUse(Some) is unchanged.
- opened_folder.rs: pub(crate) identified() (the folder has an identity, so same_folder can tell it from others). Without it, same_folder on Windows says true for any two folders.
- The Drop comment at the old :299 now says what holds ("an open refused until then is still told this process holds it"). The order is unchanged: retain after the unlock.
- ui-egui tests/fixtures.rs: lock_as_another_process held the lock in this process and rewrote the note's pid. With the folder check that is InThisProcess, so it now spawns a child process (an ignored helper test, lock_holder_child, as in catalog's spawn_holder) that takes the lock as the given program. A guard kills the child and waits for it on drop. This also settles the nit about the note left behind in the temp folder.
- whats-new: says the check uses the program's locks, so it works when the owner note is missing, and that an unidentified holder is called unidentified, not another LightCraft (settles the whats-new nit).

Nit not taken: apps/lightcraft-cli/src/main.rs:152 still appends the headless `mcp --library` advice to every LibraryInUse, including InThisProcess. The engine turns every LockError into a String (EngineError::LibraryInUse), so the CLI can't tell them apart without a new error variant. No CLI path opens a library twice. Left as a follow-up.

Tests
- New: tests_lock.rs a_lock_without_its_note_is_still_this_process_s (Unix only; Windows folders have no identity yet). The lock is held with a folder at the note's name, so no note is written; a second open is InThisProcess naming the holder's program. Then the lock is held again and its note removed by hand: the same.
- Extended: a_note_with_this_process_id_that_it_did_not_write_names_no_one now also asserts that the message names neither this pid nor LightCraft.
- Fail without the change: with lock.rs put back to 0f46f3c8f's (new tests kept), both of these fail. The other 14 lock tests pass. The revert ran before the squash; lock.rs is the same in the final commit.
- library_problem::unopenable_library_asks_instead_of_running_a_demo and launch_library::return_opens_the_selected_library_and_a_failure_says_why now use a real other process and still see "already open in another LightCraft" (the child's program name). Both pass.

Checks run (RUST_TEST_THREADS=2) on 385e3e884, all passed:
- cargo fmt --all -- --check
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings
- cargo test -p lightcraft-catalog --lib: 601 passed
- cargo test -p lightcraft-engine --lib -- library opened_folder trash: 420 passed
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library switch_library: 79 passed
Run on the old base c652b3c11 only, before the rebase: cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings. It failed with the same pre-existing "drop of a value that does not implement Drop" errors in untouched test files (icon_button_tests.rs, tests_text_button.rs and others, as round 2 reported); none came from the changed files.
Not run: cargo xtask ci (full or --quick), the full engine and ui-egui suites, the CLI integration tests, the wasm check, Windows and macOS, the app. The wasm check is untouched code-wise: lock.rs is used natively only.

Follow-ups (not done)
- Delete claude/2683-r3 (the bad squash, see above).
- CLI advice on InThisProcess (main.rs:152, above).
- host_name() is empty on macOS GUI launches (lock.rs host_name): a note with an empty host counts as this computer.
- NFS on Linux emulates flock with POSIX locks, so a second open in one process is not refused there (pre-existing).
- A folder copied while the library is open still holds this process's note; if another process then locks the copy and can't write its own note, same_folder (through the note) calls it this process's. This needs a failed note write on a copy, so it is very unlikely.

Draft PR
Title: Library lock: a library this process already holds is not blamed on another LightCraft

Body:
Part of #2683.

When a library's lock was refused, the message named whatever process the owner note held. If that was this same process, it said the library was "already open in LightCraft (process N)" with this window's own process number.

The process now keeps a list of the library locks it holds and the folder each was taken in. A refused open in one of those folders is a second open in this process: the error says so (`LockError::InThisProcess`), names the program that holds it, and the log records where the second open came from. This is decided from the folder, not the owner note, so it also works while the note is missing: not yet written, already removed, or not writable. On Windows folders have no identity yet, so there a note one of these locks wrote decides.

The owner note is now used only to name another process. A note that names this process when this process doesn't hold the lock names no one. When nobody can be named, the message says the library is open in a program that can't be identified, instead of calling it another LightCraft: any program that locks the file is refused the same way.

A library that another process has open is refused as before.

No cause of the double open in the report was found: at launch the library is opened once, and the launch list, renderer retries, restarts and the Open Library check don't take a second lock. The window that showed no message isn't explained either. Both stay open in #2683.

Tests: a second lock in this process gets the new error even when the first lock's note couldn't be written or was removed (Unix). A note with this process's id that it didn't write, while a child process holds the lock, names no one. Both fail without the change. Two UI tests that stood in for another program now use a real child process that holds the lock.

Checks run: cargo fmt --check; clippy -D warnings --all-targets on catalog and engine, and on the ui-egui lib; catalog lib tests; engine lib tests filtered to library, opened_folder and trash; ui-egui lib tests filtered to library_problem, launch_library and switch_library. Not run: cargo xtask ci, the full engine and ui-egui suites, CLI integration tests, wasm, Windows and macOS.

Diff against 0f46f3c8f (claude/2683-r2)
```diff
diff --git a/crates/catalog/src/lock.rs b/crates/catalog/src/lock.rs
index c0d3204e8..eabc517bc 100644
--- a/crates/catalog/src/lock.rs
+++ b/crates/catalog/src/lock.rs
@@ -26,10 +26,13 @@
 //!   open (issue #3240). It's a separate file because a Windows lock also blocks reading the
 //!   locked file. It's only a hint: it may be missing or left over from a crash. The note holds a
 //!   value no other lock's note has ([`LockOwner::token`]), so no two folders hold the same note.
-//! - A refused open whose note names this process (its id, on this computer) is checked against the
-//!   locks this process holds ([`HELD`], issue #2683): if one of them wrote the note, the library is
-//!   being opened a second time in this process ([`LockError::InThisProcess`]), never blamed on
-//!   another LightCraft; if none did, who holds the lock is unknown.
+//! - A refused open is checked against the locks this process holds ([`HELD`], issue #2683): if one
+//!   of them was taken in the same folder, the library is being opened a second time in this process
+//!   ([`LockError::InThisProcess`]), never blamed on another program. That is decided from the locks,
+//!   not from the note, which may be missing (not yet written, already removed, or not writable).
+//!   Only where folders have no identity (Windows, for now) does a note one of them wrote decide.
+//!   Otherwise the note names who has the library open, unless it names this process, which then
+//!   doesn't hold it: who does is unknown.
 //! - File systems without lock support (some network shares): the library opens unlocked, with a
 //!   warning — refusing it would lock the user out of their own library. Locks over SMB/NFS are
 //!   advisory and depend on the server; the owner file is then the only hint.
@@ -116,7 +119,7 @@ fn lock_token() -> String {
 #[derive(Debug, thiserror::Error)]
 pub enum LockError {
     /// Another process has the library open.
-    #[error("This library is already open in {}. Close it there first.", .0.as_ref().map(LockOwner::describe).unwrap_or_else(|| "another LightCraft program".into()))]
+    #[error("{}", in_use_message(.0.as_ref()))]
     InUse(Option<LockOwner>),
     /// This process already holds the library's lock, taken for the program named, and something
     /// in it opened the library a second time (issue #2683). Nothing else has it open.
@@ -124,12 +127,35 @@ pub enum LockError {
     InThisProcess(String),
 }
 
-/// A lock this process holds: its note's [`LockOwner::token`] and the program it was taken for.
+/// What [`LockError::InUse`] says: who has the library open, or that no one can tell.
+fn in_use_message(owner: Option<&LockOwner>) -> String {
+    match owner {
+        Some(owner) => format!("This library is already open in {}. Close it there first.", owner.describe()),
+        // anything that locks the file is refused the same way, so the holder may not be a LightCraft at all
+        None => "This library is already open in a program that can't be identified. Close that program first.".to_string(),
+    }
+}
+
+/// A lock this process holds: the folder it was taken in, its note's [`LockOwner::token`] and the
+/// program it was taken for.
+#[derive(Clone)]
 struct Held {
+    folder: Option<OpenedFolder>,
     token: String,
     program: String,
 }
 
+impl Held {
+    /// This lock was taken in the folder `dir` leads to now (`here`). Folders that have an identity
+    /// are compared by it; without one (Windows, for now) only a note this lock wrote tells.
+    fn locks(&self, here: Option<&OpenedFolder>, note: Option<&LockOwner>) -> bool {
+        match (&self.folder, here) {
+            (Some(held), Some(here)) if held.identified() && here.identified() => held.same_folder(here),
+            _ => note.is_some_and(|n| !n.token.is_empty() && n.token == self.token),
+        }
+    }
+}
+
 /// Every lock this process holds now.
 static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
 
@@ -137,17 +163,15 @@ fn held_locks() -> std::sync::MutexGuard<'static, Vec<Held>> {
     HELD.lock().unwrap_or_else(PoisonError::into_inner)
 }
 
-/// The refusal for a lock held when `dir` was opened, from the owner note there (`None`: missing or
-/// unreadable).
-fn refusal(dir: &Path, note: Option<LockOwner>) -> LockError {
+/// The refusal for a lock held when `dir` was opened, `here` being the folder `dir` leads to and
+/// `note` the owner note there (`None`: missing or unreadable).
+fn refusal(dir: &Path, here: Option<&OpenedFolder>, note: Option<LockOwner>) -> LockError {
     let me = std::process::id();
-    // the note names this process only if it names this computer too (a share reaches other computers)
-    let Some(names_me) = note.as_ref().filter(|n| n.pid == me && (n.host.is_empty() || n.host == host_name())) else {
-        return LockError::InUse(note);
-    };
-    let program = held_locks().iter().find(|h| !names_me.token.is_empty() && h.token == names_me.token).map(|h| h.program.clone());
+    // compared outside the lock on HELD: a folder on a slow share can take a while to look at
+    let held = held_locks().clone();
+    let program = held.iter().find(|h| h.locks(here, note.as_ref())).map(|h| h.program.clone());
     if let Some(program) = program {
-        // outside the lock on HELD: resolving it can take a while
+        // taken here only, never per lock: resolving it can take a while
         let at = std::backtrace::Backtrace::force_capture();
         log::error!(
             "library {}: opened a second time by this process ({me}), which holds its lock for {program}. Second open at:\n{at}",
@@ -155,8 +179,12 @@ fn refusal(dir: &Path, note: Option<LockOwner>) -> LockError {
         );
         return LockError::InThisProcess(program);
     }
+    // the note names this process only if it names this computer too (a share reaches other computers)
+    if !note.as_ref().is_some_and(|n| n.pid == me && (n.host.is_empty() || n.host == host_name())) {
+        return LockError::InUse(note);
+    }
     log::warn!(
-        "library {}: {LOCK} is held, so it was not opened. Its owner note names this process id ({me}) but none of this process's locks wrote it; who holds the lock is unknown",
+        "library {}: {LOCK} is held, so it was not opened. Its owner note names this process id ({me}) but this process doesn't hold the lock; who does is unknown",
         dir.display()
     );
     LockError::InUse(None)
@@ -200,12 +228,12 @@ impl LibraryLock {
             Ok(()) => {}
             Err(TryLockError::WouldBlock) => {
                 let owner = crate::safe_file::read_regular(dir.join(OWNER), 64 << 10).ok().and_then(|b| serde_json::from_slice::<LockOwner>(&b).ok());
-                return Err(refusal(dir, owner));
+                return Err(refusal(dir, folder.as_ref(), owner));
             }
             Err(TryLockError::Error(e)) => return Ok(unlocked(e)),
         }
         let owner = LockOwner::this_process(program);
-        held_locks().push(Held { token: owner.token.clone(), program: program.to_string() });
+        held_locks().push(Held { folder: folder.clone(), token: owner.token.clone(), program: program.to_string() });
         let note = serde_json::to_vec_pretty(&owner).ok().and_then(|json| match write_note(dir, folder.as_ref(), &json) {
             Ok(()) => {
                 // from now on the folder that holds this note is the locked one, whatever its numbers say
@@ -296,7 +324,7 @@ impl Drop for LibraryLock {
             {
                 log::warn!("library {}: can't release {LOCK}: {e}", self.dir.display());
             }
-            // after the unlock: an open refused until then still finds this lock listed
+            // after the unlock: an open refused until then is still told this process holds it
             held_locks().retain(|h| h.token != self.token);
         }
     }
diff --git a/crates/catalog/src/opened_folder.rs b/crates/catalog/src/opened_folder.rs
index 06f391628..cbbeae975 100644
--- a/crates/catalog/src/opened_folder.rs
+++ b/crates/catalog/src/opened_folder.rs
@@ -133,6 +133,12 @@ impl OpenedFolder {
         }
     }
 
+    /// The system gives this folder an identity (not on Windows, for now): [`Self::same_folder`]
+    /// tells it from other folders.
+    pub(crate) fn identified(&self) -> bool {
+        self.inner.id.is_some()
+    }
+
     /// Record the owner note this session's lock wrote into the folder ([`crate::LibraryLock`]); the
     /// first one is kept. From then on a folder at the path that holds exactly these bytes is the
     /// opened folder even when its numbers say otherwise: some file systems number a folder anew at
diff --git a/crates/catalog/src/tests_lock.rs b/crates/catalog/src/tests_lock.rs
index 3ba6221d3..9e0c4e9b0 100644
--- a/crates/catalog/src/tests_lock.rs
+++ b/crates/catalog/src/tests_lock.rs
@@ -153,7 +153,35 @@ fn a_note_with_this_process_id_that_it_did_not_write_names_no_one() {
     child.kill().unwrap();
     child.wait().unwrap();
     assert!(matches!(e, LockError::InUse(None)), "who holds it is unknown: {e:?}");
-    assert!(!e.to_string().contains(&format!("process {}", std::process::id())), "{e}");
+    let msg = e.to_string();
+    assert!(!msg.contains(&format!("process {}", std::process::id())) && !msg.contains("LightCraft"), "names no one: {msg}");
+    let _ = std::fs::remove_dir_all(&dir);
+}
+
+/// Issue #2683: whether this process holds a library is told by its locks, not by the owner note,
+/// which can be missing while this process holds the lock: not written (here a folder is at its
+/// name, so it can't be), or not yet written or already removed by another thread's lock. A second
+/// open is still told it is this process's own. (Unix: elsewhere folders have no identity yet, and
+/// only the note tells.)
+#[cfg(unix)]
+#[test]
+fn a_lock_without_its_note_is_still_this_process_s() {
+    let _serial = serial();
+    let dir = temp_dir("no-note");
+    std::fs::create_dir_all(dir.join(OWNER).join("blocked")).unwrap();
+    let first = LibraryLock::acquire(&dir, "LightCraft").unwrap();
+    assert!(first.held() && first.note().is_none(), "held, with no note written");
+    let e = LibraryLock::acquire(&dir, "lightcraft-cli").unwrap_err();
+    assert!(matches!(&e, LockError::InThisProcess(program) if program == "LightCraft"), "{e:?}");
+    drop(first);
+
+    // a note removed while the lock is held: the same
+    std::fs::remove_dir_all(dir.join(OWNER)).unwrap();
+    let first = LibraryLock::acquire(&dir, "LightCraft").unwrap();
+    std::fs::remove_file(dir.join(OWNER)).unwrap();
+    let e = LibraryLock::acquire(&dir, "lightcraft-cli").unwrap_err();
+    assert!(matches!(&e, LockError::InThisProcess(_)), "{e:?}");
+    drop(first);
     let _ = std::fs::remove_dir_all(&dir);
 }
 
diff --git a/crates/ui-egui/src/tests/fixtures.rs b/crates/ui-egui/src/tests/fixtures.rs
index 940a5abe4..3f4975934 100644
--- a/crates/ui-egui/src/tests/fixtures.rs
+++ b/crates/ui-egui/src/tests/fixtures.rs
@@ -113,14 +113,49 @@ fn write_png(path: &std::path::Path, [w, h]: [usize; 2], pixel: impl Fn(usize, u
     std::fs::write(path, png).unwrap();
 }
 
-/// The lock on the library at `dir`, as if another process held it: its owner note names another
-/// process, so a refused open names that one (an open refused by a note of this process's own
-/// says this process has it, issue #2683).
-pub(crate) fn lock_as_another_process(dir: &std::path::Path, program: &str) -> lightcraft_catalog::LibraryLock {
-    let lock = lightcraft_catalog::LibraryLock::acquire(dir, program).unwrap();
-    let note = dir.join(lightcraft_catalog::lock::OWNER);
-    let mut owner: lightcraft_catalog::LockOwner = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
-    owner.pid = owner.pid.wrapping_add(1);
-    std::fs::write(&note, serde_json::to_vec(&owner).unwrap()).unwrap();
-    lock
+/// The lock on the library at `dir`, held by another process (a child running
+/// [`lock_holder_child`] as `program`) until this is dropped. A lock this process held itself would
+/// be refused as this process's own (issue #2683).
+pub(crate) struct LockInAnotherProcess(std::process::Child);
+
+pub(crate) fn lock_as_another_process(dir: &std::path::Path, program: &str) -> LockInAnotherProcess {
+    let locked = dir.join("child-locked");
+    let _ = std::fs::remove_file(&locked);
+    let exe = std::env::current_exe().unwrap();
+    let child = std::process::Command::new(exe)
+        .args(["--exact", "tests::fixtures::lock_holder_child", "--ignored", "--test-threads=1"])
+        .env("LC_LOCK_CHILD_DIR", dir)
+        .env("LC_LOCK_CHILD_PROGRAM", program)
+        .stdout(std::process::Stdio::null())
+        .stderr(std::process::Stdio::null())
+        .spawn()
+        .unwrap();
+    let mut holder = LockInAnotherProcess(child);
+    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
+    while !locked.exists() {
+        assert!(holder.0.try_wait().unwrap().is_none(), "child exited before locking");
+        assert!(std::time::Instant::now() < deadline, "child never locked");
+        std::thread::sleep(std::time::Duration::from_millis(20));
+    }
+    let _ = std::fs::remove_file(&locked);
+    holder
+}
+
+impl Drop for LockInAnotherProcess {
+    /// The child is killed, and its lock is gone once this returns.
+    fn drop(&mut self) {
+        let _ = self.0.kill();
+        let _ = self.0.wait();
+    }
+}
+
+/// Run by [`lock_as_another_process`] in a child process: take the lock, say so, and wait to be killed.
+#[test]
+#[ignore = "helper process for lock_as_another_process"]
+fn lock_holder_child() {
+    let (Some(dir), Some(program)) = (std::env::var_os("LC_LOCK_CHILD_DIR"), std::env::var("LC_LOCK_CHILD_PROGRAM").ok()) else { return };
+    let dir = std::path::Path::new(&dir);
+    let _l = lightcraft_catalog::LibraryLock::acquire(dir, &program).unwrap();
+    std::fs::write(dir.join("child-locked"), b"").unwrap();
+    std::thread::sleep(std::time::Duration::from_secs(120));
 }
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 1c935e481..d021e914a 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -4,8 +4,9 @@
 
 ### A library this LightCraft already has open says so
 - When a library can't be opened because this same window or program already has it open, the message now says
-  that, instead of naming another LightCraft with this window's own process number (#2683). An owner note that
-  names this process but that it didn't write no longer names anyone: who has the library open is then unknown.
+  that, instead of naming another LightCraft with this window's own process number (#2683). This is told from the
+  locks the program holds, so it holds also when the library's owner note is missing. When no one can tell who has
+  the library open, the message says the program can't be identified instead of calling it another LightCraft.
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
```

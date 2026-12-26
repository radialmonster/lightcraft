# PR #6934, review round 1

Branch: claude/6934-r1
Head: d2430cbed938c8deddd3c5663e258d67d4dbb996 (one commit on the PR head 7de094187b56bf6a75005d9c0672b42ab7f50852; not rebased, main not merged)
Upstream main at the time: cc863a3bb (merge base of the PR)

## Decisions

All three threads are real and fixed in crates/engine/src/smart.rs, each with a test that fails with its fix reverted.

1. PRRT_kwDOU1ac_M7JDhNz (flat recovery ownership). Root cause: the root-level aside predicate accepted any `*.lcsp.aside`. Now a flat file counts as set aside only with a preview's name (32 lowercase hex digits, the same grammar as the sharded layout, shared through a new `preview_stem`), and recovery renames it back only if the file starts with the smart preview magic (`starts_as_preview`). Anything else is left alone and never deleted.
   Test: only_owned_flat_previews_set_aside_are_recovered (a `notes.lcsp.aside` with our magic, a correctly named file without it, and a real flat preview set aside). Fails without the fix.

2. PRRT_kwDOU1ac_M7JDhN1 (Move over an unreadable destination). Root cause: Move used `is_valid(dst)`, so "can't open" looked like "absent or damaged" and the rename replaced it. New `destination()`: nothing there (symlink_metadata NotFound) → rename; a regular file that opens → complete (prove second copy) or damaged (replace, as before); anything else (no permission, FIFO, socket, folder, dangling link) → error, both paths kept.
   Test: move_never_replaces_a_destination_it_cannot_open (socket, FIFO, and a 0o000 file when not running privileged). Fails without the fix.

3. PRRT_kwDOU1ac_M7JDhN3 (no-clobber restore). Root cause: every rename-back used plain `rename`, which replaces on Unix; the recovery loop probed then renamed (racy). New `restore()` uses the catalog's existing `safe_file::publish_new` (hard link, else exclusive placeholder then rename), then removes the aside name. All four rename-back paths use it. In `remove_if_second_copy` a taken name is reported and the older preview stays aside; in the start-of-migrate recovery a taken name keeps it aside silently, as before (the newer file holds the same content-named preview). A test-only hook runs just before the restore.
   Test: a_preview_published_while_one_is_aside_is_never_replaced (publish between the probe and the restore). Fails without the fix.

Two older tests that recover an aside file now write it with the preview magic (b"kept" → MAGIC + b"kept"): their fixtures were not previews under the new ownership rule. Their assertions are unchanged.

Looked once over the whole PR diff for the same mistakes: the only other replacing operations are the Move rename/write_atomic, reached now only when the destination is absent or a readable damaged preview; cmd/previews.rs only saves the folder name. Nothing else changed.

## Thread replies

PRRT_kwDOU1ac_M7JDhNz: Fixed. A root file counts as a preview set aside only with a preview's name (32 lowercase hex digits), and recovery renames it back only if it starts with the smart preview header. `notes.lcsp.aside` and a well-named foreign file are left alone; test covers both next to a real flat recovery file.

PRRT_kwDOU1ac_M7JDhN1: Fixed. Move now checks the destination first: absent → rename; a regular file that opens → complete (proved second copy) or damaged (replaced); anything it can't open (no permission, FIFO, socket, dangling link) → error, both paths kept. New test runs Move against a socket, a FIFO and an unreadable file.

PRRT_kwDOU1ac_M7JDhN3: Fixed. Every put-back path uses a no-replace restore (hard link, else exclusive create then rename). If the name was taken meanwhile, the newer preview stays, the older one stays aside and the error is reported. Test publishes a preview between the probe and the restore.

## Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib (4127 passed, 12 ignored); each of the three new tests with its fix reverted (each fails); cargo check -p lightcraft-engine --target wasm32-unknown-unknown (passes; its one dead-code warning, in crates/engine/src/import/job.rs:813, is in a file this change does not touch).
Not run: cargo xtask ci (full), other crates' tests (only lightcraft-engine changed), the e2e/MCP suites, Windows and macOS (the FIFO/socket/permission test is cfg(unix); no Mac or Windows available).

## Follow-ups
- Pre-existing on main, not in this PR's scope: `scan`/`files` in crates/engine/src/smart.rs (legacy branch, the `extension == "lcsp"` test) counts any root `*.lcsp` as a preview, so Move/Delete them can move or delete a user's `notes.lcsp` sitting in the root of a chosen folder. Scenario: choose a folder holding `notes.lcsp` as the Smart Previews folder, then change folder with Delete them. Fix: apply `preview_stem` to the legacy branch too (existing_file_path only looks up 32-hex names).

## PR title and body
No change to the title. Suggested addition to the body (under the existing description):

- A file left renamed aside is put back only when it is one of our previews (a preview's name and header); other files are never renamed or removed.
- Move never replaces a destination it can't open (no permission, a FIFO, a socket); the preview is kept and the failure reported.
- Putting a preview back never replaces a newer one published there meanwhile.

The What's New entry stays accurate; no change needed.

## Diff
```diff
diff --git a/crates/engine/src/smart.rs b/crates/engine/src/smart.rs
index 83dbb7697..b7789e6ab 100644
--- a/crates/engine/src/smart.rs
+++ b/crates/engine/src/smart.rs
@@ -759,7 +759,8 @@ const ASIDE: &str = ".aside";
 fn scan(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
     let Ok(entries) = std::fs::read_dir(dir) else { return (Vec::new(), Vec::new()) };
     let (mut found, mut aside) = (Vec::new(), Vec::new());
-    let legacy_aside = |name: &str| name.strip_suffix(ASIDE).is_some_and(|n| n.ends_with(".lcsp"));
+    // only the name a flat preview is looked up by (32 lowercase hex digits), plus ASIDE
+    let legacy_aside = |name: &str| name.strip_suffix(ASIDE).and_then(|n| n.strip_suffix(".lcsp")).is_some_and(preview_stem);
     for e in entries.flatten() {
         let Ok(kind) = e.file_type() else { continue };
         if kind.is_file() && e.path().extension().is_some_and(|ext| ext == "lcsp") {
@@ -779,11 +780,7 @@ fn scan(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
                 // a preview set aside has the name of a preview here, plus ASIDE
                 let (name, set_aside) = name.strip_suffix(ASIDE).map_or((name, false), |n| (n, true));
                 let Some(stem) = name.strip_suffix(".lcsp") else { continue };
-                if stem.len() == 32
-                    && stem.starts_with(shard)
-                    && stem.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
-                    && child.file_type().is_ok_and(|kind| kind.is_file())
-                {
+                if preview_stem(stem) && stem.starts_with(shard) && child.file_type().is_ok_and(|kind| kind.is_file()) {
                     if set_aside { &mut aside } else { &mut found }.push(child.path());
                 }
             }
@@ -792,6 +789,19 @@ fn scan(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
     (found, aside)
 }
 
+/// Whether `stem` is the name of a smart preview without its extension: 32 lowercase hex digits.
+fn preview_stem(stem: &str) -> bool {
+    stem.len() == 32 && stem.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
+}
+
+/// Whether the regular file at `path` starts as a smart preview does (ours, even if cut short).
+fn starts_as_preview(path: &Path) -> std::io::Result<bool> {
+    use std::io::Read;
+    let mut head = Vec::with_capacity(MAGIC.len());
+    crate::read_file::open_regular(path)?.take(MAGIC.len() as u64).read_to_end(&mut head)?;
+    Ok(head == MAGIC)
+}
+
 /// The number of smart previews in `dir` and their total size in bytes.
 pub fn stats(dir: &Path) -> (usize, u64) {
     files(dir).into_iter().fold((0usize, 0u64), |(count, bytes), path| {
@@ -834,14 +844,16 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
         let Some(name) = a.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(ASIDE)).map(|n| a.with_file_name(n)) else {
             continue;
         };
-        // a name taken again keeps the preview aside (never renamed over either file)
-        let back = match occupied(std::fs::symlink_metadata(&name)) {
-            Ok(true) => continue,
-            Ok(false) => std::fs::rename(&a, &name),
+        // a file that isn't a smart preview is left alone, whatever its name
+        let back = match starts_as_preview(&a) {
+            Ok(false) => continue,
+            Ok(true) => restore(&a, &name),
             Err(err) => Err(err),
         };
         match back {
             Ok(()) => previews.push(name),
+            // a name taken again keeps the preview aside (never renamed over either file)
+            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
             Err(err) => failed.push(format!("{}: {err}", a.display())),
         }
     }
@@ -853,7 +865,7 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
         let dst = name
             .to_str()
             .and_then(|n| n.strip_suffix(".lcsp"))
-            .filter(|stem| stem.len() == 32 && stem.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
+            .filter(|stem| preview_stem(stem))
             .map_or_else(|| to.join(name), |stem| to.join(&stem[..2]).join(name));
         // where `to` would show this very file if it were `from` by another name
         let mirror = src.strip_prefix(from).map_or_else(|_| dst.clone(), |rel| to.join(rel));
@@ -863,11 +875,12 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
                 let parent = dst.parent().unwrap_or(to);
                 // Create only the shard, never missing parent directories on an unplugged drive.
                 let prepare = if parent.is_dir() { Ok(()) } else { std::fs::create_dir(parent) };
-                prepare.and_then(|()| {
-                    if is_valid(&dst) {
+                prepare.and_then(|()| destination(&dst)).and_then(|there| {
+                    if there == Some(true) {
                         // named by content: a complete second copy already there is the same preview
                         remove_if_second_copy(&src, &[&dst])
                     } else {
+                        // nothing there, or a damaged preview we can read: replaced
                         // across drives: copied atomically (never a partial proxy at the new place)
                         // a rename onto the same file (reached through a link) succeeds and leaves `src`
                         match std::fs::rename(&src, &dst) {
@@ -889,11 +902,38 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
     (done, failed)
 }
 
+/// What Move finds at `dst`: `None` for nothing, else whether the smart preview there is complete.
+/// Anything else (a file that can't be opened, a FIFO, a socket, a folder, a link to nothing) is an
+/// error: it may be the preview itself under a name we can't read, or not ours, so it is never replaced.
+fn destination(dst: &Path) -> std::io::Result<Option<bool>> {
+    if !occupied(std::fs::symlink_metadata(dst))? {
+        return Ok(None);
+    }
+    crate::read_file::open_regular(dst)?;
+    Ok(Some(is_valid(dst)))
+}
+
+/// Put the preview set aside at `aside` back under `name`, never over a file that has that name
+/// (another session may have published the same preview meanwhile): `AlreadyExists` then, and the
+/// preview stays aside.
+fn restore(aside: &Path, name: &Path) -> std::io::Result<()> {
+    #[cfg(test)]
+    if let Some(hook) = tests::BEFORE_RESTORE.with(std::cell::Cell::get) {
+        hook(name);
+    }
+    lightcraft_catalog::safe_file::publish_new(aside, name)?;
+    // after a hard link the aside name is a second name of the restored preview
+    match std::fs::remove_file(aside) {
+        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
+        _ => Ok(()),
+    }
+}
+
 /// Remove `src` unless a file at one of `others` is `src` itself under another name → whether it
 /// was removed. Proved without any identity test, which can't recognise every second name of a
 /// folder: `src` is renamed aside inside its own folder, and a path whose file then can't be opened
-/// was `src`, which is renamed back and kept. Only a missing file proves that: any other open error
-/// renames `src` back and is reported. A path with no file needs no proof, so a plain delete costs no
+/// was `src`, which is put back and kept. Only a missing file proves that: any other open error puts
+/// `src` back and is reported. Putting back never replaces a newer file of that name ([`restore`]). A path with no file needs no proof, so a plain delete costs no
 /// extra step. A path that can't be checked, a rename that fails, or an earlier preview set aside under
 /// the same name keeps `src` and is reported.
 fn remove_if_second_copy(src: &Path, others: &[&Path]) -> std::io::Result<bool> {
@@ -921,7 +961,7 @@ fn remove_if_second_copy(src: &Path, others: &[&Path]) -> std::io::Result<bool>
         match crate::read_file::open_regular(o) {
             Ok(_) => {}
             Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => {
-                return std::fs::rename(&aside, src).map(|()| false);
+                return restore(&aside, src).map(|()| false);
             }
             Err(e) => {
                 unreadable.get_or_insert(e);
@@ -929,11 +969,11 @@ fn remove_if_second_copy(src: &Path, others: &[&Path]) -> std::io::Result<bool>
         }
     }
     if let Some(e) = unreadable {
-        std::fs::rename(&aside, src)?;
+        restore(&aside, src)?;
         return Err(e);
     }
     std::fs::remove_file(&aside).map(|()| true).inspect_err(|_| {
-        let _ = std::fs::rename(&aside, src);
+        let _ = restore(&aside, src);
     })
 }
 
diff --git a/crates/engine/src/smart/tests.rs b/crates/engine/src/smart/tests.rs
index 93880dbb6..ac4423d42 100644
--- a/crates/engine/src/smart/tests.rs
+++ b/crates/engine/src/smart/tests.rs
@@ -127,10 +127,10 @@ fn a_preview_left_aside_is_recovered_and_second_copies_still_go() {
     std::fs::create_dir_all(a.join("a1")).unwrap();
     std::fs::create_dir_all(&b).unwrap();
     let name = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1.lcsp";
-    std::fs::write(a.join("a1").join(format!("{name}{ASIDE}")), b"kept").unwrap();
+    std::fs::write(a.join("a1").join(format!("{name}{ASIDE}")), [MAGIC, b"kept"].concat()).unwrap();
     assert_eq!(stats(&a).0, 0, "a preview set aside is not counted");
     assert_eq!(migrate(&a, &b, Existing::Leave).0, 0);
-    assert_eq!(std::fs::read(a.join("a1").join(name)).unwrap(), b"kept", "renamed back");
+    assert_eq!(std::fs::read(a.join("a1").join(name)).unwrap(), [MAGIC, b"kept"].concat(), "renamed back");
     assert_eq!(stats(&a).0, 1);
     // a complete copy at the destination that is a different file: the old one goes
     let img = lightcraft_scenes::demo_library()[0].render(64, 40);
@@ -226,13 +226,13 @@ fn a_failed_recovery_is_reported() {
     std::fs::create_dir_all(&shard).unwrap();
     std::fs::create_dir_all(&b).unwrap();
     let aside = shard.join(format!("a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1.lcsp{ASIDE}"));
-    std::fs::write(&aside, b"kept").unwrap();
+    std::fs::write(&aside, [MAGIC, b"kept"].concat()).unwrap();
     std::fs::set_permissions(&shard, std::fs::Permissions::from_mode(0o555)).unwrap();
     // a privileged user renames inside a read-only folder anyway: nothing to check then
     if std::fs::write(shard.join("probe"), b"").is_err() {
         let (done, failed) = migrate(&a, &b, Existing::Leave);
         assert_eq!((done, failed.len()), (0, 1), "{failed:?}");
-        assert_eq!(std::fs::read(&aside).unwrap(), b"kept");
+        assert_eq!(std::fs::read(&aside).unwrap(), [MAGIC, b"kept"].concat());
     }
     std::fs::set_permissions(&shard, std::fs::Permissions::from_mode(0o755)).unwrap();
     let _ = std::fs::remove_dir_all(&base);
@@ -1044,3 +1044,100 @@ fn reconnected_dng_proxy(compatible: bool) {
     assert_eq!(std::fs::read(&legacy).unwrap(), bytes, "routing does not discard retained data");
     std::fs::remove_dir_all(dir).unwrap();
 }
+
+thread_local! {
+    /// Runs in [`restore`] just before a preview set aside is put back under `name` (a test hook).
+    pub(super) static BEFORE_RESTORE: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
+}
+
+/// A root file named like a preview set aside but not one (another name, or not a smart preview) is
+/// never renamed or removed; a flat preview set aside is put back (review of #6896).
+#[test]
+fn only_owned_flat_previews_set_aside_are_recovered() {
+    let base = temp("aside-flat");
+    let (a, b) = (base.join("a"), base.join("b"));
+    std::fs::create_dir_all(&a).unwrap();
+    std::fs::create_dir_all(&b).unwrap();
+    let notes = a.join("notes.lcsp.aside");
+    let foreign = a.join("d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4.lcsp.aside");
+    std::fs::write(&notes, [MAGIC, b"not ours"].concat()).unwrap();
+    std::fs::write(&foreign, b"not a preview").unwrap();
+    let name = "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5.lcsp";
+    std::fs::write(a.join(format!("{name}{ASIDE}")), [MAGIC, b"cut short"].concat()).unwrap();
+    assert_eq!(migrate(&a, &b, Existing::Leave), (0, Vec::new()));
+    assert_eq!(std::fs::read(a.join(name)).unwrap(), [MAGIC, b"cut short"].concat(), "ours is put back");
+    let (done, failed) = migrate(&a, &b, Existing::Discard);
+    assert!(failed.is_empty(), "{failed:?}");
+    assert_eq!(done, 1, "only our preview is deleted");
+    assert_eq!(std::fs::read(&notes).unwrap(), [MAGIC, b"not ours"].concat());
+    assert_eq!(std::fs::read(&foreign).unwrap(), b"not a preview");
+    assert!(!a.join("notes.lcsp").exists() && !a.join("d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4.lcsp").exists());
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Move into a folder whose same-named entry can't be opened (no permission, a FIFO, a socket):
+/// that may be the preview itself, so neither file is replaced and the failure is reported.
+#[cfg(unix)]
+#[test]
+fn move_never_replaces_a_destination_it_cannot_open() {
+    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
+    let base = temp("move-unreadable");
+    let (a, b) = (base.join("a"), base.join("b"));
+    std::fs::create_dir_all(&a).unwrap();
+    std::fs::create_dir_all(&b).unwrap();
+    let mut names = vec!["2.lcsp"];
+    let _listener = std::os::unix::net::UnixListener::bind(b.join("2.lcsp")).unwrap();
+    if std::process::Command::new("mkfifo").arg(b.join("4.lcsp")).status().is_ok_and(|s| s.success()) {
+        names.push("4.lcsp");
+    }
+    let locked = b.join("1.lcsp");
+    std::fs::write(&locked, b"other account").unwrap();
+    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
+    // a privileged user reads the locked file anyway: a readable damaged preview is replaced then
+    if std::fs::File::open(&locked).is_err() {
+        names.push("1.lcsp");
+    }
+    for name in &names {
+        std::fs::write(a.join(name), b"preview").unwrap();
+    }
+    let (tx, rx) = std::sync::mpsc::channel();
+    let (from, to) = (a.clone(), b.clone());
+    std::thread::spawn(move || tx.send(migrate(&from, &to, Existing::Move)));
+    let (done, failed) = rx.recv_timeout(std::time::Duration::from_secs(60)).expect("migrate never waits on a FIFO");
+    assert_eq!((done, failed.len()), (0, names.len()), "{failed:?}");
+    for name in &names {
+        assert_eq!(std::fs::read(a.join(name)).unwrap(), b"preview", "{name} kept under its name");
+    }
+    assert!(std::fs::symlink_metadata(b.join("2.lcsp")).unwrap().file_type().is_socket());
+    if names.contains(&"4.lcsp") {
+        assert!(std::fs::symlink_metadata(b.join("4.lcsp")).unwrap().file_type().is_fifo());
+    }
+    if names.contains(&"1.lcsp") {
+        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
+        assert_eq!(std::fs::read(&locked).unwrap(), b"other account");
+    }
+    assert!(scan(&a).1.is_empty(), "nothing left aside");
+    let _ = std::fs::remove_dir_all(&base);
+}
+
+/// Another session publishes the preview while it is set aside: putting it back never replaces the
+/// newer file; the older one stays aside and the failure is reported (review of #6896).
+#[test]
+fn a_preview_published_while_one_is_aside_is_never_replaced() {
+    let base = temp("aside-race");
+    let from = base.join("from");
+    std::fs::create_dir_all(from.join("sub")).unwrap();
+    std::fs::create_dir_all(from.join("a1")).unwrap();
+    let src = from.join("a1").join("a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1.lcsp");
+    std::fs::write(&src, b"older").unwrap();
+    BEFORE_RESTORE.with(|hook| hook.set(Some(|name: &Path| std::fs::write(name, b"newer").unwrap())));
+    // the same folder by another name: the probe finds the preview gone, so it is put back
+    let (done, failed) = migrate(&from, &from.join("sub").join(".."), Existing::Discard);
+    BEFORE_RESTORE.with(|hook| hook.set(None));
+    assert_eq!((done, failed.len()), (0, 1), "{failed:?}");
+    assert_eq!(std::fs::read(&src).unwrap(), b"newer", "the newer preview is kept");
+    let (_, aside) = scan(&from);
+    assert_eq!(aside.len(), 1);
+    assert_eq!(std::fs::read(&aside[0]).unwrap(), b"older", "the older one is kept aside");
+    let _ = std::fs::remove_dir_all(&base);
+}
```

# #6896 r4: two one-line fixes on r3

Branch: claude/6896-r4, head 04f9a0f5b (one commit)
Base: upstream/main cc863a3bb. claude/6896-r3 (2fe2c81ac) rebased onto it; the only conflict was
docs/whats-new.md (another Unreleased entry at the same spot), resolved by keeping both entries.

What changed against 2fe2c81ac (apart from the rebase)
1. remove_if_second_copy: only NotFound or NotADirectory when reopening the destination proves it was
   the preview itself (rename back, keep, not counted). Any other open error renames the preview back
   and returns that error, so it lands in `failed` and is reported.
2. Move, rename to an invalid destination: a rename that succeeds but leaves the source in place (the
   same file through a linked folder) returns Ok(false), not counted as moved.
Commit message updated for both. Nothing else from the review; crash recovery unchanged.

Tests
- New smart/tests.rs an_unreadable_destination_is_reported_not_taken_for_the_same_file (unix): Delete
  into a separate folder with a same-named file that can't be opened: a chmod 000 file (only when the
  user really can't read it, i.e. not root) and a Unix socket (can't be opened even by root). Expects
  nothing done, one failure per file, the previews kept under their names, nothing aside.
- Extended migrate_to_the_same_folder_by_another_name_keeps_every_preview: the count equals the
  number of previews that left their path (only the legacy one, filed into its shard on Move).
Reverted checks: fix 1 reverted -> the new test fails (left (0, 0), right (0, 1) as root; (0, 2) as
nobody, which also exercises the permission case; the fixed build passes as nobody). Fix 2 reverted ->
the alias test fails (done 2, left 1).

Checks (RUST_TEST_THREADS=2)
Ran and passed: cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings;
cargo test -p lightcraft-engine --lib (4122 passed, 12 ignored); cargo xtask layers; cargo xtask wasm
(after rustup target add wasm32-unknown-unknown; warnings only in files not touched).
PR #6895 (b05df3d32): merged into this head locally without conflicts; on the merged tree
cargo test -p lightcraft-engine --lib smart built and passed (130 passed). The merge was not pushed.
Not run: xtask ci --quick, roots, assets, parity; full engine suite on the merged tree; ui-egui, mcp,
cli tests; Windows and macOS legs; a real network share.

Exact diff against 2fe2c81ac apart from the rebase (git diff d927fb581 04f9a0f5b, where d927fb581 is
the plain rebase):

```diff
diff --git a/crates/engine/src/smart.rs b/crates/engine/src/smart.rs
index 63d71e1bb..c80c0b6f6 100644
--- a/crates/engine/src/smart.rs
+++ b/crates/engine/src/smart.rs
@@ -864,7 +864,8 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
                         remove_if_second_copy(&src, &[&dst])
                     } else {
                         // across drives: copied atomically (never a partial proxy at the new place)
-                        std::fs::rename(&src, &dst).map(|()| true).or_else(|_| {
+                        // a rename onto the same file (reached through a link) succeeds and leaves `src`
+                        std::fs::rename(&src, &dst).map(|()| std::fs::symlink_metadata(&src).is_err()).or_else(|_| {
                             std::fs::read(&src)
                                 .and_then(|b| lightcraft_catalog::safe_file::write_atomic(&dst, &b))
                                 .and_then(|()| remove_if_second_copy(&src, &[&dst]))
@@ -885,8 +886,9 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
 /// Remove `src` unless a file at one of `others` is `src` itself under another name → whether it
 /// was removed. Proved without any identity test, which can't recognise every second name of a
 /// folder: `src` is renamed aside inside its own folder, and a path whose file then can't be opened
-/// was `src`, which is renamed back and kept. A path with no file needs no proof, so a plain delete
-/// costs no extra step. A rename that fails keeps `src` and is reported.
+/// was `src`, which is renamed back and kept. Only a missing file proves that: any other open error
+/// renames `src` back and is reported. A path with no file needs no proof, so a plain delete costs no
+/// extra step. A rename that fails keeps `src` and is reported.
 fn remove_if_second_copy(src: &Path, others: &[&Path]) -> std::io::Result<bool> {
     let present: Vec<&Path> = others.iter().copied().filter(|o| o.exists()).collect();
     if present.is_empty() {
@@ -897,8 +899,21 @@ fn remove_if_second_copy(src: &Path, others: &[&Path]) -> std::io::Result<bool>
     let aside = PathBuf::from(aside);
     std::fs::rename(src, &aside)?;
     // an open asks the server, where a cached file status could still show the old name
-    if present.iter().any(|o| std::fs::File::open(o).is_err()) {
-        return std::fs::rename(&aside, src).map(|()| false);
+    let mut unreadable = None;
+    for o in &present {
+        match std::fs::File::open(o) {
+            Ok(_) => {}
+            Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => {
+                return std::fs::rename(&aside, src).map(|()| false);
+            }
+            Err(e) => {
+                unreadable.get_or_insert(e);
+            }
+        }
+    }
+    if let Some(e) = unreadable {
+        std::fs::rename(&aside, src)?;
+        return Err(e);
     }
     std::fs::remove_file(&aside).map(|()| true).inspect_err(|_| {
         let _ = std::fs::rename(&aside, src);
diff --git a/crates/engine/src/smart/tests.rs b/crates/engine/src/smart/tests.rs
index fd72e1630..7c043ab2f 100644
--- a/crates/engine/src/smart/tests.rs
+++ b/crates/engine/src/smart/tests.rs
@@ -98,8 +98,11 @@ fn migrate_to_the_same_folder_by_another_name_keeps_every_preview() {
             std::fs::write(path, bytes).unwrap();
         }
         let before = stats(&from);
-        let (_, failed) = migrate(&from, &alias, what);
+        let (done, failed) = migrate(&from, &alias, what);
         assert!(failed.is_empty(), "{what:?}: {failed:?}");
+        // only a legacy preview filed into its shard has left its place, and only that is counted
+        let left = files.iter().filter(|(path, _)| !path.exists()).count();
+        assert_eq!(done, left, "{what:?}: a preview still in place is not counted as moved or deleted");
         assert_eq!(stats(&from), before, "{what:?}: every preview is still in the folder");
         let (_, aside) = scan(&from);
         assert!(aside.is_empty(), "{what:?}: nothing left aside: {aside:?}");
@@ -142,6 +145,38 @@ fn a_preview_left_aside_is_recovered_and_second_copies_still_go() {
     let _ = std::fs::remove_dir_all(&base);
 }
 
+/// Delete them into a separate folder whose same-named file can't be read: that is no proof of the
+/// same file, so the preview is kept and the failure reported (not silently skipped).
+#[cfg(unix)]
+#[test]
+fn an_unreadable_destination_is_reported_not_taken_for_the_same_file() {
+    use std::os::unix::fs::PermissionsExt;
+    let base = temp("unreadable");
+    let (a, b) = (base.join("a"), base.join("b"));
+    std::fs::create_dir_all(&a).unwrap();
+    std::fs::create_dir_all(&b).unwrap();
+    let locked = b.join("1.lcsp");
+    std::fs::write(&locked, b"other account").unwrap();
+    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
+    // a socket can't be opened even by a privileged user, who reads the locked file anyway
+    let socket = b.join("2.lcsp");
+    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
+    let mut names = vec!["2.lcsp"];
+    if std::fs::File::open(&locked).is_err() {
+        names.push("1.lcsp");
+    }
+    for name in &names {
+        std::fs::write(a.join(name), b"preview").unwrap();
+    }
+    let (done, failed) = migrate(&a, &b, Existing::Discard);
+    assert_eq!((done, failed.len()), (0, names.len()), "{failed:?}");
+    for name in &names {
+        assert_eq!(std::fs::read(a.join(name)).unwrap(), b"preview", "{name} kept under its name");
+    }
+    assert!(scan(&a).1.is_empty(), "nothing left aside");
+    let _ = std::fs::remove_dir_all(&base);
+}
+
 #[test]
 fn damaged_proxies_are_invalid_and_never_kept_over_good_ones() {
     let base = temp("valid");
```

Draft PR
Title: Smart Previews folder: never delete a preview the new folder holds only under another name

Body:
Fixes #6896

Choosing the Smart Previews folder already in use under another name (a link to it or to the library,
a `..` spelling, a share under another server name) deleted its previews: with Move them each preview
found itself at the destination and was removed as "already moved"; with Delete them the folder that
stays in use was emptied.

- `smart::migrate` removes a preview from the old folder only once it has shown that the new folder
  holds a separate copy, without testing folder identity: it renames the preview aside in its own
  folder and opens the destination again. If that file is now missing, it was the same file, so the
  preview is renamed back and kept (not counted). Any other error opening the destination also puts
  the preview back and is reported. The extra step runs only where a file exists at the destination;
  Delete also checks the place where the old folder's own layout would show the preview in the new one.
- A move whose rename leaves the preview in place (the same file through a linked folder) is not
  counted as moved. A failed rename keeps the preview and is reported.
- A crash between the steps can leave a preview renamed to `*.lcsp.aside` in the old folder: it is not
  counted or deleted, and the next folder change puts it back under its name if that is still free.
- `library.smartPreviewsLocation` still skips the move when the system recognises the same folder, and
  refuses an invalid `existing` first. The chosen name is saved as before.

Tested: migrate into the folder in use under a `..` name (Move and Delete, sharded, legacy and damaged
previews: all kept, only real moves counted); a destination file that can't be opened is reported and
the preview kept; a crash-left aside file is recovered; a real second copy is still removed; the
command with a link to the folder or the library, a `..` spelling, shards of a new folder linked to
the ones in use, and nested folders. The alias, linked-shard and unreadable-destination tests fail
without the change.

Merges with #6895 without conflicts; the smart tests pass on the merged tree.

Checks: fmt, clippy -D warnings --all-targets for lightcraft-engine, engine lib tests, xtask layers and
wasm. Not run: ui-egui, mcp and cli tests, the Windows and macOS legs, a real network share.

# PR 6934, review round c2

Branch: claude/6934-c2
Head: 52e153a94 (one commit on the PR head)
Base: d2430cbed938c8deddd3c5663e258d67d4dbb996 (PR head, fix/issue-6896; not rebased, main not merged)

## What was decided
Thread PRRT_kwDOU1ac_M7JE8d1 is real, and nit 1 of claude/report-6931-6934-review has the same root: recovery
treated any taken name as "leave the preview aside" and said nothing. Two crashes leave the name taken by our own
unfinished step: (a) without hard links (FAT/exFAT, some shares) safe_file::publish_new claims the name with an empty
file and then renames; a crash in between left the empty file, Move then moved the empty file and reported success
while the real preview stayed aside where no reader looks; (b) a crash after the hard link and before the aside
name's removal left two names of one file, aside for good, and every later Move/Discard of it failed with "a
preview set aside earlier is in the way".
A true no-replace rename on a volume without hard links needs a platform call std does not offer (and unsafe/FFI is
not allowed here), so the fix makes recovery finish the job instead.
Fix (crates/engine/src/smart.rs): new recover(), used by migrate's recovery loop instead of restore():
- name free: restore() as before (hard link, else placeholder + rename).
- name taken by something that is not a regular file (a link, a folder): never touched, reported.
- name is the same file (identity) or holds a complete preview (is_valid): the aside name is a spare and is removed.
- name holds no complete preview (the empty placeholder, a damaged preview) and the aside copy is complete: the aside
  copy is renamed over it.
- otherwise both stay and the failure is reported (it was silently ignored).
A complete preview under the name is never replaced. A preview published under the name between the check and the
rename has the same content name, so nothing is lost (stated in the doc comment). A crash at any other step
(after remove_if_second_copy's rename aside, during the new rename) leaves either a free name or a state recover()
handles on the next change of folder. A name already listed by the scan is not pushed twice.

## Tests (RUST_TEST_THREADS=2)
New, in crates/engine/src/smart/tests.rs:
- recovery_interrupted_by_a_crash_is_finished_by_the_next_change_of_folder: aside complete preview with (1) an empty
  file under the name and hard links disabled (safe_file::without_hard_links), (2) the name a hard link of the aside
  file. Leave puts the preview under its name with nothing aside and no failure; Move then moves the complete preview.
- a_name_taken_again_is_kept_and_the_aside_copy_settled: a complete preview under the name is kept and the complete
  copy aside removed; a damaged aside with an empty file under the name is reported and both kept.
Revert check: smart.rs reset to d2430cbed with the new tests kept, both FAILED (tests.rs:1168, the empty file stayed
under the name; tests.rs:1193, the spare stayed aside); restored, both pass. Existing recovery tests unchanged and pass.

## Checks
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (clean);
cargo test -p lightcraft-engine --lib filtered "smart" (123 passed) and the full engine lib suite: 4129 passed, 0 failed, 12 ignored.
Not run: wasm check (no wasm32 target here; no target-specific code), cargo xtask ci, other crates, Windows/macOS.

## Thread replies
- PRRT_kwDOU1ac_M7JE8d1: Fixed in recovery. A taken name is now settled: if it holds the preview itself or a complete preview, the spare aside copy goes; if it holds the empty placeholder or a damaged preview and the aside copy is complete, that copy replaces it; otherwise the failure is reported. A complete preview is never replaced. Tests cover both crash points.
- Review nit (aside stuck when the name is taken): settled by the same change; a crash between the hard link and the removal, or a complete preview under the name, no longer leaves the preview aside or blocks later moves.

## PR title/body
No change needed. If the body says a preview set aside is put back "only if the name is still free", add: "If a
crash left the name taken by the preview itself, by a complete preview or by an empty placeholder, the next change
of folder finishes the recovery; anything else is reported."

## Follow-ups
- Review nit 2 and 3 stand as narrow windows (a preview build's atomic rename landing between the placeholder and the
  rename; Move's main rename after destination() == None): same content-named preview, nothing lost.

## Diff
```diff
diff --git a/crates/engine/src/smart.rs b/crates/engine/src/smart.rs
index b7789e6ab..ec398bdab 100644
--- a/crates/engine/src/smart.rs
+++ b/crates/engine/src/smart.rs
@@ -847,13 +847,13 @@ pub fn migrate(from: &Path, to: &Path, what: Existing) -> (usize, Vec<String>) {
         // a file that isn't a smart preview is left alone, whatever its name
         let back = match starts_as_preview(&a) {
             Ok(false) => continue,
-            Ok(true) => restore(&a, &name),
+            Ok(true) => recover(&a, &name),
             Err(err) => Err(err),
         };
         match back {
-            Ok(()) => previews.push(name),
-            // a name taken again keeps the preview aside (never renamed over either file)
-            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
+            Ok(()) if !previews.contains(&name) => previews.push(name),
+            Ok(()) => {}
+            // the preview stays aside, and the next change of folder tries again
             Err(err) => failed.push(format!("{}: {err}", a.display())),
         }
     }
@@ -929,6 +929,39 @@ fn restore(aside: &Path, name: &Path) -> std::io::Result<()> {
     }
 }
 
+/// Recovery of the preview a crash left set aside at `aside`: afterwards `name` holds it, or the
+/// error says why not and it stays aside. A free name gets it back ([`restore`]). A name already
+/// taken is never replaced by a complete preview: when it is the preview itself (a crash between
+/// the hard link and the removal in [`restore`]) or a complete preview (the same content, published
+/// again meanwhile), the aside name is a spare and goes. A name that holds no complete preview
+/// (the empty file a crash leaves in the fallback of [`restore`] on a volume without hard links, or
+/// a damaged preview) is replaced by the aside preview only when that one is complete. A preview
+/// published under the name after that check has the same content, so the rename loses nothing.
+fn recover(aside: &Path, name: &Path) -> std::io::Result<()> {
+    match restore(aside, name) {
+        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
+        done => return done,
+    }
+    let in_the_way = || {
+        let msg = format!("{} is taken by a file that is not a complete preview, and the one set aside is not complete either", name.display());
+        std::io::Error::new(std::io::ErrorKind::AlreadyExists, msg)
+    };
+    // a link, folder or anything else that is not a regular file of its own is never touched
+    if !std::fs::symlink_metadata(name)?.is_file() {
+        return Err(in_the_way());
+    }
+    if lightcraft_catalog::safe_file::same_file_identity(aside, name) == Some(true) || is_valid(name) {
+        return match std::fs::remove_file(aside) {
+            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
+            _ => Ok(()),
+        };
+    }
+    if !is_valid(aside) {
+        return Err(in_the_way());
+    }
+    std::fs::rename(aside, name)
+}
+
 /// Remove `src` unless a file at one of `others` is `src` itself under another name → whether it
 /// was removed. Proved without any identity test, which can't recognise every second name of a
 /// folder: `src` is renamed aside inside its own folder, and a path whose file then can't be opened
diff --git a/crates/engine/src/smart/tests.rs b/crates/engine/src/smart/tests.rs
index ac4423d42..7661f4d05 100644
--- a/crates/engine/src/smart/tests.rs
+++ b/crates/engine/src/smart/tests.rs
@@ -1141,3 +1141,62 @@ fn a_preview_published_while_one_is_aside_is_never_replaced() {
     assert_eq!(std::fs::read(&aside[0]).unwrap(), b"older", "the older one is kept aside");
     let _ = std::fs::remove_dir_all(&base);
 }
+
+/// A crash during recovery leaves the name of a preview set aside taken: by an empty file (the
+/// fallback without hard links claims the name before the rename), or by the preview itself (after
+/// the hard link, before the aside name is removed). The next change of folder finishes the
+/// recovery: the complete preview ends up under its name and moves, nothing stays aside, and an
+/// empty file never moves in its place (review of #6896).
+#[test]
+fn recovery_interrupted_by_a_crash_is_finished_by_the_next_change_of_folder() {
+    let good = encode(&lightcraft_scenes::demo_library()[0].render(64, 40), None).unwrap();
+    let name = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1.lcsp";
+    for (case, hard_links) in [("placeholder", false), ("same file", true)] {
+        let base = temp(&format!("aside-crash-{hard_links}"));
+        let (a, b) = (base.join("a"), base.join("b"));
+        std::fs::create_dir_all(a.join("a1")).unwrap();
+        std::fs::create_dir_all(&b).unwrap();
+        let aside = a.join("a1").join(format!("{name}{ASIDE}"));
+        std::fs::write(&aside, &good).unwrap();
+        if hard_links {
+            std::fs::hard_link(&aside, a.join("a1").join(name)).unwrap();
+        } else {
+            std::fs::write(a.join("a1").join(name), b"").unwrap();
+        }
+        let _no_links = (!hard_links).then(lightcraft_catalog::safe_file::without_hard_links);
+        assert_eq!(migrate(&a, &b, Existing::Leave), (0, Vec::new()), "{case}");
+        assert_eq!(std::fs::read(a.join("a1").join(name)).unwrap(), good, "{case}: the preview is under its name");
+        assert!(scan(&a).1.is_empty(), "{case}: nothing left aside");
+        assert_eq!(migrate(&a, &b, Existing::Move), (1, Vec::new()), "{case}");
+        assert_eq!(std::fs::read(b.join("a1").join(name)).unwrap(), good, "{case}: the complete preview moved");
+        assert!(scan(&a).1.is_empty(), "{case}: nothing left aside");
+        let _ = std::fs::remove_dir_all(&base);
+    }
+}
+
+/// A name taken by a complete preview keeps it, and the copy set aside goes; a damaged preview set
+/// aside never replaces a damaged one under the name, and is reported instead (review of #6896).
+#[test]
+fn a_name_taken_again_is_kept_and_the_aside_copy_settled() {
+    let library = lightcraft_scenes::demo_library();
+    let (newer, older) = (encode(&library[0].render(64, 40), None).unwrap(), encode(&library[1].render(64, 40), None).unwrap());
+    let name = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1.lcsp";
+    let base = temp("aside-taken");
+    let (a, b) = (base.join("a"), base.join("b"));
+    std::fs::create_dir_all(a.join("a1")).unwrap();
+    std::fs::create_dir_all(&b).unwrap();
+    let (aside, there) = (a.join("a1").join(format!("{name}{ASIDE}")), a.join("a1").join(name));
+    std::fs::write(&aside, &older).unwrap();
+    std::fs::write(&there, &newer).unwrap();
+    assert_eq!(migrate(&a, &b, Existing::Leave), (0, Vec::new()));
+    assert_eq!(std::fs::read(&there).unwrap(), newer, "the complete preview under the name is kept");
+    assert!(scan(&a).1.is_empty(), "the spare copy set aside is gone");
+    // both damaged: neither is taken for the other, both stay and the failure is reported
+    let damaged = [MAGIC, b"cut short"].concat();
+    std::fs::write(&aside, &damaged).unwrap();
+    std::fs::write(&there, b"").unwrap();
+    let (done, failed) = migrate(&a, &b, Existing::Leave);
+    assert_eq!((done, failed.len()), (0, 1), "{failed:?}");
+    assert_eq!((std::fs::read(&aside).unwrap(), std::fs::read(&there).unwrap()), (damaged, Vec::new()));
+    let _ = std::fs::remove_dir_all(&base);
+}
```

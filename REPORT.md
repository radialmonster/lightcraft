# #5354: Import review allocates per candidate on every frame

Branch: claude/5354-fix
Head: 1460851790b200178070f9f2c1a824c4d50e23bf
Base: upstream/main c652b3c1184ce43b6fe732079e085d4a545ceb46 (one commit on top)

Rechecked first: no open PR covers it (searched "import review", "5354" and nearby terms; #6892 reworks the import screen but is a different feature). #5354 is split from #5349 because #5349 is already covered by open PR #2414 (see claude/report-5349).

## Root cause
The dialog host (crates/ui-egui/src/dialogs.rs:514-515) clones the open dialog twice every frame (`app.ui.dialog.clone()`, `at_start = dlg.clone()`), compares it with the clone at the end (:842) and stores the clone back (:853). For the import review that copied the whole candidate list (every path, name, format, capture date and note) twice a frame and walked it once more to compare. The measuring pass (body.rs:165) cloned it again. On top of that, the body counted checked files with `selected_paths().len()` (a copy of every checked path, done twice: body.rs:212 and the OK label in dialogs.rs:1028), and the file type buttons built an upper-cased String per candidate for `file_types()` and again per type for `type_checked()`.

## Change
- `ImportDialog::candidates` is an `Arc<Vec<ImportCandidate>>`: the scan's list is never changed after the review opens, so clones share it, and `ImportCandidate` now derives `Eq` so the equality check sees the same allocation at once.
- `ImportDialog::selected_count()` counts what `selected_paths()` would return without copying paths; the review's "n selected" line and the Import button use it.
- `file_type` returns a `Cow<str>`: borrowed when the format or extension is already upper-case ASCII, so the common case builds no string. `file_types()` allocates once per distinct type.
- What's New line, as neighbouring performance fixes have.

## Measured (20,000 candidates, headless frames, release build, 4-core container; scratch harness, not committed)
- Before: about 59 ms per frame (two runs: 60.4, 58.5). A 20-file review: 9.3 ms.
- After: about 17 ms per frame (18.4, 17.6, 16.5). A 20-file review: 9.3 ms.
- After: cloning the dialog twice and comparing takes about 2 µs; `dup_counts` 0.14 ms; count + file types + per-type checks 0.65 ms. The rest of the 17 ms is drawing the cells on screen (the 20,000-file grid shows more cells than the 20-file one).

## Tests
- `tests::import_review_frame::a_frame_of_the_import_review_keeps_its_file_list_in_place` (new): the review's candidate list is the same allocation after frames. Fails without the change (reverted the four source files, kept the test: FAILED at import_review_frame.rs:27), passes with it.
- `dialogs::import::tests::the_reviews_counts_and_types_agree_with_the_paths_over_random_edits` (new): over 40 random reviews (mixed-case formats and extensions, JPEG/TIFF, non-ASCII, empty formats, duplicates, errors, browsed, trashed, restore-refused) and 30 random edits each (click, Shift-click, type toggle, transfer, Recently Deleted choice), `selected_count` equals `selected_paths().len()`, and `file_types` / `type_checked` equal the old allocating way of working them out. Compares answers, no timing. It needs the new `selected_count`, so it does not compile without the change.

## Checks
Ran:
- cargo fmt --check for lightcraft-engine and lightcraft-ui-egui: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: only the 20 known `drop_non_drop` errors in untouched ui-egui test files (icon_button_tests.rs, tests_text_button.rs, etc.); nothing in changed files.
- cargo test --release -p lightcraft-ui-egui --lib import (RUST_TEST_THREADS=2): 271 passed, 1 ignored.
- cargo test --release -p lightcraft-engine --lib import (RUST_TEST_THREADS=2): 523 passed, 1 ignored.
- cargo xtask wasm: passes (warnings only, none in changed files).
Not run: cargo xtask ci --quick and the full ui-egui and engine suites (ui-egui's full suite runs out of memory here; tests were run in the release profile, filtered to "import"). layers/assets/parity not run (no dependency, asset or tracker change). The app was not run by hand.

## Follow-ups (not in this change)
- crates/ui-egui/src/dialogs/import/body.rs:739 `candidate_cell` clones the candidate per visible cell per frame (tens of cells, not per file: minor).
- crates/ui-egui/src/panels/bursts.rs:269 `selection.state_of` per burst cell is the #5349 linear scan in a view #2414 does not reach.

## Draft PR
Title: Import review: share the file list instead of copying it every frame

Body:
Fixes #5354

## Problem
The dialog host clones the open dialog twice every frame and compares it with the clone. For the import review that copied the whole list of scanned files (every path, name and format) twice a frame and walked it again to compare. The review also counted the checked files by copying their paths, twice a frame, and its file type buttons built an upper-case string per file for every type.

## Change
- `ImportDialog::candidates` is shared behind an `Arc`: the list never changes after the scan, so the per-frame clones share it, and `ImportCandidate` derives `Eq` so the comparison sees the same allocation at once.
- `ImportDialog::selected_count()` counts the files an import would take without copying paths; the "n selected" line and the Import button use it.
- A file's type is borrowed when its format or extension is already upper case, so grouping by type builds one string per type, not per file.

With 20,000 files listed, a headless frame of the review went from about 59 ms to about 17 ms in a release build (a 20-file review takes 9.3 ms either way). What is left is drawing the cells on screen.

## Tests
- `a_frame_of_the_import_review_keeps_its_file_list_in_place` fails without the change.
- `the_reviews_counts_and_types_agree_with_the_paths_over_random_edits` checks that the new count and file types give the same answers as the old ones over random reviews and edits.

Ran: fmt, clippy -D warnings --all-targets on the two crates (only the known drop_non_drop errors in untouched test files), the ui-egui and engine lib tests filtered to "import", and the wasm check. Not run: the full ui-egui suite.

## Exact diff
```diff
diff --git a/crates/engine/src/import/types.rs b/crates/engine/src/import/types.rs
index 85b913ece..8556fa9bc 100644
--- a/crates/engine/src/import/types.rs
+++ b/crates/engine/src/import/types.rs
@@ -171,7 +171,7 @@ impl Organize {
 }
 
 /// A file found by [`scan`], for the import review.
-#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
+#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
 #[serde(default, rename_all = "camelCase")]
 pub struct ImportCandidate {
     pub path: String,
diff --git a/crates/ui-egui/src/dialogs.rs b/crates/ui-egui/src/dialogs.rs
index e66904887..7532caeed 100644
--- a/crates/ui-egui/src/dialogs.rs
+++ b/crates/ui-egui/src/dialogs.rs
@@ -1025,7 +1025,7 @@ fn photos_ok_label(verb: &str, n: usize) -> String {
 /// Recently Deleted is restored, not moved (its files stay where they are), so Move counts those apart:
 /// "Move 2 Photos · Restore 1 Photo", or "Restore 1 Photo" when nothing is left to move.
 fn import_ok_label(opts: &crate::import::ImportDialog) -> String {
-    let n = opts.selected_paths().len();
+    let n = opts.selected_count();
     if !(opts.copy && opts.move_files) {
         return photos_ok_label("Import", n);
     }
diff --git a/crates/ui-egui/src/dialogs/import.rs b/crates/ui-egui/src/dialogs/import.rs
index 8805f12d6..24a74ee6d 100644
--- a/crates/ui-egui/src/dialogs/import.rs
+++ b/crates/ui-egui/src/dialogs/import.rs
@@ -95,7 +95,9 @@ pub(super) fn folder_param(template: &str) -> Result<String, String> {
 pub struct ImportDialog {
     /// The files / folders that were scanned (shown as the source).
     pub sources: Vec<String>,
-    pub candidates: Vec<ImportCandidate>,
+    /// The scan's files. Shared, not copied: the dialog host clones and compares the whole dialog every frame, and a
+    /// review can list tens of thousands of files.
+    pub candidates: std::sync::Arc<Vec<ImportCandidate>>,
     pub checked: Vec<bool>,
     /// Copy into the library (else add in place).
     pub copy: bool,
@@ -160,25 +162,32 @@ pub struct ImportDialog {
 }
 
 /// A candidate's file type, as the review groups them: its format, or its extension when the
-/// probe named none (`JPEG` and `JPG` are one type).
-fn file_type(c: &ImportCandidate) -> String {
+/// probe named none (`JPEG` and `JPG` are one type). Borrowed when the name is already upper case, so the review,
+/// which asks for every candidate's type each frame, builds no string per file.
+fn file_type(c: &ImportCandidate) -> std::borrow::Cow<'_, str> {
+    use std::borrow::Cow;
     let f = if c.format.trim().is_empty() {
-        std::path::Path::new(&c.path).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()
+        std::path::Path::new(&c.path).extension().and_then(|e| e.to_str()).unwrap_or_default()
     } else {
-        c.format.clone()
+        c.format.as_str()
     };
-    match f.trim().to_uppercase().as_str() {
-        "JPEG" => "JPG".into(),
-        "TIFF" => "TIF".into(),
-        "" => "?".into(),
-        other => other.to_string(),
+    let f = f.trim();
+    if f.is_empty() {
+        return Cow::Borrowed("?");
+    }
+    let upper: Cow<'_, str> =
+        if f.is_ascii() && !f.bytes().any(|b| b.is_ascii_lowercase()) { Cow::Borrowed(f) } else { Cow::Owned(f.to_uppercase()) };
+    match upper.as_ref() {
+        "JPEG" => Cow::Borrowed("JPG"),
+        "TIFF" => Cow::Borrowed("TIF"),
+        _ => upper,
     }
 }
 
 impl ImportDialog {
     pub fn new(candidates: Vec<ImportCandidate>) -> Self {
         let checked = candidates.iter().map(|c| c.duplicate.is_none() && c.error.is_none() && c.restore_refused.is_none()).collect();
-        ImportDialog { candidates, checked, on_deleted: "restore".into(), ..Default::default() }
+        ImportDialog { candidates: std::sync::Arc::new(candidates), checked, on_deleted: "restore".into(), ..Default::default() }
     }
 
     /// Whether the library the scan was made in is still the open one (a review that names none counts).
@@ -255,8 +264,14 @@ impl ImportDialog {
     /// The file types among the candidates (`ARW`, `JPG`…, upper case, sorted) and how many of each.
     pub fn file_types(&self) -> Vec<(String, usize)> {
         let mut types: std::collections::BTreeMap<String, usize> = Default::default();
-        for c in &self.candidates {
-            *types.entry(file_type(c)).or_default() += 1;
+        for c in self.candidates.iter() {
+            let ty = file_type(c);
+            match types.get_mut(ty.as_ref()) {
+                Some(n) => *n += 1,
+                None => {
+                    types.insert(ty.into_owned(), 1);
+                }
+            }
         }
         types.into_iter().collect()
     }
@@ -327,6 +342,10 @@ impl ImportDialog {
         let checked = self.checked.iter().enumerate().filter(|(i, on)| **on && self.importable(*i));
         checked.filter(|(i, _)| restoring && self.is_trashed(*i)).count()
     }
+    /// How many files the import would take: [`ImportDialog::selected_paths`]'s length, without copying a path.
+    pub fn selected_count(&self) -> usize {
+        self.checked.iter().enumerate().filter(|(i, on)| **on && *i < self.candidates.len() && self.importable(*i)).count()
+    }
     pub fn selected_paths(&self) -> Vec<String> {
         self.candidates
             .iter()
@@ -419,7 +438,7 @@ mod tests {
     #[test]
     fn a_browsed_photo_is_importable_only_when_adding_in_place() {
         let mut d = dialog();
-        d.candidates[5].local = true;
+        std::sync::Arc::make_mut(&mut d.candidates)[5].local = true;
         assert!(d.is_browsed(5) && d.importable(5));
         assert_eq!(dup_counts(&d), (0, 1, 0), "adding in place: not skipped");
         d.copy = true;
@@ -429,8 +448,8 @@ mod tests {
         assert!(!d.is_browsed(3), "a duplicate isn't browsed");
         // its library twin is in Recently Deleted: still offered in place ("Import as new" brings it in), never copied
         d.copy = false;
-        d.candidates[4].local = true;
-        d.candidates[4].duplicate = Some("content".into());
+        std::sync::Arc::make_mut(&mut d.candidates)[4].local = true;
+        std::sync::Arc::make_mut(&mut d.candidates)[4].duplicate = Some("content".into());
         d.set_trashed(vec![false, false, false, false, true, false]);
         assert!(d.importable(4));
         d.copy = true;
@@ -573,10 +592,10 @@ mod tests {
     fn copies_within_the_source_are_not_counted_as_in_the_library() {
         let mut d = dialog();
         assert_eq!(dup_counts(&d), (0, 1, 0), "same bytes as an earlier file, no library photo");
-        d.candidates[4].duplicate = Some("content".into());
-        d.candidates[4].existing = Some(7);
-        d.candidates[5].duplicate = Some("path".into());
-        d.candidates[5].existing = Some(8);
+        std::sync::Arc::make_mut(&mut d.candidates)[4].duplicate = Some("content".into());
+        std::sync::Arc::make_mut(&mut d.candidates)[4].existing = Some(7);
+        std::sync::Arc::make_mut(&mut d.candidates)[5].duplicate = Some("path".into());
+        std::sync::Arc::make_mut(&mut d.candidates)[5].existing = Some(8);
         assert_eq!(dup_counts(&d), (2, 1, 0));
     }
 
@@ -606,6 +625,76 @@ mod tests {
         assert_eq!(d.checked, [true, true, false, true, false]);
     }
 
+    /// The type a file is grouped under, worked out the plain way: [`file_type`] must give the same answer without a
+    /// string per file.
+    fn file_type_plainly(c: &ImportCandidate) -> String {
+        let f = if c.format.trim().is_empty() {
+            std::path::Path::new(&c.path).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()
+        } else {
+            c.format.clone()
+        };
+        match f.trim().to_uppercase().as_str() {
+            "JPEG" => "JPG".into(),
+            "TIFF" => "TIF".into(),
+            "" => "?".into(),
+            other => other.to_string(),
+        }
+    }
+
+    /// The counts and file types the review shows every frame give the same answers as the plain ways of working them
+    /// out, over random reviews and random edits (clicks, Shift-clicks, type toggles, transfer and Recently Deleted choices).
+    #[test]
+    fn the_reviews_counts_and_types_agree_with_the_paths_over_random_edits() {
+        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
+        let mut next = move |n: usize| {
+            seed ^= seed << 13;
+            seed ^= seed >> 7;
+            seed ^= seed << 17;
+            (seed % n.max(1) as u64) as usize
+        };
+        let names = ["a.jpg", "b.JPG", "c.jpeg", "d.ARW", "e.arw", "f.TiFf", "g", "h.png ", "i.straße", "j.ǆ", "k. cr3"];
+        let formats = ["", "", "JPEG", "jpeg", "ARW", " tiff ", "TIF", "Png", "ß"];
+        for _ in 0..40 {
+            let n = 1 + next(24);
+            let candidates: Vec<ImportCandidate> = (0..n)
+                .map(|i| ImportCandidate {
+                    path: format!("dir/{i}{}", names[next(names.len())]),
+                    format: formats[next(formats.len())].into(),
+                    duplicate: [None, None, Some("content".to_string()), Some("path".to_string())][next(4)].clone(),
+                    error: (next(8) == 0).then(|| "unreadable".to_string()),
+                    local: next(5) == 0,
+                    browsed_twin: (next(6) == 0).then(|| "x".to_string()),
+                    restore_refused: (next(9) == 0).then(|| "changed".to_string()),
+                    ..Default::default()
+                })
+                .collect();
+            let mut d = ImportDialog::new(candidates);
+            d.set_trashed((0..n).map(|_| next(4) == 0).collect());
+            for _ in 0..30 {
+                match next(5) {
+                    0 | 1 => d.click(next(n), next(2) == 0),
+                    2 => {
+                        let types = d.file_types();
+                        let (ty, _) = &types[next(types.len())];
+                        d.check_type(ty, next(2) == 0);
+                    }
+                    3 => d.set_transfer(next(2) == 0, next(2) == 0),
+                    _ => d.set_on_deleted(["", "restore", "fresh"][next(3)]),
+                }
+                assert_eq!(d.selected_count(), d.selected_paths().len(), "{:?}", d.checked);
+                let mut plain: std::collections::BTreeMap<String, usize> = Default::default();
+                for c in d.candidates.iter() {
+                    *plain.entry(file_type_plainly(c)).or_default() += 1;
+                }
+                assert_eq!(d.file_types(), plain.into_iter().collect::<Vec<_>>());
+                for (ty, _) in d.file_types() {
+                    let plainly = (0..n).any(|i| d.checked[i] && d.importable(i) && file_type_plainly(&d.candidates[i]) == ty);
+                    assert_eq!(d.type_checked(&ty), plainly, "{ty}");
+                }
+            }
+        }
+    }
+
     #[test]
     fn click_toggles_one_candidate() {
         let mut d = dialog();
diff --git a/crates/ui-egui/src/dialogs/import/body.rs b/crates/ui-egui/src/dialogs/import/body.rs
index 4c3f4607b..181de91af 100644
--- a/crates/ui-egui/src/dialogs/import/body.rs
+++ b/crates/ui-egui/src/dialogs/import/body.rs
@@ -209,7 +209,7 @@ fn body_inner(app: &mut LightcraftApp, ui: &mut egui::Ui, d: &mut ImportDialog)
     let t = Tokens::get(ui.ctx());
     let n = d.candidates.len();
     let (dups, in_source, trashed) = dup_counts(d);
-    let sel = d.selected_paths().len();
+    let sel = d.selected_count();
     ui.horizontal(|ui| {
         ui.label(egui::RichText::new(crate::i18n::tr_format!("{n} found · {sel} selected", n = n, sel = sel)).color(t.text));
         if dups > 0 {
diff --git a/crates/ui-egui/src/tests.rs b/crates/ui-egui/src/tests.rs
index 58f0e11f1..6ef90acfe 100644
--- a/crates/ui-egui/src/tests.rs
+++ b/crates/ui-egui/src/tests.rs
@@ -67,6 +67,7 @@ mod histogram_drag;
 mod histogram_menu;
 mod import_not_measured;
 mod import_recipe;
+mod import_review_frame;
 mod import_scan_note;
 mod import_thumbnails;
 mod import_tooltip;
diff --git a/crates/ui-egui/src/tests/import_review_frame.rs b/crates/ui-egui/src/tests/import_review_frame.rs
new file mode 100644
index 000000000..54850faf0
--- /dev/null
+++ b/crates/ui-egui/src/tests/import_review_frame.rs
@@ -0,0 +1,28 @@
+//! The import review's file list is shared, not copied, from frame to frame: the dialog host clones and compares the
+//! whole dialog every frame, and a review can list tens of thousands of files (issue #5354).
+
+use lightcraft_engine::import::ImportCandidate;
+
+use crate::dialogs::import::ImportDialog;
+use crate::headless::Headless;
+use crate::state::Dialog;
+use crate::{LightcraftApp, Services};
+
+fn listed(h: &Headless) -> *const ImportCandidate {
+    let Some(Dialog::Import { opts }) = &h.app.ui.dialog else { panic!("the review closed: {:?}", h.app.ui.dialog) };
+    opts.candidates.as_ptr()
+}
+
+#[test]
+fn a_frame_of_the_import_review_keeps_its_file_list_in_place() {
+    let candidates: Vec<ImportCandidate> =
+        (0..200).map(|i| ImportCandidate { path: format!("card/IMG_{i:04}.jpg"), format: "JPEG".into(), ..Default::default() }).collect();
+    let app = LightcraftApp::new(lightcraft_engine::Session::new(), Services { png: None, ..Default::default() });
+    let mut h = Headless::new(app, [1300.0, 900.0], 1.0);
+    h.app.ui.dialog = Some(Dialog::Import { opts: Box::new(ImportDialog::new(candidates)) });
+    h.step();
+    let before = listed(&h);
+    h.step();
+    h.step();
+    assert_eq!(listed(&h), before, "a frame made a new copy of the file list");
+}
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..551a911ba 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,11 @@
 
 ## Unreleased
 
+### The import review keeps up with big scans
+- The import review no longer copies its whole list of files on every frame, and its counts and file type buttons
+  no longer build a piece of text per file. With 20,000 files listed, a frame takes about a third of the time it
+  did (#5354).
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

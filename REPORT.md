# 6269: say when a recursive Local expand stops at its folder cap

Branch: claude/6269-fix
Head: 0d0ba3dd9566773ed048dde5852b42dc4abcc652
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Root cause
A recursive expand in Local (folder.expandAll, Cmd/Ctrl+Right, Alt-click on a triangle) admits at most
MAX_LOCAL_EXPAND_DIRS (256) descendant folders per expansion (crates/ui-egui/src/panels/left/local.rs,
LocalExpandAdmitted::admit). Admission happens while the tree draws, after the listings land on workers.
When admit refused a folder, flatten() just left the row closed: nothing recorded the refusal, so no toast
was shown, ui.inspect's localExpansion had nothing to report, and the command reply (folder_branch_command
in panels/left.rs) only carried the static descendantLimit. The reply itself cannot know: it is sent before
the listings load.

## What changed
- flatten(): when the admission budget refuses a row, the origin of the expansion is recorded in
  LocalListings.capped_origins; after its subtree is drawn the origin row adds its own path to
  LocalListings.capped (post-order, so it works for expansions started by the command and by Alt-click alike).
- LocalListings::publish(): one toast per expansion that newly reaches the cap ("Only the first {count}
  subfolders were opened; expand the rest separately"), deduplicated across frames like the listing-error toast.
- listing_status() / ui.inspect: localExpansion.capped lists the folders whose expansion stopped at the cap.
- docs/library-shortcuts.md: toast, localExpansion.capped, and that the reply cannot say it yet.

## Tests
- Extended panels::left::local::tests::recursive_expand_does_not_revoke_opened_siblings_when_listings_complete
  (limit 3, four folders): asserts the root is listed in localExpansion.capped and a toast is set; later, an
  expansion within its budget reports nothing capped.
- Reverted the recording line (kept the test): the test fails at the capped assertion (local.rs:1928). Restored: passes.
- Fixed the struct literal in a_listing_error_toasts_while_another_listing_is_still_pending (..Default).

## Checks
Ran:
- cargo fmt -p lightcraft-ui-egui --check: ok
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: only the 20 known drop_non_drop errors in test
  files; with -A clippy::drop_non_drop it is clean
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- recursive_expand listing: 14 passed
- cargo xtask wasm: ok (its local.rs warning at ReadUnavailable predates this change)
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, a GUI screenshot of the toast.

## Follow-ups / limits
- A refused row may be a leaf with no subfolders (its listing is never read because it is not opened), so
  the cap can be reported although nothing visible is missing. The budget is genuinely spent in that case.
  local.rs flatten(), the admit closure.
- The command reply still cannot say whether the cap is reached; callers poll ui.inspect localExpansion
  (pending false, then capped), as they already do for errors.

## Draft PR
Title: Say when expanding a Local folder stops at its 256-folder limit

Body:
Expanding a Local folder and all its subfolders opens at most 256 folders, so a very large place such as the
home folder cannot start unbounded directory listings. When an expansion used up that limit, the rest of the
tree stayed closed without any message, and automation saw only a successful reply.

Now the Local tree records which expansions ran out of their folder budget while it draws:
- a toast tells the person once for each expansion that reaches the limit, and suggests expanding the rest separately;
- ui.inspect lists those folders in localExpansion.capped, next to pending and errors.

The command still replies before the folder listings load, so it cannot say this itself; the docs now say to
check localExpansion. A refused folder may have no subfolders of its own, in which case the message is shown
although nothing is hidden; the limit was still reached.

Tests: the existing recursive-expand test now checks that a capped expansion is reported and toasted and that
one within its budget is not; it fails without the change. Ran fmt, clippy (only the known drop_non_drop
errors in test files), the Local listing tests and the wasm check; the full ui-egui suite and xtask ci did not run.

Fixes #6269

## Diff
```diff
diff --git a/crates/ui-egui/src/panels/left/local.rs b/crates/ui-egui/src/panels/left/local.rs
index 59a866448..250e86786 100644
--- a/crates/ui-egui/src/panels/left/local.rs
+++ b/crates/ui-egui/src/panels/left/local.rs
@@ -562,7 +562,18 @@ fn flatten(
     let sel = current.is_some_and(|c| same_folder(c, path));
     let on_the_way = !sel && current.is_some_and(|c| folder_within(c, path));
     let can_disclose = depth < MAX_ROW_DEPTH;
-    let allowed_above = if can_disclose { above.allowed(ui.ctx(), open_id, |said| admitted.admit(said, open_id)) } else { above.open };
+    let allowed_above = if can_disclose {
+        above.allowed(ui.ctx(), open_id, |said| {
+            let admitted = admitted.admit(said, open_id);
+            if !admitted {
+                // the expansion that said to open this row has used its folder budget
+                listings.capped_origins.insert(said.origin());
+            }
+            admitted
+        })
+    } else {
+        above.open
+    };
     let mut open = can_disclose && tree_open(ui, open_id, false, allowed_above);
     // what an Alt-click on this folder's triangle (or folder.expandAll/collapseAll) said of the folders inside it
     let inside = above.inside(ui.ctx(), open_id, allowed_above);
@@ -614,6 +625,10 @@ fn flatten(
             _ => {}
         }
     }
+    // Visited after the rows below it, so any refusal inside this expansion is already known.
+    if listings.capped_origins.contains(&open_id) {
+        listings.capped.insert(path.to_owned());
+    }
 }
 
 /// Local's rows: each place as a folder tree, Browse Folder…, and the way back for hidden places.
@@ -938,6 +953,11 @@ fn command_listing(ctx: &egui::Context, path: &str, lookup: Lookup) -> Result<Ar
 struct LocalListings {
     pending: bool,
     errors: std::collections::BTreeMap<String, String>,
+    /// Folders whose recursive expansion stopped at [`MAX_LOCAL_EXPAND_DIRS`] and left
+    /// subfolders closed.
+    capped: std::collections::BTreeSet<String>,
+    /// The rows (by open key) whose expansion was refused a folder in this draw.
+    capped_origins: HashSet<egui::Id>,
 }
 
 impl LocalListings {
@@ -953,12 +973,25 @@ impl LocalListings {
             if *noticed != self.errors {
                 noticed.clone_from(&self.errors);
             }
+            let capped = d.get_temp_mut_or_default::<std::collections::BTreeSet<String>>(Self::id().with("capped"));
+            // One toast for each expansion that newly reaches the cap, not one per frame.
+            let notify_cap = self.capped.iter().any(|path| !capped.contains(path));
+            if *capped != self.capped {
+                capped.clone_from(&self.capped);
+            }
             d.insert_temp(Self::id(), self);
-            notify
+            (notify, notify_cap)
         });
-        if notify {
+        if notify.0 {
             app.toast(ctx, crate::i18n::tr("Some Local folders could not be listed"));
         }
+        if notify.1 {
+            app.toast(
+                ctx,
+                crate::i18n::tr("Only the first {count} subfolders were opened; expand the rest separately")
+                    .replace("{count}", &MAX_LOCAL_EXPAND_DIRS.to_string()),
+            );
+        }
     }
 }
 
@@ -966,7 +999,7 @@ impl LocalListings {
 /// acknowledges expansion immediately; callers can inspect the partial result.
 pub(in crate::panels) fn listing_status(ctx: &egui::Context) -> serde_json::Value {
     let status = ctx.data(|d| d.get_temp::<LocalListings>(LocalListings::id())).unwrap_or_default();
-    serde_json::json!({"pending": status.pending, "errors": status.errors})
+    serde_json::json!({"pending": status.pending, "errors": status.errors, "capped": status.capped})
 }
 
 fn local_listing_pending_id() -> egui::Id {
@@ -1222,6 +1255,7 @@ mod tests {
         let failed = |paths: &[&str], pending| super::LocalListings {
             pending,
             errors: paths.iter().map(|p| ((*p).to_owned(), "denied".to_owned())).collect(),
+            ..super::LocalListings::default()
         };
         failed(&["/a"], true).publish(&mut app, &ctx);
         assert!(app.ui.toast.take().is_some(), "a hung sibling listing does not hold back the toast");
@@ -1890,6 +1924,9 @@ mod tests {
 
         let widgets = settle(&mut time, &mut app);
         assert!(has(&widgets, &root.join("c").join("leaf")), "c should expand and expose c/leaf");
+        let capped = |ctx: &egui::Context| super::listing_status(ctx)["capped"].as_array().cloned().unwrap_or_default();
+        assert!(capped(&view_ctx).iter().any(|p| p == &root_s), "the expansion that ran out of its folder budget is reported");
+        assert!(app.ui.toast.take().is_some(), "the person is told the expansion stopped at its cap");
 
         let deferred = root.join("a").join("grand").join("great");
         std::fs::create_dir_all(&deferred).unwrap();
@@ -1919,6 +1956,7 @@ mod tests {
         assert!(super::set_branch_open(&app, &view_ctx, &root_s, &root.join("c").to_string_lossy(), true));
         let widgets = settle(&mut time, &mut app);
         assert!(has(&widgets, &root.join("c").join("leaf")), "the ancestor need not be expanded recursively");
+        assert!(capped(&view_ctx).is_empty(), "an expansion within its budget is not reported as capped");
         std::fs::remove_dir_all(&root).unwrap();
         time += 3.0;
         let widgets = settle(&mut time, &mut app);
diff --git a/docs/library-shortcuts.md b/docs/library-shortcuts.md
index 4a014964e..0265d6500 100644
--- a/docs/library-shortcuts.md
+++ b/docs/library-shortcuts.md
@@ -121,7 +121,7 @@ In the Library sidebar (**Folders**, **Local**, **Albums**, **Keywords**, and **
 
 <!-- coderabbit-ai-generated-section:v1:2fde98d59c7b33c350739441f17fe98e447f8853d055f6c5e8f5c414571a2501 -->
 
-Local shows folders up to eight levels below each place. Within that depth, it opens up to 256 descendant folders automatically per expansion. If the expansion reaches the 256-folder cap, expand the remaining branches separately. Automation returns this cap as `descendantLimit`; listings load in the background. An expansion reply acknowledges the request. A named expansion returns `deferred: true` if an ancestor is closed (including when the expansion reaches its folder cap), the Library panel is not visible, or the Local section is hidden or collapsed. The saved expansion takes effect once the branch is visible. While the Local section is open, `ui.inspect` reports `localExpansion.pending` and `localExpansion.errors` for the current tree, including failed ancestor listings that hide an active expansion. Readable folders remain visible if a listing fails in part; a toast reports those failures even while other listings remain pending.
+Local shows folders up to eight levels below each place. Within that depth, it opens up to 256 descendant folders automatically per expansion. If the expansion reaches the 256-folder cap, the rest stay closed and a toast says so; expand the remaining branches separately. Automation returns this cap as `descendantLimit`; listings load in the background, so the reply cannot yet say whether the cap is reached. An expansion reply acknowledges the request. A named expansion returns `deferred: true` if an ancestor is closed (including when the expansion reaches its folder cap), the Library panel is not visible, or the Local section is hidden or collapsed. The saved expansion takes effect once the branch is visible. While the Local section is open, `ui.inspect` reports `localExpansion.pending`, `localExpansion.errors`, and `localExpansion.capped` (the folders whose expansion stopped at the cap) for the current tree, including failed ancestor listings that hide an active expansion. Readable folders remain visible if a listing fails in part; a toast reports those failures even while other listings remain pending.
 
 <!-- /coderabbit-ai-generated:v1 -->
 
```

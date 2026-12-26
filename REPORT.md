Report for 5837-r3: the review findings on claude/5837-r2 (claude/report-5837-r2-review).

Branch: claude/5837-r3
Head: 2c5ec8d40 (4ab29ff4e plus one commit)
Base: 4ab29ff4e (claude/5837-r2), itself one commit on upstream/main 2c204b43b
Fixes #5713, part of #5837.

STATUS: UNVERIFIED. The code and both tests are pushed, but the cold build of the lightcraft-ui-egui test binary
had not finished by the deadline (a first run was killed by my own 20-minute timeout at 12:34). The new tests and the
existing photo_focus and scroll tests have NOT been run; nor the revert check. Missing: run
`RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib photo_focus` and `... --lib scroll`, then revert the
grid.rs hunk and confirm both new tests fail.

Root cause
Both findings come from the roving stop introduced in 4ab29ff4e: the stop is the active photo's cell, but nothing
tied the moment it gains the focus to the selection or to the scroll position.
1. Hidden active photo: stop_at (crates/ui-egui/src/panels/grid.rs, show_inner) falls back to the first shown photo
   when the active one is filtered out, so Tab focused one photo while the photo keys acted on the hidden one.
2. Off-screen stop: the stop is built even when its row is scrolled away, and gaining the focus never scrolled.

What changed (crates/ui-egui/src/panels/grid.rs, cell)
- When the stop gains the focus from the keyboard (gained_focus with no pointer press or release this pass) and its
  photo is not the active one, the photo becomes the active and selected one (library.select): selection follows
  the focus, as in a roving list. Clicks keep their own selection handling (Cmd/Shift-click unchanged).
- When the stop gains the focus from the keyboard and its cell is not fully inside the grid's clip rect, the grid
  scrolls it into view (ui.scroll_to_rect, minimal scroll), as an arrow move does.

Tests (crates/ui-egui/src/tests/photo_focus.rs)
- tab_into_a_grid_that_hides_the_active_photo_makes_the_focused_photo_the_active_one: the review's scenario (active
  photo rated 1, filter rating 5); Tab lands on a shown photo, which is then active; a rating key rates it and
  leaves the hidden photo alone.
- tab_into_the_grid_scrolls_the_active_photo_into_view: largest thumbnails, Page Down x3 with nothing focused, Tab:
  the focused active photo intersects the grid's viewport after settling and keeps the focus.

Nits
- "the next Tab leaves the grid": with date grouping the date headers follow the photos. The PR text below now says
  so. The 4ab29ff4e commit message still has the old wording (not rewritten: one commit on top was asked for).
- Space on the focused stop with several photos selected selects only that photo: now mentioned in the PR text.

Checks
(see bottom of file)

Follow-ups (also on main, not fixed here)
- Date headers are Tab stops after all photos though drawn above them (panels/grid.rs group_header); one Tab per
  visible header to leave the grid.
- Detail filmstrip cells are separate Tab stops before the loupe (panels/detail.rs).

Draft PR
Title: Photos as keyboard focus stops: the grid is one Tab stop and the photo keys move between photos

Body:
Fixes #5713
Part of #5837

Tab reached the grid's thumbnails and the photo in Detail, but the arrow keys did nothing there, and each grid
photo was a Tab stop of its own, so the focused photo and the active photo (the one the photo keys act on) could be
different photos.

What changes
- The grid's photos are one Tab stop, the active photo. Tab enters the photos there and the next Tab leaves them
  (to the date headers when the grid is grouped by date, then on to the next control).
- If the active photo is filtered out of the grid, Tab enters on the first photo shown and makes it the active and
  selected photo, so the photo keys never act on a hidden photo.
- If the active photo is scrolled out of view, Tab scrolls it into view so its focus ring can be seen.
- With a grid photo or the Detail photo focused, the arrows, Home and End move between photos as they do with nothing
  focused, and Page Up and Page Down scroll the grid as they do then. The rating, flag and label keys act on the
  focused photo. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to.
  Space on the focused photo selects only that photo, as in a list.
- In Detail the photo shows a focus ring while focused, and the photo an arrow moved to is announced through a
  polite live region.
- Shift+Tab from a focused photo moves the focus back to the previous control and hides nothing. With nothing
  focused (after a click on a photo) Shift+Tab still hides the panels; that default is left for #5837.

Tests
- crates/ui-egui/src/tests/photo_focus.rs: Tab enters on the active photo; the arrows go to the exact neighbour;
  Home, End, Page Down and a rating key work on the focused photo; the next Tab leaves the photos; an arrow and a
  rating in one pass behave as with nothing focused; with the active photo filtered out, Tab makes the focused photo
  the active one and a rating goes to it; with the active photo scrolled away, Tab scrolls it into view; the Detail
  photo shows its ring and announces the new photo.
- crates/ui-egui/src/shortcuts/tests.rs: returned moves go back at their places among the pass's events.
- crates/ui-egui/src/tests/scroll.rs: the grid's edge crossing now uses the arrows on the active photo; the
  filmstrip still uses Tab.

Not checked with a real screen reader or on Windows or macOS.

Diff of this round (4ab29ff4e..2c5ec8d40)
```
diff --git a/crates/ui-egui/src/panels/grid.rs b/crates/ui-egui/src/panels/grid.rs
index 4c4f3a9e2..79be1d127 100644
--- a/crates/ui-egui/src/panels/grid.rs
+++ b/crates/ui-egui/src/panels/grid.rs
@@ -1141,6 +1141,17 @@ fn cell(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, r: Rect, view:
     if let Some(resp) = &resp {
         crate::widgets::register_response(format!("thumb:{}", id.0), r, resp);
         super::second::thumbnail(app, id, resp);
+        // the stop gained the focus from the keyboard (Tab, Shift+Tab), not a click
+        let by_key = resp.gained_focus() && !ui.ctx().input(|i| i.pointer.any_pressed() || i.pointer.any_released());
+        if by_key && app.session.active() != Some(id) {
+            // the stop fell back to the first photo because the active one is filtered out of the grid: the selection
+            // follows the focus, so the photo keys act on the photo that is announced, not on a hidden one
+            let _ = app.run("library.select", serde_json::json!({"ids": [id.0], "active": id.0}));
+        }
+        if by_key && !ui.clip_rect().contains_rect(r) {
+            // Tab came to a photo scrolled out of view: bring it into view, as an arrow move does
+            ui.scroll_to_rect(r, None);
+        }
         follow_focus(ui.ctx(), resp, id, app.session.active());
     }
     let hovered = resp.as_ref().is_some_and(|resp| resp.hovered());
diff --git a/crates/ui-egui/src/tests/photo_focus.rs b/crates/ui-egui/src/tests/photo_focus.rs
index f00a1bf64..e3e710b89 100644
--- a/crates/ui-egui/src/tests/photo_focus.rs
+++ b/crates/ui-egui/src/tests/photo_focus.rs
@@ -229,3 +229,60 @@ fn tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_b
     assert_eq!(panels(&h), shown, "Shift+Tab from the focused photo hides no panel");
     assert!(!ring(&h), "the ring goes with the focus");
 }
+
+fn rating(h: &Headless, id: lightcraft_catalog::PhotoId) -> u8 {
+    h.app.session.catalog.photo(id).expect("the photo").rating
+}
+
+/// With the active photo filtered out of the grid, Tab enters on a photo that is shown, and that photo becomes the
+/// active one: the photo keys act on the photo the focus is on, never on a hidden one.
+#[test]
+fn tab_into_a_grid_that_hides_the_active_photo_makes_the_focused_photo_the_active_one() {
+    let mut h = demo("view.photoGrid");
+    let order = visible(&mut h);
+    // the first photo has five stars and the third, made active, one
+    activate(&mut h, 0);
+    key(&mut h, "5", false);
+    activate(&mut h, 2);
+    key(&mut h, "1", false);
+    let hidden = order[2];
+    assert_eq!(rating(&h, hidden), 1);
+    assert!(h.app.run("library.filter", json!({"rating": 5})).is_ok());
+    h.settle(SETTLE);
+    let shown = visible(&mut h);
+    assert!(!shown.contains(&hidden) && !shown.is_empty(), "the filter hides the active photo and shows others");
+    assert_eq!(h.app.session.active(), Some(hidden), "the hidden photo is still the active one");
+    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
+    let focused = focused_name(&h);
+    let on = shown.iter().copied().find(|id| thumb(*id) == focused).expect("the focus is on a photo the grid shows");
+    assert_eq!(h.app.session.active(), Some(on), "the focused photo is the active one");
+    let before = rating(&h, on);
+    let stars = if before == 2 { "3" } else { "2" };
+    key(&mut h, stars, false);
+    assert_ne!(rating(&h, on), before, "the rating key rates the focused photo");
+    assert_eq!(rating(&h, hidden), 1, "the hidden photo keeps its rating");
+}
+
+/// Tab into the grid with the active photo's row scrolled away brings that photo into view, so its focus ring shows
+/// and the photo the keys act on can be seen.
+#[test]
+fn tab_into_the_grid_scrolls_the_active_photo_into_view() {
+    let mut h = demo("view.photoGrid");
+    h.app.ui.thumb_size = crate::state::THUMB_SIZE_MAX;
+    h.settle(SETTLE);
+    let order = visible(&mut h);
+    activate(&mut h, 0);
+    for _ in 0..3 {
+        key(&mut h, "PageDown", false);
+    }
+    h.settle(SETTLE);
+    assert_eq!(h.app.session.active(), Some(order[0]), "the page keys scroll and leave the active photo");
+    let viewport = |h: &Headless| h.app.widgets.iter().find(|(w, _)| w == "grid:scroll").map(|(_, r)| *r).expect("the grid");
+    let shows = |h: &Headless| h.app.widgets.iter().any(|(w, r)| Some(w.clone()) == thumb(order[0]) && r.intersects(viewport(h)));
+    assert!(!shows(&h), "the active photo's row has scrolled away");
+    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
+    assert_eq!(focused_name(&h), thumb(order[0]), "Tab enters on the active photo");
+    h.settle(SETTLE);
+    assert!(shows(&h), "the focused photo is scrolled into view");
+    assert_eq!(focused_name(&h), thumb(order[0]), "and keeps the focus");
+}
```

Checks
- rustfmt --check on both changed files: clean.
- photo_focus and scroll lib tests: NOT RUN (cold build unfinished at 12:43 UTC).
- Revert check: NOT RUN.
- clippy, wasm, ci --quick: NOT RUN (brief asked for the two test filters only).
- Risk to check first: tests/scroll.rs tab_crosses_the_edge_of_the_grids_and_the_filmstrip focuses edge cells with
  request_focus; with no pointer press that counts as "from the keyboard", so a partly visible stop now scrolls fully
  into view. The test should still hold (it checks the focus goes to the next/previous cell), but it is unverified.

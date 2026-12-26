Report for 5837-r2: rework of claude/5837-fix (ad5dbf489) after the review on claude/report-5837-review (NOT CLEAN).

Branch: claude/5837-r2
Head: 4ab29ff4e (one commit)
Base: 2c204b43b (upstream/main, "Merge #6994 into main")
Fixes #5713, part of #5837. The #5837 default (Shift+Tab with nothing focused hides the panels) is left to the
maintainer, as before.

Root cause (unchanged from the first round)
The runtime routes arrows, Home, End and the page keys to a focused grid cell as moves the cell never uses, and the
shortcut pass left the arrows to any focused control. So with a photo focused by Tab, the photo keys did nothing.
The deeper cause behind finding 1: each grid cell was its own Tab stop, separate from the selection, so the focus and
the active photo could drift apart, and the photo keys (which act on the active photo) then acted on a photo other
than the one announced.

How each finding is settled
1. Focus and active photo drift apart (medium). The grid's photos are now one roving Tab stop: only the active
   photo's cell (the first photo's when none is active) takes the focus; the other cells are pointer-only
   (host::Target::pointer_only, which the code already had). Tab enters on the active photo, the next Tab leaves the
   grid, and the arrows move the active photo with the focus. The focused photo is therefore always the one the arrow,
   rating, flag and label keys act on, which is how the grid's keys already work. The stop's cell is built even when
   its row is not (grid.rs show_inner), so Tab still reaches the photos when the active one is scrolled away, and the
   focus follows a move to a row outside the rows built in that pass.
2. Home, End, Page Up, Page Down dropped on a focused cell (medium-low). return_photo_moves (shortcuts.rs) now hands
   back every routed move, not only the four arrow moves. Home and End move the photo and the focus; Page Down scrolls
   the grid as it does with nothing focused (it never moved the selection), and the focus stays on the active photo.
   The follow_focus doc comment now names the keys that really move the selection.
3. Detail does not announce the new photo (low). While the Detail photo has the focus, a polite live region
   (detail.rs announce_photo_change, node id photo_live_id) carries "Photo: <name>" once an arrow has moved to another
   photo. It stays empty until the first move, so the photo is not read twice when the focus arrives. Not checked
   with a real screen reader.
4. Returned presses appended at the end (low). Only the presses of the moves actually taken come back (by their
   places from take_where_placed), and with_returned puts each back at its place among the pass's events; events the
   pass added go last. Note: an end-to-end probe showed that the shortcut pass applies a rating before a move typed in
   the same pass whether or not anything is focused (pre-existing, see follow-ups), so the user-visible scenario in
   finding 4 does not change with the order of the events; the test therefore checks that a focused photo behaves
   exactly as nothing focused, and a unit test checks the order.

Nits
- mark_photo_focus kept the old active photo when the focus came back to the same cell: it now records afresh when
  the surface gains the focus (response.gained_focus, read before the data lock).
- Detail's own 2 pt ring: kept, but it is the ring the app's own focus areas draw (widgets::hit_area: 2 pt, theme
  focus colour, inside the area so the panels around cannot cover it); the comment now says so. The framework's
  FocusLook is only reachable inside a framework component, and the loupe is a raw egui area.
- photo_focus.rs asserted only that Right moved "somewhere": the tests now assert the exact neighbour in the grid's
  order, start from a photo that is neither the first nor the one drawn first (thumb:7, the third photo), and check
  End, Home, Page Down, a rating key, that the next Tab leaves the grid and that Shift+Tab comes back to the active
  photo.
- PR text: the line about Home, End and Page keys is corrected (below).

Existing test changed
tests/scroll.rs tab_crosses_the_edge_of_the_grids_and_the_filmstrip pinned Tab from the last visible grid photo to
the next cell, which the roving stop deliberately removes. For the two grid views it now checks the same edge
crossing with Right and Left on the active photo (the focus goes to the cell out of view); the filmstrip case still
uses Tab and Shift+Tab, unchanged.

Tests and revert checks
- New or changed: tests/photo_focus.rs (3 tests: grid one stop with photo keys, arrow plus rating in one pass equal
  to nothing focused, Detail ring plus live region), shortcuts/tests.rs returned_photo_moves_go_back_at_their_places,
  tests/scroll.rs (above).
- Revert: with grid.rs, detail.rs and shortcuts.rs reset to ad5dbf489's versions (on the same base, with a test-only
  stub of with_returned that appends as the old code did, and a stub photo_live_id), all four new tests fail:
  Tab entered on thumb:21 instead of the active thumb:7; the one-pass test failed at the same point; the Detail test
  found no live region; the unit test got the moves after the digits. With the change all four pass.
- Not run against plain upstream/main (the first round's report showed both earlier tests failing there).

Checks run
- cargo fmt --all: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. --all-targets: only the 20 known drop_non_drop errors
  in test files this change does not touch.
- Lib tests, RUST_TEST_THREADS=2, filters: shortcuts 138, panel_keys 17, grid 160 (1 ignored), canvas_keys 32,
  keymap 40, focus 121, filmstrip 62, detail 94, loupe 117 (1 ignored), escape 129, thumb 202, scroll 74, tab 166,
  photo_focus 3: all pass (grid, filmstrip and tab after the scroll.rs update).
- Integration tests crates/ui-egui/tests/it: all 84 pass.
- cargo xtask parity: OK. cargo xtask wasm: passed (after installing the wasm32 target here); its warnings are all in
  code this change does not touch.
Checks not run
- cargo xtask ci and the full ui-egui lib suite (out of memory here), other crates' tests (no other crate changed).
- Windows, macOS, Wayland, a real screen reader, a manual run of the app.

Follow-ups (not fixed here, each also on main)
- Ratings run before moves in one pass: shortcuts.rs handle() fires rating and flag bindings before the arrow
  navigation of the same pass, so an arrow and a digit in one pass (key repeat, a batched control script) rate the
  photo being left, with or without focus.
- Stale comments: grid.rs show_inner ("the row beyond is where Tab and Shift+Tab go next") and
  CellInteractions::keeps_near still describe each cell as a Tab stop; neighbouring stack badges and headers remain
  stops, so the building they keep is still useful, but the wording could be narrowed.
- Detail filmstrip cells come before the loupe in Tab order (panels/detail.rs) and are each a Tab stop; the same
  roving stop could apply there.
- The grid's date headers are Tab stops of their own between photo rows (grid.rs group_header); with the photos one
  stop, Tab from the photos may land on a header. Not probed.

Draft PR
Title: Photos as keyboard focus stops: the grid is one Tab stop and the photo keys move between photos

Body:
Fixes #5713
Part of #5837

Tab reached the grid's thumbnails and the photo in Detail, but the arrow keys did nothing there, and each grid
photo was a Tab stop of its own, so the focused photo and the active photo (the one the photo keys act on) could be
different photos.

What changes
- The grid's photos are one Tab stop, the active photo. Tab enters the grid there and the next Tab leaves it.
- With a grid photo or the Detail photo focused, the arrows, Home and End move between photos as they do with nothing
  focused, and Page Up and Page Down scroll the grid as they do then. The rating, flag and label keys act on the
  focused photo. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to.
- In Detail the photo shows a focus ring while focused, and the photo an arrow moved to is announced through a
  polite live region.
- Shift+Tab from a focused photo moves the focus back to the previous control and hides nothing. With nothing
  focused (after a click on a photo) Shift+Tab still hides the panels; that default is left for #5837.

Tests
- crates/ui-egui/src/tests/photo_focus.rs: Tab enters on the active photo; the arrows go to the exact neighbour;
  Home, End, Page Down and a rating key work on the focused photo; the next Tab leaves the grid; an arrow and a
  rating in one pass behave as with nothing focused; the Detail photo shows its ring and announces the new photo.
- crates/ui-egui/src/shortcuts/tests.rs: returned moves go back at their places among the pass's events.
- crates/ui-egui/src/tests/scroll.rs: the grid's edge crossing now uses the arrows on the active photo; the
  filmstrip still uses Tab.

Not checked with a real screen reader or on Windows or macOS.

Diff against ad5dbf489 (that commit applied to the same base, then compared with the head)
```
diff --git a/crates/ui-egui/src/panels/detail.rs b/crates/ui-egui/src/panels/detail.rs
index 7ee4d8fc9..00bc644b3 100644
--- a/crates/ui-egui/src/panels/detail.rs
+++ b/crates/ui-egui/src/panels/detail.rs
@@ -471,17 +471,53 @@ pub fn show(app: &mut LightcraftApp, ui: &mut egui::Ui) {
     if !fullscreen {
         photo.preview_only.as_deref().inspect(|why| preview_only_pill(ui, canvas, why));
     }
-    // Tab reaches the photo: its focus shows, and the arrows then move between photos as with nothing focused (#5713)
-    if resp.has_focus() {
-        super::grid::mark_photo_focus(ui.ctx(), &resp, Some(id));
-        // the arrows are the photos': egui keeps them from moving the focus to the nearest widget
-        let arrows = egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false };
-        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
-        ui.painter().rect_stroke(canvas, 0.0, Stroke::new(2.0, t.focus), StrokeKind::Inside);
-    }
+    loupe_focus(app, ui, &resp, &photo, canvas);
     loupe_context_menu(app, ui, &resp, id);
 }
 
+/// Tab reaches the photo: its focus shows, the arrows then move between photos as with nothing focused, and the photo
+/// an arrow moved to is announced (#5713).
+fn loupe_focus(app: &LightcraftApp, ui: &mut egui::Ui, resp: &egui::Response, photo: &lightcraft_catalog::Photo, canvas: Rect) {
+    if !resp.has_focus() {
+        return;
+    }
+    let t = Tokens::get(ui.ctx());
+    let moved = super::grid::photo_changed_under_focus(ui.ctx(), resp, Some(photo.id));
+    super::grid::mark_photo_focus(ui.ctx(), resp, Some(photo.id));
+    // the arrows are the photos': egui keeps them from moving the focus to the nearest widget
+    let arrows = egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false };
+    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
+    // the ring of a focused area (`widgets::hit_area`): inside it, so the panels around never cover it
+    ui.painter().rect_stroke(canvas, 0.0, Stroke::new(2.0, t.focus), StrokeKind::Inside);
+    announce_photo_change(app, resp, photo, moved, canvas);
+}
+
+/// While the photo has the keyboard focus, a polite live region says the photo an arrow moved to: the focused node
+/// keeps its id and only its name changes, which screen readers often don't read again. It stays empty until the
+/// first move, so the photo is not read twice when the focus arrives (AGENTS.md: announce state changes).
+fn announce_photo_change(app: &LightcraftApp, resp: &egui::Response, photo: &lightcraft_catalog::Photo, moved: bool, at: Rect) {
+    let key = egui::Id::unique("loupe-moved");
+    let gained = resp.gained_focus();
+    let moved = resp.ctx.data_mut(|d| {
+        let was = !gained && d.get_temp::<bool>(key).unwrap_or(false);
+        d.insert_temp(key, was || moved);
+        was || moved
+    });
+    let text =
+        if moved { crate::i18n::tr_format!("Photo: {name}", name = super::grid::photo_spoken(&app.session.catalog, photo)) } else { String::new() };
+    resp.ctx.accesskit_node_builder(photo_live_id(), |node| {
+        node.set_role(egui::accesskit::Role::Label);
+        node.set_value(text);
+        node.set_live(egui::accesskit::Live::Polite);
+        node.set_bounds(egui::accesskit::Rect { x0: f64::from(at.min.x), y0: f64::from(at.min.y), x1: f64::from(at.max.x), y1: f64::from(at.max.y) });
+    });
+}
+
+/// The live region [`announce_photo_change`] keeps while the Detail view's photo has the keyboard focus.
+pub(crate) fn photo_live_id() -> egui::Id {
+    egui::Id::unique("loupe-live")
+}
+
 /// Names the loupe for screen readers as the grid names the same photo (file, rating, flag, label), not
 /// just "Photo".
 fn announce_photo(app: &LightcraftApp, resp: &egui::Response, photo: &lightcraft_catalog::Photo) {
diff --git a/crates/ui-egui/src/panels/grid.rs b/crates/ui-egui/src/panels/grid.rs
index 23476105c..4c4f3a9e2 100644
--- a/crates/ui-egui/src/panels/grid.rs
+++ b/crates/ui-egui/src/panels/grid.rs
@@ -491,6 +491,11 @@ fn show_inner(app: &mut LightcraftApp, ui: &mut egui::Ui) {
         Follow::NewOrder | Follow::Stay => None,
     };
     let to_top = follow == Follow::NewOrder && scroll_to.is_none();
+    // The photos are one Tab stop, the active photo's cell (the first photo's with none active): Tab enters the grid
+    // there and leaves it with the next Tab, and the arrows move the active photo and the focus with it, so the
+    // focused photo is always the one the photo keys act on (#5713)
+    let stop_at = active.and_then(|id| app.session.visible_position(generation, &ids, id)).or((!ids.is_empty()).then_some(0));
+    let mut stop_built = false;
     let mut active_seen = false;
     let mut prefetched_ids = HashSet::new();
     let mut visited = 0u64;
@@ -535,13 +540,24 @@ fn show_inner(app: &mut LightcraftApp, ui: &mut egui::Ui) {
                 let r = rect.translate(origin.to_vec2());
                 let onscreen = rect.intersects(viewport);
                 active_seen |= onscreen && Some(id) == active;
-                if near || r.intersects(clip) || interactions.keeps_near(&ids, i, "cell", crate::thumb::Surface::Grid) {
-                    cell(app, ui, id, r, CellView { square, onscreen, ppp, stack: stacks.get(&id).copied() });
+                let stop = stop_at == Some(i);
+                if near || stop || r.intersects(clip) || interactions.keeps_near(&ids, i, "cell", crate::thumb::Surface::Grid) {
+                    stop_built |= stop;
+                    cell(app, ui, id, r, CellView { square, onscreen, ppp, stack: stacks.get(&id).copied(), stop });
                 } else {
                     request_cell_thumb(app, id, cell_image_rect(r, square), ppp, onscreen);
                 }
             }
         }
+        // the stop is built wherever it is, so Tab still reaches the photos when the active one is scrolled away, and
+        // the focus can follow a move (Page Down, End) to a photo outside the rows built this pass
+        if !stop_built
+            && let Some(i) = stop_at
+            && let (Some(&id), Some(&rect)) = (ids.get(i), lay.cells.get(i))
+        {
+            let r = rect.translate(origin.to_vec2());
+            cell(app, ui, id, r, CellView { square, onscreen: false, ppp, stack: stacks.get(&id).copied(), stop: true });
+        }
         // date headers (top to bottom); the current group's header sticks to the top while its
         // photos scroll by
         let first = lay.headers.partition_point(|h| h.bottom() < viewport.top());
@@ -1100,7 +1116,7 @@ fn cell_image_rect(r: Rect, square: bool) -> Rect {
 }
 
 fn cell(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, r: Rect, view: CellView) {
-    let CellView { square, onscreen, ppp, stack } = view;
+    let CellView { square, onscreen, ppp, stack, stop } = view;
     let t = Tokens::get(ui.ctx());
     let Some(photo) = app.session.catalog.photo(id).cloned() else { return };
     let state = app.session.selection.state_of(id);
@@ -1119,6 +1135,8 @@ fn cell(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, r: Rect, view:
     // sizing and SDK measuring passes only paint: they sense, publish and act on nothing. A selectable list item, as
     // the filmstrip's thumbnail (`widgets::announce_cell`)
     let target = host::Target::new(spoken).drag().selected(selected).list_item();
+    // the grid's one Tab stop is the active photo's cell (see `show_inner`); the others take the pointer only
+    let target = if stop { target } else { target.pointer_only() };
     let resp = host::live(ui).then(|| host::target(ui, ("cell", id.0), r, target));
     if let Some(resp) = &resp {
         crate::widgets::register_response(format!("thumb:{}", id.0), r, resp);
@@ -1168,31 +1186,41 @@ fn photo_focus_key() -> egui::Id {
 }
 
 /// Records that `response`, a photo surface (a grid cell, the Detail view's photo), has the keyboard focus, with
-/// `active`, the active photo when the focus came to it: [`photos_have_focus`] then holds, so the arrows reach photo
-/// navigation. A surface that keeps the focus keeps the photo it was recorded with, so [`follow_focus`] sees the
-/// active photo change whichever cell is drawn first.
+/// `active`, the active photo when the focus came to it: [`photos_have_focus`] then holds, so the photo keys reach
+/// photo navigation. While the surface keeps the focus it keeps the photo it was recorded with, so [`follow_focus`]
+/// and [`photo_changed_under_focus`] see the active photo change whichever surface is drawn first; a surface that
+/// gains the focus again is recorded afresh.
 pub(crate) fn mark_photo_focus(ctx: &egui::Context, response: &egui::Response, active: Option<PhotoId>) {
     if !response.has_focus() {
         return;
     }
+    // (read before the lock: the focus lives in the same context)
+    let gained = response.gained_focus();
     ctx.data_mut(|d| {
-        if d.get_temp::<PhotoFocus>(photo_focus_key()).is_none_or(|was| was.widget != response.id) {
+        if gained || d.get_temp::<PhotoFocus>(photo_focus_key()).is_none_or(|was| was.widget != response.id) {
             d.insert_temp(photo_focus_key(), PhotoFocus { widget: response.id, active });
         }
     });
 }
 
-/// Whether the keyboard focus is on a photo surface (a grid cell, the Detail view's photo): the arrows then move
-/// between photos, as with nothing focused, instead of being kept by the focused control (#5713).
+/// Whether the keyboard focus is on a photo surface (a grid cell, the Detail view's photo): the photo keys (the
+/// arrows, Home, End, Page Up and Page Down) then move between photos, as with nothing focused, instead of being kept
+/// by the focused control (#5713).
 pub(crate) fn photos_have_focus(ctx: &egui::Context) -> bool {
     let focused = ctx.memory(|m| m.focused());
     focused.is_some() && focused == ctx.data(|d| d.get_temp::<PhotoFocus>(photo_focus_key())).map(|f| f.widget)
 }
 
-/// Keeps the keyboard focus with the active photo: while a grid cell has the focus and the active photo changes (an
-/// arrow, Home or End moved it), the active photo's cell takes the focus, so the focus ring, the screen reader and
-/// the next arrow follow the selection. A Tab between cells moves the focus without changing the active photo, so
-/// it stays where Tab put it.
+/// Whether the photo surface `response` has kept the keyboard focus while the active photo changed from the one it
+/// was focused with: a screen reader may not read the new name of a node that keeps the focus.
+pub(crate) fn photo_changed_under_focus(ctx: &egui::Context, response: &egui::Response, active: Option<PhotoId>) -> bool {
+    response.has_focus()
+        && ctx.data(|d| d.get_temp::<PhotoFocus>(photo_focus_key())).is_some_and(|was| was.widget == response.id && was.active != active)
+}
+
+/// Keeps the keyboard focus on the grid's one Tab stop, the active photo's cell: while a cell has the focus and the
+/// active photo changes (an arrow, Home, End or a page key moved it), the active photo's cell takes the focus, so the
+/// focus ring, the screen reader and the next photo key follow the selection.
 fn follow_focus(ctx: &egui::Context, response: &egui::Response, id: PhotoId, active: Option<PhotoId>) {
     if response.has_focus() {
         mark_photo_focus(ctx, response, active);
@@ -1394,6 +1422,8 @@ struct CellView {
     onscreen: bool,
     ppp: f32,
     stack: Option<(lightcraft_catalog::StackId, usize)>,
+    /// The grid's one Tab stop: the active photo's cell.
+    stop: bool,
 }
 
 /// The regular album the library shows: the one whose photos can be put in Custom Order.
diff --git a/crates/ui-egui/src/shortcuts.rs b/crates/ui-egui/src/shortcuts.rs
index f783753a5..47668946d 100644
--- a/crates/ui-egui/src/shortcuts.rs
+++ b/crates/ui-egui/src/shortcuts.rs
@@ -425,32 +425,44 @@ pub(crate) fn framework_commands(keymap: &Keymap) -> craft::ui::runtime::command
     CommandInput::new().overrides(overrides)
 }
 
-/// The arrows the runtime routed to a focused photo (a grid cell) as moves, which the cell has no use for, go back to
-/// egui's input as the presses they were: photo navigation then reads them as with nothing focused (#5713).
-fn return_photo_arrows(ctx: &egui::Context) {
-    use craft::behavior::NavMove;
-    use craft::ui::runtime::keys::{intents_of, pass_events, settle};
+/// The moves the runtime routed to a focused photo (a grid cell) this pass, which the cell has no use for: the arrows,
+/// Home, End, Page Up and Page Down go back to egui's input as the presses they were, each at its place among the
+/// pass's events, so photo navigation reads them as with nothing focused, in the order they were typed (#5713).
+fn return_photo_moves(ctx: &egui::Context) {
+    use craft::ui::runtime::keys::{Intent, intents_of, pass_events, settle};
     if craft::ui::runtime::measure::active(ctx) || !crate::panels::grid::photos_have_focus(ctx) {
         return;
     }
     let Some(rec) = craft::ui::runtime::focus::focused_rec(ctx) else { return };
     let mut intents = intents_of(ctx, Some(rec.stop.id), false);
-    let mut took = false;
-    while intents.take_move_where(|mv, _| matches!(mv, NavMove::Back | NavMove::Forward | NavMove::Up | NavMove::Down)).is_some() {
-        took = true;
+    let mut places = Vec::new();
+    while let Some((_, place)) = intents.take_where_placed(|intent| matches!(intent, Intent::Move(..))) {
+        places.extend(place);
     }
-    if !took {
+    if places.is_empty() {
         return;
     }
     settle(ctx, Some(rec.stop.id), &intents);
-    let arrows: Vec<egui::Event> = pass_events(ctx)
-        .into_iter()
-        .map(|(_, event)| event)
-        .filter(|event| {
-            matches!(event, egui::Event::Key { key: Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown, pressed: true, .. })
-        })
-        .collect();
-    ctx.input_mut(|i| i.events.extend(arrows));
+    let original = pass_events(ctx);
+    ctx.input_mut(|input| input.events = with_returned(std::mem::take(&mut input.events), &original, &places));
+}
+
+/// `events` with the pass's `original` events at `places` put back where they were: an event of `events` keeps its
+/// order and goes before a returned event that came after it; one the pass added (not among `original`) goes last.
+fn with_returned(events: Vec<egui::Event>, original: &[(usize, egui::Event)], places: &[usize]) -> Vec<egui::Event> {
+    let mut out = Vec::with_capacity(events.len() + places.len());
+    let mut events = events.into_iter().peekable();
+    for (place, event) in original {
+        if places.contains(place) {
+            out.push(event.clone());
+        } else if events.peek() == Some(event)
+            && let Some(kept) = events.next()
+        {
+            out.push(kept);
+        }
+    }
+    out.extend(events);
+    out
 }
 
 /// Takes the Escape (`Intent::Cancel`) the runtime routed to the focused framework stop this pass and that stop left
@@ -908,7 +920,7 @@ pub fn handle(app: &mut LightcraftApp, ctx: &egui::Context) {
     // Left/Right the slider key pass took from the input: taken now, so they are consumed even when this pass
     // returns early. A stash of an earlier pass that never ran has lost its moment.
     let (held, nudged) = crate::panels::edit::take_horizontal(ctx);
-    return_photo_arrows(ctx);
+    return_photo_moves(ctx);
     ctx.data_mut(|data| data.remove::<Deferred>(deferred_key()));
     // Alt+digit presses the runtime held back for the app (see `hold_alt_digits`) come back as ordinary key events,
     // so the bindings below read them like any other key.
diff --git a/crates/ui-egui/src/shortcuts/tests.rs b/crates/ui-egui/src/shortcuts/tests.rs
index 606817dcb..bfb9051cd 100644
--- a/crates/ui-egui/src/shortcuts/tests.rs
+++ b/crates/ui-egui/src/shortcuts/tests.rs
@@ -1152,3 +1152,22 @@ fn keyword_set_key_names_the_key_the_platform_uses() {
     assert!(mac.contains('⌥') && !mac.contains("Alt"), "{mac}");
     assert_ne!(super::keyword_set_key(1, false), super::keyword_set_key(9, false));
 }
+
+/// The moves a focused photo hands back go back at their places among the pass's events, and the events still in the
+/// input keep their order around them (#5713).
+#[test]
+fn returned_photo_moves_go_back_at_their_places() {
+    use egui::{Key, Modifiers};
+    let key = |key| egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::NONE };
+    let original: Vec<(usize, egui::Event)> =
+        [key(Key::Num1), key(Key::ArrowRight), key(Key::Num2), key(Key::End), key(Key::Num3)].into_iter().enumerate().collect();
+    // the runtime took the arrow and End (routed to the focused cell); a later step added an event of its own
+    let left = vec![key(Key::Num1), key(Key::Num2), key(Key::Num3), key(Key::F5)];
+    let back = super::with_returned(left, &original, &[1, 3]);
+    assert_eq!(back, vec![key(Key::Num1), key(Key::ArrowRight), key(Key::Num2), key(Key::End), key(Key::Num3), key(Key::F5)]);
+    // only the presses at the places given come back: an arrow still in the input is not doubled
+    let left = vec![key(Key::Num1), key(Key::ArrowRight), key(Key::Num2), key(Key::Num3)];
+    let back = super::with_returned(left, &original, &[3]);
+    assert_eq!(back.iter().filter(|e| **e == key(Key::ArrowRight)).count(), 1);
+    assert_eq!(back, vec![key(Key::Num1), key(Key::ArrowRight), key(Key::Num2), key(Key::End), key(Key::Num3)]);
+}
diff --git a/crates/ui-egui/src/tests/photo_focus.rs b/crates/ui-egui/src/tests/photo_focus.rs
index 51db002bc..f00a1bf64 100644
--- a/crates/ui-egui/src/tests/photo_focus.rs
+++ b/crates/ui-egui/src/tests/photo_focus.rs
@@ -1,6 +1,7 @@
-//! Headless tests of the photos as keyboard focus stops (#5713): Tab reaches the grid's photos and the Detail view's
-//! photo, the arrows then move between photos with the focus and the selection together, the focus shows and is
-//! named, and Shift+Tab leaves the photos again without hiding the panels.
+//! Headless tests of the photos as keyboard focus stops (#5713): the grid's photos are one Tab stop on the active photo
+//! and the Detail view's photo is one; the photo keys (arrows, Home, End, page keys, ratings) then act there with the
+//! focus and the selection together, the focus shows and is named, and Shift+Tab leaves the photos again without
+//! hiding the panels.
 
 use std::time::Duration;
 
@@ -69,35 +70,123 @@ fn focused_node(h: &Headless) -> (egui::accesskit::Role, String) {
     (node.role(), node.label().unwrap_or_default().to_owned())
 }
 
+/// The photos in the grid's order.
+fn visible(h: &mut Headless) -> Vec<lightcraft_catalog::PhotoId> {
+    h.app.session.visible().to_vec()
+}
+
+fn thumb(id: lightcraft_catalog::PhotoId) -> Option<String> {
+    Some(format!("thumb:{}", id.0))
+}
+
+fn file(h: &Headless, id: lightcraft_catalog::PhotoId) -> String {
+    h.app.session.catalog.photo(id).expect("the photo").file_name.clone()
+}
+
+/// Makes the photo at `at` in the grid's order the active one with the arrows, nothing focused.
+fn activate(h: &mut Headless, at: usize) {
+    key(h, "Home", false);
+    for _ in 0..at {
+        key(h, "ArrowRight", false);
+    }
+    let shown = visible(h);
+    assert_eq!(h.app.session.active(), shown.get(at).copied(), "the arrows with nothing focused reach the photo at {at}");
+}
+
 #[test]
-fn tab_reaches_the_grid_photos_and_the_arrows_move_the_focus_with_the_selection() {
+fn the_grid_photos_are_one_tab_stop_on_the_active_photo_and_the_photo_keys_move_it_with_the_focus() {
     let mut h = demo("view.photoGrid");
     let shown = panels(&h);
+    let order = visible(&mut h);
+    assert!(order.len() >= 6, "the demo library has enough photos: {}", order.len());
+    // the active photo is not the first one, and not the one drawn first
+    activate(&mut h, 2);
     assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
-    let start = h.app.session.active().expect("an active photo");
-    let file = |h: &Headless, id: lightcraft_catalog::PhotoId| h.app.session.catalog.photo(id).expect("the photo").file_name.clone();
+    assert_eq!(focused_name(&h), thumb(order[2]), "Tab enters the grid on the active photo");
     // the photo with the focus is named and is a list item to a screen reader
-    let focused = focused_name(&h).expect("a named cell");
-    let id = lightcraft_catalog::PhotoId(focused.trim_start_matches("thumb:").parse().expect("a photo id"));
     let (role, name) = focused_node(&h);
     assert_eq!(role, egui::accesskit::Role::ListItem);
-    assert!(name.starts_with(&file(&h, id)), "{name:?}");
-    // the arrows move between photos, and the focus goes with the active photo
+    assert!(name.starts_with(&file(&h, order[2])), "{name:?}");
+    // the arrows move to the neighbour in the grid's order, once per press, and the focus goes with the active photo
     key(&mut h, "ArrowRight", false);
-    let next = h.app.session.active().expect("an active photo");
-    assert_ne!(next, start, "ArrowRight on a focused photo moved to another photo");
-    assert_eq!(focused_name(&h), Some(format!("thumb:{}", next.0)), "the focus follows the active photo");
-    assert!(focused_node(&h).1.starts_with(&file(&h, next)), "the screen reader hears the photo the arrow moved to");
+    assert_eq!(h.app.session.active(), Some(order[3]), "ArrowRight on the focused photo moves to the next photo");
+    assert_eq!(focused_name(&h), thumb(order[3]), "the focus follows the active photo");
+    assert!(focused_node(&h).1.starts_with(&file(&h, order[3])), "the screen reader hears the photo the arrow moved to");
     key(&mut h, "ArrowLeft", false);
-    assert_eq!(h.app.session.active(), Some(start));
-    assert_eq!(focused_name(&h), Some(format!("thumb:{}", start.0)));
+    assert_eq!(h.app.session.active(), Some(order[2]));
+    assert_eq!(focused_name(&h), thumb(order[2]));
+    // the photo keys act on the photo with the focus
+    key(&mut h, "3", false);
+    assert_eq!(h.app.session.catalog.photo(order[2]).expect("the photo").rating, 3, "3 rates the focused photo");
+    // End, Home and the page keys move the photo as they do with nothing focused, and the focus goes along
+    let last = *order.last().expect("a photo");
+    key(&mut h, "End", false);
+    assert_eq!(h.app.session.active(), Some(last), "End on the focused photo goes to the last photo");
+    assert_eq!(focused_name(&h), thumb(last), "the focus follows End");
+    key(&mut h, "Home", false);
+    assert_eq!(h.app.session.active(), Some(order[0]), "Home on the focused photo goes to the first photo");
+    assert_eq!(focused_name(&h), thumb(order[0]), "the focus follows Home");
+    // Page Down scrolls the grid as with nothing focused (large thumbnails, so there is somewhere to scroll), and the
+    // focus stays on the active photo though its row has scrolled away
+    h.app.ui.thumb_size = crate::state::THUMB_SIZE_MAX;
+    h.settle(SETTLE);
+    let top = h.app.grid_scroll.unwrap_or_default();
+    key(&mut h, "PageDown", false);
+    h.settle(SETTLE);
+    assert!(h.app.grid_scroll.unwrap_or_default() > top, "Page Down on the focused photo scrolls the grid: {:?}", h.app.grid_scroll);
+    let paged = h.app.session.active().expect("an active photo");
+    assert_eq!(paged, order[0], "Page Down scrolls and leaves the active photo");
+    assert_eq!(focused_name(&h), thumb(paged), "the focus stays on the active photo");
+    // the photos are one stop: the next Tab leaves the grid, and Shift+Tab comes back to the active photo
+    key(&mut h, "Tab", false);
+    assert!(!on_a_thumbnail(&h), "Tab leaves the grid's photos, not to another photo: {:?}", focused_name(&h));
+    assert!(tab_until(&mut h, true, on_a_thumbnail), "Shift+Tab came back to the grid's photos");
+    assert_eq!(focused_name(&h), thumb(paged), "Shift+Tab comes back to the active photo");
     // Shift+Tab moves the focus back out of the photos, and leaves the panels alone; Tab comes back to them
-    assert!(tab_until(&mut h, true, |h| !on_a_thumbnail(h)), "Shift+Tab never left the grid's photos");
-    assert!(h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to another control");
+    key(&mut h, "Tab", true);
+    assert!(!on_a_thumbnail(&h) && h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to the control before");
     assert_eq!(panels(&h), shown, "Shift+Tab from a focused photo moves the focus and hides no panel");
     assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab came back to the grid's photos");
 }
 
+/// An arrow and a rating typed in one pass, with the second photo active and focused by Tab (`focused`) or with
+/// nothing focused: the photo the arrow made active, and the photos the rating went to (by their place in the grid).
+fn arrow_and_rating_in_one_pass(focused: bool) -> (usize, Vec<usize>) {
+    let mut h = demo("view.photoGrid");
+    let order = visible(&mut h);
+    activate(&mut h, 1);
+    if focused {
+        assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
+        assert_eq!(focused_name(&h), thumb(order[1]));
+    }
+    let ratings = |h: &Headless| order.iter().map(|id| h.app.session.catalog.photo(*id).expect("the photo").rating).collect::<Vec<_>>();
+    let before = ratings(&h);
+    // a rating neither the second nor the third photo has yet
+    let (stars, digit) = [(1, egui::Key::Num1), (2, egui::Key::Num2), (3, egui::Key::Num3), (4, egui::Key::Num4)]
+        .into_iter()
+        .find(|(stars, _)| before.get(1..3).is_some_and(|two| !two.contains(stars)))
+        .expect("a free rating");
+    let key = |key, pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: egui::Modifiers::NONE };
+    h.events.extend([key(egui::Key::ArrowRight, true), key(egui::Key::ArrowRight, false), key(digit, true)]);
+    h.events.extend([egui::Event::Text(stars.to_string()), key(digit, false)]);
+    for _ in 0..3 {
+        h.step();
+    }
+    let active = h.app.session.active().and_then(|id| order.iter().position(|o| *o == id)).expect("an active photo in the grid");
+    let rated = ratings(&h).iter().zip(&before).enumerate().filter(|(_, (now, was))| now != was).map(|(at, _)| at).collect();
+    (active, rated)
+}
+
+/// A focused photo leaves an arrow and a rating typed in one pass (key repeat, fast typing, a batched script) to the
+/// photo keys exactly as nothing focused does: one move per press, and the rating on the same photo.
+#[test]
+fn an_arrow_and_a_rating_in_one_pass_act_on_a_focused_grid_photo_as_with_nothing_focused() {
+    let unfocused = arrow_and_rating_in_one_pass(false);
+    assert_eq!(unfocused.0, 2, "with nothing focused the arrow moves one photo");
+    assert_eq!(unfocused.1.len(), 1, "with nothing focused the rating goes to one photo: {unfocused:?}");
+    assert_eq!(arrow_and_rating_in_one_pass(true), unfocused, "a focused photo takes the same keys the same way");
+}
+
 #[test]
 fn tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_by_arrow() {
     let mut h = demo("view.detail");
@@ -117,9 +206,21 @@ fn tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_b
     };
     assert!(ring(&h), "the focused photo shows a focus ring");
     // the arrows move between photos and the photo keeps the focus
+    let live = |h: &Headless| {
+        let tree = h.view.accesskit.as_ref().expect("accessibility tree");
+        let id = crate::panels::detail::photo_live_id().accesskit_id();
+        tree.nodes.iter().find(|(node, _)| *node == id).map(|(_, node)| (node.live(), node.value().unwrap_or_default().to_owned()))
+    };
+    assert!(live(&h).is_none_or(|(_, said)| said.is_empty()), "the photo is not read twice when the focus arrives: {:?}", live(&h));
     key(&mut h, "ArrowRight", false);
-    assert_ne!(h.app.session.active(), Some(start), "ArrowRight on the focused photo moved to the next one");
+    let next = h.app.session.active().expect("an active photo");
+    assert_ne!(next, start, "ArrowRight on the focused photo moved to the next one");
     assert!(loupe_focused(&h));
+    // the focused node keeps its id, so a polite live region says the photo the arrow moved to
+    let (politeness, said) = live(&h).expect("a live region while the photo has the focus");
+    assert_eq!(politeness, Some(egui::accesskit::Live::Polite));
+    let file = h.app.session.catalog.photo(next).expect("the photo").file_name.clone();
+    assert!(said.starts_with("Photo:") && said.contains(&file), "{said:?}");
     key(&mut h, "ArrowLeft", false);
     assert_eq!(h.app.session.active(), Some(start));
     // Shift+Tab leaves the photo without hiding the panels, and its ring goes
diff --git a/crates/ui-egui/src/tests/scroll.rs b/crates/ui-egui/src/tests/scroll.rs
index 134961c46..5b4c252a3 100644
--- a/crates/ui-egui/src/tests/scroll.rs
+++ b/crates/ui-egui/src/tests/scroll.rs
@@ -140,8 +140,10 @@ fn long_view(library: &crate::tests_fixtures::SyntheticLibrary, view: crate::sta
     (h, ids)
 }
 
-/// Tab and Shift+Tab go to the stops built in the last pass: from the last photo in view, the next
-/// photo's cell has to be built although it is out of view, and the one before the first.
+/// The focus crosses the edge of the view to a photo out of view: in the filmstrip Tab and Shift+Tab go to the stops
+/// built in the last pass, from the last photo in view to the next photo, whose cell has to be built although it is
+/// out of view, and from the first to the one before. The grid's photos are one Tab stop, the active photo (#5713):
+/// there Right and Left move the active photo, and the focus with it, across the edge.
 #[test]
 fn tab_crosses_the_edge_of_the_grids_and_the_filmstrip() {
     use crate::state::ViewMode;
@@ -152,16 +154,29 @@ fn tab_crosses_the_edge_of_the_grids_and_the_filmstrip() {
         let (area, prefix, key) = if film { ("filmstrip", "film", "film") } else { ("grid:scroll", "thumb", "cell") };
         let cell = |h: &Headless, i: usize| widget_opt(h, &format!("{prefix}:{}", ids[i].0));
         let focus = |i: usize| egui::Id::unique((key, ids[i].0));
+        // the photo at `i` takes the focus (in the grid, as the active photo: its one Tab stop)
+        let focus_on = |h: &mut Headless, i: usize| {
+            if !film {
+                assert!(h.app.run("library.select", json!({"ids": [ids[i].0], "active": ids[i].0})).is_ok());
+                assert!(h.settle(SETTLE));
+            }
+            h.view.ctx.memory_mut(|m| m.request_focus(focus(i)));
+            h.step();
+        };
+        let (next, back) = if film {
+            (json!({"key": "Tab"}), json!({"key": "Tab", "shift": true}))
+        } else {
+            (json!({"key": "ArrowRight"}), json!({"key": "ArrowLeft"}))
+        };
         let viewport = widget(&h, area);
         let last = (0..ids.len()).rev().find(|&i| cell(&h, i).is_some_and(|r| r.intersects(viewport))).expect("visible cells");
-        h.view.ctx.memory_mut(|m| m.request_focus(focus(last)));
-        h.step();
+        focus_on(&mut h, last);
         assert!(h.view.ctx.memory(|m| m.has_focus(focus(last))), "{view:?}: the last visible photo has the focus");
-        assert_eq!(h.request("ui.key", json!({"key": "Tab"}), T)["ok"], true);
+        assert_eq!(h.request("ui.key", next, T)["ok"], true);
         assert!(h.settle(SETTLE));
-        assert!(h.view.ctx.memory(|m| m.has_focus(focus(last + 1))), "{view:?}: Tab goes on to the next photo, out of view");
+        assert!(h.view.ctx.memory(|m| m.has_focus(focus(last + 1))), "{view:?}: the focus goes on to the next photo, out of view");
 
-        // scrolled away from the start, Shift+Tab from the first visible photo goes back to the one before
+        // scrolled away from the start, the focus goes back from the first visible photo to the one before
         let at = viewport.center();
         assert_eq!(h.request("ui.move", json!({"x": at.x, "y": at.y}), T)["ok"], true);
         let far = if film { json!({"dx": -2.5 * cell(&h, 0).unwrap().width()}) } else { json!({"dy": -1.5 * cell(&h, 0).unwrap().height()}) };
@@ -169,11 +184,10 @@ fn tab_crosses_the_edge_of_the_grids_and_the_filmstrip() {
         assert!(h.settle(SETTLE));
         let first = (0..ids.len()).find(|&i| cell(&h, i).is_some_and(|r| r.intersects(viewport))).expect("visible cells");
         assert!(first > 1, "{view:?}: scrolled away from the start");
-        h.view.ctx.memory_mut(|m| m.request_focus(focus(first)));
-        h.step();
-        assert_eq!(h.request("ui.key", json!({"key": "Tab", "shift": true}), T)["ok"], true);
+        focus_on(&mut h, first);
+        assert_eq!(h.request("ui.key", back, T)["ok"], true);
         assert!(h.settle(SETTLE));
-        assert!(h.view.ctx.memory(|m| m.has_focus(focus(first - 1))), "{view:?}: Shift+Tab goes back to the previous photo, out of view");
+        assert!(h.view.ctx.memory(|m| m.has_focus(focus(first - 1))), "{view:?}: the focus goes back to the previous photo, out of view");
     }
 }
 
diff --git a/docs/parity-checklist.md b/docs/parity-checklist.md
index 57ddb0b2a..70f0b06e8 100644
--- a/docs/parity-checklist.md
+++ b/docs/parity-checklist.md
@@ -496,7 +496,7 @@ differences and missing bindings are in [ui-parity.md](ui-parity.md#shortcuts).
 | LR-BEHAV-TOOLTIPS | Tooltips with shortcuts | P0 | ✅ | `crates/ui-egui/src/panels/bottombar.rs` | |
 | LR-BEHAV-TEXTFIELD | Text fields behave alike | P1 | 🟡 | `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/topbar.rs`, `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/panels/right.rs` (`meta_field`), `crates/ui-egui/src/dialogs.rs`, `crates/ui-egui/src/panels/unnamed.rs` | one shared field: right-click Cut / Copy / Paste / Select All (no Paste in the browser), Esc gives back the text from before the edit, Return / leaving / Esc reported to the caller, optional select-on-focus; agents use `ui.clipboard` (MCP `clipboard`) and `ui.inspect` → `copied`. Used by Search Photos, slider values, the Info panel's metadata fields (multi-line captions), the one-field dialogs (New / Rename Album, New Smart Album, Rename / Merge Keywords, text prompts) and the unnamed faces' name field so far; Info, selected Settings fields, slideshow text and preset renames save when hidden or closed unless cancelled with Esc. Some dialogs, masking and keyword fields still use their own controls |
 | LR-BEHAV-HEADLESS | Headless UI snapshots | P2 | ✅ | `apps/lightcraft-cli/src/main.rs`, `crates/ui-egui/src/headless.rs`, `docs/control-protocol.md` | `snapshot` rasterizes the UI and defaults photo development to the CPU before the first frame, without adapter discovery; scaled dimensions are validated before allocation, and UI zoom preserves the requested physical viewport; JSON-lines control scripts are supported |
-| LR-BEHAV-ACCESS | Accessibility | P2 | 🟡 | `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/grid.rs`, `crates/ui-egui/src/panels/detail/filmstrip.rs`, `crates/ui-egui/tests/it/accessibility.rs`, `crates/ui-egui/tests/it/thumb_cells.rs`, `crates/ui-egui/tests/it/filmstrip_names.rs` | AccessKit (VoiceOver / Narrator / AT-SPI): sliders announce control, value, range and step and take Increment / Decrement (the value field beside each is named `<slider> value` and describes how to type or drag), buttons / icon buttons / dropdowns / section headers / sources their labels and state, text fields their caption, grid thumbnails file name, rating, flag and label, filmstrip thumbnails the same and whether they are selected (both are a list item with AccessKit's selected state, which macOS reads as "selected", not a toggled button, which it reads as a check box; `tests/it/thumb_cells.rs` checks the role, the selected state and that a screen reader's click selects the photo, `tests/it/filmstrip_names.rs` that the filmstrip says exactly what the grid says for the same photo). `tests/it/accessibility.rs` fails on an unnamed control, a slider without range or an untitled dialog in every view, Develop tool and 13 dialogs, and checks that Crop and Remove sliders are reached with Tab and that Tab walks the right panels top to bottom. Canvas tools by keyboard (`crates/ui-egui/src/canvas_keys.rs`, `crates/ui-egui/src/tests/canvas_keys.rs`): crop corners, edges and box, spot targets and sources, a New spot point (Return adds), radial / linear gradient handles and mask pins take the focus, are announced with their position and move with the arrows (Shift: further). While the White Balance selector, the Channel Mixer's Neutral pick, Point Color's sampler or Convert Negative's Film Base or Gray Point selector is armed, a cursor on the photo does the same and Return picks there as a click does (`crates/ui-egui/src/panels/detail/point_pick.rs`, `crates/ui-egui/src/tests/point_pick_keys.rs`); the Color Range eyedropper is pointer-only. Dialogs with one name field (New Album, New Smart Album, Save Metadata Preset, the renames) take the focus once when they open, so Tab and Shift+Tab reach their check box, Cancel and OK, and Return and Esc still confirm and cancel (`crates/ui-egui/src/tests/dialog_tab.rs`). The photo in Detail is named like its grid cell, `Photo: <file>, <rating>, <flag>, <label>` (`crates/ui-egui/src/panels/detail.rs`, `crates/ui-egui/tests/it/photo_name.rs`). Tab reaches the grid's photos and the photo in Detail; there the arrows move between photos, the grid's focus follows the active photo, the Detail photo shows a focus ring, and Shift+Tab leaves them without hiding the panels (`crates/ui-egui/src/tests/photo_focus.rs`, #5713). The grid's Thumbnail size control is a slider with its value and range; Increment / Decrement and Up / Down move it one step (`crates/ui-egui/src/panels/bottombar.rs`, `crates/ui-egui/tests/it/thumb_size_slider.rs`). Icon-only buttons (the tool strip, the view and Before/After / Filmstrip buttons of the bottom bar, the top bar's Import, the mask overlay and White Balance Selector buttons, the slideshow controls; `crates/ui-egui/src/panels/topbar.rs`) are named by their bare label and the tooltip's key hint ("Edit (E)" → name "Edit", description "E") is their description, which VoiceOver reads after a pause instead of on every visit. The top bar, tool strip and bottom bar are announced as toolbars, and the sidebar, photos, Tools / Presets panel and filmstrip as landmarks (`widgets::announce_region`, `crates/ui-egui/tests/it/landmarks.rs`). The Flatpak may talk to the accessibility bus (`--talk-name=org.a11y.Bus` in both manifests, checked by `packaging/check-app-specific.sh`), which AccessKit needs to reach AT-SPI inside the sandbox. Brush strokes and red-eye ellipses are pointer-only; not tried with a real screen reader ([audit](ui-parity.md#accessibility-audit)). The sidebar's and the keyword list's disclosure triangles say which row they open or close, as "Expand Travel" (`crates/ui-egui/tests/it/sidebar_names.rs`). A date header in the photo grid is named with the text it shows (`crates/ui-egui/tests/it/grid_names.rs`). Reduce motion (Settings ▸ Interface, `cmd:view.reduceMotion` (`{on?, follow?}`), `crates/ui-egui/src/motion.rs`): a click or Z zooms at once, egui's widget easing, scrolling to a photo (jumps), a trackpad or touch scroll's bounce at a panel's edge (stops there), the sync spinner and the activity bar's sweep stop; toast and slideshow fades stay; follows macOS Reduce Motion (NSWorkspace) until changed; Settings ▸ Interface ▸ Use the system setting hands the choice back; Windows, Linux and web: manual. Tested in `crates/ui-egui/src/tests/reduce_motion.rs`. |
+| LR-BEHAV-ACCESS | Accessibility | P2 | 🟡 | `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/grid.rs`, `crates/ui-egui/src/panels/detail/filmstrip.rs`, `crates/ui-egui/tests/it/accessibility.rs`, `crates/ui-egui/tests/it/thumb_cells.rs`, `crates/ui-egui/tests/it/filmstrip_names.rs` | AccessKit (VoiceOver / Narrator / AT-SPI): sliders announce control, value, range and step and take Increment / Decrement (the value field beside each is named `<slider> value` and describes how to type or drag), buttons / icon buttons / dropdowns / section headers / sources their labels and state, text fields their caption, grid thumbnails file name, rating, flag and label, filmstrip thumbnails the same and whether they are selected (both are a list item with AccessKit's selected state, which macOS reads as "selected", not a toggled button, which it reads as a check box; `tests/it/thumb_cells.rs` checks the role, the selected state and that a screen reader's click selects the photo, `tests/it/filmstrip_names.rs` that the filmstrip says exactly what the grid says for the same photo). `tests/it/accessibility.rs` fails on an unnamed control, a slider without range or an untitled dialog in every view, Develop tool and 13 dialogs, and checks that Crop and Remove sliders are reached with Tab and that Tab walks the right panels top to bottom. Canvas tools by keyboard (`crates/ui-egui/src/canvas_keys.rs`, `crates/ui-egui/src/tests/canvas_keys.rs`): crop corners, edges and box, spot targets and sources, a New spot point (Return adds), radial / linear gradient handles and mask pins take the focus, are announced with their position and move with the arrows (Shift: further). While the White Balance selector, the Channel Mixer's Neutral pick, Point Color's sampler or Convert Negative's Film Base or Gray Point selector is armed, a cursor on the photo does the same and Return picks there as a click does (`crates/ui-egui/src/panels/detail/point_pick.rs`, `crates/ui-egui/src/tests/point_pick_keys.rs`); the Color Range eyedropper is pointer-only. Dialogs with one name field (New Album, New Smart Album, Save Metadata Preset, the renames) take the focus once when they open, so Tab and Shift+Tab reach their check box, Cancel and OK, and Return and Esc still confirm and cancel (`crates/ui-egui/src/tests/dialog_tab.rs`). The photo in Detail is named like its grid cell, `Photo: <file>, <rating>, <flag>, <label>` (`crates/ui-egui/src/panels/detail.rs`, `crates/ui-egui/tests/it/photo_name.rs`). The grid's photos are one Tab stop, the active photo's cell, and Tab reaches the photo in Detail; there the arrows, Home, End and the page keys move between photos and the photo keys act on the focused photo, the grid's focus follows the active photo, Detail announces the new photo in a polite live region and shows a focus ring, and Shift+Tab leaves them without hiding the panels (`crates/ui-egui/src/tests/photo_focus.rs`, #5713). The grid's Thumbnail size control is a slider with its value and range; Increment / Decrement and Up / Down move it one step (`crates/ui-egui/src/panels/bottombar.rs`, `crates/ui-egui/tests/it/thumb_size_slider.rs`). Icon-only buttons (the tool strip, the view and Before/After / Filmstrip buttons of the bottom bar, the top bar's Import, the mask overlay and White Balance Selector buttons, the slideshow controls; `crates/ui-egui/src/panels/topbar.rs`) are named by their bare label and the tooltip's key hint ("Edit (E)" → name "Edit", description "E") is their description, which VoiceOver reads after a pause instead of on every visit. The top bar, tool strip and bottom bar are announced as toolbars, and the sidebar, photos, Tools / Presets panel and filmstrip as landmarks (`widgets::announce_region`, `crates/ui-egui/tests/it/landmarks.rs`). The Flatpak may talk to the accessibility bus (`--talk-name=org.a11y.Bus` in both manifests, checked by `packaging/check-app-specific.sh`), which AccessKit needs to reach AT-SPI inside the sandbox. Brush strokes and red-eye ellipses are pointer-only; not tried with a real screen reader ([audit](ui-parity.md#accessibility-audit)). The sidebar's and the keyword list's disclosure triangles say which row they open or close, as "Expand Travel" (`crates/ui-egui/tests/it/sidebar_names.rs`). A date header in the photo grid is named with the text it shows (`crates/ui-egui/tests/it/grid_names.rs`). Reduce motion (Settings ▸ Interface, `cmd:view.reduceMotion` (`{on?, follow?}`), `crates/ui-egui/src/motion.rs`): a click or Z zooms at once, egui's widget easing, scrolling to a photo (jumps), a trackpad or touch scroll's bounce at a panel's edge (stops there), the sync spinner and the activity bar's sweep stop; toast and slideshow fades stay; follows macOS Reduce Motion (NSWorkspace) until changed; Settings ▸ Interface ▸ Use the system setting hands the choice back; Windows, Linux and web: manual. Tested in `crates/ui-egui/src/tests/reduce_motion.rs`. |
 | LR-BEHAV-LOCALE | Language options | P2 | ✅ | `cmd:app.language.english`, `cmd:app.language.simplifiedChinese`, `cmd:app.language.traditionalChinese`, `cmd:app.language.japanese`, `cmd:app.language.portuguese`, `cmd:app.language.french`, `cmd:app.language.spanish`, `cmd:app.language.german`, `cmd:app.language.russian`, `cmd:app.language.ukrainian`, `cmd:app.language.georgian`, `cmd:app.language.polish`, `cmd:app.language.czech`, `cmd:app.language.italian`, `cmd:app.language.swedish`, `cmd:app.language.finnish`, `cmd:app.language.indonesian`, `cmd:app.language.vietnamese` | Settings > General > Language lists every language in the table and the active one is checked, after a first choice, Sync with System, that follows the system's preferred language again (`followSystemLanguage` in the settings file; that choice is the checked one while it is on); the commands are in no menu, so Edit has no Language submenu (docs/localization.md) |
 | LR-BEHAV-LOCALIZE | Localisation | P2 | 🟡 | `crates/ui-egui/src/i18n.rs`, `crates/ui-egui/locales/`, `docs/localization.md`, `docs/localization-zh-hans.md`, `docs/localization-zh-hant.md`, `docs/localization-ja.md`, `docs/localization-pt-br.md`, `docs/localization-es.md`, `docs/localization-de.md`, `docs/localization-ru.md`, `docs/localization-ka.md`, `docs/localization-pl.md` | One table entry per language (code, endonym, ISO 15924 script, catalog): English, Simplified Chinese, Traditional Chinese (Taiwan), Japanese, Brazilian Portuguese, Spanish, German, Russian, French, Ukrainian, Polish, Czech, Italian, Georgian, Swedish, Finnish, Indonesian and Vietnamese UI with a persisted language preference and craft-fonts regular/bold faces per script (a variable face, as for Arabic, is drawn heavier for bold from its one file); menus, edit, crop/masks, settings, import/export and primary progress messages. Adding a language registers the locale and its language command, plus two catalogs. Stock presets/profiles, history steps, library headings, date headings and capture times are localised (user-named items stay verbatim); the Ukrainian catalog covers every existing catalog key, command/control label and rule-editor label; the German catalog reports newly added gaps; the other catalogs fall back to English for messages they lack. Technical errors remain English; release notes are translated in German and Ukrainian; craft-fonts faces for other scripts (Thai, Arabic, …) are UI fallbacks in every language, for file, folder and album names (#736); Traditional Chinese borrows the Simplified Chinese face (no TC face in craft-fonts yet), and the web build embeds the Japanese, Thai and Georgian faces in WASM while loading the Simplified Chinese face from a separate font file. |
 | LR-BEHAV-LEARN | Tutorials | OOS | 🚫 | | |
@@ -832,7 +832,7 @@ GPU equivalence covers V18, V26 and V28 in SDR and HDR.
 
 | Date | Change | Summary |
 |---|---|---|
-| 2026-12-25 | patch | LR-BEHAV-ACCESS: with a grid photo or the Detail photo focused by Tab, the arrows move between photos and the grid's focus follows the active photo; the Detail photo shows a focus ring (#5713); status unchanged (🟡) |
+| 2026-12-25 | patch | LR-BEHAV-ACCESS: the grid's photos are one Tab stop on the active photo; with it or the Detail photo focused, the arrows, Home, End and the page keys move between photos and the grid's focus follows the active photo; the Detail photo shows a focus ring and announces the new photo (#5713); status unchanged (🟡) |
 | 2026-12-25 | patch | LR-EDIT-COLOR-GRADING: a menu on each wheel to copy, paste and reset it, or reset all four (`grading.copyWheel`, `grading.pasteWheel`, `grading.resetWheel`, #6524). Status and counts unchanged. |
 | 2026-12-25 | minor | LR-LIB-DELETE: Move Files to Trash… in the app (Photo menu, grid menu, Recently Deleted), in the background with a separate question before erasing; MCP needs `--allow-trash-files` (#2943). Status and counts unchanged. |
 | 2026-12-24 | minor | LR-EDIT-LIGHT-BLACKS, LRC-DEV-PROCESS: from process V31 global Blacks on raws moves the shadows in even steps (#1371); V1 to V30 keep their Blacks; statuses unchanged |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 9566b5b23..90b480130 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -3,9 +3,11 @@
 ## Unreleased
 
 ### Tab to the photos and move between them with the arrows
-- With a photo in the grid or the photo in Detail reached by Tab, the arrow keys now move to the next or previous
-  photo, as they do when nothing has the keyboard focus. In the grid the focus moves with the selection, so a screen
-  reader reads the photo you moved to. Before, the arrows did nothing there (#5713).
+- The grid's photos are one Tab stop: Tab enters them on the active photo and the next Tab leaves them. There, and
+  on the photo in Detail, the arrows, Home, End, Page Up and Page Down move between photos as they do when nothing
+  has the keyboard focus, and the rating, flag and label keys act on the photo with the focus. In the grid the focus
+  moves with the active photo, so a screen reader reads the photo you moved to; in Detail the new photo is announced.
+  Before, these keys did nothing there (#5713).
 - The photo in Detail shows a focus ring while it has the keyboard focus.
 - Shift+Tab from a focused photo moves the focus back to the control before it. With nothing focused (after a click on
   a photo, for example) Shift+Tab still hides all the panels.
```

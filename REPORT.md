# Report: 5837 (Shift+Tab) with 5713 (photos as focus stops)

Branch: claude/5837-fix
Head: ad5dbf48980cab82b868da1a3f20e5c039dafa90
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main, "Merge #6920 into main")
One commit. It fixes #5713. #5837 is only partly covered; the rest is the maintainer's decision (see below).

## What main does now (measured with a headless Tab walk, demo library, before any change)
- Grid: every visible thumbnail is already a Tab stop (host target `Mode::Control`, panels/detail/host.rs:65). It has
  the framework's focus ring, its name (file, rating, flag, label) and the role list item. So since #5713 was filed the
  grid has become reachable by Tab. But on a focused thumbnail the arrow keys, which should move between photos, did
  nothing. The runtime routes them to the cell as `Intent::Move`, which the cell never takes, and `keyboard_owned`
  (shortcuts.rs:711-719) leaves every arrow to a focused stop.
- Detail: the photo (`ui.interact(.., "loupe", click_and_drag)`, panels/detail.rs:236) is already a Tab stop, the
  last one, after the filmstrip. It is named "Photo: <file>, ..." with the role button. But it painted no focus ring,
  and an arrow moved egui's focus off it to the nearest widget, so the arrows did nothing for the photos.
- Shift+Tab: the app binds it as an alias of `view.allPanels` (Hide All Panels, shortcuts.rs:318). The app ships one
  keymap: defaults plus ALIASES, which the user can edit in Help > Keyboard Shortcuts. Plain Tab is unbound on purpose
  (docs/ui-parity.md:100). `reserve_panel_tab` (shortcuts.rs:490-506) gives Shift+Tab to the panel shortcut only while
  nothing has focus (no egui focus, no framework stop, no popup). The reporter's case is a photo selected by a click.
  A click releases the focus on purpose (#5836, host.rs:225-236), so nothing has focus and Shift+Tab hides the panels.
  From a photo reached by Tab, Shift+Tab already moved the focus back.

## Root cause
Focused photos were stops that kept the navigation keys and did not use them. The grid cell's moves were swallowed
by the runtime. In the shortcut pass, the focused-stop rule kept the arrows. On the Detail photo, egui's arrow focus
navigation moved the focus off it. A deeper cause: a click deliberately leaves nothing focused (#5836). So after a
click, a keyboard user has no focused photo and Shift+Tab means "hide panels". That is the #5837 conflict, and it is a
key-binding decision.

## What changed
- panels/grid.rs: records which photo surface has the focus (`mark_photo_focus`, `photos_have_focus`). A grid cell
  takes the focus when its photo becomes active while another cell has it (`follow_focus`). So the ring and the screen
  reader follow the selection. A Tab between cells does not change the active photo and is left alone.
- shortcuts.rs: `return_photo_arrows` takes the untaken Left/Right/Up/Down moves the runtime routed to a focused grid
  cell, settles them, and puts the original arrow presses back into egui's input for the normal shortcut pass.
  `keyboard_owned` no longer keeps the arrows when a photo has the focus. Enter, Space and Tab stay the stop's.
- panels/detail.rs: the focused Detail photo sets egui's focus-lock filter for the arrows, as canvas handles do
  (canvas_keys.rs). It also draws a 2 pt ring in the theme's `focus` token, which already has a 3:1 contrast test
  in theme.rs.
- docs: a What's New entry, and the LR-BEHAV-ACCESS row plus a history line in docs/parity-checklist.md.
- No change to Shift+Tab or Tab bindings, `reserve_panel_tab`, or click behaviour: the panel shortcuts work as before.

## Tests
New: crates/ui-egui/src/tests/photo_focus.rs (headless, keyboard-driven, reads the AccessKit tree):
- tab_reaches_the_grid_photos_and_the_arrows_move_the_focus_with_the_selection: Tab reaches a thumbnail. Its focused
  node is a ListItem named by its file. Right moves to another photo, the focus and the focused node's name follow it,
  and Left comes back. Shift+Tab leaves the photos without a trap and hides no panel. Tab comes back.
- tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_by_arrow: Tab reaches the photo. Its
  focused node is a Button named "Photo: ...", and a ring in the focus colour runs around it. Right changes the photo
  and the photo keeps the focus. Left comes back. Shift+Tab moves the focus away, hides no panel, and the ring goes.
Reverted check: I removed the three source changes and kept the tests. Both tests fail: the grid test at the arrow
step (photo_focus.rs:88, the active photo did not change) and the Detail test at the ring (photo_focus.rs:118). Both
pass with the change.

## Checks
Ran:
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- clippy --all-targets: only the 20 known drop_non_drop errors in existing test files. No other findings.
- lib tests at RUST_TEST_THREADS=2, filtered to shortcuts, panel_keys, grid, canvas_keys, scroll_focus, keymap, focus,
  filmstrip, detail, arrow, loupe, escape and tab: 999 passed, 0 failed, 2 ignored.
- tests/it, filtered to accessibility, thumb_cells, photo_name, grid_names, landmarks and filmstrip_names: 22 passed.
- cargo xtask parity: OK.
- cargo xtask wasm: passed (after installing the wasm32 target; its dead-code warnings are existing ones).
Not run:
- the full ui-egui lib suite (runs out of memory here), cargo xtask ci / ci --quick (same reason), other crates'
  tests (no other crate changed), the Windows leg.
- No windowed screenshot: the ring and the tree were checked in the headless tests instead.
- Not tried with a real screen reader.

## What is left of #5837 (needs a maintainer's decision)
After a mouse click on a photo, nothing has the focus (#5836), so Shift+Tab is still Hide All Panels there, as in the
reference app's Classic keymap. Two ways to give it the reporter's behaviour, both visible to people who use the
shortcut:
1. Let a click on a thumbnail keep the keyboard focus on that cell (undoing part of #5836's surrender for grid cells
   only). Shift+Tab after a click would then walk back to the folder list, and Hide All Panels would work only with
   nothing focused (after Escape).
2. Move Hide All Panels off Shift+Tab (keep it in Window > Hide All Panels and in the keymap editor) and let Shift+Tab
   always move the focus.
Either way, the What's New line and docs/ui-parity.md:100 need updating.

## Follow-ups (not in this change)
- Tab order inside the grid is not reading order. A headless walk visited thumb:21, 14, 7, 6, 20, 13, 5 ... (cells are
  registered in draw order, grid.rs show_inner). Each visible photo is its own Tab stop, so reaching the photos takes
  one Tab per photo. A grid would normally be one stop with the arrows inside (a roving group). This needs a design
  decision.
- The loupe is the last Tab stop in Detail, after every filmstrip cell (panels/detail.rs:206-236 draws the filmstrip
  first), which is not where it appears on screen.
- Home, End, Page Up and Page Down on a focused grid cell are not kept by the stop, so they run as shortcuts. After
  Page Down the focused cell may scroll out of the built rows and lose the focus. `follow_focus` only moves the focus
  when the new active cell is built in that pass.

## Comment for #5713 / #5837 (under 120 words)
The photos in the grid and Detail can be reached with Tab and now act like photos: the arrow keys move between them,
the grid's focus follows the selection, and the Detail photo shows a focus ring. Shift+Tab from a photo reached with
Tab moves the focus back and hides nothing. After a mouse click on a photo, nothing has the focus (#5836), so Shift+Tab
still runs Hide All Panels there. Changing that means either keeping the focus on the clicked photo or moving Hide All
Panels to another key. That is a maintainer's call, so #5837 stays open for it.

## Draft PR
Title: Arrows move between photos when a grid photo or the Detail photo has the keyboard focus

Body:
Tab already reached the grid's thumbnails and the photo in Detail, but once one of them had the focus the arrow keys did
nothing: the grid cell's arrow moves were routed to the cell and dropped, the shortcut pass left every arrow to the
focused control, and on the Detail photo egui moved the focus away on an arrow. The Detail photo also showed no focus
ring.

Now a focused photo leaves the arrows to photo navigation. In the grid the keyboard focus follows the active photo, so
the focus ring and a screen reader follow the selection. The Detail photo keeps the focus on an arrow and draws a focus
ring in the theme's focus colour. Shift+Tab from a focused photo moves the focus to the control before it and hides no
panel. With nothing focused (after a mouse click on a photo, for example), Shift+Tab still hides all the panels. Which
key should do what in that case is left for #5837.

Fixes #5713
Part of #5837

Accessibility
- New headless tests (crates/ui-egui/src/tests/photo_focus.rs) drive Tab, the arrows and Shift+Tab by keyboard. They
  check where the focus is after each step, the focused AccessKit node's role and name (a list item named by its file
  in the grid, a button named "Photo: ..." in Detail), and the focus ring. Both tests fail without the change.
- Focus handling changed, so this needs a screen reader test.

Checks: fmt; clippy -D warnings on the lib (all targets: only the known drop_non_drop errors in existing test files);
the related lib tests (999 passed) and the accessibility integration tests (22 passed); xtask parity; xtask wasm.
Not run: the full ui-egui suite, the Windows leg.

## Exact diff

```diff
diff --git a/crates/ui-egui/src/panels/detail.rs b/crates/ui-egui/src/panels/detail.rs
index 1f08f5993..aedfa3bc6 100644
--- a/crates/ui-egui/src/panels/detail.rs
+++ b/crates/ui-egui/src/panels/detail.rs
@@ -468,6 +468,14 @@ pub fn show(app: &mut LightcraftApp, ui: &mut egui::Ui) {
     if !fullscreen {
         photo.preview_only.as_deref().inspect(|why| preview_only_pill(ui, canvas, why));
     }
+    // Tab reaches the photo: its focus shows, and the arrows then move between photos as with nothing focused (#5713)
+    if resp.has_focus() {
+        super::grid::mark_photo_focus(ui.ctx(), &resp, Some(id));
+        // the arrows are the photos': egui keeps them from moving the focus to the nearest widget
+        let arrows = egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false };
+        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
+        ui.painter().rect_stroke(canvas, 0.0, Stroke::new(2.0, t.focus), StrokeKind::Inside);
+    }
     loupe_context_menu(app, ui, &resp, id);
 }
 
diff --git a/crates/ui-egui/src/panels/grid.rs b/crates/ui-egui/src/panels/grid.rs
index 2a95d6f9a..23476105c 100644
--- a/crates/ui-egui/src/panels/grid.rs
+++ b/crates/ui-egui/src/panels/grid.rs
@@ -1123,6 +1123,7 @@ fn cell(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, r: Rect, view:
     if let Some(resp) = &resp {
         crate::widgets::register_response(format!("thumb:{}", id.0), r, resp);
         super::second::thumbnail(app, id, resp);
+        follow_focus(ui.ctx(), resp, id, app.session.active());
     }
     let hovered = resp.as_ref().is_some_and(|resp| resp.hovered());
     let p = ui.painter();
@@ -1154,6 +1155,59 @@ fn cell(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, r: Rect, view:
     }
 }
 
+/// The photo surface that had the keyboard focus in the last pass (a grid cell, the Detail view's photo), with the
+/// photo that was active then.
+#[derive(Clone, Copy)]
+struct PhotoFocus {
+    widget: egui::Id,
+    active: Option<PhotoId>,
+}
+
+fn photo_focus_key() -> egui::Id {
+    egui::Id::unique("lc-photo-surface-focus")
+}
+
+/// Records that `response`, a photo surface (a grid cell, the Detail view's photo), has the keyboard focus, with
+/// `active`, the active photo when the focus came to it: [`photos_have_focus`] then holds, so the arrows reach photo
+/// navigation. A surface that keeps the focus keeps the photo it was recorded with, so [`follow_focus`] sees the
+/// active photo change whichever cell is drawn first.
+pub(crate) fn mark_photo_focus(ctx: &egui::Context, response: &egui::Response, active: Option<PhotoId>) {
+    if !response.has_focus() {
+        return;
+    }
+    ctx.data_mut(|d| {
+        if d.get_temp::<PhotoFocus>(photo_focus_key()).is_none_or(|was| was.widget != response.id) {
+            d.insert_temp(photo_focus_key(), PhotoFocus { widget: response.id, active });
+        }
+    });
+}
+
+/// Whether the keyboard focus is on a photo surface (a grid cell, the Detail view's photo): the arrows then move
+/// between photos, as with nothing focused, instead of being kept by the focused control (#5713).
+pub(crate) fn photos_have_focus(ctx: &egui::Context) -> bool {
+    let focused = ctx.memory(|m| m.focused());
+    focused.is_some() && focused == ctx.data(|d| d.get_temp::<PhotoFocus>(photo_focus_key())).map(|f| f.widget)
+}
+
+/// Keeps the keyboard focus with the active photo: while a grid cell has the focus and the active photo changes (an
+/// arrow, Home or End moved it), the active photo's cell takes the focus, so the focus ring, the screen reader and
+/// the next arrow follow the selection. A Tab between cells moves the focus without changing the active photo, so
+/// it stays where Tab put it.
+fn follow_focus(ctx: &egui::Context, response: &egui::Response, id: PhotoId, active: Option<PhotoId>) {
+    if response.has_focus() {
+        mark_photo_focus(ctx, response, active);
+        return;
+    }
+    if active != Some(id) || !photos_have_focus(ctx) {
+        return;
+    }
+    let Some(was) = ctx.data(|d| d.get_temp::<PhotoFocus>(photo_focus_key())) else { return };
+    if was.active != active {
+        response.request_focus();
+        ctx.data_mut(|d| d.insert_temp(photo_focus_key(), PhotoFocus { widget: response.id, active }));
+    }
+}
+
 /// What a screen reader says for a photo's thumbnail, in the grid and in the filmstrip: the file,
 /// then rating / flag / label.
 pub(crate) fn photo_spoken(catalog: &lightcraft_catalog::Catalog, photo: &lightcraft_catalog::Photo) -> String {
diff --git a/crates/ui-egui/src/shortcuts.rs b/crates/ui-egui/src/shortcuts.rs
index 3c02de7d5..f783753a5 100644
--- a/crates/ui-egui/src/shortcuts.rs
+++ b/crates/ui-egui/src/shortcuts.rs
@@ -425,6 +425,34 @@ pub(crate) fn framework_commands(keymap: &Keymap) -> craft::ui::runtime::command
     CommandInput::new().overrides(overrides)
 }
 
+/// The arrows the runtime routed to a focused photo (a grid cell) as moves, which the cell has no use for, go back to
+/// egui's input as the presses they were: photo navigation then reads them as with nothing focused (#5713).
+fn return_photo_arrows(ctx: &egui::Context) {
+    use craft::behavior::NavMove;
+    use craft::ui::runtime::keys::{intents_of, pass_events, settle};
+    if craft::ui::runtime::measure::active(ctx) || !crate::panels::grid::photos_have_focus(ctx) {
+        return;
+    }
+    let Some(rec) = craft::ui::runtime::focus::focused_rec(ctx) else { return };
+    let mut intents = intents_of(ctx, Some(rec.stop.id), false);
+    let mut took = false;
+    while intents.take_move_where(|mv, _| matches!(mv, NavMove::Back | NavMove::Forward | NavMove::Up | NavMove::Down)).is_some() {
+        took = true;
+    }
+    if !took {
+        return;
+    }
+    settle(ctx, Some(rec.stop.id), &intents);
+    let arrows: Vec<egui::Event> = pass_events(ctx)
+        .into_iter()
+        .map(|(_, event)| event)
+        .filter(|event| {
+            matches!(event, egui::Event::Key { key: Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown, pressed: true, .. })
+        })
+        .collect();
+    ctx.input_mut(|i| i.events.extend(arrows));
+}
+
 /// Takes the Escape (`Intent::Cancel`) the runtime routed to the focused framework stop this pass and that stop left
 /// untaken, when `owns` says the stop is the caller's (a menu opener, or a field that leaves an Escape it has no use
 /// for), so the caller can act on it.
@@ -710,12 +738,13 @@ fn keyboard_owned(app: &LightcraftApp, ctx: &egui::Context) -> bool {
     // A framework stop keeps the keys it uses (the runtime takes them); only one that types owns the rest.
     if craft::ui::runtime::focus::focused_rec(ctx).is_some() {
         // A focused control that doesn't type still owns activation and navigation (Enter, Space, Tab and the
-        // arrows: a host target reads them from egui's input too); its letters and Escape stay the app's.
+        // arrows: a host target reads them from egui's input too); its letters and Escape stay the app's. A focused
+        // photo (a grid cell, the Detail view's photo) leaves the arrows to photo navigation (#5713).
+        let arrows = !crate::panels::grid::photos_have_focus(ctx);
         return crate::text_field::typing(ctx)
             || ctx.input(|input| {
-                [Key::Enter, Key::Space, Key::Tab, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown]
-                    .iter()
-                    .any(|key| input.key_pressed(*key))
+                [Key::Enter, Key::Space, Key::Tab].iter().any(|key| input.key_pressed(*key))
+                    || (arrows && [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown].iter().any(|key| input.key_pressed(*key)))
             });
     }
     if !ctx.egui_wants_keyboard_input() {
@@ -879,6 +908,7 @@ pub fn handle(app: &mut LightcraftApp, ctx: &egui::Context) {
     // Left/Right the slider key pass took from the input: taken now, so they are consumed even when this pass
     // returns early. A stash of an earlier pass that never ran has lost its moment.
     let (held, nudged) = crate::panels::edit::take_horizontal(ctx);
+    return_photo_arrows(ctx);
     ctx.data_mut(|data| data.remove::<Deferred>(deferred_key()));
     // Alt+digit presses the runtime held back for the app (see `hold_alt_digits`) come back as ordinary key events,
     // so the bindings below read them like any other key.
diff --git a/crates/ui-egui/src/tests.rs b/crates/ui-egui/src/tests.rs
index 58f0e11f1..a96fb4827 100644
--- a/crates/ui-egui/src/tests.rs
+++ b/crates/ui-egui/src/tests.rs
@@ -121,6 +121,7 @@ mod panel_restore;
 pub(super) mod panels;
 mod paste_feedback;
 mod people_scope;
+mod photo_focus;
 mod point_color;
 mod point_pick_keys;
 mod ported_fills;
diff --git a/crates/ui-egui/src/tests/photo_focus.rs b/crates/ui-egui/src/tests/photo_focus.rs
new file mode 100644
index 000000000..51db002bc
--- /dev/null
+++ b/crates/ui-egui/src/tests/photo_focus.rs
@@ -0,0 +1,130 @@
+//! Headless tests of the photos as keyboard focus stops (#5713): Tab reaches the grid's photos and the Detail view's
+//! photo, the arrows then move between photos with the focus and the selection together, the focus shows and is
+//! named, and Shift+Tab leaves the photos again without hiding the panels.
+
+use std::time::Duration;
+
+use serde_json::json;
+
+use crate::headless::Headless;
+use crate::{LightcraftApp, Services};
+
+const T: Duration = Duration::from_secs(20);
+const SETTLE: Duration = Duration::from_secs(120);
+/// More presses than the window has stops: a walk that has not arrived by then never will.
+const MAX_PRESSES: usize = 300;
+
+fn demo(view: &str) -> Headless {
+    let services = Services { png: None, ..Default::default() };
+    let mut app = LightcraftApp::new(lightcraft_engine::Session::with_demo(), services);
+    app.ui.settings.gpu = false;
+    let mut h = Headless::new(app, [1400.0, 900.0], 1.0);
+    h.view.ctx.enable_accesskit();
+    h.step();
+    assert!(h.app.run(view, json!({})).is_ok());
+    h.app.ui.left_panel = true;
+    h.settle(SETTLE);
+    h
+}
+
+fn key(h: &mut Headless, k: &str, shift: bool) {
+    let r = h.request("ui.key", json!({"key": k, "shift": shift}), T);
+    assert_eq!(r["ok"], true, "{r}");
+    for _ in 0..3 {
+        h.step();
+    }
+}
+
+/// The control-channel name of the widget with the keyboard focus.
+fn focused_name(h: &Headless) -> Option<String> {
+    let id = h.view.ctx.memory(|m| m.focused())?;
+    h.app.widget_hits.iter().find(|(_, hit)| hit.id == id).map(|(name, _)| name.clone())
+}
+
+fn loupe_focused(h: &Headless) -> bool {
+    h.view.ctx.memory(|m| m.focused()) == Some(egui::Id::unique("loupe"))
+}
+
+/// Presses Tab (Shift+Tab with `back`) until `arrived`, and says whether it did.
+fn tab_until(h: &mut Headless, back: bool, arrived: impl Fn(&Headless) -> bool) -> bool {
+    (0..MAX_PRESSES).any(|_| {
+        key(h, "Tab", back);
+        arrived(h)
+    })
+}
+
+fn on_a_thumbnail(h: &Headless) -> bool {
+    focused_name(h).is_some_and(|name| name.starts_with("thumb:"))
+}
+
+/// The panels Shift+Tab would hide: (left panel, right panel, filmstrip).
+fn panels(h: &Headless) -> (bool, crate::state::RightPanel, bool) {
+    (h.app.ui.left_panel, h.app.ui.right, h.app.ui.filmstrip)
+}
+
+/// The AccessKit node of the keyboard focus: its role and name.
+fn focused_node(h: &Headless) -> (egui::accesskit::Role, String) {
+    let tree = h.view.accesskit.as_ref().expect("accessibility tree");
+    let node = tree.nodes.iter().find(|(id, _)| *id == tree.focus).map(|(_, node)| node).expect("the focused node is in the tree");
+    (node.role(), node.label().unwrap_or_default().to_owned())
+}
+
+#[test]
+fn tab_reaches_the_grid_photos_and_the_arrows_move_the_focus_with_the_selection() {
+    let mut h = demo("view.photoGrid");
+    let shown = panels(&h);
+    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
+    let start = h.app.session.active().expect("an active photo");
+    let file = |h: &Headless, id: lightcraft_catalog::PhotoId| h.app.session.catalog.photo(id).expect("the photo").file_name.clone();
+    // the photo with the focus is named and is a list item to a screen reader
+    let focused = focused_name(&h).expect("a named cell");
+    let id = lightcraft_catalog::PhotoId(focused.trim_start_matches("thumb:").parse().expect("a photo id"));
+    let (role, name) = focused_node(&h);
+    assert_eq!(role, egui::accesskit::Role::ListItem);
+    assert!(name.starts_with(&file(&h, id)), "{name:?}");
+    // the arrows move between photos, and the focus goes with the active photo
+    key(&mut h, "ArrowRight", false);
+    let next = h.app.session.active().expect("an active photo");
+    assert_ne!(next, start, "ArrowRight on a focused photo moved to another photo");
+    assert_eq!(focused_name(&h), Some(format!("thumb:{}", next.0)), "the focus follows the active photo");
+    assert!(focused_node(&h).1.starts_with(&file(&h, next)), "the screen reader hears the photo the arrow moved to");
+    key(&mut h, "ArrowLeft", false);
+    assert_eq!(h.app.session.active(), Some(start));
+    assert_eq!(focused_name(&h), Some(format!("thumb:{}", start.0)));
+    // Shift+Tab moves the focus back out of the photos, and leaves the panels alone; Tab comes back to them
+    assert!(tab_until(&mut h, true, |h| !on_a_thumbnail(h)), "Shift+Tab never left the grid's photos");
+    assert!(h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to another control");
+    assert_eq!(panels(&h), shown, "Shift+Tab from a focused photo moves the focus and hides no panel");
+    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab came back to the grid's photos");
+}
+
+#[test]
+fn tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_by_arrow() {
+    let mut h = demo("view.detail");
+    let shown = panels(&h);
+    assert!(tab_until(&mut h, false, loupe_focused), "Tab never reached the Detail view's photo");
+    let start = h.app.session.active().expect("an active photo");
+    let (role, name) = focused_node(&h);
+    assert_eq!(role, egui::accesskit::Role::Button);
+    assert!(name.starts_with("Photo:"), "{name:?}");
+    // a focus ring in the theme's focus colour runs around the photo's area
+    let canvas = h.app.canvas_rect.expect("the photo's area");
+    let focus = crate::theme::Tokens::get(&h.view.ctx).focus;
+    let ring = |h: &Headless| {
+        h.view.painted_shapes().iter().any(|shape| {
+            matches!(shape, egui::epaint::Shape::Rect(r) if r.stroke.color == focus && r.stroke.width > 0.0 && r.rect.contains_rect(canvas.shrink(1.0)))
+        })
+    };
+    assert!(ring(&h), "the focused photo shows a focus ring");
+    // the arrows move between photos and the photo keeps the focus
+    key(&mut h, "ArrowRight", false);
+    assert_ne!(h.app.session.active(), Some(start), "ArrowRight on the focused photo moved to the next one");
+    assert!(loupe_focused(&h));
+    key(&mut h, "ArrowLeft", false);
+    assert_eq!(h.app.session.active(), Some(start));
+    // Shift+Tab leaves the photo without hiding the panels, and its ring goes
+    key(&mut h, "Tab", true);
+    assert!(!loupe_focused(&h) && h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to the control before");
+    assert_eq!(panels(&h), shown, "Shift+Tab from the focused photo hides no panel");
+    assert!(!ring(&h), "the ring goes with the focus");
+}
diff --git a/docs/parity-checklist.md b/docs/parity-checklist.md
index 564884731..6a8fff14d 100644
--- a/docs/parity-checklist.md
+++ b/docs/parity-checklist.md
@@ -496,7 +496,7 @@ differences and missing bindings are in [ui-parity.md](ui-parity.md#shortcuts).
 | LR-BEHAV-TOOLTIPS | Tooltips with shortcuts | P0 | ✅ | `crates/ui-egui/src/panels/bottombar.rs` | |
 | LR-BEHAV-TEXTFIELD | Text fields behave alike | P1 | 🟡 | `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/topbar.rs`, `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/panels/right.rs` (`meta_field`), `crates/ui-egui/src/dialogs.rs`, `crates/ui-egui/src/panels/unnamed.rs` | one shared field: right-click Cut / Copy / Paste / Select All (no Paste in the browser), Esc gives back the text from before the edit, Return / leaving / Esc reported to the caller, optional select-on-focus; agents use `ui.clipboard` (MCP `clipboard`) and `ui.inspect` → `copied`. Used by Search Photos, slider values, the Info panel's metadata fields (multi-line captions), the one-field dialogs (New / Rename Album, New Smart Album, Rename / Merge Keywords, text prompts) and the unnamed faces' name field so far; Info, selected Settings fields, slideshow text and preset renames save when hidden or closed unless cancelled with Esc. Some dialogs, masking and keyword fields still use their own controls |
 | LR-BEHAV-HEADLESS | Headless UI snapshots | P2 | ✅ | `apps/lightcraft-cli/src/main.rs`, `crates/ui-egui/src/headless.rs`, `docs/control-protocol.md` | `snapshot` rasterizes the UI and defaults photo development to the CPU before the first frame, without adapter discovery; scaled dimensions are validated before allocation, and UI zoom preserves the requested physical viewport; JSON-lines control scripts are supported |
-| LR-BEHAV-ACCESS | Accessibility | P2 | 🟡 | `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/grid.rs`, `crates/ui-egui/src/panels/detail/filmstrip.rs`, `crates/ui-egui/tests/it/accessibility.rs`, `crates/ui-egui/tests/it/thumb_cells.rs`, `crates/ui-egui/tests/it/filmstrip_names.rs` | AccessKit (VoiceOver / Narrator / AT-SPI): sliders announce control, value, range and step and take Increment / Decrement (the value field beside each is named `<slider> value` and describes how to type or drag), buttons / icon buttons / dropdowns / section headers / sources their labels and state, text fields their caption, grid thumbnails file name, rating, flag and label, filmstrip thumbnails the same and whether they are selected (both are a list item with AccessKit's selected state, which macOS reads as "selected", not a toggled button, which it reads as a check box; `tests/it/thumb_cells.rs` checks the role, the selected state and that a screen reader's click selects the photo, `tests/it/filmstrip_names.rs` that the filmstrip says exactly what the grid says for the same photo). `tests/it/accessibility.rs` fails on an unnamed control, a slider without range or an untitled dialog in every view, Develop tool and 13 dialogs, and checks that Crop and Remove sliders are reached with Tab and that Tab walks the right panels top to bottom. Canvas tools by keyboard (`crates/ui-egui/src/canvas_keys.rs`, `crates/ui-egui/src/tests/canvas_keys.rs`): crop corners, edges and box, spot targets and sources, a New spot point (Return adds), radial / linear gradient handles and mask pins take the focus, are announced with their position and move with the arrows (Shift: further). While the White Balance selector, the Channel Mixer's Neutral pick, Point Color's sampler or Convert Negative's Film Base or Gray Point selector is armed, a cursor on the photo does the same and Return picks there as a click does (`crates/ui-egui/src/panels/detail/point_pick.rs`, `crates/ui-egui/src/tests/point_pick_keys.rs`); the Color Range eyedropper is pointer-only. Dialogs with one name field (New Album, New Smart Album, Save Metadata Preset, the renames) take the focus once when they open, so Tab and Shift+Tab reach their check box, Cancel and OK, and Return and Esc still confirm and cancel (`crates/ui-egui/src/tests/dialog_tab.rs`). The photo in Detail is named like its grid cell, `Photo: <file>, <rating>, <flag>, <label>` (`crates/ui-egui/src/panels/detail.rs`, `crates/ui-egui/tests/it/photo_name.rs`). The grid's Thumbnail size control is a slider with its value and range; Increment / Decrement and Up / Down move it one step (`crates/ui-egui/src/panels/bottombar.rs`, `crates/ui-egui/tests/it/thumb_size_slider.rs`). Icon-only buttons (the tool strip, the view and Before/After / Filmstrip buttons of the bottom bar, the top bar's Import, the mask overlay and White Balance Selector buttons, the slideshow controls; `crates/ui-egui/src/panels/topbar.rs`) are named by their bare label and the tooltip's key hint ("Edit (E)" → name "Edit", description "E") is their description, which VoiceOver reads after a pause instead of on every visit. The top bar, tool strip and bottom bar are announced as toolbars, and the sidebar, photos, Tools / Presets panel and filmstrip as landmarks (`widgets::announce_region`, `crates/ui-egui/tests/it/landmarks.rs`). The Flatpak may talk to the accessibility bus (`--talk-name=org.a11y.Bus` in both manifests, checked by `packaging/check-app-specific.sh`), which AccessKit needs to reach AT-SPI inside the sandbox. Brush strokes and red-eye ellipses are pointer-only; not tried with a real screen reader ([audit](ui-parity.md#accessibility-audit)). The sidebar's and the keyword list's disclosure triangles say which row they open or close, as "Expand Travel" (`crates/ui-egui/tests/it/sidebar_names.rs`). A date header in the photo grid is named with the text it shows (`crates/ui-egui/tests/it/grid_names.rs`). Reduce motion (Settings ▸ Interface, `cmd:view.reduceMotion` (`{on?, follow?}`), `crates/ui-egui/src/motion.rs`): a click or Z zooms at once, egui's widget easing, scrolling to a photo (jumps), a trackpad or touch scroll's bounce at a panel's edge (stops there), the sync spinner and the activity bar's sweep stop; toast and slideshow fades stay; follows macOS Reduce Motion (NSWorkspace) until changed; Settings ▸ Interface ▸ Use the system setting hands the choice back; Windows, Linux and web: manual. Tested in `crates/ui-egui/src/tests/reduce_motion.rs`. |
+| LR-BEHAV-ACCESS | Accessibility | P2 | 🟡 | `crates/ui-egui/src/widgets.rs`, `crates/ui-egui/src/widgets/text_field.rs`, `crates/ui-egui/src/panels/grid.rs`, `crates/ui-egui/src/panels/detail/filmstrip.rs`, `crates/ui-egui/tests/it/accessibility.rs`, `crates/ui-egui/tests/it/thumb_cells.rs`, `crates/ui-egui/tests/it/filmstrip_names.rs` | AccessKit (VoiceOver / Narrator / AT-SPI): sliders announce control, value, range and step and take Increment / Decrement (the value field beside each is named `<slider> value` and describes how to type or drag), buttons / icon buttons / dropdowns / section headers / sources their labels and state, text fields their caption, grid thumbnails file name, rating, flag and label, filmstrip thumbnails the same and whether they are selected (both are a list item with AccessKit's selected state, which macOS reads as "selected", not a toggled button, which it reads as a check box; `tests/it/thumb_cells.rs` checks the role, the selected state and that a screen reader's click selects the photo, `tests/it/filmstrip_names.rs` that the filmstrip says exactly what the grid says for the same photo). `tests/it/accessibility.rs` fails on an unnamed control, a slider without range or an untitled dialog in every view, Develop tool and 13 dialogs, and checks that Crop and Remove sliders are reached with Tab and that Tab walks the right panels top to bottom. Canvas tools by keyboard (`crates/ui-egui/src/canvas_keys.rs`, `crates/ui-egui/src/tests/canvas_keys.rs`): crop corners, edges and box, spot targets and sources, a New spot point (Return adds), radial / linear gradient handles and mask pins take the focus, are announced with their position and move with the arrows (Shift: further). While the White Balance selector, the Channel Mixer's Neutral pick, Point Color's sampler or Convert Negative's Film Base or Gray Point selector is armed, a cursor on the photo does the same and Return picks there as a click does (`crates/ui-egui/src/panels/detail/point_pick.rs`, `crates/ui-egui/src/tests/point_pick_keys.rs`); the Color Range eyedropper is pointer-only. Dialogs with one name field (New Album, New Smart Album, Save Metadata Preset, the renames) take the focus once when they open, so Tab and Shift+Tab reach their check box, Cancel and OK, and Return and Esc still confirm and cancel (`crates/ui-egui/src/tests/dialog_tab.rs`). The photo in Detail is named like its grid cell, `Photo: <file>, <rating>, <flag>, <label>` (`crates/ui-egui/src/panels/detail.rs`, `crates/ui-egui/tests/it/photo_name.rs`). Tab reaches the grid's photos and the photo in Detail; there the arrows move between photos, the grid's focus follows the active photo, the Detail photo shows a focus ring, and Shift+Tab leaves them without hiding the panels (`crates/ui-egui/src/tests/photo_focus.rs`, #5713). The grid's Thumbnail size control is a slider with its value and range; Increment / Decrement and Up / Down move it one step (`crates/ui-egui/src/panels/bottombar.rs`, `crates/ui-egui/tests/it/thumb_size_slider.rs`). Icon-only buttons (the tool strip, the view and Before/After / Filmstrip buttons of the bottom bar, the top bar's Import, the mask overlay and White Balance Selector buttons, the slideshow controls; `crates/ui-egui/src/panels/topbar.rs`) are named by their bare label and the tooltip's key hint ("Edit (E)" → name "Edit", description "E") is their description, which VoiceOver reads after a pause instead of on every visit. The top bar, tool strip and bottom bar are announced as toolbars, and the sidebar, photos, Tools / Presets panel and filmstrip as landmarks (`widgets::announce_region`, `crates/ui-egui/tests/it/landmarks.rs`). The Flatpak may talk to the accessibility bus (`--talk-name=org.a11y.Bus` in both manifests, checked by `packaging/check-app-specific.sh`), which AccessKit needs to reach AT-SPI inside the sandbox. Brush strokes and red-eye ellipses are pointer-only; not tried with a real screen reader ([audit](ui-parity.md#accessibility-audit)). The sidebar's and the keyword list's disclosure triangles say which row they open or close, as "Expand Travel" (`crates/ui-egui/tests/it/sidebar_names.rs`). A date header in the photo grid is named with the text it shows (`crates/ui-egui/tests/it/grid_names.rs`). Reduce motion (Settings ▸ Interface, `cmd:view.reduceMotion` (`{on?, follow?}`), `crates/ui-egui/src/motion.rs`): a click or Z zooms at once, egui's widget easing, scrolling to a photo (jumps), a trackpad or touch scroll's bounce at a panel's edge (stops there), the sync spinner and the activity bar's sweep stop; toast and slideshow fades stay; follows macOS Reduce Motion (NSWorkspace) until changed; Settings ▸ Interface ▸ Use the system setting hands the choice back; Windows, Linux and web: manual. Tested in `crates/ui-egui/src/tests/reduce_motion.rs`. |
 | LR-BEHAV-LOCALE | Language options | P2 | ✅ | `cmd:app.language.english`, `cmd:app.language.simplifiedChinese`, `cmd:app.language.traditionalChinese`, `cmd:app.language.japanese`, `cmd:app.language.portuguese`, `cmd:app.language.french`, `cmd:app.language.spanish`, `cmd:app.language.german`, `cmd:app.language.russian`, `cmd:app.language.ukrainian`, `cmd:app.language.georgian`, `cmd:app.language.polish`, `cmd:app.language.czech`, `cmd:app.language.italian`, `cmd:app.language.swedish`, `cmd:app.language.finnish`, `cmd:app.language.indonesian`, `cmd:app.language.vietnamese` | Settings > General > Language lists every language in the table and the active one is checked, after a first choice, Sync with System, that follows the system's preferred language again (`followSystemLanguage` in the settings file; that choice is the checked one while it is on); the commands are in no menu, so Edit has no Language submenu (docs/localization.md) |
 | LR-BEHAV-LOCALIZE | Localisation | P2 | 🟡 | `crates/ui-egui/src/i18n.rs`, `crates/ui-egui/locales/`, `docs/localization.md`, `docs/localization-zh-hans.md`, `docs/localization-zh-hant.md`, `docs/localization-ja.md`, `docs/localization-pt-br.md`, `docs/localization-es.md`, `docs/localization-de.md`, `docs/localization-ru.md`, `docs/localization-ka.md`, `docs/localization-pl.md` | One table entry per language (code, endonym, ISO 15924 script, catalog): English, Simplified Chinese, Traditional Chinese (Taiwan), Japanese, Brazilian Portuguese, Spanish, German, Russian, French, Ukrainian, Polish, Czech, Italian, Georgian, Swedish, Finnish, Indonesian and Vietnamese UI with a persisted language preference and craft-fonts regular/bold faces per script (a variable face, as for Arabic, is drawn heavier for bold from its one file); menus, edit, crop/masks, settings, import/export and primary progress messages. Adding a language registers the locale and its language command, plus two catalogs. Stock presets/profiles, history steps, library headings, date headings and capture times are localised (user-named items stay verbatim); the Ukrainian catalog covers every existing catalog key, command/control label and rule-editor label; the German catalog reports newly added gaps; the other catalogs fall back to English for messages they lack. Technical errors remain English; release notes are translated in German and Ukrainian; craft-fonts faces for other scripts (Thai, Arabic, …) are UI fallbacks in every language, for file, folder and album names (#736); Traditional Chinese borrows the Simplified Chinese face (no TC face in craft-fonts yet), and the web build embeds the Japanese, Thai and Georgian faces in WASM while loading the Simplified Chinese face from a separate font file. |
 | LR-BEHAV-LEARN | Tutorials | OOS | 🚫 | | |
@@ -832,6 +832,7 @@ GPU equivalence covers V18, V26 and V28 in SDR and HDR.
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-25 | patch | LR-BEHAV-ACCESS: with a grid photo or the Detail photo focused by Tab, the arrows move between photos and the grid's focus follows the active photo; the Detail photo shows a focus ring (#5713); status unchanged (🟡) |
 | 2026-12-25 | patch | LR-EDIT-COLOR-GRADING: a menu on each wheel to copy, paste and reset it, or reset all four (`grading.copyWheel`, `grading.pasteWheel`, `grading.resetWheel`, #6524). Status and counts unchanged. |
 | 2026-12-25 | minor | LR-LIB-DELETE: Move Files to Trash… in the app (Photo menu, grid menu, Recently Deleted), in the background with a separate question before erasing; MCP needs `--allow-trash-files` (#2943). Status and counts unchanged. |
 | 2026-12-24 | minor | LR-EDIT-LIGHT-BLACKS, LRC-DEV-PROCESS: from process V31 global Blacks on raws moves the shadows in even steps (#1371); V1 to V30 keep their Blacks; statuses unchanged |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..f52e856d2 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,14 @@
 
 ## Unreleased
 
+### Tab to the photos and move between them with the arrows
+- With a photo in the grid or the photo in Detail reached by Tab, the arrow keys now move to the next or previous
+  photo, as they do when nothing has the keyboard focus. In the grid the focus moves with the selection, so a screen
+  reader reads the photo you moved to. Before, the arrows did nothing there (#5713).
+- The photo in Detail shows a focus ring while it has the keyboard focus.
+- Shift+Tab from a focused photo moves the focus back to the control before it. With nothing focused (after a click on
+  a photo, for example) Shift+Tab still hides all the panels.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```

//! Headless tests of the photos as keyboard focus stops (#5713): Tab reaches the grid's photos and the Detail view's
//! photo, the arrows then move between photos with the focus and the selection together, the focus shows and is
//! named, and Shift+Tab leaves the photos again without hiding the panels.

use std::time::Duration;

use serde_json::json;

use crate::headless::Headless;
use crate::{LightcraftApp, Services};

const T: Duration = Duration::from_secs(20);
const SETTLE: Duration = Duration::from_secs(120);
/// More presses than the window has stops: a walk that has not arrived by then never will.
const MAX_PRESSES: usize = 300;

fn demo(view: &str) -> Headless {
    let services = Services { png: None, ..Default::default() };
    let mut app = LightcraftApp::new(lightcraft_engine::Session::with_demo(), services);
    app.ui.settings.gpu = false;
    let mut h = Headless::new(app, [1400.0, 900.0], 1.0);
    h.view.ctx.enable_accesskit();
    h.step();
    assert!(h.app.run(view, json!({})).is_ok());
    h.app.ui.left_panel = true;
    h.settle(SETTLE);
    h
}

fn key(h: &mut Headless, k: &str, shift: bool) {
    let r = h.request("ui.key", json!({"key": k, "shift": shift}), T);
    assert_eq!(r["ok"], true, "{r}");
    for _ in 0..3 {
        h.step();
    }
}

/// The control-channel name of the widget with the keyboard focus.
fn focused_name(h: &Headless) -> Option<String> {
    let id = h.view.ctx.memory(|m| m.focused())?;
    h.app.widget_hits.iter().find(|(_, hit)| hit.id == id).map(|(name, _)| name.clone())
}

fn loupe_focused(h: &Headless) -> bool {
    h.view.ctx.memory(|m| m.focused()) == Some(egui::Id::unique("loupe"))
}

/// Presses Tab (Shift+Tab with `back`) until `arrived`, and says whether it did.
fn tab_until(h: &mut Headless, back: bool, arrived: impl Fn(&Headless) -> bool) -> bool {
    (0..MAX_PRESSES).any(|_| {
        key(h, "Tab", back);
        arrived(h)
    })
}

fn on_a_thumbnail(h: &Headless) -> bool {
    focused_name(h).is_some_and(|name| name.starts_with("thumb:"))
}

/// The panels Shift+Tab would hide: (left panel, right panel, filmstrip).
fn panels(h: &Headless) -> (bool, crate::state::RightPanel, bool) {
    (h.app.ui.left_panel, h.app.ui.right, h.app.ui.filmstrip)
}

/// The AccessKit node of the keyboard focus: its role and name.
fn focused_node(h: &Headless) -> (egui::accesskit::Role, String) {
    let tree = h.view.accesskit.as_ref().expect("accessibility tree");
    let node = tree.nodes.iter().find(|(id, _)| *id == tree.focus).map(|(_, node)| node).expect("the focused node is in the tree");
    (node.role(), node.label().unwrap_or_default().to_owned())
}

#[test]
fn tab_reaches_the_grid_photos_and_the_arrows_move_the_focus_with_the_selection() {
    let mut h = demo("view.photoGrid");
    let shown = panels(&h);
    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab never reached a photo of the grid");
    let start = h.app.session.active().expect("an active photo");
    let file = |h: &Headless, id: lightcraft_catalog::PhotoId| h.app.session.catalog.photo(id).expect("the photo").file_name.clone();
    // the photo with the focus is named and is a list item to a screen reader
    let focused = focused_name(&h).expect("a named cell");
    let id = lightcraft_catalog::PhotoId(focused.trim_start_matches("thumb:").parse().expect("a photo id"));
    let (role, name) = focused_node(&h);
    assert_eq!(role, egui::accesskit::Role::ListItem);
    assert!(name.starts_with(&file(&h, id)), "{name:?}");
    // the arrows move between photos, and the focus goes with the active photo
    key(&mut h, "ArrowRight", false);
    let next = h.app.session.active().expect("an active photo");
    assert_ne!(next, start, "ArrowRight on a focused photo moved to another photo");
    assert_eq!(focused_name(&h), Some(format!("thumb:{}", next.0)), "the focus follows the active photo");
    assert!(focused_node(&h).1.starts_with(&file(&h, next)), "the screen reader hears the photo the arrow moved to");
    key(&mut h, "ArrowLeft", false);
    assert_eq!(h.app.session.active(), Some(start));
    assert_eq!(focused_name(&h), Some(format!("thumb:{}", start.0)));
    // Shift+Tab moves the focus back out of the photos, and leaves the panels alone; Tab comes back to them
    assert!(tab_until(&mut h, true, |h| !on_a_thumbnail(h)), "Shift+Tab never left the grid's photos");
    assert!(h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to another control");
    assert_eq!(panels(&h), shown, "Shift+Tab from a focused photo moves the focus and hides no panel");
    assert!(tab_until(&mut h, false, on_a_thumbnail), "Tab came back to the grid's photos");
}

#[test]
fn tab_reaches_the_detail_photo_which_shows_its_focus_and_moves_between_photos_by_arrow() {
    let mut h = demo("view.detail");
    let shown = panels(&h);
    assert!(tab_until(&mut h, false, loupe_focused), "Tab never reached the Detail view's photo");
    let start = h.app.session.active().expect("an active photo");
    let (role, name) = focused_node(&h);
    assert_eq!(role, egui::accesskit::Role::Button);
    assert!(name.starts_with("Photo:"), "{name:?}");
    // a focus ring in the theme's focus colour runs around the photo's area
    let canvas = h.app.canvas_rect.expect("the photo's area");
    let focus = crate::theme::Tokens::get(&h.view.ctx).focus;
    let ring = |h: &Headless| {
        h.view.painted_shapes().iter().any(|shape| {
            matches!(shape, egui::epaint::Shape::Rect(r) if r.stroke.color == focus && r.stroke.width > 0.0 && r.rect.contains_rect(canvas.shrink(1.0)))
        })
    };
    assert!(ring(&h), "the focused photo shows a focus ring");
    // the arrows move between photos and the photo keeps the focus
    key(&mut h, "ArrowRight", false);
    assert_ne!(h.app.session.active(), Some(start), "ArrowRight on the focused photo moved to the next one");
    assert!(loupe_focused(&h));
    key(&mut h, "ArrowLeft", false);
    assert_eq!(h.app.session.active(), Some(start));
    // Shift+Tab leaves the photo without hiding the panels, and its ring goes
    key(&mut h, "Tab", true);
    assert!(!loupe_focused(&h) && h.view.ctx.memory(|m| m.focused()).is_some(), "Shift+Tab moved the focus to the control before");
    assert_eq!(panels(&h), shown, "Shift+Tab from the focused photo hides no panel");
    assert!(!ring(&h), "the ring goes with the focus");
}

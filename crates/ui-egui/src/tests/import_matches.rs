//! Issue #1401: a file the import review greys out as a duplicate says what it matches, in its tooltip and in its
//! accessible name and description, and a long path there stays inside the window.

use std::time::Duration;

use serde_json::json;

use lightcraft_engine::import::ImportCandidate;

use crate::dialogs::import::ImportDialog;
use crate::headless::Headless;
use crate::state::Dialog;
use crate::{LightcraftApp, Services};

const T: Duration = Duration::from_secs(20);

/// Where the last frame drew the row of text holding `needle`, with the shape's whole text.
fn row_with(h: &Headless, needle: &str) -> Option<(egui::Rect, String)> {
    h.view.painted_shapes().into_iter().find_map(|shape| {
        let egui::epaint::Shape::Text(text) = shape else { return None };
        let row = text.galley.rows.iter().find(|row| row.glyphs.iter().map(|g| g.chr).collect::<String>().contains(needle))?;
        Some((row.rect().translate(text.pos.to_vec2()), text.galley.job.text.clone()))
    })
}

#[test]
fn a_duplicate_says_which_library_photo_it_matches_even_with_a_deep_path() {
    let matched = format!("/Volumes/archive/{}photo-end.jpg", "a-very-long-folder-name-of-the-trip/".repeat(40));
    let candidate = ImportCandidate {
        path: "/in/b.jpg".into(),
        name: "b.jpg".into(),
        format: "JPEG".into(),
        duplicate: Some("content".into()),
        existing: Some(9),
        existing_path: Some(matched.clone()),
        ..Default::default()
    };
    let app = LightcraftApp::new(lightcraft_engine::Session::new().with_fs(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1000.0, 700.0], 1.0);
    h.view.ctx.enable_accesskit();
    h.app.ui.dialog = Some(Dialog::Import { opts: Box::new(ImportDialog::new(vec![candidate])) });
    h.step();
    h.step();
    // the cell's accessible name ends with its badge, and its description says what it matches
    let id = crate::control::widget_hit(&h.app, "import:0").expect("registered").id.accesskit_id();
    let tree = h.view.accesskit.as_ref().expect("accessibility tree");
    let (_, node) = tree.nodes.iter().find(|(node_id, _)| *node_id == id).expect("the cell's node");
    let badge = crate::i18n::tr("Duplicate");
    assert!(node.label().is_some_and(|l| l.starts_with("b.jpg") && l.ends_with(badge)), "{:?}", node.label());
    assert!(node.description().is_some_and(|d| d.contains(&matched)), "{:?}", node.description());
    // the tooltip names the photo, and the end of its deep path is drawn inside the window
    assert_eq!(h.request("ui.hoverWidget", json!({"id": "import:0"}), T)["ok"], true);
    assert!(h.step_until(T, |h| row_with(h, "photo-end.jpg").is_some()), "no tooltip with the matched path");
    let (row, text) = row_with(&h, "photo-end.jpg").unwrap();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, h.size);
    assert!(screen.contains_rect(row), "the path's last row {row:?} is outside the {screen:?} window");
    assert!(text.contains(crate::i18n::tr("Same content as a photo in the library:")), "{text}");
}

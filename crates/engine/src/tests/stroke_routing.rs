//! Where `mask.brushStroke` puts a stroke (issue #6117): an erase takes effect where it lands, also
//! when shapes were added after the mask's brush; paint goes into the user's brush, so shapes after
//! it keep limiting it.
use super::*;
use lightcraft_develop::{Mask, MaskOp, MaskShape};
use lightcraft_pipeline::geometry::Frame;
use lightcraft_pipeline::masks::evaluate_one_without_guide;

const W: usize = 96;
const H: usize = 64;

fn mask(s: &Session) -> Mask {
    active_dev(s).masks.first().cloned().expect("a mask")
}

/// The mask's selection at normalized `(x, y)`, as rendered.
fn alpha_at(s: &Session, x: f64, y: f64) -> f32 {
    let d = active_dev(s);
    let m = d.masks.first().expect("a mask");
    let frame = Frame::new(W, H, &d, true);
    let a = evaluate_one_without_guide(m, &frame, W, H, 0.0, None).expect("a mask without image-dependent shapes");
    a.data[(y * H as f64) as usize * W + (x * W as f64) as usize]
}

fn stroke(s: &mut Session, x: f64, y: f64, erase: bool) -> Value {
    s.execute("mask.brushStroke", &json!({"points": [[x, y]], "size": 0.08, "feather": 0, "erase": erase})).unwrap()
}

/// A brush mask with a spot painted at the top left, then Add → Radial in the middle.
fn brush_then_radial() -> Session {
    let mut s = demo();
    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
    stroke(&mut s, 0.15, 0.2, false);
    s.execute("mask.addComponent", &json!({"op": "add", "kind": "radial", "center": [0.6, 0.5], "rx": 0.3, "ry": 0.3, "feather": 0})).unwrap();
    s
}

/// The issue's steps: an erase inside a radial added after the brush unselects the spot; the
/// painted spot and the rest of the radial stay selected, and undo brings the spot back.
#[test]
fn an_erase_over_a_shape_after_the_brush_unselects_where_it_lands() {
    let mut s = brush_then_radial();
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9 && alpha_at(&s, 0.15, 0.2) > 0.9);
    stroke(&mut s, 0.6, 0.5, true);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "erased spot: {}", alpha_at(&s, 0.6, 0.5));
    assert!(alpha_at(&s, 0.75, 0.5) > 0.9, "the rest of the radial stays");
    assert!(alpha_at(&s, 0.15, 0.2) > 0.9, "the painted spot stays");
    let m = mask(&s);
    assert_eq!(m.components.len(), 3);
    let last = m.components.last().unwrap();
    assert!(last.op == MaskOp::Subtract && last.from_stroke && !last.invert);
    // the user's brush is untouched by the erase
    let MaskShape::Brush { strokes } = &m.components[0].shape else { panic!("brush") };
    assert_eq!(strokes.len(), 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(mask(&s).components.len(), 2);
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9);
}

/// The same over a gradient, which covers most of the frame.
#[test]
fn an_erase_over_a_gradient_after_the_brush_unselects_where_it_lands() {
    let mut s = demo();
    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
    stroke(&mut s, 0.15, 0.2, false);
    s.execute("mask.addComponent", &json!({"op": "add", "kind": "linear", "start": [0.0, 0.31], "end": [0.0, 0.3]})).unwrap();
    assert!(alpha_at(&s, 0.5, 0.7) > 0.9);
    stroke(&mut s, 0.5, 0.7, true);
    assert!(alpha_at(&s, 0.5, 0.7) < 0.05);
    assert!(alpha_at(&s, 0.8, 0.7) > 0.9);
}

/// Strokes one after another: erases keep unselecting (the second erase does not give back the
/// first), paint over an erased spot selects it again, and an erase after that unselects again.
#[test]
fn strokes_one_after_another_each_take_effect_where_they_land() {
    let mut s = brush_then_radial();
    stroke(&mut s, 0.6, 0.5, true);
    stroke(&mut s, 0.62, 0.5, true);
    stroke(&mut s, 0.75, 0.5, true);
    assert_eq!(mask(&s).components.len(), 3, "erases one after another share their brush");
    for x in [0.6, 0.62, 0.75] {
        assert!(alpha_at(&s, x, 0.5) < 0.05, "erased at {x}: {}", alpha_at(&s, x, 0.5));
    }
    stroke(&mut s, 0.6, 0.5, false);
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9, "paint selects the erased spot again");
    assert!(alpha_at(&s, 0.75, 0.5) < 0.05, "the other erase stays");
    stroke(&mut s, 0.6, 0.5, true);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "erasing after painting unselects again");
    // paint far from the radial grows the selection as the brush always did
    stroke(&mut s, 0.1, 0.85, false);
    assert!(alpha_at(&s, 0.1, 0.85) > 0.9);
    let m = mask(&s);
    assert_eq!(m.components.len(), 3, "paint goes into the user's brush");
    let MaskShape::Brush { strokes } = &m.components[0].shape else { panic!("brush") };
    assert!(strokes.iter().all(|s| !s.erase), "erases over the radial don't go into the user's brush");
}

/// Touching up an edge back and forth: the mask keeps its components however many strokes alternate.
#[test]
fn many_alternating_strokes_keep_the_components() {
    let mut s = brush_then_radial();
    stroke(&mut s, 0.6, 0.5, true);
    let n = mask(&s).components.len();
    for i in 0..60 {
        stroke(&mut s, 0.6, 0.5, i % 2 == 1);
    }
    assert_eq!(mask(&s).components.len(), n);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "the last stroke was an erase");
    stroke(&mut s, 0.6, 0.5, false);
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9);
}

/// Brush, then Intersect → Linear Gradient (selects the lower part): paint above the gradient stays
/// clipped by it, an erase inside it unselects, and paint there selects it again, still clipped.
#[test]
fn an_intersect_shape_after_the_brush_keeps_limiting_paint() {
    let mut s = demo();
    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
    stroke(&mut s, 0.3, 0.75, false);
    s.execute("mask.addComponent", &json!({"op": "intersect", "kind": "linear", "start": [0.0, 0.51], "end": [0.0, 0.5]})).unwrap();
    assert!(alpha_at(&s, 0.3, 0.75) > 0.9);
    stroke(&mut s, 0.6, 0.25, false);
    assert!(alpha_at(&s, 0.6, 0.25) < 0.05, "paint outside the intersected gradient stays unselected");
    stroke(&mut s, 0.6, 0.75, false);
    assert!(alpha_at(&s, 0.6, 0.75) > 0.9, "paint inside it selects");
    stroke(&mut s, 0.3, 0.75, true);
    assert!(alpha_at(&s, 0.3, 0.75) < 0.05, "an erase inside it unselects");
    stroke(&mut s, 0.3, 0.75, false);
    stroke(&mut s, 0.3, 0.25, false);
    assert!(alpha_at(&s, 0.3, 0.75) > 0.9, "paint over the erased spot selects it again");
    assert!(alpha_at(&s, 0.3, 0.25) < 0.05, "and stays clipped by the gradient");
}

/// Brush, then Subtract → Radial: paint inside the radial stays unselected; an erase on the brush's
/// paint unselects it, and paint gives it back.
#[test]
fn a_subtract_shape_after_the_brush_keeps_limiting_paint() {
    let mut s = demo();
    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
    stroke(&mut s, 0.2, 0.5, false);
    s.execute("mask.addComponent", &json!({"op": "subtract", "kind": "radial", "center": [0.6, 0.5], "rx": 0.15, "ry": 0.15, "feather": 0})).unwrap();
    stroke(&mut s, 0.6, 0.5, false);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "paint inside the subtracted radial stays unselected");
    stroke(&mut s, 0.2, 0.5, true);
    assert!(alpha_at(&s, 0.2, 0.5) < 0.05);
    stroke(&mut s, 0.2, 0.5, false);
    assert!(alpha_at(&s, 0.2, 0.5) > 0.9);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "the radial still subtracts");
}

/// Paint sent again as it grows, over an erased spot: it replaces itself in the user's brush and
/// in the erase brush it gives the spot back in.
#[test]
fn live_paint_over_an_erase_replaces_itself_in_both_brushes() {
    let mut s = brush_then_radial();
    stroke(&mut s, 0.6, 0.5, true);
    let count = |s: &Session| {
        mask(s).components.iter().map(|c| if let MaskShape::Brush { strokes } = &c.shape { strokes.len() } else { 0 }).collect::<Vec<_>>()
    };
    let before = count(&s);
    s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.5]], "size": 0.08, "feather": 0})).unwrap();
    for n in [2, 3] {
        let pts: Vec<[f64; 2]> = (0..n).map(|i| [0.5 + 0.05 * i as f64, 0.5]).collect();
        s.execute("mask.brushStroke", &json!({"points": pts, "size": 0.08, "feather": 0, "continue": true})).unwrap();
    }
    let after = count(&s);
    assert_eq!(after.len(), before.len());
    assert!(after[0] == before[0] + 1 && after[2] == before[2] + 1, "{before:?} -> {after:?}");
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9);
}

/// A stroke sent again as it grows (live painting) stays in the brush it started: one new brush.
#[test]
fn a_live_erase_replaces_itself_in_the_brush_it_started() {
    let mut s = brush_then_radial();
    s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.5], [0.55, 0.5]], "size": 0.08, "feather": 0, "erase": true})).unwrap();
    for n in [3, 4] {
        let pts: Vec<[f64; 2]> = (0..n).map(|i| [0.5 + 0.05 * i as f64, 0.5]).collect();
        s.execute("mask.brushStroke", &json!({"points": pts, "size": 0.08, "feather": 0, "erase": true, "continue": true})).unwrap();
    }
    let m = mask(&s);
    assert_eq!(m.components.len(), 3);
    let MaskShape::Brush { strokes } = &m.components[2].shape else { panic!("brush") };
    assert_eq!(strokes.iter().map(|s| (s.points.len(), s.erase)).collect::<Vec<_>>(), vec![(4, false)]);
    assert!(alpha_at(&s, 0.65, 0.5) < 0.05);
}

/// A ⇧-click line starts where the last stroke ended, also when it starts a brush of its own.
#[test]
fn a_connected_erase_starts_from_the_last_stroke() {
    let mut s = brush_then_radial();
    let r = s.execute("mask.brushStroke", &json!({"points": [[0.6, 0.5]], "size": 0.08, "erase": true, "connect": true})).unwrap();
    assert_eq!(r["connected"], true);
    let m = mask(&s);
    let MaskShape::Brush { strokes } = &m.components[2].shape else { panic!("brush") };
    assert_eq!(strokes[0].points.first().map(|p| (p.x, p.y)), Some((0.15, 0.2)));
}

/// A brush the user made and that is the mask's last component is painted as before: an erase is
/// an erase stroke in it, and paint into a Subtract → Brush subtracts.
#[test]
fn a_last_brush_the_user_made_takes_strokes_as_before() {
    let mut s = demo();
    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
    stroke(&mut s, 0.3, 0.3, false);
    stroke(&mut s, 0.3, 0.3, true);
    let m = mask(&s);
    assert_eq!(m.components.len(), 1);
    let MaskShape::Brush { strokes } = &m.components[0].shape else { panic!("brush") };
    assert_eq!(strokes.iter().map(|s| s.erase).collect::<Vec<_>>(), vec![false, true]);
    assert!(!m.components[0].from_stroke);

    let mut s = brush_then_radial();
    s.execute("mask.addComponent", &json!({"op": "subtract", "kind": "brush"})).unwrap();
    stroke(&mut s, 0.6, 0.5, false);
    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "painting into the user's Subtract brush subtracts");
    stroke(&mut s, 0.6, 0.5, true);
    assert!(alpha_at(&s, 0.6, 0.5) > 0.9, "erasing in it gives the spot back");
    assert_eq!(mask(&s).components.len(), 3);
}

/// Inverting the erase brush makes it the user's: an erase then goes into it as an erase.
#[test]
fn choosing_the_erase_brushs_inversion_makes_it_the_users() {
    let mut s = brush_then_radial();
    stroke(&mut s, 0.6, 0.5, true);
    s.execute("mask.component", &json!({"component": 2, "action": "invert"})).unwrap();
    assert!(!mask(&s).components[2].from_stroke);
    stroke(&mut s, 0.3, 0.8, true);
    let m = mask(&s);
    assert_eq!(m.components.len(), 3, "the erase goes into the user's brush");
    let MaskShape::Brush { strokes } = &m.components[2].shape else { panic!("brush") };
    assert!(strokes.last().is_some_and(|s| s.erase));
}

/// Saved edits: a mask from before reads and writes as it did, the marker is kept, and it does not
/// change the render.
#[test]
fn saved_edits_keep_their_json_and_their_render() {
    let mut s = brush_then_radial();
    let before = serde_json::to_value(mask(&s)).unwrap();
    assert!(before["components"].as_array().unwrap().iter().all(|c| c.get("from_stroke").is_none()));
    stroke(&mut s, 0.6, 0.5, true);
    let m = mask(&s);
    let json = serde_json::to_value(&m).unwrap();
    assert_eq!(json["components"][2]["from_stroke"], true);
    let back: Mask = serde_json::from_value(json).unwrap();
    assert_eq!(back, m);
    let mut plain = m.clone();
    plain.components[2].from_stroke = false;
    let d = active_dev(&s);
    let frame = Frame::new(W, H, &d, true);
    let a = evaluate_one_without_guide(&m, &frame, W, H, 0.0, None).unwrap();
    let b = evaluate_one_without_guide(&plain, &frame, W, H, 0.0, None).unwrap();
    assert_eq!(a.data, b.data);
}

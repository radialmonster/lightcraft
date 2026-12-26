//! A Color Range on a grainy photo selects the same areas at every output size (process V36, issue #6693).

use lightcraft_develop::{DevelopSettings, Mask, MaskComponent, MaskOp, MaskShape, Process};
use lightcraft_geom::Point;
use lightcraft_raster::{Rgb32f, Rgba8};

use crate::{MaskView, Overlay, PixelWindow, RenderRequest, SourceInfo, render};

const W: usize = 1536;
const H: usize = 1024;
/// The flat patch (normalized x and y), and the line across the top (y, half its width in source pixels).
const PATCH: std::ops::Range<f64> = 0.3..0.7;
const LINE: (f64, f64) = (0.15, 1.5);
const GREEN: [f32; 3] = [0.10, 0.16, 0.07];
const GREY: [f32; 3] = [0.18; 3];
/// Source pixels at the edge of a zoomed window that are not measured: its blur reads past the edge.
const MARGIN: usize = 16;

/// A stateless hash of `k` to 0..1.
fn uniform(k: u64) -> f32 {
    let mut z = k.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// About N(0, 1), per pixel and channel `c`.
fn gauss(x: usize, y: usize, c: u64) -> f32 {
    let k = (((y as u64) << 20 | x as u64) * 4 + c) * 4;
    (0..4).map(|i| uniform(k + i)).sum::<f32>() * 3f32.sqrt() - 2.0 * 3f32.sqrt()
}

/// A green patch and a green line on grey, with grain in every source pixel: `grain` of luminance and a
/// third of it per channel, as on a film scan.
fn photo(grain: f32) -> Rgb32f {
    Rgb32f::from_fn(W, H, |x, y| {
        let (u, v) = ((x as f64 + 0.5) / W as f64, (y as f64 + 0.5) / H as f64);
        let line = ((v - LINE.0) * H as f64).abs() < LINE.1 && (0.1..0.9).contains(&u);
        let base = if (PATCH.contains(&u) && PATCH.contains(&v)) || line { GREEN } else { GREY };
        let l = 1.0 + grain * gauss(x, y, 0);
        std::array::from_fn(|c| (base[c] * l * (1.0 + grain / 3.0 * gauss(x, y, c as u64 + 1))).max(0.0))
    })
}

fn with_range(process: Process, sample: [f64; 3]) -> DevelopSettings {
    let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
    let mask = Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
    DevelopSettings { process: process.version(), masks: vec![mask], ..Default::default() }
}

/// The mean of the mask over the output pixels whose normalized centres (in `region` of the photo) `keep` takes.
fn share(mask: &Rgba8, region: [f64; 4], keep: impl Fn(f64, f64) -> bool) -> f64 {
    let (w, h) = (mask.width, mask.height);
    let (mut sum, mut n) = (0.0, 0usize);
    for y in 0..h {
        for x in 0..w {
            let u = region[0] + (x as f64 + 0.5) / w as f64 * (region[2] - region[0]);
            let v = region[1] + (y as f64 + 0.5) / h as f64 * (region[3] - region[1]);
            if keep(u, v) {
                sum += mask.data[y * w + x][0] as f64 / 255.0;
                n += 1;
            }
        }
    }
    assert!(n > 0, "no pixels measured");
    sum / n as f64
}

fn inside(u: f64, v: f64) -> bool {
    (0.35..0.65).contains(&u) && (0.35..0.65).contains(&v)
}

/// Far from the patch and the line: grey.
fn outside(u: f64, v: f64) -> bool {
    !(0.25..0.75).contains(&u) && ((v - LINE.0) * H as f64).abs() > 20.0
}

/// The mask of `s` (a white-on-black overlay), and the part of the photo it covers.
fn mask_of(src: &Rgb32f, s: &DevelopSettings, req: RenderRequest) -> (Rgba8, [f64; 4]) {
    let overlay = Overlay::Mask { id: 1, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
    let region = match req.window {
        Some(win) => [win.x as f64 / W as f64, win.y as f64 / H as f64, (win.x + win.w) as f64 / W as f64, (win.y + win.h) as f64 / H as f64],
        None => [0.0, 0.0, 1.0, 1.0],
    };
    (render(src, &SourceInfo::default(), s, &RenderRequest { overlay, ..req }).image, region)
}

/// A colour sampled the way `mask.sampleColor` does: from a small render.
fn sample_at(src: &Rgb32f, p: Point) -> [f64; 3] {
    let s = DevelopSettings::default();
    crate::color_range_sample(src, &SourceInfo::default(), &s, &RenderRequest::fit(192, 192), p).expect("on the photo")
}

/// On a grainy photo, a preview, a 1:1 view and a full-size export select the same share of the flat
/// patch the colour was sampled from (V31 lost about half of it at full size), and no more of the grey.
#[test]
fn grainy_colour_range_selects_the_same_at_every_size() {
    let src = photo(0.5);
    let sample = sample_at(&src, Point::new(0.5, 0.5));
    let win = PixelWindow { x: W * 2 / 5, y: H * 2 / 5, w: W / 5, h: H / 5 };
    let shares = |process| {
        let s = with_range(process, sample);
        let (preview, all) = mask_of(&src, &s, RenderRequest::fit(384, 384));
        let (full, _) = mask_of(&src, &s, RenderRequest::exact(W, H));
        let (zoom, region) = mask_of(&src, &s, RenderRequest { window: Some(win), ..RenderRequest::fit(W, H) });
        // (the app renders a zoomed view with a margin: `window_for` in the UI)
        let (mx, my) = (MARGIN as f64 / W as f64, MARGIN as f64 / H as f64);
        let away = |u: f64, v: f64| inside(u, v) && u > region[0] + mx && u < region[2] - mx && v > region[1] + my && v < region[3] - my;
        let ins = [share(&preview, all, inside), share(&zoom, region, away), share(&full, all, inside)];
        (ins, share(&preview, all, outside), share(&full, all, outside))
    };
    let (old, _, old_out) = shares(Process::V31);
    assert!(old[2] < old[0] - 0.2, "V31 keeps its look: the export selects less than the preview {old:?}");
    let (new, new_preview_out, new_out) = shares(Process::V36);
    for (what, got) in ["preview", "1:1", "export"].iter().zip(new) {
        assert!(got > 0.98, "{what}: {got} of the patch selected {new:?}");
    }
    assert!(new_preview_out < 0.01 && new_out <= old_out + 0.005, "the grey stays out: {new_preview_out}, {new_out} (V31 {old_out})");
}

/// Thin features keep their selection: a 3 px line in the sampled colour is selected at full size without
/// grain (the blur alone would wash it out), and with grain at least as much as under V31.
#[test]
fn colour_range_keeps_thin_lines() {
    let on_line = |u: f64, v: f64| (0.2..0.8).contains(&u) && ((v - LINE.0) * H as f64).abs() < 0.5;
    let line = |grain: f32, process| {
        let src = photo(grain);
        let s = with_range(process, sample_at(&src, Point::new(0.5, 0.5)));
        let (full, all) = mask_of(&src, &s, RenderRequest::exact(W, H));
        share(&full, all, on_line)
    };
    let clean = line(0.0, Process::V36);
    assert!(clean > 0.95, "a clean line: {clean}");
    let (old, new) = (line(0.5, Process::V31), line(0.5, Process::V36));
    assert!(new >= old - 1e-3, "a grainy line: {new} under V36, {old} under V31");
}

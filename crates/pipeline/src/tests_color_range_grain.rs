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
/// Grain: the standard deviation of each source pixel's luminance, relative to it.
const GRAIN: f32 = 0.3;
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

/// `base` with grain: `grain` of luminance and a third of it per channel, as on a film scan.
fn grainy(base: [f32; 3], grain: f32, x: usize, y: usize) -> [f32; 3] {
    let l = 1.0 + grain * gauss(x, y, 0);
    std::array::from_fn(|c| (base[c] * l * (1.0 + grain / 3.0 * gauss(x, y, c as u64 + 1))).max(0.0))
}

/// A green patch and a green line on grey, with `grain` in every source pixel.
fn photo(grain: f32) -> Rgb32f {
    Rgb32f::from_fn(W, H, |x, y| {
        let (u, v) = ((x as f64 + 0.5) / W as f64, (y as f64 + 0.5) / H as f64);
        let line = ((v - LINE.0) * H as f64).abs() < LINE.1 && (0.1..0.9).contains(&u);
        let base = if (PATCH.contains(&u) && PATCH.contains(&v)) || line { GREEN } else { GREY };
        grainy(base, grain, x, y)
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
/// patch the colour was sampled from (V31 lost about a quarter of it at full size), and no more of the grey.
#[test]
fn grainy_colour_range_selects_the_same_at_every_size() {
    let src = photo(GRAIN);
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
    assert!(old[2] < old[0] - 0.15, "V31 keeps its look: the export selects less than the preview {old:?}");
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
    let (old, new) = (line(GRAIN, Process::V31), line(GRAIN, Process::V36));
    assert!(new >= old - 1e-3, "a grainy line: {new} under V36, {old} under V31");
}

const SKY: [f32; 3] = [0.10, 0.20, 0.45];
/// Vertical lines across the sky (centre x, width in source pixels, colour): hair and wires, threads and fibres.
const LINES: [(f64, f64, [f32; 3]); 6] = [
    (0.2, 1.0, [0.03, 0.025, 0.02]),
    (0.3, 2.0, [0.03, 0.025, 0.02]),
    (0.4, 4.0, [0.03, 0.025, 0.02]),
    (0.55, 1.0, [0.55, 0.55, 0.50]),
    (0.65, 4.0, [0.55, 0.55, 0.50]),
    (0.8, 8.0, [0.55, 0.55, 0.50]),
];

/// The share of each of [`LINES`] that a Color Range sampled from the sky selects, in a `req` render of the sky
/// with `grain`, under `process`.
fn lines_selected(grain: f32, process: Process, req: RenderRequest) -> Vec<f64> {
    let src = Rgb32f::from_fn(W, H, |x, y| {
        let on = LINES.iter().find(|(u, wd, _)| (x as f64 + 0.5 - u * W as f64).abs() < wd / 2.0);
        grainy(on.map_or(SKY, |l| l.2), grain, x, y)
    });
    let (mask, _) = mask_of(&src, &with_range(process, sample_at(&src, Point::new(0.1, 0.5))), req);
    let (mw, mh) = (mask.width, mask.height);
    LINES
        .iter()
        .map(|(u, wd, _)| {
            // the output pixels whose centres lie on the line (at least the nearest one)
            let half = (wd / 2.0 * mw as f64 / W as f64).max(0.5);
            let xs: Vec<usize> = (0..mw).filter(|x| (*x as f64 + 0.5 - u * mw as f64).abs() < half).collect();
            let ys = mh / 4..mh * 3 / 4;
            let data = &mask.data;
            let sum: f64 = ys.clone().flat_map(|y| xs.iter().map(move |x| data[y * mw + x][0] as f64 / 255.0)).sum();
            sum / (xs.len() * ys.len()).max(1) as f64
        })
        .collect()
}

/// Lines of other colours across the sampled one stay out of the selection as they did under V31: on a clean photo
/// at full size and in a smaller view (the photo's grain-free colour is no excuse to take them), and on a grainy one,
/// where they stand out of the grain.
#[test]
fn colour_range_leaves_out_thin_lines_of_other_colours() {
    for (what, grain, req) in [
        ("clean, full size", 0.0, RenderRequest::exact(W, H)),
        ("clean, preview", 0.0, RenderRequest::fit(640, 640)),
        ("grainy, full size", GRAIN, RenderRequest::exact(W, H)),
    ] {
        let old = lines_selected(grain, Process::V31, req);
        let new = lines_selected(grain, Process::V36, req);
        for (k, (o, n)) in old.iter().zip(&new).enumerate() {
            assert!(*n <= o + 0.03, "{what}: line {k} {n} selected under V36, {o} under V31 ({new:.2?} / {old:.2?})");
        }
    }
}

/// The selection ends where V31's did beside a colour just outside it, or half inside it: no rim of the sampled
/// colour spills over the edge on a clean photo.
#[test]
fn colour_range_adds_no_rim_at_edges() {
    for other in [[0.16, 0.20, 0.28], [0.13, 0.20, 0.36]] {
        let src = Rgb32f::from_fn(W, H, |x, _| if x < W / 2 { SKY } else { other });
        let sample = sample_at(&src, Point::new(0.2, 0.5));
        let column = |process| {
            let (mask, _) = mask_of(&src, &with_range(process, sample), RenderRequest::exact(W, H));
            // the mean of each of the 24 columns beyond the edge
            (W / 2..W / 2 + 24)
                .map(|x| (H / 4..H * 3 / 4).map(|y| mask.data[y * W + x][0] as f64 / 255.0).sum::<f64>() / (H / 2) as f64)
                .collect::<Vec<_>>()
        };
        let (old, new) = (column(Process::V31), column(Process::V36));
        for (k, (o, n)) in old.iter().zip(&new).enumerate() {
            assert!((n - o).abs() <= 0.03, "{other:?}: {k} px past the edge {n} under V36, {o} under V31");
        }
    }
}

/// Even textures of a clean photo (by name; colour at source pixel x, y), at about 4 to 5 window sigmas
/// ([`crate::masks::color_range_blur`]) where a purely local grain estimate takes them for grain.
const TEXTURES: [(&str, fn(usize, usize) -> [f32; 3]); 5] = [
    ("stripes 8", |x, _| if (x / 4).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
    ("stripes 16", |x, _| if (x / 8).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
    ("checker 8", |x, y| if (x / 4 + y / 4).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
    ("weave 3", |x, y| if (x / 3 + y / 3).is_multiple_of(2) { [0.35, 0.03, 0.04] } else { [0.03, 0.05, 0.4] }),
    ("foliage 2", |x, y| [[0.02, 0.06, 0.015], [0.10, 0.25, 0.05], [0.005; 3]][(uniform((((y / 2) << 20) | (x / 2)) as u64) * 3.0) as usize % 3]),
];

/// The share of the texture (left half) that a Color Range sampled on the wall (right half, the texture's mean
/// colour) selects, under `process` at `refine`, in a `req` render.
fn texture_selected(texture: fn(usize, usize) -> [f32; 3], process: Process, refine: f64, req: RenderRequest) -> f64 {
    let n = (W / 2 * H) as f32;
    let mut wall = [0f32; 3];
    for y in 0..H {
        for x in 0..W / 2 {
            let c = texture(x, y);
            (0..3).for_each(|k| wall[k] += c[k] / n);
        }
    }
    let src = Rgb32f::from_fn(W, H, |x, y| if x < W / 2 { texture(x, y) } else { wall });
    let mut s = with_range(process, sample_at(&src, Point::new(0.75, 0.5)));
    if let MaskShape::ColorRange { refine: r, .. } = &mut s.masks[0].components[0].shape {
        *r = refine;
    }
    let (mask, all) = mask_of(&src, &s, req);
    share(&mask, all, |u, v| u < 0.45 && (0.05..0.95).contains(&u) && (0.05..0.95).contains(&v))
}

/// A clean, evenly textured area beside a wall of its mean colour stays out of a Color Range sampled on the wall as
/// it did under V31, at full size and in a preview: its texture is not the photo's grain (the photo's grain level,
/// about 0 here, bounds the local estimate). Before the bound, V36 selected up to half of each texture.
#[test]
fn colour_range_keeps_clean_textures_out() {
    let cases = TEXTURES.iter().flat_map(|t| [(t, 50.0, RenderRequest::exact(W, H)), (t, 50.0, RenderRequest::fit(1280, 1280))]);
    let extra =
        TEXTURES.iter().filter(|(n, _)| n.starts_with("stripes 8") || n.starts_with("foliage")).map(|t| (t, 25.0, RenderRequest::exact(W, H)));
    for ((name, texture), refine, req) in cases.chain(extra) {
        let (old, new) = (texture_selected(*texture, Process::V31, refine, req), texture_selected(*texture, Process::V36, refine, req));
        assert!(
            new <= old + 0.02,
            "{name}, Refine {refine}, {}x{}: {new:.3} of the texture selected under V36, {old:.3} under V31",
            req.max_w,
            req.max_h
        );
    }
}

/// A grainy photo with black across its bottom (a film rebate, a letterbox, the fill of a transform) selects its flat
/// patch as the same photo without it does: black holds no grain and stays out of the photo's grain level. Counted,
/// a quarter or more of the frame in black set the level to 0, and the patch came out speckled as under V31.
#[test]
fn grainy_colour_range_ignores_black_borders() {
    let clean = photo(GRAIN);
    let sample = sample_at(&clean, Point::new(0.5, 0.5));
    let s = with_range(Process::V36, sample);
    for black in [0.28, 0.4] {
        let edge = (H as f64 * (1.0 - black)) as usize;
        let src = Rgb32f::from_fn(W, H, |x, y| if y >= edge { [0.0; 3] } else { clean.data[y * W + x] });
        let (full, all) = mask_of(&src, &s, RenderRequest::exact(W, H));
        let got = share(&full, all, |u, v| inside(u, v) && v < 0.55);
        assert!(got > 0.98, "bottom {black} black: {got} of the patch selected");
    }
}

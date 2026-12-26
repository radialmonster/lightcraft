//! A Color Range on a grainy photo (process V36, issue #6693): the GPU selects what the CPU does, at a
//! preview, a 1:1 window and full size.

use std::sync::Arc;

use lightcraft_develop::{DevelopSettings, Mask, MaskComponent, MaskOp, MaskShape, Process};
use lightcraft_geom::Point;
use lightcraft_pipeline::{MaskView, Overlay, PixelWindow, RenderRequest, SourceInfo, render};
use lightcraft_raster::{Rgb32f, Rgba8};

const W: usize = 1536;
const H: usize = 1024;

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

/// A green patch (x and y 0.3..0.7) on grey, with grain in every source pixel.
fn photo() -> Rgb32f {
    Rgb32f::from_fn(W, H, |x, y| {
        let (u, v) = ((x as f64 + 0.5) / W as f64, (y as f64 + 0.5) / H as f64);
        let base = if (0.3..0.7).contains(&u) && (0.3..0.7).contains(&v) { [0.10, 0.16, 0.07] } else { [0.18; 3] };
        let l = 1.0 + 0.3 * gauss(x, y, 0);
        std::array::from_fn(|c| (base[c] * l * (1.0 + 0.3 / 3.0 * gauss(x, y, c as u64 + 1))).max(0.0))
    })
}

/// The mean mask over the patch's middle, for an output covering `region` of the photo, leaving out `inset` pixels
/// at its edge.
fn inside(mask: &Rgba8, region: [f64; 4], inset: usize) -> f64 {
    let (w, h) = (mask.width, mask.height);
    let (mut sum, mut n) = (0.0, 0usize);
    for y in 0..h {
        for x in 0..w {
            let u = region[0] + (x as f64 + 0.5) / w as f64 * (region[2] - region[0]);
            let v = region[1] + (y as f64 + 0.5) / h as f64 * (region[3] - region[1]);
            let edge = x.min(y).min(w - 1 - x).min(h - 1 - y);
            if (0.35..0.65).contains(&u) && (0.35..0.65).contains(&v) && edge >= inset {
                sum += mask.data[y * w + x][0] as f64 / 255.0;
                n += 1;
            }
        }
    }
    sum / n.max(1) as f64
}

#[test]
fn grainy_colour_range_matches_the_cpu_at_every_size() {
    if !super::equivalence::gpu() {
        return;
    }
    let src = Arc::new(photo());
    let info = SourceInfo::default();
    let plain = DevelopSettings::default();
    let sample = lightcraft_pipeline::color_range_sample(&src, &info, &plain, &RenderRequest::fit(192, 192), Point::new(0.5, 0.5)).unwrap();
    let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
    let mask = Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
    let s = DevelopSettings { process: Process::V36.version(), masks: vec![mask], ..Default::default() };
    let overlay = Overlay::Mask { id: 1, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
    let win = PixelWindow { x: W * 2 / 5, y: H * 2 / 5, w: W / 5, h: H / 5 };
    // (a window's edge left out: its blur reads past it, and the app renders a zoomed view with a margin,
    // `window_for` in the UI)
    for (name, req, region, inset) in [
        ("preview", RenderRequest::fit(384, 384), [0.0, 0.0, 1.0, 1.0], 0),
        ("1:1", RenderRequest { window: Some(win), ..RenderRequest::fit(W, H) }, [0.4, 0.4, 0.6, 0.6], 16),
        ("full size", RenderRequest::exact(W, H), [0.0, 0.0, 1.0, 1.0], 0),
    ] {
        let req = RenderRequest { overlay, ..req };
        let cpu = render(&src, &info, &s, &req).image;
        let gpu = lightcraft_gpu::try_render(&src, &info, &s, &req, None).expect("GPU render without CPU fallback").image;
        let (c, g) = (inside(&cpu, region, inset), inside(&gpu, region, inset));
        assert!(c > 0.98 && g > 0.98, "{name}: CPU selects {c}, GPU {g} of the patch");
        let diff = cpu.data.iter().zip(&gpu.data).map(|(a, b)| a[0].abs_diff(b[0]) as f64).sum::<f64>() / cpu.data.len() as f64;
        assert!(diff < 0.5, "{name}: the masks differ by {diff} levels on average");
    }
}

/// On a clean photo the GPU leaves out what the CPU does (thin lines of other colours across the sampled one, the
/// rim beside a near colour), and two Color Range masks of one render, which share the grain-free planes, each
/// select as the CPU does.
#[test]
fn clean_colour_ranges_match_the_cpu() {
    if !super::equivalence::gpu() {
        return;
    }
    let (sky, near) = ([0.10, 0.20, 0.45], [0.13, 0.20, 0.36]);
    let src = Arc::new(Rgb32f::from_fn(W, H, |x, _| match x {
        _ if x == W / 5 || x / 2 == W / 8 => [0.03, 0.025, 0.02],
        _ if x / 4 == W / 12 => [0.55, 0.55, 0.50],
        _ if x < W / 2 => sky,
        _ => near,
    }));
    let info = SourceInfo::default();
    let at = |u| {
        lightcraft_pipeline::color_range_sample(&src, &info, &DevelopSettings::default(), &RenderRequest::fit(192, 192), Point::new(u, 0.5)).unwrap()
    };
    let mask = |id, sample| {
        let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
        Mask { id, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() }
    };
    let s = DevelopSettings { process: Process::V36.version(), masks: vec![mask(1, at(0.1)), mask(2, at(0.9))], ..Default::default() };
    for id in [1, 2] {
        for req in [RenderRequest::exact(W, H), RenderRequest::fit(640, 640)] {
            let overlay = Overlay::Mask { id, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
            let req = RenderRequest { overlay, ..req };
            let cpu = render(&src, &info, &s, &req).image;
            let gpu = lightcraft_gpu::try_render(&src, &info, &s, &req, None).expect("GPU render without CPU fallback").image;
            let worst = cpu.data.iter().zip(&gpu.data).map(|(a, b)| a[0].abs_diff(b[0])).max().unwrap_or(0);
            assert!(worst <= 8, "mask {id}, {} px wide: the GPU differs by up to {worst} levels", cpu.width);
        }
    }
}

/// A clean, evenly striped area beside a wall of its mean colour: the GPU, like the CPU, takes no more variance for
/// grain than the photo's grain level (`masks::RangePlanes::level`, about 0 here), so a Color Range sampled on the
/// wall leaves the stripes out, at full size and in a preview.
#[test]
fn clean_texture_stays_out_on_the_gpu() {
    if !super::equivalence::gpu() {
        return;
    }
    let stripe = |x: usize| if (x / 4).is_multiple_of(2) { 0.02 } else { 0.6 };
    let wall = (0..W / 2).map(stripe).sum::<f32>() / (W / 2) as f32;
    let src = Arc::new(Rgb32f::from_fn(W, H, |x, _| [if x < W / 2 { stripe(x) } else { wall }; 3]));
    let info = SourceInfo::default();
    let sample =
        lightcraft_pipeline::color_range_sample(&src, &info, &DevelopSettings::default(), &RenderRequest::fit(192, 192), Point::new(0.75, 0.5))
            .unwrap();
    let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
    let mask = Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
    let overlay = Overlay::Mask { id: 1, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
    let striped = |m: &Rgba8| {
        let (w, h) = (m.width, m.height);
        (h / 4..h * 3 / 4).flat_map(|y| (w / 20..w * 9 / 20).map(move |x| (x, y))).map(|(x, y)| m.data[y * w + x][0] as f64 / 255.0).sum::<f64>()
            / ((h * 3 / 4 - h / 4) * (w * 9 / 20 - w / 20)) as f64
    };
    for req in [RenderRequest::exact(W, H), RenderRequest::fit(1280, 1280)] {
        let req = RenderRequest { overlay, ..req };
        let settings = |p: Process| DevelopSettings { process: p.version(), masks: vec![mask.clone()], ..Default::default() };
        let old = striped(&render(&src, &info, &settings(Process::V31), &req).image);
        let gpu =
            striped(&lightcraft_gpu::try_render(&src, &info, &settings(Process::V36), &req, None).expect("GPU render without CPU fallback").image);
        assert!(gpu <= old + 0.02, "{} px wide: the GPU selects {gpu:.3} of the stripes, V31 {old:.3}", req.max_w);
    }
}

/// The grainy photo with black across its bottom (a film rebate, a letterbox): the GPU, like the CPU, leaves the black
/// out of the photo's grain level (`masks::RangePlanes::level`), so the patch is selected at full size as without it.
#[test]
fn black_border_keeps_the_grain_out_on_the_gpu() {
    if !super::equivalence::gpu() {
        return;
    }
    let grainy = photo();
    let info = SourceInfo::default();
    let plain = DevelopSettings::default();
    let sample = lightcraft_pipeline::color_range_sample(&grainy, &info, &plain, &RenderRequest::fit(192, 192), Point::new(0.5, 0.5)).unwrap();
    let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
    let mask = Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
    let s = DevelopSettings { process: Process::V36.version(), masks: vec![mask], ..Default::default() };
    let overlay = Overlay::Mask { id: 1, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
    let edge = H * 3 / 5;
    let src = Arc::new(Rgb32f::from_fn(W, H, |x, y| if y >= edge { [0.0; 3] } else { grainy.data[y * W + x] }));
    let req = RenderRequest { overlay, ..RenderRequest::exact(W, H) };
    let gpu = lightcraft_gpu::try_render(&src, &info, &s, &req, None).expect("GPU render without CPU fallback").image;
    // (the patch above the black: rows 0.35..0.55 of the photo, columns 0.35..0.65)
    let px: Vec<f64> = (H * 7 / 20..H * 11 / 20)
        .flat_map(|y| (W * 7 / 20..W * 13 / 20).map(move |x| (x, y)))
        .map(|(x, y)| gpu.data[y * W + x][0] as f64 / 255.0)
        .collect();
    let g = px.iter().sum::<f64>() / px.len() as f64;
    assert!(g > 0.98, "the GPU selects {g} of the patch above 40 % black");
}

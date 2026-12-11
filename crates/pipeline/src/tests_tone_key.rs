//! Process V18 (issue #1371): Highlights keyed to the frame's own bright tones, and Whites on a
//! raw's camera curve moving the scene's brightest tones. Global raw Blacks moves in even steps.

use lightcraft_develop::{DevelopSettings, Process, controls};
use lightcraft_raster::Rgb32f;

use crate::finish::{HL_RAMP, SCENE_WHITES_RAMP, ToneKey};
use crate::{DeepSamples, OutputDepth, RenderRequest, SourceInfo, render};

/// 480 × 320: luminance rising over 12 stops left to right (up to about 2.2 stops over grey at
/// `gain` 1), four colour bands, thin bright and dark lines, a few clipped highlights; `gain`
/// scales it (1/64: a low-key frame whose brightest tones sit about 4 stops under grey).
fn scene(gain: f32) -> Rgb32f {
    Rgb32f::from_fn(480, 320, |x, y| {
        let v = 0.0002 * 1.0175f32.powi(x as i32);
        let c = match y / 80 {
            0 => [v, v, v],
            1 => [v * 1.3, v * 0.8, v * 0.4],
            2 => [v * 0.35, v * 0.9, v * 1.4],
            _ => [v * 0.9, v * 0.3, v * 1.1],
        };
        let c = if x % 16 == 7 {
            c.map(|k| k * 2.5)
        } else if y % 16 == 11 {
            c.map(|k| k * 0.35)
        } else if x > 440 && y % 40 < 3 {
            [4.0, 4.0, 4.0]
        } else {
            c
        };
        c.map(|k| k * gain)
    })
}

fn raw() -> SourceInfo {
    SourceInfo { raw: true, as_shot_temp: 5200.0, as_shot_tint: 4.0, ..Default::default() }
}

fn camera_look() -> SourceInfo {
    let knots = std::array::from_fn(|i| {
        let x = 0.004 * 1.18f32.powi(i as i32);
        [x, 1.0 - (-2.0 * x).exp()]
    });
    let curve = crate::tone::CameraTone::new(knots).unwrap().with_chroma([1.3, 1.2, 1.1, 1.0, 0.9, 0.7, 0.5, 0.4]).unwrap();
    SourceInfo { camera_tone: Some(curve), ..raw() }
}

fn settings(process: Process, edits: &[(&str, f64)]) -> DevelopSettings {
    let mut s = DevelopSettings { process: process.version(), ..DevelopSettings::for_raw(5200.0, 4.0) };
    for (id, v) in edits {
        controls::set(&mut s, id, *v);
    }
    s
}

/// 8-bit Rec. 709 luma of every pixel of a render of `src`.
fn luma(src: &Rgb32f, info: &SourceInfo, s: &DevelopSettings) -> Vec<f32> {
    let img = render(src, info, s, &RenderRequest::fit(480, 480)).image;
    img.data.iter().map(|p| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).collect()
}

fn percentile(v: &[f32], q: f32) -> f32 {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * q).round() as usize]
}

/// The mean luma of `edited` over the pixels where `unedited` is at or above its 90th percentile.
fn bright_mean(unedited: &[f32], edited: &[f32]) -> f32 {
    let p90 = percentile(unedited, 0.9);
    let (sum, n) = unedited.iter().zip(edited).filter(|(u, _)| **u >= p90).fold((0.0, 0.0), |(s, n), (_, e)| (s + e, n + 1.0));
    sum / n
}

#[test]
fn tone_key_before_v18_is_the_fixed_ramp_whatever_the_frame() {
    for process in Process::ALL.into_iter().filter(|p| *p < Process::V18) {
        let s = settings(process, &[("light.highlights", -80.0), ("light.whites", 60.0)]);
        for info in [raw(), camera_look()] {
            assert!(!ToneKey::needed(&s, &info), "{process:?}");
            for key in [None, Some(-6.0), Some(0.0), Some(5.0)] {
                let k = ToneKey::new(&s, &info, key, -2.0);
                assert_eq!(k.hl_ramp, HL_RAMP, "{process:?}");
                assert_eq!(k.wh_scene, 0.0, "{process:?}");
                assert_eq!(k.wh_ramp, SCENE_WHITES_RAMP, "{process:?}");
            }
        }
    }
}

#[test]
fn tone_key_shift_is_bounded_and_zero_on_bright_frames() {
    assert_eq!(ToneKey::shift(2.5), 0.0);
    assert_eq!(ToneKey::shift(crate::finish::BRIGHT_KEY_REF), 0.0);
    assert_eq!(ToneKey::shift(-1.0), crate::finish::BRIGHT_KEY_REF + 1.0);
    assert_eq!(ToneKey::shift(-40.0), crate::finish::BRIGHT_KEY_MAX_SHIFT);
    assert_eq!(ToneKey::shift(f32::NAN), 0.0);
    assert_eq!(ToneKey::shift(f32::NEG_INFINITY), 0.0);
}

#[test]
fn bright_percentile_ignores_non_finite_values() {
    use crate::local::bright_percentile;
    assert_eq!(bright_percentile(&[], 0.02), None);
    assert_eq!(bright_percentile(&[f32::NAN, f32::INFINITY], 0.02), None);
    let v: Vec<f32> = (0..100).map(|i| i as f32).chain([f32::NAN]).collect();
    assert_eq!(bright_percentile(&v, 0.02), Some(97.0));
    assert_eq!(bright_percentile(&v, f32::NAN), Some(99.0));
}

/// Follow the same shadow pixels throughout the sweep. Including already black
/// pixels would hide a stalled response, and reselecting would change the sample.
#[test]
fn v18_blacks_move_raw_shadows_evenly() {
    let src = scene(1.0);
    for info in [raw(), camera_look()] {
        let at = |process, b| luma(&src, &info, &settings(process, &[("light.blacks", b)]));
        let base = at(Process::V17, 0.0);
        assert_eq!(base, at(Process::V18, 0.0));
        let band: Vec<_> = (0..base.len()).filter(|&i| (24.0..56.0).contains(&base[i])).collect();
        let sweep = |process| {
            let mut clipped = 0;
            [-100., -75., -50., -25., 0., 25., 50., 75., 100.].map(|b| {
                let edited = at(process, b);
                if process == Process::V18 && b <= 0.0 {
                    let zeros = edited.iter().filter(|&&y| y == 0.0).count();
                    if b > -100.0 {
                        assert!(zeros < clipped, "clipping stalled at {b}: {zeros} vs {clipped}");
                    }
                    clipped = zeros;
                }
                band.iter().map(|&i| edited[i]).sum::<f32>() / band.len() as f32
            })
        };
        let old = sweep(Process::V17);
        let new = sweep(Process::V18);
        eprintln!("camera={}: V17 {old:.2?}, V18 {new:.2?}", info.camera_tone.is_some());
        for b in [-25., 50.] {
            assert_eq!(at(Process::V17, b), at(Process::V16, b));
        }
        let steps: Vec<_> = new.windows(2).map(|w| w[1] - w[0]).collect();
        let mean = (new[8] - new[0]) / 8.0;
        assert!(mean > 5.0 && steps.iter().all(|&d| (0.5 * mean..1.5 * mean).contains(&d)), "{steps:?}");
    }
}

/// With Blacks and Whites neutral, V18 is V17 at zero Highlights or on a bright frame.
#[test]
fn v18_renders_as_v17_at_zero_and_on_bright_frames() {
    let (bright, dark) = (scene(2.0), scene(1.0 / 64.0));
    for info in [SourceInfo::default(), raw(), camera_look()] {
        let edits = [("light.exposure", 0.3), ("light.shadows", 40.0), ("light.contrast", 20.0)];
        for src in [&bright, &dark] {
            assert_eq!(luma(src, &info, &settings(Process::V17, &edits)), luma(src, &info, &settings(Process::V18, &edits)));
        }
        let edits = [("light.highlights", -70.0)];
        assert_eq!(luma(&bright, &info, &settings(Process::V17, &edits)), luma(&bright, &info, &settings(Process::V18, &edits)));
    }
}

/// On a low-key frame V17's Highlights, keyed to the scene's absolute level, leaves the frame's
/// own brightest tones alone; V18's moves them, both ways, in order, and at Exposure −2 too.
#[test]
fn v18_highlights_move_a_dark_frames_own_highlights() {
    // brightest tones about 2 stops under grey, 4 at Exposure −2
    let dark = scene(1.0 / 16.0);
    for info in [raw(), camera_look()] {
        for ev in [0.0, -2.0] {
            let at = |p: Process, hl: f64| luma(&dark, &info, &settings(p, &[("light.exposure", ev), ("light.highlights", hl)]));
            let base = at(Process::V17, 0.0);
            let moved = |p: Process, hl: f64| bright_mean(&base, &at(p, hl)) - bright_mean(&base, &base);
            let (v17_down, v17_up) = (moved(Process::V17, -100.0), moved(Process::V17, 100.0));
            let (down, half_down, up) = (moved(Process::V18, -100.0), moved(Process::V18, -50.0), moved(Process::V18, 100.0));
            assert!(v17_down.abs() < 1.0 && v17_up.abs() < 1.0, "V17 barely moves them: {v17_down} {v17_up}");
            assert!(down < -3.0 && up > 3.0, "V18 moves them: {down} {up} (ev {ev})");
            assert!(down < half_down && half_down < 0.0, "in order: {down} {half_down}");
        }
    }
}

/// On a raw's camera curve V17's Whites only reaches the gentle display adjustment; V18 moves
/// the scene's brightest tones about as far as the generic raw curve's white point moves.
#[test]
fn v18_whites_move_the_camera_curves_bright_region() {
    let src = scene(1.0);
    let info = camera_look();
    let at = |p: Process, w: f64| luma(&src, &info, &settings(p, &[("light.whites", w)]));
    let base = at(Process::V17, 0.0);
    assert_eq!(base, at(Process::V18, 0.0));
    let moved = |p: Process, w: f64| bright_mean(&base, &at(p, w)) - bright_mean(&base, &base);
    let (v17_down, v17_up) = (moved(Process::V17, -100.0), moved(Process::V17, 100.0));
    let (down, half_down, half_up, up) =
        (moved(Process::V18, -100.0), moved(Process::V18, -50.0), moved(Process::V18, 50.0), moved(Process::V18, 100.0));
    assert!(down < half_down && half_down < 0.0 && 0.0 < half_up && half_up < up, "in order: {down} {half_down} {half_up} {up}");
    assert!(down < 1.5 * v17_down && down < -8.0, "Whites −100 lowers the bright region more than V17: {down} vs {v17_down}");
    assert!(up > v17_up, "Whites +100 lifts the bright region more than V17: {up} vs {v17_up}");
}

/// Highlights and camera-curve Whites both at −100 (or mixed) keep a smooth ramp in order: the
/// Whites move is keyed on the luminance Highlights leaves, so the two compose rather than add.
/// Checked on 16-bit output over 6-pixel spans (about 0.15 EV of input), well above rounding.
#[test]
fn v18_highlights_and_whites_together_keep_tones_in_order() {
    let ramp = Rgb32f::from_fn(480, 320, |x, _| {
        let v = 0.0002 * 1.0175f32.powi(x as i32);
        [v, v, v]
    });
    let req = RenderRequest { depth: OutputDepth::U16, ..RenderRequest::fit(480, 480) };
    for (hl, wh) in [(-100.0, -100.0), (-100.0, 100.0), (100.0, -100.0), (100.0, 100.0)] {
        for info in [raw(), camera_look()] {
            let s = settings(Process::V18, &[("light.highlights", hl), ("light.whites", wh)]);
            let deep = render(&ramp, &info, &s, &req).deep.unwrap();
            let DeepSamples::U16(v) = deep.samples else { panic!("16-bit samples") };
            let g: Vec<i32> = (0..deep.width).map(|x| i32::from(v[(160 * deep.width + x) * 3 + 1])).collect();
            let worst = g.windows(7).map(|w| w[6] - w[0]).min().unwrap();
            assert!(worst > -64, "a brighter input renders darker at Highlights {hl}, Whites {wh}: 6 px step {worst} of 65535");
        }
    }
}

/// The bright key is measured on the same proxy whatever the output size and downscale filter, so
/// a thumbnail keys as an export does.
#[test]
fn bright_key_is_the_same_for_a_thumbnail_and_an_export() {
    let src = scene(1.0 / 16.0);
    let info = camera_look();
    let s = settings(Process::V18, &[("light.highlights", -60.0)]);
    let key = |req: &RenderRequest| crate::plan(&src, &info, &s, req).bright_key;
    let thumb = key(&RenderRequest::fit(128, 128));
    let export = key(&RenderRequest { downscale: crate::Downscale::Sharp, ..RenderRequest::fit(6000, 6000) });
    assert!(thumb.is_some());
    assert_eq!(thumb, export);
}

/// 16-bit samples of V4, V10 and V17 renders with Highlights and Whites set, on a bright and a
/// low-key frame, three sources: captured on main at 2fced8cdc (before process V18 existed).
fn locked_samples() -> Vec<[u16; 3]> {
    const AT: [(usize, usize); 8] = [(20, 20), (232, 40), (400, 60), (470, 1), (200, 125), (350, 140), (263, 210), (420, 290)];
    let req = RenderRequest { depth: OutputDepth::U16, ..RenderRequest::fit(480, 480) };
    let mut out = Vec::new();
    for src in [scene(1.0), scene(1.0 / 64.0)] {
        for info in [SourceInfo::default(), raw(), camera_look()] {
            for process in [Process::V4, Process::V10, Process::V17] {
                let s = settings(process, &[("light.exposure", -0.5), ("light.highlights", -80.0), ("light.whites", 60.0), ("light.shadows", 20.0)]);
                let deep = render(&src, &info, &s, &req).deep.unwrap();
                let DeepSamples::U16(v) = deep.samples else { panic!("16-bit samples") };
                for (x, y) in AT {
                    let i = (y * deep.width + x) * 3;
                    out.push([v[i], v[i + 1], v[i + 2]]);
                }
            }
        }
    }
    out
}

#[test]
fn processes_before_v18_render_as_before_it() {
    let got = locked_samples();
    assert_eq!(got.len(), LOCKED.len());
    let worst = got.iter().zip(&LOCKED).flat_map(|(g, w)| (0..3).map(move |k| g[k].abs_diff(w[k]))).max().unwrap_or(0);
    // exact where the samples were captured; other platforms' maths may differ in the last bits
    let tolerance = if cfg!(all(target_os = "linux", target_arch = "x86_64")) { 0 } else { 2 };
    assert!(worst <= tolerance, "worst difference {worst} 16-bit steps\n{got:?}");
}

#[rustfmt::skip]
const LOCKED: [[u16; 3]; 144] = [
    [213, 213, 213], [6195, 6195, 6195], [27444, 27444, 27444], [65535, 65535, 65535],
    [6027, 3279, 1546], [24577, 16537, 11015], [0, 15224, 18677], [35468, 15366, 34750],
    [213, 213, 213], [6195, 6195, 6195], [27436, 27436, 27436], [65535, 65535, 65535],
    [6039, 3275, 1529], [24576, 16536, 11013], [0, 15221, 18674], [35465, 15365, 34747],
    [203, 203, 203], [5998, 5998, 5998], [27432, 27432, 27432], [65535, 65535, 65535],
    [5842, 3134, 1455], [24461, 16454, 10953], [0, 14868, 18256], [35433, 15349, 34715],
    [269, 269, 269], [7245, 7245, 7245], [32911, 32911, 32911], [65535, 65535, 65535],
    [7031, 3997, 1961], [28458, 19311, 13028], [0, 17540, 21418], [41621, 18353, 40789],
    [269, 269, 269], [7244, 7244, 7244], [32902, 32902, 32902], [63863, 63863, 63863],
    [7045, 3992, 1940], [28457, 19309, 13026], [0, 17537, 21415], [41616, 18351, 40785],
    [256, 256, 256], [7023, 7023, 7023], [32895, 32895, 32895], [63863, 63863, 63863],
    [6826, 3836, 1846], [28318, 19210, 12954], [0, 17124, 20925], [41575, 18331, 40745],
    [424, 424, 424], [9427, 9427, 9427], [35666, 35666, 35666], [65152, 65152, 65152],
    [9910, 5308, 1594], [34494, 22044, 12221], [0, 21151, 25692], [48412, 18265, 47395],
    [424, 424, 424], [9427, 9427, 9427], [35658, 35658, 35658], [64305, 64305, 64305],
    [9929, 5301, 1551], [34493, 22043, 12217], [0, 21148, 25688], [48408, 18263, 47391],
    [404, 404, 404], [9167, 9167, 9167], [35652, 35652, 35652], [64305, 64305, 64305],
    [9655, 5119, 1475], [34352, 21943, 12144], [0, 20702, 25160], [48371, 18242, 47355],
    [3, 3, 3], [122, 122, 122], [2661, 2661, 2661], [16772, 16772, 16772],
    [117, 52, 24], [1855, 828, 384], [0, 594, 890], [4012, 751, 3872],
    [3, 3, 3], [122, 122, 122], [2661, 2661, 2661], [16772, 16772, 16772],
    [117, 52, 24], [1855, 828, 384], [0, 594, 890], [4012, 751, 3872],
    [3, 3, 3], [116, 116, 116], [2532, 2532, 2532], [16593, 16593, 16593],
    [111, 50, 23], [1765, 788, 365], [0, 566, 847], [3856, 714, 3719],
    [4, 4, 4], [154, 154, 154], [3308, 3308, 3308], [19469, 19469, 19469],
    [147, 66, 30], [2342, 1046, 485], [0, 750, 1123], [4793, 949, 4639],
    [4, 4, 4], [154, 154, 154], [3308, 3308, 3308], [19469, 19469, 19469],
    [148, 66, 30], [2342, 1046, 485], [0, 750, 1123], [4793, 949, 4639],
    [4, 4, 4], [146, 146, 146], [3166, 3166, 3166], [19254, 19254, 19254],
    [140, 62, 29], [2229, 995, 461], [0, 714, 1069], [4621, 903, 4470],
    [7, 7, 7], [243, 243, 243], [4745, 4745, 4745], [22999, 22999, 22999],
    [264, 97, 24], [3968, 1539, 390], [0, 1184, 1774], [7254, 913, 7033],
    [7, 7, 7], [243, 243, 243], [4745, 4744, 4745], [23000, 23000, 23000],
    [265, 97, 24], [3968, 1539, 390], [0, 1184, 1774], [7254, 913, 7033],
    [6, 6, 6], [231, 231, 231], [4574, 4574, 4574], [22777, 22777, 22777],
    [252, 92, 23], [3814, 1465, 371], [0, 1127, 1688], [7032, 869, 6816],
];

/// Two sources of one size whose sampled fingerprint pixels match but whose other pixels differ
/// get their own bright keys, whichever renders first.
#[test]
fn bright_key_tells_apart_sources_that_differ_off_the_fingerprint() {
    let base = |x: usize| 0.0004 * 1.02f32.powi(x as i32 % 200);
    let a = Rgb32f::from_fn(256, 256, |x, _| [base(x); 3]);
    let b = Rgb32f::from_fn(256, 256, |x, _| if x % 16 != 0 { [base(x) * 16.0; 3] } else { [base(x); 3] });
    let info = camera_look();
    let s = settings(Process::V18, &[("light.highlights", -60.0)]);
    let req = RenderRequest::fit(256, 256);
    let ka = crate::plan(&a, &info, &s, &req).bright_key.unwrap();
    let kb = crate::plan(&b, &info, &s, &req).bright_key.unwrap();
    assert!(kb > ka + 1.0, "the brighter source keys brighter: {ka} vs {kb}");
}

/// A 640 × 400 frame with smooth gradients and some texture, for the frame-proxy store.
fn textured() -> Rgb32f {
    Rgb32f::from_fn(640, 400, |x, y| {
        let g = 0.002 * 1.012f32.powi(x as i32) * (1.0 + 0.3 * (y as f32 / 400.0));
        let n = if (x * 7 + y * 13) % 5 == 0 { 1.4 } else { 1.0 };
        [g * n, g * 0.9 * n, g * 0.7]
    })
}

/// Two renders of one source through one view's cache that differ only in Exposure sample the
/// bright key's small render once, and key alike.
#[test]
fn bright_key_proxy_is_sampled_once_per_source_and_view() {
    use std::sync::atomic::Ordering;
    let src = std::sync::Arc::new(textured());
    let info = camera_look();
    let cache = crate::StageCache::default();
    let req = RenderRequest::fit(320, 320);
    let mut keys = Vec::new();
    for ev in [0.01, -0.01, 0.01] {
        let s = settings(Process::V18, &[("light.highlights", -60.0), ("light.exposure", ev)]);
        crate::render_cached(&src, &info, &s, &req, &cache);
        keys.push(crate::plan_cached(&src, &info, &s, &req, &cache).bright_key.unwrap());
    }
    assert_eq!(cache.proxies.samples.load(Ordering::Relaxed), 1, "one small render for every Exposure");
    assert!(keys.iter().all(|k| k.to_bits() == keys[0].to_bits()), "{keys:?}");
    assert!(cache.bytes() >= 256 * 160 * 12, "the small render counts in the cache's bytes");
    // a different white balance measures again, on the same small render
    let s = settings(Process::V18, &[("light.highlights", -60.0), ("wb.temp", 3800.0)]);
    let warm = crate::plan_cached(&src, &info, &s, &req, &cache).bright_key.unwrap();
    assert_eq!(warm.to_bits(), crate::plan(&src, &info, &s, &req).bright_key.unwrap().to_bits());
    assert_eq!(cache.proxies.samples.load(Ordering::Relaxed), 1);
}

/// Two sources with the same pixels are told apart by identity: each gets its own small render,
/// and both key alike; a source that differs off the fingerprint keys differently through one cache.
#[test]
fn frame_proxies_know_sources_by_identity() {
    use std::sync::atomic::Ordering;
    let info = camera_look();
    let s = settings(Process::V18, &[("light.highlights", -60.0)]);
    let req = RenderRequest::fit(256, 256);
    let cache = crate::StageCache::default();
    let a = std::sync::Arc::new(textured());
    let b = std::sync::Arc::new(textured());
    let ka = crate::plan_cached(&a, &info, &s, &req, &cache).bright_key.unwrap();
    let kb = crate::plan_cached(&b, &info, &s, &req, &cache).bright_key.unwrap();
    assert_eq!(cache.proxies.samples.load(Ordering::Relaxed), 2, "one small render per source");
    assert_eq!(ka.to_bits(), kb.to_bits());
    let base = |x: usize| 0.0004 * 1.02f32.powi(x as i32 % 200);
    let dim = std::sync::Arc::new(Rgb32f::from_fn(256, 256, |x, _| [base(x); 3]));
    let bright = std::sync::Arc::new(Rgb32f::from_fn(256, 256, |x, _| if x % 16 != 0 { [base(x) * 16.0; 3] } else { [base(x); 3] }));
    let kd = crate::plan_cached(&dim, &info, &s, &req, &cache).bright_key.unwrap();
    let kbr = crate::plan_cached(&bright, &info, &s, &req, &cache).bright_key.unwrap();
    assert!(kbr > kd + 1.0, "the brighter source keys brighter: {kd} vs {kbr}");
}

/// A plan through a view's cache measures the bright key, a window's airlight and its ProRAW
/// neighbourhood bit for bit as a plan sampling the source directly, the first time and from the store.
#[test]
fn cached_plan_measures_the_frame_as_the_uncached_plan() {
    let src = std::sync::Arc::new(textured());
    let s = settings(Process::V18, &[("light.highlights", -60.0), ("light.shadows", 30.0), ("effects.dehaze", 25.0)]);
    let win = crate::PixelWindow { x: 300, y: 200, w: 400, h: 300 };
    let req = RenderRequest { window: Some(win), ..RenderRequest::fit(1280, 1280) };
    let cache = crate::StageCache::default();
    // (a camera curve keys the frame; Apple ProRAW reads the neighbourhood instead)
    let (mut keyed, mut context) = (false, false);
    for info in [camera_look(), crate::tests_proraw::proraw_info()] {
        let direct = crate::plan(&src, &info, &s, &req);
        keyed |= direct.bright_key.is_some();
        context |= direct.frame_context.is_some();
        assert!(direct.fixed_air.is_some());
        for _ in 0..2 {
            let cached = crate::plan_cached(&src, &info, &s, &req, &cache);
            assert_eq!(cached.bright_key.map(f32::to_bits), direct.bright_key.map(f32::to_bits));
            assert_eq!(cached.fixed_air.map(f32::to_bits), direct.fixed_air.map(f32::to_bits));
            let bits = |p: &Option<lightcraft_raster::Plane>| {
                p.as_ref().map(|p| (p.width, p.height, p.data.iter().map(|x| x.to_bits()).collect::<Vec<_>>()))
            };
            assert!(bits(&cached.frame_context) == bits(&direct.frame_context));
        }
    }
    assert!(keyed && context);
    // bright key, airlight and context: three small renders
    assert_eq!(cache.proxies.samples.load(std::sync::atomic::Ordering::Relaxed), 3);
}

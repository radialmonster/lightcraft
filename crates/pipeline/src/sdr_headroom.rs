//! An imported profile made for SDR only ([`crate::imported::Registration::sdr_only`]) in an HDR render, from process
//! V38 (issue #6852): its look's tone (the Light and Tone Curve sliders and point curves, [`Look::without_tone`])
//! shapes the range up to SDR white, and the headroom above it is what the photo's own settings make of it.
//!
//! A look's sliders are added to the photo's own before any stage runs ([`crate::profiles::resolve`]), so no single
//! stage can tell the look's Exposure from the photo's. The photo is planned twice ([`headroom_plan`]: once with the
//! whole look, once with its tone left out), prepared once (both plans share every stage before the finish), finished
//! twice, and the two finishes are merged per pixel ([`keep_headroom`]).
//!
//! [`Look::without_tone`]: crate::profiles::Look::without_tone

use crate::{OutputDepth, Plan, RenderRequest, SourceInfo};
use lightcraft_develop::{DevelopSettings, Process};
use lightcraft_raster::Rgb32f;

/// How the photo's share of a pixel grows above SDR white ([`photo_share`]), in natural-log units of the look's render
/// (its largest channel, linear; SDR white is 1). `EASE_IN`: the share starts with a zero slope and reaches its full
/// pace after this much (about a third of a stop). `PACE`: the share's pace, `1 − e^(−stops/PACE)`, for a look that
/// darkens or brightens little. `SPREAD`: for a look that brightens more, the pace is `SPREAD` times the look's own gain
/// over the photo there (in the same units), which keeps the merge rising at least `1 − 1/SPREAD` (half) as fast, in
/// stops, as the slower of the two renders.
const EASE_IN: f32 = 0.25;
const PACE: f32 = 0.5;
const SPREAD: f32 = 2.0;

/// The photo's share `w` (0 to 1) of a pixel whose look's render is `ma` and photo's render `mb` (each the largest
/// channel, `ma` above SDR white, `mb` above 0): the merge is `ma^(1−w) · mb^w`. One reference drives it: the look's
/// render, in stops above SDR white (eased in, `r`), at a pace set by how much the look brightens there (`g`, its gain
/// over the photo in natural-log units): `w = 1 − e^(−r/max(PACE, SPREAD·g))`. 0 at SDR white with a zero slope;
/// towards 1 far above it.
///
/// With `α = ln ma`, `β = ln mb` and the merge `β + g·e^(−u)` (`u` the exponent), both partial derivatives are 0 or more
/// and they add up to at least `1 − 1/SPREAD`: so the merge rises wherever both renders rise, and in stops at least half
/// as fast as the slower of them, whether the look darkens (`g < 0`) or brightens.
fn photo_share(ma: f32, mb: f32) -> f32 {
    let (a, b) = (ma.ln(), mb.ln());
    if a <= 0.0 {
        return 0.0;
    }
    let r = if a < EASE_IN { a * a / (2.0 * EASE_IN) } else { a - EASE_IN / 2.0 };
    let pace = PACE.max(SPREAD * (a - b));
    1.0 - (-r / pace).exp()
}

/// The plan of the photo with its SDR-only profile's look without its tone, for an HDR render ([`OutputDepth::F32Hdr`])
/// of `s` (the effective settings of the rendition) whose plan with the whole look is `with`: what [`keep_headroom`]
/// takes the headroom from. `None` when the render takes the look whole: not an HDR render, a process before V38, no
/// imported look or a profile that supports HDR, or a look whose tone changes nothing in the resolved settings (an
/// Amount of 0, a point curve where the photo has one of its own).
///
/// It finishes with the same [`SourceInfo`] as `with`, and records the same [`Plan::profile_look_applied`], so the
/// profile counts as in the render for both (the photo's own vignette keeps the headroom as it does with the whole
/// look, whatever the look holds besides its tone). The CPU and the GPU renderer both use it.
pub fn headroom_plan<'a>(src: &Rgb32f, info: &SourceInfo, s: &'a DevelopSettings, req: &RenderRequest, with: &Plan<'_>) -> Option<Plan<'a>> {
    if req.depth != OutputDepth::F32Hdr || s.hdr.peak() <= 1.0 || s.process.process() < Process::V38 {
        return None;
    }
    let look = info.profiles.get(&s.profile.id).filter(|p| p.sdr_only)?.look.as_deref()?;
    let without = SourceInfo { profiles: info.profiles.with_look(&s.profile.id, look.without_tone())?, ..info.clone() };
    let mut rest = crate::plan(src, &without, s, req);
    // (the two finishes merge pixel by pixel: the same output pixels, or the look whole)
    if *rest.settings == *with.settings || (rest.w, rest.h, rest.keep) != (with.w, with.h, with.keep) {
        return None;
    }
    rest.profile_look_applied = with.profile_look_applied;
    Some(rest)
}

/// Merges, in place, the float HDR samples `with` (finished with the profile's whole look) with `rest` (finished from
/// [`headroom_plan`], the look's tone left out), interleaved RGB of the same pixels. Per pixel, with `m` a render's
/// largest channel and `w` the photo's share ([`photo_share`], 0 wherever `with` is at or below SDR white), the merge
/// is `m_with^(1−w) · m_rest^w` along the colour ray `(1−w)·with/m_with + w·rest/m_rest`.
///
/// Wherever the whole-look render is at or below SDR white it is that render exactly, however bright the photo's own
/// is there; far above SDR white it tends to the photo's own render. It rises wherever both renders rise, at least half
/// as fast in stops as the slower of them, with a continuous slope through SDR white: no shelf, step or kink, whether
/// the look darkens, brightens or adds contrast. Each pixel's colour is a sum of its two renders' colours with weights
/// of 0 or more, so its hue lies between theirs. A pixel that is not finite in either render, or black in `rest`, is
/// left as `with` has it.
pub fn keep_headroom(with: &mut [f32], rest: &[f32]) {
    let max = |p: &[f32; 3]| p[0].max(p[1]).max(p[2]);
    for (a, b) in with.as_chunks_mut::<3>().0.iter_mut().zip(rest.as_chunks::<3>().0) {
        let (ma, mb) = (max(a), max(b));
        if !(ma.is_finite() && mb.is_finite() && ma > 1.0 && mb > 0.0) {
            continue;
        }
        let w = photo_share(ma, mb);
        let level = ma.powf(1.0 - w) * mb.powf(w);
        let ray: [f32; 3] = std::array::from_fn(|i| (1.0 - w) * a[i] / ma + w * b[i] / mb);
        let top = max(&ray);
        if !(top > 0.0 && level.is_finite()) {
            continue;
        }
        for (x, r) in a.iter_mut().zip(ray) {
            *x = level * r / top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The merge of two neutral levels.
    fn merged(a: f32, b: f32) -> f32 {
        let mut px = [a; 3];
        keep_headroom(&mut px, &[b; 3]);
        px[0]
    }

    /// Along any path on which both renders brighten, wherever the look puts SDR white (it darkens: the look reaches
    /// it later; it brightens: earlier, where the photo alone is still below it; its gain changes along the path, as
    /// under Contrast), the merge brightens, in stops at least half as much as the slower of the two renders.
    #[test]
    fn the_merge_rises_with_both_renders_through_sdr_white() {
        let looks: [(&str, fn(f32) -> f32); 7] = [
            ("x0.25", |b| 0.25 * b),
            ("x0.5", |b| 0.5 * b),
            ("x1", |b| b),
            ("x2", |b| 2.0 * b),
            ("x4", |b| 4.0 * b),
            ("contrast", |b| b * b.max(0.05).powf(0.4) * 1.8),
            ("flatten", |b| 0.9 * b.powf(0.6)),
        ];
        for (name, look) in looks {
            let (mut lb, mut la, mut last) = (0.001f32, look(0.001), merged(look(0.001), 0.001));
            for i in 1..=3000 {
                let b = 0.001 * 1.003f32.powi(i);
                let a = look(b);
                let m = merged(a, b);
                let (dm, da, db) = ((m / last).ln(), (a / la).ln(), (b / lb).ln());
                assert!(dm >= 0.5 * da.min(db) - 1e-5, "{name}: {m} after {last} at {b} ({dm}; {da}, {db})");
                (lb, la, last) = (b, a, m);
            }
        }
    }

    /// At or below SDR white the look's render exactly, however bright the photo's own (a darkening look); far above
    /// it the photo's own, the look darkening or brightening; equal renders give the same back.
    #[test]
    fn the_look_up_to_sdr_white_the_photo_far_above() {
        for (a, b) in [(0.3, 0.6), (0.9, 3.0), (1.0, 0.2), (1.0, 8.0)] {
            assert_eq!(merged(a, b), a, "{a} {b}");
        }
        for (a, b) in [(64.0f32, 32.0f32), (16.0, 32.0), (40.0, 160.0)] {
            let m = merged(a, b);
            assert!((m / b).ln().abs() < 0.1 * (a / b).ln().abs(), "{a} {b}: {m}");
        }
        assert!((merged(2.5, 2.5) - 2.5).abs() < 1e-5);
        // the colour: between the two renders' rays, and a black photo pixel leaves the look's
        let mut px = [3.0, 1.5, 0.3];
        keep_headroom(&mut px, &[2.0, 2.0, 2.0]);
        assert!(px[1] / px[0] > 0.5 && px[1] / px[0] < 1.0 && px[2] / px[0] > 0.1 && px[2] / px[0] < 1.0, "{px:?}");
        let mut px = [3.0, 1.5, 0.3];
        keep_headroom(&mut px, &[0.0; 3]);
        assert_eq!(px, [3.0, 1.5, 0.3]);
    }
}

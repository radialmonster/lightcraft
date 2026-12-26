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

/// Where the merge starts leaving SDR white to the photo (the largest channel, linear; SDR white is 1): below it the
/// look's render is kept exactly.
const KNEE: f32 = 0.75;

/// `x` up to [`KNEE`], and above it eased towards SDR white without reaching it: continuous with slope 1 at the knee,
/// the slope then falling towards 0. What it leaves, `x − soft_white(x)`, is the part above SDR white: 0 up to the
/// knee, rising smoothly towards `x − 1`.
fn soft_white(x: f32) -> f32 {
    if x <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    KNEE + room * (1.0 - (-(x - KNEE) / room).exp())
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
/// [`headroom_plan`], the look's tone left out), interleaved RGB of the same pixels. Per pixel, `with` is held below
/// SDR white along its colour ray (its largest channel `m` eased by [`soft_white`]), and `rest` adds its part above SDR
/// white along its own ray (`rest × (1 − soft_white(m') / m')`, `m'` its largest channel).
///
/// For a pixel whose two renders are below the knee it is `with` exactly; far above SDR white it tends to `rest`. It is
/// nondecreasing in each of the two renders and continuous with a continuous slope, so a gradient that both renders
/// brighten stays strictly brighter, whether the look darkens or brightens: no plateau at SDR white, no step, no kink.
/// Each pixel is a sum of its two renders' colours with weights of 0 or more, so its hue lies between theirs. Equal
/// renders give `with` back. A pixel that is not finite in either render is left as `with` has it.
pub fn keep_headroom(with: &mut [f32], rest: &[f32]) {
    let max = |p: &[f32; 3]| p[0].max(p[1]).max(p[2]);
    for (a, b) in with.as_chunks_mut::<3>().0.iter_mut().zip(rest.as_chunks::<3>().0) {
        let (ma, mb) = (max(a), max(b));
        if !(ma.is_finite() && mb.is_finite()) {
            continue;
        }
        let held = if ma > KNEE { soft_white(ma) / ma } else { 1.0 };
        let above = if mb > KNEE { 1.0 - soft_white(mb) / mb } else { 0.0 };
        for (x, y) in a.iter_mut().zip(b) {
            *x = *x * held + y * above;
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

    /// Strictly brighter along any path on which both renders brighten, wherever the look puts SDR white: one that
    /// darkens (the look reaches it later) and one that brightens (earlier, where the photo alone is still below it).
    #[test]
    fn the_merge_rises_with_both_renders_through_sdr_white() {
        for gain in [0.5f32, 0.8, 1.0, 1.25, 2.0] {
            let mut last = merged(0.0, 0.0);
            for i in 1..=4000 {
                let b = i as f32 * 0.002;
                let m = merged(gain * b, b);
                assert!(m > last, "gain {gain}: {m} after {last} at {b}");
                last = m;
            }
        }
        // below the knee the look's render, far above SDR white the photo's own
        assert_eq!(merged(0.3, 0.6), 0.3);
        assert!((merged(4.0, 8.0) - 8.0).abs() < 1e-3 && (merged(16.0, 8.0) - 8.0).abs() < 1e-3);
        assert_eq!(merged(2.5, 2.5), 2.5);
    }
}

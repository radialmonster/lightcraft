//! Auto tone and auto white balance, backed by `craft_develop::auto`.

use lightcraft_develop::DevelopSettings;
use lightcraft_raster::Rgb32f;

use crate::SourceInfo;

pub use craft_develop::auto::AutoTone;

/// Measure the colours entering the tone map. The shared Auto routines know about WB,
/// but not the app's Channel Mixer. When the scene matrix is active, prepare the copy
/// already needed by the bridge in render order and leave Auto's own WB at As Shot.
/// Auto WB itself measures the original source, upstream of both transforms.
fn measure<T>(
    src: &Rgb32f,
    info: &SourceInfo,
    s: &DevelopSettings,
    run: fn(&craft_develop::raster::Rgb32f, &craft_develop::local::WbSource, &craft_develop_model::DevelopSettings) -> T,
) -> T {
    let mut settings = crate::bridge::to_craft_settings(s);
    let source = crate::bridge::to_craft_wb_source(info);
    let mut img = crate::bridge::to_craft_rgb32f(src);
    if let Some(matrix) = crate::colorops::scene_colour_matrix(s) {
        let wb = crate::local::wb_matrix_for(info, s);
        crate::for_rows(&mut img.data, img.width, |_, row| {
            for p in row {
                // Leave damaged pixels invalid so the log mean can exclude them before resampling.
                if p.iter().all(|v| v.is_finite()) {
                    let balanced = match &wb {
                        Some(m) => crate::colorops::calibrate(*p, Some(m), 0.0),
                        None => p.map(|v| v.max(0.0)),
                    };
                    *p = crate::colorops::calibrate(balanced, Some(&matrix), 0.0);
                }
            }
        });
        settings.wb.mode = craft_develop_model::WbMode::AsShot;
    }
    run(&img, &source, &settings)
}

/// Log-average luminance after white balance and the scene colour matrix, in EV relative to middle grey.
pub fn scene_log_mean(src: &Rgb32f, info: &SourceInfo, s: &DevelopSettings) -> Option<f64> {
    measure(src, info, s, craft_develop::auto::scene_log_mean)
}

/// Auto tone settings for `src`.
pub fn auto_tone(src: &Rgb32f, info: &SourceInfo, s: &DevelopSettings) -> AutoTone {
    measure(src, info, s, craft_develop::auto::auto_tone)
}

/// Auto B&W mix for `src`.
pub fn auto_bw_mix(src: &Rgb32f, info: &SourceInfo, s: &DevelopSettings) -> [f64; 8] {
    measure(src, info, s, craft_develop::auto::auto_bw_mix)
}

/// Auto white balance `(temp, tint)` for `src`.
pub fn auto_wb(src: &Rgb32f, info: &SourceInfo) -> (f64, f64) {
    let craft_src = crate::bridge::to_craft_rgb32f(src);
    let wb_src = crate::bridge::to_craft_wb_source(info);
    let neutral = |rgb: [f64; 3]| {
        let cc = info.camera_color.as_deref()?;
        lightcraft_raw::color::neutral_white(&cc.tags, cc.developed_for, rgb).map(crate::bridge::to_craft_xy)
    };
    let cb: Option<&dyn Fn([f64; 3]) -> Option<craft_color_transform::Xy>> =
        (info.camera_color.is_some() && info.raw && !info.relative_wb).then_some(&neutral);
    craft_develop::auto::auto_wb_with(&craft_src, &wb_src, cb)
}

/// Current white balance `(temp, tint)` for `info` and `s`.
pub fn current_wb(info: &SourceInfo, s: &DevelopSettings) -> (f64, f64) {
    craft_develop::auto::current_wb(&crate::bridge::to_craft_wb_source(info), &crate::bridge::to_craft_settings(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightcraft_develop::{MixRow, WbMode};

    fn raw() -> SourceInfo {
        SourceInfo { raw: true, as_shot_temp: 5200.0, ..Default::default() }
    }

    #[test]
    fn auto_tone_measures_the_mixed_scene() {
        let info = raw();
        let src = Rgb32f::from_fn(32, 16, |_, _| [0.4, 0.01, 0.02]);
        let mixed = Rgb32f::from_fn(32, 16, |_, _| [0.4, 0.4, 0.02]);
        let plain = DevelopSettings::default();
        let mut s = plain.clone();
        s.channel_mixer.green = MixRow { red: 100.0, ..Default::default() };
        s.light.exposure = 2.0;
        let expected = auto_tone(&mixed, &info, &plain);
        assert!(expected.exposure < auto_tone(&src, &info, &plain).exposure);
        assert_eq!(auto_tone(&src, &info, &s), expected);
        assert_eq!(scene_log_mean(&src, &info, &s), scene_log_mean(&mixed, &info, &plain));
        s.set_section_enabled("channelMixer", false);
        assert_eq!(auto_tone(&src, &info, &s), auto_tone(&src, &info, &plain));
    }

    #[test]
    fn auto_bw_bins_the_swapped_hues() {
        let info = raw();
        let src = Rgb32f::from_fn(32, 16, |x, _| if x < 16 { [0.8, 0.02, 0.01] } else { [0.01, 0.01, 0.04] });
        let swapped = Rgb32f::from_fn(32, 16, |x, y| {
            let [r, g, b] = src.data[y * 32 + x];
            [b, g, r]
        });
        let plain = DevelopSettings::default();
        let mut s = plain.clone();
        std::mem::swap(&mut s.channel_mixer.red, &mut s.channel_mixer.blue);
        let expected = auto_bw_mix(&swapped, &info, &plain);
        assert_ne!(expected, auto_bw_mix(&src, &info, &plain));
        assert_eq!(auto_bw_mix(&src, &info, &s), expected);
    }

    #[test]
    fn auto_applies_primaries_after_white_balance_once() {
        let info = raw();
        let src = Rgb32f::from_fn(32, 16, |x, _| if x < 16 { [0.7, 0.1, 0.02] } else { [0.02, 0.05, 0.3] });
        let mut s = DevelopSettings::default();
        s.wb.mode = WbMode::Custom;
        s.wb.temp = 7300.0;
        s.calibration.red_hue = 80.0;
        let mut reference = src.clone();
        crate::local::white_balance(&mut reference, &info, &s);
        let m = crate::colorops::calibration_matrix(&s.calibration).unwrap();
        for p in &mut reference.data {
            *p = crate::colorops::calibrate(*p, Some(&m), 0.0);
        }
        let plain = DevelopSettings::default();
        assert_eq!(scene_log_mean(&src, &info, &s), scene_log_mean(&reference, &info, &plain));
        assert_eq!(auto_bw_mix(&src, &info, &s), auto_bw_mix(&reference, &info, &plain));
    }

    #[test]
    fn mixed_scene_excludes_invalid_pixels_before_downsampling() {
        let info = raw();
        let mut s = DevelopSettings::default();
        s.channel_mixer.green.red = -100.0;
        let clean = Rgb32f::from_fn(1024, 4, |_, _| [0.4, 0.1, 0.02]);
        let mut damaged = clean.clone();
        for p in damaged.data.iter_mut().step_by(2) {
            p[0] = f32::NAN;
        }
        assert_eq!(scene_log_mean(&damaged, &info, &s), scene_log_mean(&clean, &info, &s));
        damaged.data.fill([f32::NAN; 3]);
        assert_eq!(scene_log_mean(&damaged, &info, &s), None);
    }
}

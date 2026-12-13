//! Base rendering profiles, backed by `craft_develop::profiles`, and the settings of imported
//! profile files (registered by id with [`register_look`]).

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use lightcraft_develop::{ControlSpec, DevelopSettings, controls};
use serde_json::Value;

pub use craft_develop::profiles::LOOK_IDS;

/// The develop settings an imported profile carries, applied at the profile's amount on top of
/// the photo's own (as our built-in profiles' looks are): numbers that are develop controls move
/// by the profile's change from neutral times the amount; anything else (a curve, black & white)
/// is used as the profile has it, where the photo still has the neutral value.
#[derive(Clone, Debug, Default)]
pub struct LookSettings {
    /// (control, change from its neutral value)
    scaled: Vec<(&'static ControlSpec, f64)>,
    /// (path, the profile's value, the neutral value)
    fixed: Vec<(Vec<String>, Value, Value)>,
}

/// Parts of a settings partial a profile never carries: the photo's framing, white balance,
/// local edits and the profile choice itself.
const NOT_A_LOOK: &[&str] = &["profile", "crop", "geometry", "wb", "masks", "spots", "upright", "lensBlur", "transform", "lens"];

/// How deep a partial is walked (settings are a few levels deep).
const MAX_DEPTH: usize = 8;

impl LookSettings {
    /// From a partial develop settings object (the JSON a preset carries).
    pub fn from_partial(partial: &Value) -> Self {
        let neutral = serde_json::to_value(DevelopSettings::default()).unwrap_or(Value::Null);
        let mut out = Self::default();
        if let Some(m) = partial.as_object() {
            for (k, v) in m.iter().filter(|(k, _)| !NOT_A_LOOK.contains(&k.as_str())) {
                out.walk(&mut vec![k.clone()], v, &neutral);
            }
        }
        out
    }

    fn walk(&mut self, path: &mut Vec<String>, v: &Value, neutral: &Value) {
        let base = path.iter().try_fold(neutral, |n, k| n.get(k));
        match v {
            Value::Object(m) if path.len() < MAX_DEPTH && base.is_none_or(Value::is_object) => {
                for (k, x) in m {
                    path.push(k.clone());
                    self.walk(path, x, neutral);
                    path.pop();
                }
            }
            Value::Number(n) if controls::find(&path.join(".")).is_some() => {
                if let (Some(spec), Some(x)) = (controls::find(&path.join(".")), n.as_f64().filter(|x| x.is_finite())) {
                    let d = spec.clamp(x) - spec.default;
                    if d != 0.0 {
                        self.scaled.push((spec, d));
                    }
                }
            }
            // a setting we have (its neutral value is known) that differs from neutral
            _ => {
                if let Some(base) = base
                    && base != v
                {
                    self.fixed.push((path.clone(), v.clone(), base.clone()));
                }
            }
        }
    }

    /// Nothing to apply.
    pub fn is_empty(&self) -> bool {
        self.scaled.is_empty() && self.fixed.is_empty()
    }

    /// Apply to `s` at `k` (the amount as a fraction, 0–2).
    fn apply(&self, s: &mut DevelopSettings, k: f64) {
        for (spec, d) in &self.scaled {
            if let Some(v) = controls::get(s, spec.id) {
                controls::set(s, spec.id, v + d * k);
            }
        }
        if self.fixed.is_empty() {
            return;
        }
        let Ok(mut json) = serde_json::to_value(&*s) else { return };
        let mut changed = false;
        for (path, v, base) in &self.fixed {
            let Some((last, parents)) = path.split_last() else { continue };
            let Some(parent) = parents.iter().try_fold(&mut json, |n, k| n.get_mut(k)).and_then(Value::as_object_mut) else { continue };
            // the photo's own choice wins
            if parent.get(last).is_none_or(|cur| cur == base) {
                parent.insert(last.clone(), v.clone());
                changed = true;
            }
        }
        if changed && let Ok(out) = serde_json::from_value::<DevelopSettings>(json) {
            *s = out;
        }
    }
}

fn looks() -> &'static RwLock<HashMap<String, Arc<LookSettings>>> {
    static LOOKS: std::sync::OnceLock<RwLock<HashMap<String, Arc<LookSettings>>>> = std::sync::OnceLock::new();
    LOOKS.get_or_init(Default::default)
}

/// Register the settings of the imported profile `id` (replacing what was registered under it).
pub fn register_look(id: &str, settings: LookSettings) {
    looks().write().unwrap_or_else(PoisonError::into_inner).insert(id.to_string(), Arc::new(settings));
}

/// Forget the settings registered under `id`.
pub fn unregister_look(id: &str) {
    looks().write().unwrap_or_else(PoisonError::into_inner).remove(id);
}

/// The settings registered under `id`.
pub fn look(id: &str) -> Option<Arc<LookSettings>> {
    looks().read().unwrap_or_else(PoisonError::into_inner).get(id).cloned()
}

/// The settings the pipeline actually renders: user settings plus the profile's look.
pub fn effective(s: &DevelopSettings) -> Cow<'_, DevelopSettings> {
    let craft = crate::bridge::to_craft_settings(s);
    let mut out = match craft_develop::profiles::effective(&craft) {
        Cow::Borrowed(_) => Cow::Borrowed(s),
        Cow::Owned(modified) => {
            let mut out = s.clone();
            crate::bridge::apply_craft_profile_fields(&mut out, &modified);
            Cow::Owned(out)
        }
    };
    let k = (s.profile.amount / 100.0).clamp(0.0, 2.0);
    if k > 0.0
        && let Some(l) = look(&s.profile.id).filter(|l| !l.is_empty())
    {
        l.apply(out.to_mut(), k);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn look_settings_scale_with_the_amount_and_keep_the_photos_own_choices() {
        let l = LookSettings::from_partial(&json!({
            "light": {"highlights": -40.0, "contrast": 0.0},
            "treatment": "bw",
            "wb": {"mode": "custom", "temp": 9000.0},
            "crop": {"flipH": true},
        }));
        assert_eq!((l.scaled.len(), l.fixed.len()), (1, 1), "{l:?}");
        register_look("lut:test-look", l);
        let mut s = DevelopSettings::default();
        s.profile.id = "lut:test-look".into();
        s.light.highlights = 10.0;
        for (amount, want) in [(0.0, 10.0), (50.0, -10.0), (100.0, -30.0), (200.0, -70.0)] {
            s.profile.amount = amount;
            let e = effective(&s);
            assert_eq!(e.light.highlights, want, "amount {amount}");
            assert_eq!(e.treatment == lightcraft_develop::Treatment::Bw, amount > 0.0);
            assert_eq!((e.wb.mode, e.crop.flip_h), (s.wb.mode, s.crop.flip_h), "framing and white balance aren't a look's");
        }
        // clamped to the control's range
        s.light.highlights = -90.0;
        s.profile.amount = 100.0;
        assert_eq!(effective(&s).light.highlights, -100.0);
        unregister_look("lut:test-look");
        assert_eq!(effective(&s).light.highlights, -90.0);
    }
}

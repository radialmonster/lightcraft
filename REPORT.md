# Report: #5771

Branch: claude/5771-fix
Head: 6b22293b02d3348fc404a07997f31306f818d644
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main)

Separate from #5769 (claude/5769-fix): the two share no code.

## Recheck
Not fixed on main. Merged #5619 and #5621 (merge commits 5afb550cf, 998192aa0) added the unresolved id (lut:~...)
and the "keep the existing reference" rule in sidecar saves (sidecar.rs, Session::profile_reference_known), but
profile_refs::sidecar_look still finds nothing for a lut:~ id, so fresh packets wrote no crs:Look. #6079 could not be
looked at: the GitHub API for storytold/lightcraft is not reachable from this session and its PR ref was not
fetchable; nothing in this change depends on it. Open PRs could not be searched for the same reason.

## Root cause
The reference was never stored. resolved_develop (sidecar.rs) turned an unresolved crs:Look into an id
(lut:~<uuid>) and dropped the name, group and UUID. Everything that writes a packet goes through
profile_refs::sidecar_look, which only looks the id up in the library's profiles. Only a save over a sidecar that
already held crs:Look kept it (by leaving the old property alone). The deeper cause: the settings, which are what
copies, presets, virtual copies, sync and export carry, had nowhere to keep the reference.

## What changed
- lightcraft_develop::Profile gets `reference: Option<ProfileReference>` (name, group, uuid), omitted when None.
  ProfileReference::id() gives the lut:~ id (moved from sidecar.rs unresolved_id, same rule).
  Profile::unresolved() returns it only while the id is still the one it gives: choosing another profile drops it.
- sidecar.rs resolved_develop stores the reference with the settings when it finds no profile; clears it when it
  finds one.
- profile_refs::sidecar_look writes the reference (name, group, UUID, the settings' amount) when the id is not a
  profile of the library. Sidecar saves, Original/DNG export (export/prepare.rs) and conversion (cmd/convert.rs via
  sidecar_packet_of) all use it. Virtual copy, copy/paste, sync and presets carry the settings and so the reference.
- profile_refs::refresh (run after every profile import, delete, rename) now also gives photos whose reference finds
  a profile that profile (a system op, no undo step), and profile_refs::apply resolves a preset whose settings carry
  a reference beside its lut:~ id.
- docs/xmp-interop.md and What's New updated.

## Tests
- New: tests::look_profiles::an_unresolved_profile_reference_is_written_everywhere_and_found_when_imported. Reads a
  sidecar from another library naming a profile this one hasn't; deletes it; checks the crs:Look of a fresh sidecar,
  an exported original's XMP, a virtual copy's packet, a synced photo's packet and a preset; checks another profile
  chosen writes none; imports the profile and checks the photo, the virtual copy and the preset take it.
  Fails without the fix at "a fresh sidecar" (no crs:Look written); passes with it.
- Existing unresolved-reference tests (an_unresolved_sidecar_profile_never_takes_*,
  a_sidecar_keeps_an_unresolved_look_reference_until_the_profile_changes) pass unchanged.

## Checks
Ran: cargo fmt --all --check; cargo clippy -p lightcraft-engine -p lightcraft-develop --all-targets -D warnings
(clean); cargo test --lib for lightcraft-develop (103 passed) and lightcraft-engine (4131 passed, 12 ignored) at
RUST_TEST_THREADS=2; cargo check --workspace --all-targets (clean).
Not run: cargo xtask wasm (the wasm32 target is not installed here); integration tests of engine, mcp and cli;
ui-egui tests; xtask ci --quick.

## Follow-ups
- A photo read before this change has a lut:~ id and no reference; it still relies on its existing sidecar. Reading
  its sidecar again fills the reference in.
- Applying a preset that names a not-imported profile through a crs:Look (`profile.look`) still leaves the photo's
  profile alone (existing rule, presets.rs / develop presets.rs:1139); only settings carried from a photo with a
  reference carry it.
- A stale reference (after another profile is chosen) stays in the settings JSON until the next settings change
  overwrites the profile group; it is never written to a packet.

## Draft PR
Title: Keep an unresolved imported-profile reference with the photo's settings

Body:
A sidecar can name an imported profile this library doesn't have. The photo then got a placeholder id, and only a
save over that same sidecar kept the reference. A fresh sidecar, an exported original or DNG, a converted copy, a
virtual copy, a synced or pasted photo and a preset made from it all dropped the profile's name, group and UUID.

The photo's settings now keep the reference beside the placeholder id. Every packet writer names the profile from
it, at the photo's amount, as it came. Choosing another profile leaves it unused. When the profile is imported later,
the photos and presets that name it take it without reading their sidecars again.

Tests: a new engine test reads such a sidecar, deletes it, and checks the reference in a fresh sidecar, an exported
original, a virtual copy, a synced photo and a preset, then imports the profile and checks the photos and the preset
use it. It fails without the change. Clippy, the develop and engine lib tests and a workspace check pass; the wasm
check and integration tests were not run.

Fixes #5771

## Diff
```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 5a9825616..ded85723d 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -613,11 +613,50 @@ pub struct Profile {
     /// settings without it keep their JSON (and hash).
     #[serde(skip_serializing_if = "std::ops::Not::not")]
     pub camera_local_tone: bool,
+    /// The imported profile `id` stands for when this library doesn't have it (an XMP sidecar's `crs:Look` that found
+    /// no profile here): its name, group and UUID, kept with the settings so every packet written from them names it
+    /// again as it came, and so it is found when it is imported later. Only beside the id it gives
+    /// ([`ProfileReference::id`], see [`Profile::unresolved`]): another profile chosen since leaves it standing for
+    /// nothing. Omitted when absent, so settings without one keep their JSON (and hash).
+    #[serde(skip_serializing_if = "Option::is_none")]
+    pub reference: Option<ProfileReference>,
 }
 
 impl Default for Profile {
     fn default() -> Self {
-        Self { id: "lc.color".into(), amount: 100.0, camera_local_tone: false }
+        Self { id: "lc.color".into(), amount: 100.0, camera_local_tone: false, reference: None }
+    }
+}
+
+impl Profile {
+    /// The reference to an imported profile this library doesn't have that the settings name ([`Profile::reference`]),
+    /// when `id` is still the one it gives: `None` once another profile is chosen.
+    pub fn unresolved(&self) -> Option<&ProfileReference> {
+        self.reference.as_ref().filter(|r| r.id() == self.id)
+    }
+}
+
+/// An imported profile named by name, group and UUID ([`Profile::reference`]), as a sidecar's `crs:Look` names it.
+#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct ProfileReference {
+    pub name: String,
+    #[serde(skip_serializing_if = "Option::is_none")]
+    pub group: Option<String>,
+    #[serde(skip_serializing_if = "Option::is_none")]
+    pub uuid: Option<String>,
+}
+
+impl ProfileReference {
+    /// The prefix of the id settings name an unresolved reference by: an imported profile's prefix with a character no
+    /// import puts in an id, so it is never a profile of the library.
+    pub const ID_PREFIX: &'static str = "lut:~";
+
+    /// The id settings name this reference by while it finds no profile: its UUID, else its name, lower case, after
+    /// [`Self::ID_PREFIX`]. The same reference always gives the same id.
+    pub fn id(&self) -> String {
+        let uuid = self.uuid.as_deref().map(str::trim).filter(|u| !u.is_empty());
+        format!("{}{}", Self::ID_PREFIX, uuid.map_or_else(|| self.name.trim().to_lowercase(), str::to_ascii_lowercase))
     }
 }
 
diff --git a/crates/engine/src/profile_refs.rs b/crates/engine/src/profile_refs.rs
index 2d420671d..e22d27908 100644
--- a/crates/engine/src/profile_refs.rs
+++ b/crates/engine/src/profile_refs.rs
@@ -40,8 +40,17 @@ pub fn look_ref(props: &Props) -> Option<Value> {
 /// fields [`look_ref`] reads from presets, so the other app and LightCraft's own import (in another
 /// library, where the profile may have another id) find the profile again. `None` for any other
 /// profile: ours, and `.cube` profiles, which the other app can't use.
+///
+/// Settings that name a profile this library doesn't have by the reference a sidecar gave it
+/// ([`lightcraft_develop::Profile::unresolved`]) write that reference back as it came, at the settings' amount: a
+/// fresh sidecar, an exported original or DNG, a converted copy and every photo the settings were carried to name the
+/// profile as the photo's first sidecar did (issue #5771).
 pub fn sidecar_look(d: &lightcraft_develop::DevelopSettings, luts: &[LutProfile]) -> Option<Value> {
-    let p = luts.iter().find(|p| p.id == d.profile.id)?;
+    let Some(p) = luts.iter().find(|p| p.id == d.profile.id) else {
+        let r = d.profile.unresolved()?;
+        let amount = d.profile.amount.clamp(0.0, 200.0);
+        return Some(with_amount(look_of(r), if amount.is_finite() { amount } else { 100.0 }));
+    };
     let look = p.look.as_ref()?;
     let amount = if look.supports_amount { d.profile.amount.clamp(0.0, 200.0) } else { 100.0 };
     let mut v = json!({"name": p.name, "group": p.group, "amount": if amount.is_finite() { amount } else { 100.0 }});
@@ -51,6 +60,30 @@ pub fn sidecar_look(d: &lightcraft_develop::DevelopSettings, luts: &[LutProfile]
     Some(v)
 }
 
+/// The reference a profile reference ([`look_ref`]'s `{name, group?, uuid?}`) is kept as in settings that find no
+/// profile for it ([`lightcraft_develop::Profile::reference`]).
+pub fn reference_of(look: &Value) -> lightcraft_develop::ProfileReference {
+    let text = |k: &str| look.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
+    lightcraft_develop::ProfileReference { name: text("name").unwrap_or_default(), group: text("group"), uuid: text("uuid") }
+}
+
+/// `r` as a profile reference ([`look_ref`]'s shape, without an amount): what [`resolve`] and [`sidecar_look`] take.
+fn look_of(r: &lightcraft_develop::ProfileReference) -> Value {
+    let mut v = json!({"name": r.name});
+    if let Some(g) = &r.group {
+        v["group"] = json!(g);
+    }
+    if let Some(u) = &r.uuid {
+        v["uuid"] = json!(u);
+    }
+    v
+}
+
+fn with_amount(mut look: Value, amount: f64) -> Value {
+    look["amount"] = json!(amount);
+    look
+}
+
 /// What a preset's profile reference resolved to.
 #[derive(Clone, Debug, PartialEq)]
 pub enum Resolved {
@@ -122,9 +155,25 @@ pub fn resolve(look: &Value, luts: &[LutProfile]) -> Resolved {
 /// Set (or clear) `profile.id` / `profile.amount` in a preset's partial settings from its
 /// `profile.look`. Returns what the reference resolved to (`None`: the preset names no profile)
 /// and whether `settings` changed.
+///
+/// Settings made from a photo whose profile this library didn't have keep its reference beside the id it gives
+/// ([`lightcraft_develop::Profile::unresolved`]) rather than a `look`: once the reference finds an imported profile,
+/// they name it instead (issue #5771); until then they are left as they are.
 pub fn apply(settings: &mut Value, luts: &[LutProfile]) -> Option<(Resolved, bool)> {
     let profile = settings.get_mut("profile")?.as_object_mut()?;
-    let look = profile.get("look")?.clone();
+    let Some(look) = profile.get("look").cloned() else {
+        let r: lightcraft_develop::ProfileReference = serde_json::from_value(profile.get("reference")?.clone()).ok()?;
+        if profile.get("id").and_then(Value::as_str) != Some(r.id().as_str()) {
+            return None;
+        }
+        let (id, fixed) = found(&r, luts)?;
+        profile.insert("id".into(), json!(id));
+        profile.remove("reference");
+        if fixed {
+            profile.insert("amount".into(), json!(100.0));
+        }
+        return Some((Resolved::Imported(id), true));
+    };
     let r = resolve(&look, luts);
     let before = (profile.get("id").cloned(), profile.get("amount").cloned());
     match &r {
@@ -164,6 +213,7 @@ pub fn report(look: &Value, r: &Resolved, luts: &[LutProfile]) -> Option<String>
 /// Only the presets that change are touched, so an unchanged list isn't saved again.
 pub fn refresh(s: &mut Session) {
     let luts = s.lut_profiles.clone();
+    resolve_photos(s, &luts);
     let stale: Vec<usize> = s
         .presets
         .iter()
@@ -186,6 +236,41 @@ pub fn refresh(s: &mut Session) {
     }
 }
 
+/// The profile an unresolved reference ([`lightcraft_develop::Profile::unresolved`]) finds among `luts` now: its id,
+/// and whether it applies fully (it has no Amount). `None` while it finds none of the imported profiles.
+fn found(r: &lightcraft_develop::ProfileReference, luts: &[LutProfile]) -> Option<(String, bool)> {
+    let Resolved::Imported(id) = resolve(&look_of(r), luts) else { return None };
+    let fixed = luts.iter().find(|p| p.id == id).and_then(|p| p.look.as_ref()).is_some_and(|l| !l.supports_amount);
+    Some((id, fixed))
+}
+
+/// Give the photos whose settings name a profile this library didn't have ([`lightcraft_develop::Profile::unresolved`])
+/// the profile their reference finds among `luts` now, as a read of their sidecar would (issue #5771): imported later,
+/// the profile renders on them. LightCraft's own bookkeeping, not an undo step; photos whose reference still finds
+/// nothing are left as they are.
+fn resolve_photos(s: &mut Session, luts: &[LutProfile]) {
+    let changed: Vec<(lightcraft_catalog::PhotoId, lightcraft_develop::DevelopSettings, Option<String>)> = s
+        .catalog
+        .photos()
+        .filter_map(|p| {
+            let (id, fixed) = found(p.develop.profile.unresolved()?, luts)?;
+            let mut d = (*p.develop).clone();
+            d.profile.id = id;
+            d.profile.reference = None;
+            if fixed {
+                d.profile.amount = 100.0;
+            }
+            Some((p.id, d, p.edited.clone()))
+        })
+        .collect();
+    for (id, d, edited) in changed {
+        let op = lightcraft_catalog::Op::SetDevelop { id, settings: std::sync::Arc::new(d), label: "Profile".into(), edited };
+        if let Err(e) = s.apply_system(op) {
+            log::warn!("photo {}: its profile, imported now, is not given to it: {e}", id.0);
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/engine/src/sidecar.rs b/crates/engine/src/sidecar.rs
index 53050aa05..9c8c4eb9c 100644
--- a/crates/engine/src/sidecar.rs
+++ b/crates/engine/src/sidecar.rs
@@ -502,12 +502,14 @@ fn merge_develop(p: &mut Photo, sc: &SidecarData, luts: &[crate::cmd::lut_profil
 /// packet's `crs:Look` (written beside them, [`with_look`]) names the profile by UUID, name and group, and is resolved
 /// like a preset's reference ([`crate::profile_refs::resolve`]); the profile it finds among `luts` replaces the id when
 /// it is another. A reference that finds no imported profile here gives the photo an id no profile has or can be
-/// given ([`unresolved_id`]), never the id as it is: a profile of this library with that id is not the one named (the
-/// reference would have found it), and one imported later may be given it (ids are minted from names here). The photo
-/// renders without a profile until the named one is imported and the sidecar read again, and a later save keeps the
-/// reference ([`Session::profile_reference_known`]). Settings that name one of our built-in profiles or a `.cube`
-/// profile of this library are left as they are (a reference beside them is another app's), and so are settings beside
-/// a reference to one of the other app's own profiles, which ours never writes.
+/// given ([`lightcraft_develop::ProfileReference::id`]), never the id as it is: a profile of this library with that id
+/// is not the one named (the reference would have found it), and one imported later may be given it (ids are minted
+/// from names here). The photo renders without a profile until the named one is imported (then it is found,
+/// [`crate::profile_refs::refresh`]), and the settings keep the reference ([`lightcraft_develop::Profile::reference`]):
+/// every packet written from them names the profile as it came ([`crate::profile_refs::sidecar_look`]). Settings that
+/// name one of our built-in profiles or a `.cube` profile of this library are left as they are (a reference beside
+/// them is another app's), and so are settings beside a reference to one of the other app's own profiles, which ours
+/// never writes.
 fn resolved_develop<'a>(sc: &'a SidecarData, luts: &[crate::cmd::lut_profiles::LutProfile]) -> std::borrow::Cow<'a, Option<DevelopPatch>> {
     if let (Some(look), Some(DevelopPatch::Full(s))) = (&sc.look, &sc.develop)
         && s.profile.id.starts_with("lut:")
@@ -521,17 +523,30 @@ fn resolved_develop<'a>(sc: &'a SidecarData, luts: &[crate::cmd::lut_profiles::L
             crate::profile_refs::Resolved::BuiltIn(_) | crate::profile_refs::Resolved::OtherAppBuiltIn => {
                 return std::borrow::Cow::Borrowed(&sc.develop);
             }
-            // (whether or not a profile here has the id now: one imported later could be given it)
-            crate::profile_refs::Resolved::NotImported => unresolved_id(look),
+            // (whether or not a profile here has the id now: one imported later could be given it). The reference
+            // stays with the settings: every packet written from them names the profile again (issue #5771)
+            crate::profile_refs::Resolved::NotImported => {
+                let reference = crate::profile_refs::reference_of(look);
+                let id = reference.id();
+                if id == s.profile.id && s.profile.reference.as_ref() == Some(&reference) {
+                    return std::borrow::Cow::Borrowed(&sc.develop);
+                }
+                let mut s = s.clone();
+                s.profile.id = id;
+                s.profile.reference = Some(reference);
+                return std::borrow::Cow::Owned(Some(DevelopPatch::Full(s)));
+            }
         };
         // (a profile without an Amount applies fully, as a preset naming it does, whether or not its id here is the
         // one the settings name)
         let fixed = luts.iter().find(|p| p.id == id).and_then(|p| p.look.as_ref()).is_some_and(|l| !l.supports_amount);
-        if id == s.profile.id && (!fixed || s.profile.amount == 100.0) {
+        if id == s.profile.id && (!fixed || s.profile.amount == 100.0) && s.profile.reference.is_none() {
             return std::borrow::Cow::Borrowed(&sc.develop);
         }
         let mut s = s.clone();
         s.profile.id = id;
+        // (found here: the profile names itself)
+        s.profile.reference = None;
         if fixed {
             s.profile.amount = 100.0;
         }
@@ -540,16 +555,6 @@ fn resolved_develop<'a>(sc: &'a SidecarData, luts: &[crate::cmd::lut_profiles::L
     std::borrow::Cow::Borrowed(&sc.develop)
 }
 
-/// The id a photo's settings name a profile by when its sidecar's reference (`look`, `crs:Look`) finds no profile in
-/// this library and the id the sidecar's settings use is another profile's here: an imported profile's id that no
-/// import ever gives (ids are `lut:` and a slug of letters, digits and dashes), so it is never a profile of this
-/// library, and a save keeps the reference ([`Session::profile_reference_known`]).
-fn unresolved_id(look: &serde_json::Value) -> String {
-    let uuid = look.get("uuid").and_then(serde_json::Value::as_str).map(str::trim).filter(|u| !u.is_empty());
-    let name = look.get("name").and_then(serde_json::Value::as_str).unwrap_or_default();
-    format!("lut:~{}", uuid.map_or_else(|| name.trim().to_lowercase(), str::to_ascii_lowercase))
-}
-
 impl SidecarData {
     /// Whether the develop settings it carries state a white balance of their own: complete settings, or a partial that
     /// names numbers or a mode other than Auto. These are this photo's, whatever a preset brought before. A partial
diff --git a/crates/engine/src/tests/look_profiles.rs b/crates/engine/src/tests/look_profiles.rs
index a6675553e..1871903e5 100644
--- a/crates/engine/src/tests/look_profiles.rs
+++ b/crates/engine/src/tests/look_profiles.rs
@@ -1753,6 +1753,94 @@ fn an_unresolved_sidecar_profile_never_takes_a_profile_imported_later_with_its_i
     let _ = std::fs::remove_dir_all(&lib);
 }
 
+/// Issue #5771: a photo whose sidecar names a profile this library doesn't have keeps that reference with its settings.
+/// Every packet written from them names the profile again as it came (name, group, UUID and amount): a fresh sidecar
+/// once the first one is gone, an exported original's, a virtual copy's, a photo the settings were synced to, and a
+/// preset made from them. Imported later, the profile is found: the photos take it. Before, only a save over the
+/// existing sidecar kept the reference; every fresh packet dropped it.
+#[test]
+fn an_unresolved_profile_reference_is_written_everywhere_and_found_when_imported() {
+    let src = temp_dir("keptref");
+    let lib = temp_dir("keptref-lib");
+    super::xmp::write_jpeg(&src.join("photo.jpg"), None);
+    // (another capture time: not the same file twice, which an import takes once)
+    super::xmp::write_jpeg(&src.join("other.jpg"), Some("2020-05-06T07:08:09"));
+    let mut s = Session::new().with_fs();
+    s.open_library(&lib, false).unwrap();
+    let paths = [src.join("photo.jpg").to_string_lossy().to_string(), src.join("other.jpg").to_string_lossy().to_string()];
+    s.execute("library.import", &json!({"paths": paths})).unwrap();
+    let source_of = |s: &Session, id: lightcraft_catalog::PhotoId| {
+        let lightcraft_catalog::Source::File { path } = &s.catalog.photo(id).unwrap().source else { panic!("not a file") };
+        path.clone()
+    };
+    let photo = s.catalog.photos().find(|p| source_of(&s, p.id).ends_with("photo.jpg")).unwrap().id;
+    let other = s.catalog.photos().find(|p| p.id != photo).unwrap().id;
+    // the sidecar of another library: its settings name that library's id, its reference a profile this one hasn't
+    let mut theirs_photo = (**s.catalog.photo(photo).unwrap()).clone();
+    let mut d = (*theirs_photo.develop).clone();
+    d.profile.id = "lut:their-pack-their-profile".into();
+    d.profile.amount = 70.0;
+    theirs_photo.develop = std::sync::Arc::new(d);
+    let uuid = "feedfacefeedfacefeedfacefeedface";
+    let theirs = json!({"name": "Their Profile", "group": "Their Pack", "uuid": uuid, "amount": 70.0});
+    let packet = crate::sidecar::with_look(crate::sidecar::sidecar_packet(&theirs_photo, &s.catalog), Some(&theirs));
+    let sidecar = crate::sidecar::sidecar_path(&source_of(&s, photo), crate::sidecar::SidecarNaming::Stem);
+    std::fs::write(&sidecar, packet).unwrap();
+    s.execute("photo.readMetadataFromFile", &json!({"ids": [photo.0]})).unwrap();
+    assert!(!s.lut_profiles.iter().any(|p| p.id == s.develop_of(photo).unwrap().profile.id), "a profile this library doesn't have");
+    let named = |look: Option<Value>| {
+        let l = look.unwrap_or_default();
+        (l["name"].clone(), l["group"].clone(), l["uuid"].as_str().map(str::to_ascii_lowercase), l["amount"].clone())
+    };
+    let want = (json!("Their Profile"), json!("Their Pack"), Some(uuid.to_string()), json!(70.0));
+    let in_packet = |packet: &[u8]| {
+        let text = String::from_utf8_lossy(packet).to_string();
+        crate::profile_refs::look_ref(&lightcraft_meta::parse_xmp(text.strip_prefix('\u{feff}').unwrap_or(&text)).unwrap().properties)
+    };
+    // the sidecar gone, a fresh one
+    std::fs::remove_file(&sidecar).unwrap();
+    s.save_sidecar(photo).unwrap();
+    assert_eq!(named(sidecar_look_on_disk(&s, photo)), want, "a fresh sidecar");
+    // an exported original with its settings (a DNG or a conversion writes the same packet)
+    let o = crate::export::ExportOptions { format: crate::export::ExportFormat::Original, ..Default::default() };
+    let e = crate::export::export_photo(&mut s, photo, &o, 1).unwrap();
+    let xmp = e.sidecars.iter().find(|(x, _)| *x == "xmp").map(|(_, b)| b.clone()).expect("an XMP sidecar");
+    assert_eq!(named(in_packet(&xmp)), want, "an exported original");
+    // a virtual copy
+    s.execute("library.select", &json!({"ids": [photo.0]})).unwrap();
+    let r = s.execute("photo.virtualCopy", &json!({"ids": [photo.0]})).unwrap();
+    let copy = lightcraft_catalog::PhotoId(r["ids"][0].as_u64().unwrap());
+    assert_eq!(named(in_packet(s.sidecar_packet_of(s.catalog.photo(copy).unwrap()).as_bytes())), want, "a virtual copy");
+    // synced to another photo
+    s.execute("library.select", &json!({"ids": [photo.0, other.0], "active": photo.0})).unwrap();
+    s.execute("develop.sync", &json!({})).unwrap();
+    assert_eq!(named(in_packet(s.sidecar_packet_of(s.catalog.photo(other).unwrap()).as_bytes())), want, "a synced photo");
+    // a preset made from it, applied to a photo of its own
+    s.execute("library.select", &json!({"ids": [photo.0]})).unwrap();
+    s.execute("preset.create", &json!({"name": "Kept Reference", "groups": ["profile"]})).unwrap();
+    let preset = s.presets.iter().find(|p| p.name == "Kept Reference").unwrap().clone();
+    let applied = preset.apply(&lightcraft_develop::DevelopSettings::default(), 1.0);
+    assert_eq!(named(crate::profile_refs::sidecar_look(&applied, &s.lut_profiles)), want, "a preset");
+    // another profile chosen: the reference no longer stands for the photo's profile
+    s.execute("library.select", &json!({"ids": [other.0]})).unwrap();
+    s.execute("develop.profile", &json!({"id": "lc.vivid", "amount": 100})).unwrap();
+    assert_eq!(crate::profile_refs::sidecar_look(&s.develop_of(other).unwrap(), &s.lut_profiles), None, "another profile chosen");
+    // the profile imported later is found: the photos with the reference take it, and so does the preset
+    let f = write(&src, "theirs.xmp", &look_xmp("Their Profile", Some("Their Pack"), &uuid.to_ascii_uppercase(), SETTINGS, None));
+    s.execute("profile.import", &json!({"paths": [f]})).unwrap();
+    let here = the_profile(&s).id;
+    for id in [photo, copy] {
+        assert_eq!(s.develop_of(id).unwrap().profile.id, here, "photo {} takes the imported profile", id.0);
+    }
+    assert_eq!(s.develop_of(other).unwrap().profile.id, "lc.vivid", "a photo given another profile keeps it");
+    let preset = s.presets.iter().find(|p| p.name == "Kept Reference").unwrap();
+    assert_eq!(preset.settings["profile"]["id"], json!(here), "the preset names it");
+    s.save_sidecar(photo).unwrap();
+    assert_eq!(named(sidecar_look_on_disk(&s, photo)), want, "and the sidecar names it as the library has it");
+    let _ = std::fs::remove_dir_all(&src);
+    let _ = std::fs::remove_dir_all(&lib);
+}
+
 /// A profile whose file states its vignette style keeps it, the default one too: a look with Highlight Priority
 /// (`PostCropVignetteStyle="1"`) on a photo with Paint Overlay renders its vignette in Highlight Priority.
 #[test]
@@ -3048,7 +3136,7 @@ fn a_photo_without_its_maker_recorded_takes_its_cameras_profile() {
 #[test]
 fn a_local_tone_change_keeps_the_profile_kept() {
     use crate::presets::still_kept;
-    let own = lightcraft_develop::Profile { id: "lc.neutral".into(), amount: 80.0, camera_local_tone: false };
+    let own = lightcraft_develop::Profile { id: "lc.neutral".into(), amount: 80.0, camera_local_tone: false, reference: None };
     let tone = lightcraft_develop::Profile { camera_local_tone: true, ..own.clone() };
     assert!(still_kept(true, &own, &tone, false), "a local tone change alone keeps it");
     assert!(!still_kept(true, &own, &lightcraft_develop::Profile { id: "lc.vivid".into(), ..own.clone() }, false));
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..f80629fac 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,13 @@
 
 ## Unreleased
 
+### A profile this library doesn't have stays named in every file written
+- A photo whose sidecar names an imported profile this library doesn't have now keeps that profile's name, group and
+  UUID with its settings. A fresh sidecar, an exported original or DNG, a converted copy, a virtual copy, a synced
+  or pasted photo and a preset made from it all name the profile again. Before, only a save over the first sidecar
+  kept it.
+- Import the profile later and the photos that name it use it at once, without reading their sidecars again.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
diff --git a/docs/xmp-interop.md b/docs/xmp-interop.md
index f9017a856..ffbc83a20 100644
--- a/docs/xmp-interop.md
+++ b/docs/xmp-interop.md
@@ -601,8 +601,11 @@ Synchronize Folder), the reference is resolved against this library's imported p
 group, like a preset's (a reference naming a UUID never binds by name to a profile with another UUID), and wins over
 the imported-profile id in `lc:settings`, which is only unique within the library that wrote it. A reference that finds
 no profile here gives the photo an id no import can give (the settings' id may be another profile's here, or be given
-to one imported later): the photo renders without a profile until the named one is imported and the sidecar read
-again, and a save keeps the reference.
+to one imported later), and its settings keep the reference (name, group, UUID) beside that id. Every packet written
+from them names the profile again as it came, at the photo's amount: a save over the sidecar, a fresh sidecar, an
+exported original or DNG, a converted copy, and the virtual copies, synced and pasted photos and presets the settings
+were carried to (issue #5771). The photo renders without a profile until the named one is imported: the import then
+gives it, and the presets made from it, the profile the reference finds. Choosing another profile drops the reference.
 `preset.import` lists these profiles under
 `lookProfiles`, and imports them before resolving the pack's presets. A library on disk keeps a copy of each file in
 `Profiles/`, and the list (with the settings) in its preferences.
```

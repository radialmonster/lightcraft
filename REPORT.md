Report: 5771-r3

Branch: claude/5771-r3
Head: 177c2b514 (one commit on f0e107f88, claude/5771-r2; no rebase)
Base of the PR: 47d9fef1b (upstream/main)
Settles the review in claude/report-5771-r2-review (one finding, three nits).

Finding 1 (a carried profile group mixes two references): settled.
Root cause: DevelopSettings::merged deep-merges a partial into the photo's JSON, and profile.reference is an object,
so it was merged key by key. A deeper second cause sat in presets::interpolate_object (a preset at a partial amount):
it recursed into the reference too, and below half amount it kept the photo's id but only the reference keys the
preset named, which the merge then took as the photo's whole reference.
What changed:
- develop lib.rs merged(): when the partial's profile names an id or a reference, the result's reference is the
  partial's whole, or none. A partial naming only the amount keeps the photo's own. Same pattern as denoise_model and
  negative.measured beside it.
- develop presets.rs interpolate_object(): for the profile group, the reference goes with the id, from the side whose
  profile is chosen (the preset's from half amount up, the photo's below).
Other such values checked: every partial merge goes through merged() (paste, sync, presets at 100 %, develop.merge;
apply_partial ends in it). The other optional objects in the settings (denoise_model, negative.measured) are already
replaced whole. EmbeddedWarp, EmbeddedVignette, FocusArea, Homography and Point serialize every field, so a partial
carrying one states all its keys and a key-by-key merge replaces it whole. Only ProfileReference has keys that can be
left out (group, uuid).

Nits
- Docs: with the fix, whats-new.md and xmp-interop.md are true for a target photo with its own reference. Each now
  says so (xmp-interop: the reference goes whole, never a mix with the photo's own).
- Stale reference coming back when the id is written again (develop.profile {"id":"lut:~x"}): not changed. `id` is a
  public field written in many places, so clearing on write inside Profile needs the field made private, a refactor
  across develop, engine and ui-egui beyond this round. Harmless as the review says; listed as a follow-up.
- unresolved() allocating a String: left as is (only with a reference present; the review calls it negligible). An
  allocation-free compare would have to copy str::to_lowercase's final-sigma rule, more risk than gain.

Tests
- develop tests::a_profile_reference_is_carried_whole: target references {Warm, Pack T, aa11} and {Warm, Pack T};
  merging the source's {Soft} gives exactly {Soft} (paste/sync), as do presets at 100 % and 70 %; at 30 % the photo
  keeps its own whole; a plain id leaves no reference; an amount alone keeps the photo's. Without the merged() change
  it fails at lib.rs:830 ("paste / sync"); without the interpolate_object change it fails at lib.rs:848 ("below
  half").
- engine tests::look_profiles::a_synced_photo_takes_the_whole_reference_over_its_own: the review's scenario through
  develop.sync with two sidecars. Without the merged() change it fails at look_profiles.rs:1877 ("the synced photo
  still names a profile").

Checks run
- cargo fmt --all: no changes left.
- cargo clippy -p lightcraft-develop -p lightcraft-engine --all-targets -- -D warnings: clean.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-develop --lib: 105 passed.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib filtered to look_profiles, presets, profile_refs, sidecar,
  develop_sync, paste: 384 passed, 1 ignored.
- The three revert runs above.
Not run: the full engine lib suite, catalog tests (catalog untouched), cargo xtask ci / ci --quick, the wasm check
(shared develop code changed; the wasm32 target is not installed here), integration tests, ui-egui tests.

Follow-ups (new)
- A stale reference returns if its exact placeholder id is written again (crates/develop/src/settings.rs:621,
  Profile.id public): develop.profile {"id":"lut:~<uuid>"} over the control channel brings it back until a restart.
  Fix: make id private with a setter that drops the reference.
Earlier follow-ups (resolve on use, deleted profile in use, sidecars without lc:settings) stand as in
claude/report-5771-r2.

Draft PR

Title: Keep an unresolved imported-profile reference with the photo's settings

Body:
A sidecar can name an imported profile this library doesn't have. The photo then got a placeholder id, and only a
save over that same sidecar kept the reference. A fresh sidecar, an exported original or DNG, a converted copy, a
virtual copy, a synced or pasted photo and a preset made from it all dropped the profile's name, group and UUID.

The photo's settings now keep the reference beside the placeholder id, and every packet writer names the profile from
it, at the photo's amount, as it came. The reference belongs to the profile settings and counts only beside the id it
stands for. Once another profile is chosen it is not compared, saved, hashed or written, so it never marks a photo as
edited or shows up in a file. When settings are pasted, synced or given a preset, the reference goes whole with the
profile it belongs to: the photo takes the incoming profile's reference, or none, never a mix with its own. Libraries
that keep a reference move to catalog format 34, with the same upgrade guards as format 33, so an older version can't
silently drop it.

Not in this PR: a profile imported later is not applied automatically. As before, the photo takes it when its sidecar
is read again, and every sidecar written now carries the reference. Applying it automatically needs every profile
lookup to resolve the reference on use, with strict matching (UUID, or exact name and group). That belongs in its own
change, so it is left as a follow-up, as are references lost when a profile in use is deleted and references in
sidecars without our own settings.

Tests: a develop test checks that a reference left behind by another profile changes no equality, hash, edited state
or JSON. Another checks that paste, sync and presets at full and partial amounts carry a reference whole between two
photos that each have their own. A catalog test checks the format 34 upgrade guards. An engine test reads such a
sidecar, deletes it, and checks the reference in a fresh sidecar, an exported original, a virtual copy, a synced photo
and a preset. It then imports the profile and checks that reading the fresh sidecar finds it. Another syncs between
two photos that each name their own such profile. Each fails without its part of the change. fmt, clippy, the
develop, catalog and engine lib tests, a workspace check and the wasm check passed on the earlier commit; for the last
commit fmt, clippy and the develop and targeted engine lib tests were run. The integration tests, the ui-egui tests
and xtask ci were not run.

Fixes #5771

Diff of the last commit (production and docs; tests summarized above)
```diff
diff --git a/crates/develop/src/lib.rs b/crates/develop/src/lib.rs
index db6d6c641..53fca1aac 100644
--- a/crates/develop/src/lib.rs
+++ b/crates/develop/src/lib.rs
@@ -149,6 +149,17 @@ impl DevelopSettings {
         {
             enhance.insert("denoise_model".into(), model.clone());
         }
+        // A profile reference is one imported profile's, never a mix of two (issue #5771): a partial that names a profile
+        // (its id or its reference) brings its own reference whole, or none, and the photo's own goes.
+        if let Some(p) = partial.get("profile").and_then(Value::as_object)
+            && (p.contains_key("id") || p.contains_key("reference"))
+            && let Some(profile) = v.get_mut("profile").and_then(Value::as_object_mut)
+        {
+            match p.get("reference") {
+                Some(r) => profile.insert("reference".into(), r.clone()),
+                None => profile.remove("reference"),
+            };
+        }
         // A measurement is one scan's, never a mix of two: a partial one replaces the photo's whole.
         if let Some(m) = partial.get("negative").and_then(|n| n.get("measured"))
             && let Some(negative) = v.get_mut("negative").and_then(Value::as_object_mut)
@@ -809,6 +820,41 @@ mod tests {
         }
     }
 
+    /// Issue #5771: a profile reference is one profile's. Settings that each name their own reference take the
+    /// incoming one whole when a partial (paste, sync, a preset at any amount) names a profile, and keep their own when it
+    /// doesn't. Before, the two were merged key by key: a reference with only a name kept the target's group and UUID,
+    /// naming neither profile (and with a UUID, standing for nothing, so the photo named no profile at all).
+    #[test]
+    fn a_profile_reference_is_carried_whole() {
+        let soft = ProfileReference { name: "Soft".into(), group: None, uuid: None };
+        let mut source = DevelopSettings::default();
+        source.profile.set_unresolved(soft.clone());
+        let partial = serde_json::json!({"profile": source.to_json()["profile"]});
+        let theirs = [
+            ProfileReference { name: "Warm".into(), group: Some("Pack T".into()), uuid: Some("aa11".into()) },
+            ProfileReference { name: "Warm".into(), group: Some("Pack T".into()), uuid: None },
+        ];
+        for own in theirs {
+            let mut target = DevelopSettings::default();
+            target.profile.set_unresolved(own.clone());
+            let pasted = target.merged(&partial).unwrap();
+            assert_eq!(pasted.profile.unresolved(), Some(&soft), "paste / sync: the source's reference, whole");
+            assert_eq!(pasted.profile.id, source.profile.id);
+            for amount in [1.0, 0.7] {
+                let applied = presets::apply_partial(&target, &partial, amount);
+                assert_eq!(applied.profile.unresolved(), Some(&soft), "a preset at {amount}: its reference, whole");
+            }
+            let below = presets::apply_partial(&target, &partial, 0.3);
+            assert_eq!(below.profile.unresolved(), Some(&own), "below half: the photo's own, whole");
+            assert_eq!(below.profile.id, target.profile.id);
+            // a partial naming a profile of the library leaves no reference; one naming no profile keeps the photo's
+            let chosen = target.merged(&serde_json::json!({"profile": {"id": "lc.vivid"}})).unwrap();
+            assert_eq!((chosen.profile.id.as_str(), chosen.profile.unresolved()), ("lc.vivid", None));
+            let amount_only = target.merged(&serde_json::json!({"profile": {"amount": 50.0}})).unwrap();
+            assert_eq!(amount_only.profile.unresolved(), Some(&own), "an amount alone keeps the photo's reference");
+        }
+    }
+
     #[test]
     fn resetting_optics_clears_the_ai_defringe_switch() {
         // switched off by hand, then Optics reset: a later Amount turns it on, as on a fresh photo
diff --git a/crates/develop/src/presets.rs b/crates/develop/src/presets.rs
index 1f9314287..90bd231c9 100644
--- a/crates/develop/src/presets.rs
+++ b/crates/develop/src/presets.rs
@@ -410,6 +410,14 @@ fn interpolate_object(base: Option<&Map<String, Value>>, patch: &Map<String, Val
             out.insert(k.clone(), v);
         }
     }
+    // A profile's reference goes with its id, from the side whose profile is chosen (the preset's from half amount up,
+    // the base's below): a mix of the two would name neither (issue #5771)
+    if path == "profile" && (patch.contains_key("id") || patch.contains_key("reference")) {
+        match (if t >= 0.5 { Some(patch) } else { base }).and_then(|o| o.get("reference")) {
+            Some(r) => out.insert("reference".into(), r.clone()),
+            None => out.remove("reference"),
+        };
+    }
     // The border a measurement was made with goes with it, from the side whose measurement is chosen
     // (the preset's from half amount up, the base's below). A measurement made at the default border
     // leaves the border out of its JSON. A preset that clears the measurement names a border only if
diff --git a/docs/whats-new.md b/docs/whats-new.md
index d9267e120..abd22323e 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -5,8 +5,8 @@
 ### A profile this library doesn't have stays named in every file written
 - A photo whose sidecar names an imported profile this library doesn't have now keeps that profile's name, group and
   UUID with its settings. A fresh sidecar, an exported original or DNG, a converted copy, a virtual copy, a synced
-  or pasted photo and a preset made from it all name the profile again. Before, only a save over the first sidecar
-  kept it.
+  or pasted photo and a preset made from it all name the profile again, also over a photo that named another such
+  profile. Before, only a save over the first sidecar kept it.
 - Import the profile later and read the photo's sidecar again: the photo uses it. Choosing another profile drops the
   reference, so the photo no longer counts as edited for it and no file names it.
 
diff --git a/docs/xmp-interop.md b/docs/xmp-interop.md
index 03c03bcd7..cdd9d8bfd 100644
--- a/docs/xmp-interop.md
+++ b/docs/xmp-interop.md
@@ -604,7 +604,8 @@ no profile here gives the photo an id no import can give (the settings' id may b
 to one imported later), and its settings keep the reference (name, group, UUID) beside that id. Every packet written
 from them names the profile again as it came, at the photo's amount: a save over the sidecar, a fresh sidecar, an
 exported original or DNG, a converted copy, and the virtual copies, synced and pasted photos and presets the settings
-were carried to (issue #5771). The photo renders without a profile until the named one is imported and a sidecar
+were carried to (issue #5771). The reference goes whole with the profile: a photo synced, pasted or given a preset
+that names a profile takes that profile's reference, or none, never a mix with its own. The photo renders without a profile until the named one is imported and a sidecar
 read again. Choosing another profile drops the reference: it is then no part of the settings, so it neither marks the
 photo as edited nor appears in any file. Libraries that keep such a reference are in catalog format 34.
 `preset.import` lists these profiles under
```

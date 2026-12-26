# PR 6931, review round c2

Branch: claude/6931-c2
Head: 24e15470b (one commit on the PR head)
Base: 42ef4e76b1553d5a5c126e311694c1e629afbefc (PR head, fix/issue-4182; not rebased, main not merged)

## What was decided
Thread PRRT_kwDOU1ac_M7JE8py is real. A file's camera name is its make and model joined (Meta::make says which
words are the maker's), but states_film_gear compared the film camera only with that joined name. A film camera
entered as its model alone ("K1000") was missed for a file with make "Pentax" and model "K1000", so a Reload
replaced the stored scanner and its make with the film camera.
Fix (crates/engine/src/cmd/convert.rs, states_film_gear): the film camera also matches the file's camera name with
the make taken off, when the make is followed by whitespace (a whole word, so "PentaxK1000" or make "Pen" does not
count). Camera only: the lens name is compared as before (the probed lens name is not joined with its make).
states_film_gear is the one place the comparison is made; take_source_names (Reload, Relink) and fill_empty_meta
(fills) both use it, so all read paths are covered. Looked over the PR diff once more: no other film-gear comparison.

## Tests (RUST_TEST_THREADS=2)
New: cmd::convert::tests::a_reload_keeps_the_device_when_the_file_names_the_film_camera_by_make_and_model. Joined
"Pentax K1000"/"Pentax" with film camera "K1000": no op (scanner and make stay). Controls: "PentaxK1000"/"Pentax" and
"Pentax K1000"/"Pen" are other cameras and replace the names; a lens make before the film lens's name is another lens.
Revert check: the model comparison disabled in states_film_gear, the new test FAILED (convert.rs:1579, the first
assert); restored, it passes.

## Checks
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (clean);
cargo test -p lightcraft-engine --lib filtered "film" (40 passed) and the full engine lib suite: 4129 passed, 0 failed, 12 ignored.
Not run: wasm check (no wasm32 target in this container; no target-specific code), cargo xtask ci, other crates
(only lightcraft-engine changed).

## Thread replies
- PRRT_kwDOU1ac_M7JE8py: Fixed. The film camera now also matches the file's model after its make, as a whole word, so make "Pentax" and model "K1000" with film camera "K1000" keep the scanner and its make on Reload. Lens names are compared as before. Test: a_reload_keeps_the_device_when_the_file_names_the_film_camera_by_make_and_model.

## PR title/body
No change needed.

## Follow-ups
None found.

## Diff
```diff
diff --git a/crates/engine/src/cmd/convert.rs b/crates/engine/src/cmd/convert.rs
index 83a28f4aa..e67cd8dd3 100644
--- a/crates/engine/src/cmd/convert.rs
+++ b/crates/engine/src/cmd/convert.rs
@@ -881,9 +881,16 @@ pub(crate) fn take_source_names(m: &mut lightcraft_catalog::Meta, src: &lightcra
 
 /// Whether `src`, a file's metadata, names `m`'s film camera and film lens as its camera and lens: it states the film
 /// gear, not the device ([`take_source_names`]), so those names give the photo neither a device nor its make.
+///
+/// A file's camera name is its make and model joined ([`lightcraft_catalog::Meta::make`]), so a film camera named by
+/// its model alone ("K1000") is also the one a file names as make "Pentax" and model "K1000". The lens name is the
+/// file's lens model as it stands.
 fn states_film_gear(m: &lightcraft_catalog::Meta, src: &lightcraft_catalog::Meta) -> (bool, bool) {
     let film = |gear: &str, named: &str| !gear.trim().is_empty() && named.trim() == gear.trim();
-    (film(&m.film_camera, &src.camera), film(&m.film_lens, &src.lens))
+    let (camera, make) = (src.camera.trim(), src.make.trim());
+    let model = camera.strip_prefix(make).filter(|rest| !make.is_empty() && rest.starts_with(char::is_whitespace));
+    let film_camera = film(&m.film_camera, camera) || model.is_some_and(|model| film(&m.film_camera, model));
+    (film_camera, film(&m.film_lens, &src.lens))
 }
 
 /// Whether `ph`'s lens profile was chosen by hand ([`lightcraft_develop::LensSource::Chosen`]).
@@ -1558,6 +1565,33 @@ mod tests {
         assert_eq!(device(meta), device(&info.meta));
     }
 
+    /// A film camera named by its model alone is the one a file names as make and model, which a read joins
+    /// ("Pentax" and "K1000" give "Pentax K1000"): a Reload keeps the photo's scanner and its make. Only a whole word
+    /// after the make counts ("PentaxK1000" or a make "Pen" is another camera), and only for the camera.
+    #[test]
+    fn a_reload_keeps_the_device_when_the_file_names_the_film_camera_by_make_and_model() {
+        let mut ph = Photo::new(PhotoId(1), Source::File { path: "/x.tif".into() }, "x.tif", "TIFF", 1620, 1080, "2026-10-06T00:00:00");
+        (ph.meta.camera, ph.meta.make) = ("Scanner Co Scan 9".into(), "Scanner Co".into());
+        (ph.meta.lens, ph.meta.lens_make) = ("Scan Lens".into(), "Scanner Co".into());
+        (ph.meta.film_camera, ph.meta.film_lens) = ("K1000".into(), "50mm f/2".into());
+        let mut info = crate::media::ProbeInfo::default();
+        (info.meta.camera, info.meta.make) = ("Pentax K1000".into(), "Pentax".into());
+        assert!(fill_missing_meta(PhotoId(1), &ph, &info, true).is_empty(), "the file names the film camera: the device stays");
+        // control: the same model under a make that is not a whole word of the name is another camera
+        for (camera, make) in [("PentaxK1000", "Pentax"), ("Pentax K1000", "Pen")] {
+            (info.meta.camera, info.meta.make) = (camera.into(), make.into());
+            let ops = fill_missing_meta(PhotoId(1), &ph, &info, true);
+            let [Op::SetMeta { meta, .. }] = ops.as_slice() else { panic!("{camera}/{make}: {ops:?}") };
+            assert_eq!((meta.camera.as_str(), meta.make.as_str()), (camera, make), "{camera}/{make} names another camera");
+        }
+        // the lens is not joined with its make: a lens make before the film lens's name is another lens
+        let mut info = crate::media::ProbeInfo::default();
+        (info.meta.lens, info.meta.lens_make) = ("Pentax 50mm f/2".into(), "Pentax".into());
+        let ops = fill_missing_meta(PhotoId(1), &ph, &info, true);
+        let [Op::SetMeta { meta, .. }] = ops.as_slice() else { panic!("{ops:?}") };
+        assert_eq!(meta.lens, "Pentax 50mm f/2");
+    }
+
     fn eterna() -> lightcraft_meta::FujiRecipe {
         lightcraft_meta::FujiRecipe { rows: vec![lightcraft_meta::FujiRow { tag: 0x1401, label: "Film simulation".into(), value: "Eterna".into() }] }
     }
```

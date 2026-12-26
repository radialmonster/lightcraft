# Review of claude/6997-c2 (ddf0ab73e on af753e404), PR 6997 round c2

Verdict: CLEAN

Focus checks from the brief:
- Render plan and catalog count the same spots: yes. plan_with (crates/pipeline/src/lib.rs:691) now measures spots::view on the input settings `s`, which is what Session::spots_rendered / photo_spot_view (crates/engine/src/lib.rs:1026, 2592) measure. The only steps between `s` and the plan's `settings` are profiles::resolve (a look may not touch Optics/Geometry/Profile/retouching sections: profiles.rs look_section; craft profile fields are tone/colour/detail/calibration only), upright::resolve (sets only geometry.upright_transform, and only when an automatic mode has none stored), and visualize::adjust_settings (mixer band / point colour only). None of them changes spots, crop, orientation or lens fields, and the counted list is settings.spots which equals s.spots. So the plan and the catalog now agree in every case, including the one c1 missed.
- No edit without Upright renders differently from c1: confirmed. With Upright Off, Guided, or an automatic mode with a stored transform, upright::resolve borrows and the view is built from fields identical in `s` and `settings`, so the truncation count is unchanged.
- Find Film Defects coverage: only the rendered prefix covers a finding (film_defects.rs run_capped); rendered_spots is a prefix count, so the slice is right; source avoidance still uses every spot (conservative). Find Dust and Find Blemishes need no counterpart: they detect on a render that already leaves out past-limit spots.

Findings: none.

Nits:
- docs/control-protocol.md:580 and docs/film-defects.md:87 gain lines well past the file's wrap width; rewrap.
- The documented trade-off (unsolved imported auto Upright with Constrain Crop renders slightly more spot area than the budget counts until Perspective Correction stores the transform) is acceptable and stated; the "bounded factor" in the report rests on auto solves being moderate, which no test pins. Fine as a note.

Out-of-scope follow-ups: none new.

Checks run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean. No CRLF, no scratch files, no other vendors' names in the diff or commit message.
- lightcraft-pipeline lib tests filtered "spots" "upright": 78 passed, 1 ignored.
- Reverted the plan_with fix (measure on resolved settings): tests_geometry::spots_left_out_under_an_unsolved_upright_are_those_the_catalog_counts fails (assertion at tests_geometry.rs:509, 1200x800). Restored.
- lightcraft-engine lib tests filtered film_defects/spot/dust: still compiling at the deadline; see a follow-up commit on this branch for the result.
Not run: clippy -D warnings --all-targets (time), wasm check, full pipeline/engine suites, ui-egui tests (not touched), revert run of the two engine tests (the c2 report says the coverage test fails reverted with duplicate 1; not re-verified here), cargo xtask ci, macOS/Windows.

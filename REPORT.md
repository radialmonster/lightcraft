# Report 6977-c4

Branch claude/6977-c4, head 83c3d6ba8dc0c42a17d21a265d00595b85711131, on PR #6977 head 5f27f88d25237d6ef725bd8b021c07c1e26801fe (merge base with upstream/main 47d9fef1b).

## Threads
PRRT_kwDOU1ac_M7JFuY3: Real. `remove_copies_after_prefs_save` removed a copy no save of this session named at once, without the lock check `save_prefs` applies to replaced copies. In an unlocked library another process's saved prefs can name the same copy. Now the immediate removal also needs the held lock; locked libraries still clean up at once.
PRRT_kwDOU1ac_M7JFuY9: Real. The import toast with a save error did not register `toast_once_saved`, so recovery replaced it with "Library saved". The save error is now kept apart (`ImportNews::not_saved`) and the toast registers its text without it, so only the save error goes.
PRRT_kwDOU1ac_M7JFuZB: Real. The save error was pushed as a third problem and cut off by the two-item limit, while `unsaved_seen` hid the app's own warning. It is now said after the file list, outside the limit; both import_luts and import_preset_files go through `say_not_saved`, so both are covered.

## What changed
crates/engine/src/library.rs (lock check), crates/ui-egui/src/menus/run.rs (`not_saved`, `toast_import_news`), tests in crates/engine/src/tests/look_profiles.rs and crates/ui-egui/src/tests/preset_import.rs.

## Tests
New: an_unlocked_library_keeps_a_copy_its_saves_never_named (engine), a_failed_save_stays_said_past_many_failed_files_and_goes_alone (ui-egui). All 10 preset_import tests pass. With library.rs and run.rs put back to the PR head, both new tests fail (engine: the copy is removed; ui-egui: the save error is missing from the toast) and the rest pass.

## Checks
Ran: cargo fmt; cargo test -p lightcraft-ui-egui --lib preset_import (RUST_TEST_THREADS=2). cargo test -p lightcraft-engine --lib unlocked_library (2 pass). cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib -D warnings: clean. --all-targets fails on rustc 1.98.1 with a drop-of-non-Drop lint in untouched ui-egui test files (icon_button_tests.rs, date_picker/interaction_tests.rs and others), none in the changed files; that predates this change. Not run: full ui-egui suite (OOM here), cargo xtask ci, wasm check.

## Follow-ups
Pre-existing: --all-targets clippy on rustc 1.98.1 reports drop-of-non-Drop errors in ui-egui test files (crates/ui-egui/src/widgets/icon_button_tests.rs:191 and others).

## Draft PR addition (commit message)
Profile import: keep a never-saved copy without the lock, and keep the save error apart in the toast

# #3434: catalogue settings over the file's own settings

Branch: claude/3434-catalog-settings
Head: b5f0d867584fbe0bbfb035be482a14c9c2ad0fde
Base: upstream/main 7648a67610cd8a73f9a17b046a0138269bdd0eb0

## What was left on main
The preserved-edit count was already fixed (#3751 and later): on main the report says 0 for a photo the job just added.
The settings were not. A new test on main (new, empty library; catalogue row with a newer edit than the file) fails:
the photo keeps Exposure +1 from its .xmp sidecar instead of the catalogue's -0.5, with preservedExistingEdits 0.
The same happens with a DNG's embedded XMP and a merged "-HDR.dng" with embedded XMP, with updateExisting off.
A photo browsed in Local and not changed since also kept its sidecar settings and was counted as a preserved edit
(AC-4), whether the import promoted it or found its Local record with the original offline.

## Root cause
apply_prepared (crates/engine/src/lightroom_catalog.rs) set keep_develop = existing_id.is_some() && stored_edited
&& !update_existing, with stored_edited = the record's edited time. The file step's sidecar/embedded-XMP merge sets
that time on a record the same job just made, and browsing does the same for a Local record. So settings read from
the file counted as edits made in the library. The count used a stricter rule than the decision, which hid it.
The file step promotes Local photos (local = false) before the catalogue step, so the catalogue step could no
longer tell an untouched browsed photo from an edited one.

## What changed
- import/types.rs, import/commit.rs: ImportReport::promoted_untouched records, before promotion, which promoted
  Local photos were untouched_local().
- lightroom_catalog.rs: stored_edited is false for a record this job made (in files.imported and not promoted, or
  promoted untouched) and for a Local record still untouched_local() (offline original). The preserved count now
  uses keep_develop itself, so decision and count follow one rule.
- docs/lightroom-catalog-import.md and a What's New line.
Kept as is: edits made in the library before the import (kept unless updateExisting), a promoted photo changed after
browsing (kept and counted), untouched catalogue rows (still take the file import look, existing test passes),
several rows for one file, virtual copies, damaged develop text, undo (still one step). There is no dry run for this
import on main that counts preserved edits. Cancel rolls back before the file step commits, so resume is a fresh run.

## Tests
- lightroom_catalog::tests::a_new_library_takes_the_catalog_develop_over_the_files_own_xmp (sidecar ARW, embedded
  DNG, merged HDR DNG; updateExisting off and on). Fails without the fix (sidecar ARW, updateExisting false).
- lightroom_catalog::tests::an_untouched_browsed_photo_takes_the_catalog_develop_over_its_sidecars (promoted and
  offline Local). Fails without the fix; the offline case also fails with only the promoted half of the fix.

## Checks
Ran: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (ok); cargo test -p
lightcraft-engine --lib with RUST_TEST_THREADS=2 (4048 passed, 0 failed, 12 ignored); cargo xtask wasm (ok, after
installing the wasm32 target).
cargo xtask ci --quick stopped at workspace clippy: 20 drop_non_drop errors in untouched ui-egui test files
(icon_button_tests.rs, date_picker/interaction_tests.rs, ...) under rustc 1.98.1 here; not caused by this change.
Not run: engine integration tests, mcp e2e, ui-egui tests, layers/assets/parity, the app itself.

## Follow-ups (out of scope)
- #3736: the report breakdown counts promoted Local photos as added; read_duplicates is still a job-wide flag; no
  single per-record origin. This change derives the origin once at lightroom_catalog.rs (stored_edited) but does not
  add the job-wide origin #3736 asks for.
- crates/engine/src/lightroom_catalog.rs reset rule (`!just_imported.contains`, about :1903): with updateExisting and
  an untouched row, a promoted Local photo is not put back to its import look, as a library photo is. Not checked.

## Draft PR
Title: Give photos a catalogue import adds the catalogue's develop settings

Body:
Importing a catalogue into a new library kept the develop settings saved in each raw's own file (an XMP sidecar, a
DNG's embedded XMP, a merged HDR DNG) instead of the catalogue's newer ones. The catalogue step took any edit time
on a record as an edit made in the library, including one the same import had just set when it read the file, and
one set by browsing a photo in Local that nobody changed afterwards.

Now only a record with edits from before the import keeps them (unless updateExisting is on). A record the import
made, or a browsed photo not changed since browsing (promoted, or still Local with its original offline), takes the
catalogue's settings and is not counted in preservedExistingEdits. The file import records which promoted photos were
untouched before promoting them. Edits made in LightCraft before the import, and a browsed photo changed after
browsing, are kept as before.

Tests: two new engine tests cover sidecar, embedded and merged-HDR DNGs with updateExisting on and off, and browsed
photos with the original present or offline; both fail without the change. Ran fmt, engine clippy, engine lib tests
and the wasm check. Workspace clippy fails on main's ui-egui test files with this toolchain, unrelated to this change.

Fixes #3434
Part of #3736

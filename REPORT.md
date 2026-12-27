Report: 6885-d12 (pull request #6885, issue #3434)

Branch: claude/6885-d12
Head: 0ded4ddb9bee7cb1fb0154b38b3b9b090c10def1, one commit on claude/6885-d11 f497c527d7d43778369eb9d16385d2d69ed23832
Base: upstream main 5c895eda8 (as d11). No merge of main.

Root cause
- Symptom (finding 1 of claude/report-6885-d11-review): a raw whose lens correction is already on (camera defaults or a lens refresh, no History step, the record's word that nobody made its settings) gets a lens chosen by hand. A catalog import then replaces its settings and doesn't count it.
- Why: stored_edited reads settings_by, which on d11 ranks the word above a Chosen lens. The record had no History step, because ops_for (lens_choice.rs:72 on d11) pushed the steps only inside `if !f.develop.optics.lens_profile`.
- The decision at the bottom: the writer tied the History step to a develop field changing, while the rule every reader relies on is "a person's change = a History step". Lens choice is a person's change even when it flips no field.
- Same cause, other symptoms: the sidecar writer wrote lc:edited False for such a photo, Duplicate and Clear History read it as nobody's, and its virtual copies had the same gap. All go through settings_by, so one writer fix covers them.
- Fixed in the writer, not the reader: a special case in settings_by would bring back the copied-lens fault fixed in d11.

What changed
- crates/engine/src/cmd/lens_choice.rs ops_for: for the photo and each virtual copy it changes, always push the Import step (when History is empty) and a "Lens Profile" step holding the settings. The SetDevelop (correction on, edit time) stays conditional on the correction being off. The step label is now "Lens Profile" in both cases (was "Lens Corrections" when the correction was switched on).
- No doc change: settings_by's doc ("Only records an earlier version wrote ... have the choice without one"), docs/lightroom-catalog-import.md ("a lens profile chosen by hand counts too") and What's New ("with a lens profile you chose", "choosing a lens profile in the Optics panel adds a History step") are now true as written.

Neighbour list
- Callers of ops_for: choose_from (photo.chooseLensProfile: GUI Optics picker, CLI, control channel, MCP) and tests. Signature unchanged. Covered.
- settings_by readers (stored_edited, packet_on_import_look, Duplicate, Clear History, sidecar writer): unchanged; they now see Person for this case. Covered.
- Undo: the steps are in the same Batch, so one undo takes them back with the lens (tested).
- cfg(windows), macos, wasm32: no signature, type or field changed; ops_for is used nowhere under cfg.

Tests
- New: lightroom_catalog::tests::a_lens_chosen_with_the_correction_already_on_is_kept_by_a_catalog_import. File import (word set), correction turned on with no step, a virtual copy sharing the file; choose a lens; both are edited_here with a step holding the correction; a catalog import (Exposure -0.5, correction off) keeps the photo's settings and Chosen lens and counts preservedExistingEdits 1; undo of the import and of the choice gives both no lens, no History, NoOne.
- Fails without the fix ("photo 1: a person chose the lens: [] NoOne").
- Half-right tried: step for the photo only, not its copies: fails ("photo 101: ... [] NoOne").

Checks run
- cargo fmt --all: ok. git diff --check: ok.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lens_choice lightroom_catalog history: 252 passed, 0 failed.
- rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
Not run: full engine suite, catalog suite (no catalog change), ui-egui, desktop app clippy (no change outside engine), wasm check, mcp e2e, Windows/macOS builds.

Follow-ups (notes)
- A lens chosen again with the same profile adds another identical step (harmless; a person did choose it).
- updateExisting on a Person record keeps History whose last step holds the old settings (lightroom_catalog.rs:2128; main the same).

Thread lines
PRRT_kwDOU1ac_M7JQY--: The pull request takes catalog format 37, the next free number after main's 36, with its own row, fixture and guards. If another pull request lands 37 first, this one moves to the next number.
PRRT_kwDOU1ac_M7JQY_C: A packet counts only when it gives the photo a usable develop setting. A packet whose only adjustment holds no number leaves the file's look and counts no edit; the non-numeric cases are tested and pass.
PRRT_kwDOU1ac_M7JQY_F: Who made a photo's settings is now stored on the record itself. A record the file step saved alone says nobody made its settings, so a retry after a lost catalog step replaces them. The cut-short test runs on a library upgraded at open and on one whose upgrade was put off, and passes.

Draft PR title
Keep a catalog's edits over older file settings, and record who edited a photo

Draft PR body
Fixes #3434

Importing another app's catalog into a new LightCraft library could lose the catalog's edits. A photo's own file (its XMP sidecar, or the XMP a raw or DNG holds) usually has older settings than the catalog. The import read those first and then counted them as edits made in LightCraft, so it kept them and dropped the catalog's newer settings.

The import now asks who made a photo's settings, and the library and the sidecar record the answer where they write the settings. When the answer is missing, the settings count as unknown, and unknown settings are kept and counted, never silently replaced.

How a photo says who made its settings:
- When an import, a browse, Synchronize Folder or a catalog import gives a photo settings, its record says nobody here made them (a new field, catalog format 37). History stays empty until the first edit, as before.
- Every change a person makes adds a History step, as before: sliders, presets, Paste, Sync, snapshots, commands, the import dialog's preset and adjustments, Read Metadata from File, Clear History. Choosing a lens profile now adds one too, also when the lens correction was already on and the choice changes no setting. A lens chosen with an earlier build, which has no step, still counts as an edit. A lens profile a new record copies from another photo with the same bytes does not, when the record says nobody here made its settings.
- A photo with settings, an edit time and no History that doesn't say who made its settings was saved by an earlier version, which didn't record this. Its settings are unknown.

What a catalog import does with an existing photo, unless you choose to update existing photos:
- A person's edits are kept and counted in preservedExistingEdits, as before.
- Unknown settings are kept and counted too, as before, so you can import again with "update existing photos" if the catalog's settings are the ones you want.
- Everything else takes the catalog's settings: another app's settings read from the photo's file, LightCraft's settings nobody edited, and settings an earlier import of the same catalog gave. Importing the catalog again now gives the newer settings.

XMP sidecars:
- A sidecar LightCraft saves now says, beside its settings, whether a person edited them (lc:edited, True or False). It is replaced at every save like the settings, and other apps' properties in the sidecar stay.
- Settings a person edited, read back into a new or rebuilt library (import, browse, Synchronize Folder), are listed in History as "Settings from XMP" above the Import step and stay your edits. Settings nobody edited are recorded as nobody's. A sidecar saved by an earlier version, without the word, leaves the photo unknown.
- A photo whose record doesn't say who made its settings writes no word, so a sidecar never claims more than the library knows. An earlier version's save removes the word with the settings.

Other records:
- A Duplicate keeps its original's word; a Duplicate of an edited photo starts with a "Duplicate" step.
- A virtual copy the catalog import adds doesn't take its master's History.
- Clear History on a photo nobody edited leaves it nobody's.
- A cached XMP packet that gives a photo a develop setting goes on the photo's import look, so a slider its file set and the packet leaves out doesn't stay. A packet with no usable setting leaves the file's look.
- When the import gives an older record the field, it replaces the record within the same undo step; albums and their manual order, stacks, versions, keywords, flags and the selection stay, and undo gives the record back as it was.

Catalog format 37 adds the field (left out when not set, 26 bytes when set). It doesn't wait for the library's upgrade: an older version that rewrites a record drops the field, and the photo then reads as unknown, which is kept and counted. Earlier versions can't open a library once this one has upgraded it. If another change takes 37 first, this one takes the next number.

Tests cover a table of where settings came from (another app's sidecar, imported or browsed; LightCraft's sidecar marked True, marked False, or without the word; an earlier catalog import; a record of an earlier version; a person's edit; the import look), each with the catalog import alone and after the file was imported first, as an interrupted import run again leaves it. They also cover:
- a lens database refresh before the first edit (going back to Import keeps the correction);
- History of a new photo through edit, undo, redo and Clear History;
- an older unedited record across two imports and undo, and what the record repair keeps;
- the field through the log, the snapshot and an older library;
- the sidecar mark, Duplicate, catalog virtual copies and Synchronize Folder;
- lens choices made before this change, a chosen lens copied to a new record of the same bytes, imported twice, and a lens chosen for a photo and its virtual copy with the correction already on, then a catalog import.

Checks: cargo fmt; clippy -D warnings with the newest stable for catalog, engine and the desktop app (all targets); catalog lib tests; engine lib tests for the catalog import, convert, lens choice and refresh, History and Duplicate; the wasm check.


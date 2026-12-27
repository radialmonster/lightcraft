Report: 6885-d10 (pull request #6885, issue #3434)

Branch: claude/6885-d10
Head: 5d5aefe742488e62d72ff86f82f758c567aebadb (on claude/6885-d9 c48c85d3716a74b11618cc681c25246c2fdca2d0)
- 9ea3ce248 merges upstream main 5c895eda8 as its own commit. Conflicts: crates/engine/src/import/commit.rs (main's says_nothing() test kept with the branch's no-sidecar branch), crates/engine/src/lightroom_catalog.rs (main's saved Upright check moved into the branch's shared packet_edit, so library rows and packet_on_import_look both count a saved Upright as an edit), crates/engine/src/lightroom_catalog/tests.rs (both sides' tests kept). The merge built and the 167 lightroom_catalog engine tests passed on it before the fix commit.
- 5d5aefe74 is the one fix commit.
Base: upstream main 5c895eda8 (merged). Catalog format: takes 37 (main is at 36). Other open work also waits for 37: whichever lands second takes the next number; the number lives in one row of FORMATS, one constant (SETTINGS_BY_FORMAT_VERSION), the fixture pair v37-catalog.* and three doc sentences, so it moves in one place.

Root cause
- Symptoms (review of d9). Finding 1: import before the lens database arrives, the refresh turns lens correction on, edit once, go back to Import: the photo loses lens correction, a state it never had. Finding 2: every new record nearly doubles in size (+2673 bytes measured on a default JPEG).
- Why 1: Import is not written at the first edit from the current settings any more; it was written at import (import/commit.rs start_history in d9) holding the settings of that moment.
- Why 2: d9 used that Import step as the record's provenance marker (settings_by: "Import step alone = nobody"), so it had to exist from import on.
- Why 3: so the marker was a copy of the settings. Any writer that changes settings without a person (lens_ops in cmd/convert.rs:1078 for refresh, Reload and relink; pin_import_denoisers; negative_read) leaves the copy stale (finding 1), and every record stores the copy (finding 2).
- The decision at the bottom: provenance was stored as a copy of the settings in History instead of as provenance. Next "why" leaves this code.
- Other symptoms of the same cause: History shows "Import" for photos nobody edited (panel and history.list differ from main); Local's forget rule had to learn that an Import step alone is "untouched" (catalog local.rs); Clear History of an unedited photo turned it into a person's; Duplicate had to write an Import step; the catalogue import needed SetHistory/SetHistoryCursor ops for existing records. All go with this change.
- What the rounds had in common: each round added a reader-side or writer-side mechanism that told provenance apart from data that wasn't made for it (edit time, History presence, the Import step). This round stores it as its own field with one reader. Nothing is a copy, so nothing can go stale; the wrong state (a marker holding other settings than the photo's) can no longer be represented.
- Simpler design considered: none of state. "No step and no edit time = nobody" alone (no field) misses every file or catalogue read, which sets an edit time; the library-wide time mark was weighed in d9 and does not help sidecars. The field is one bool, left out when false.

The design (as the brief decided)
1. Removed: HistoryStep::import_start, is_import_start, Photo::start_history, history_at_catalog_settings, history_ops, local.rs's Import-step allowance (back to main), the camera_looks test change (back to main). History is main's everywhere: empty for a photo nobody edited, "No edits yet." in the panel, history.list [] and photo.inspect history [] (tested), the first edit writes Import from the current settings (lib.rs first-edit code, unchanged from main), Local's forget rule as on main.
2. Photo.settings_by_no_one (bool, serde default, skipped when false): "these settings were not made by a person here". Set by start_from_file (file import, browse, Synchronize Folder new files, the catalogue's file step and its retry) for no sidecar, another app's sidecar or our sidecar marked False; by the catalogue import on every record whose settings it replaces and that has no History (new rows, offline rows, matching-bytes rows, catalogue virtual copies, existing records). Photo::settings_by is the one reader: any History step or a hand-chosen lens is Person; else the field says NoOne; else an edit time is Unknown; else NoOne.
   Person edits without a step: I checked every writer that sets develop with an edit time (develop_op, set_develop, interactions, presets, paste/sync, lens choice, recipe and preset at import, sidecar read, Clear History, history restore, snapshots/versions); each pushes a History step, except lens choice, which records LensSource::Chosen and pushes steps. lens_ops keeps the old edit time and adds no step (bookkeeping, as on main).
   Clear History: a photo whose settings_by is NoOne keeps an empty History (stays NoOne); any other gets main's "Cleared History" step (a person's stays Person).
3. Catalog format: the rule in crates/catalog/src/journal.rs module docs ("Add a row to FORMATS in the change that adds ... a serialized field to ... a photo ... that an older build would misread or silently drop") needs a number for a field an older build silently drops, as format 36 (deleted_at) did. So: format 37, FIELDS row, fixture v37-catalog.* written by write_this_formats_fixture (fixture_ops adds a photo with the word), journal docs and docs/catalog-persistence.md say it doesn't wait for the snapshot (no tag), like 36. An older release that rewrote the record would drop the field; that reads as Unknown: kept and counted, nothing lost.
   Carriers: AddPhoto carries the record (new records, Duplicate, virtual copies made here, catalogue copies). For an existing record no op carries the field; the catalogue import replaces the record in the same batch with RemovePhoto + AddPhoto, the way it already repairs a record's kind (lightroom_catalog.rs, "Repair older imports"). Only records without the word that the catalogue now gives settings get this (records an earlier build wrote); this build's records already have it.
   Undo/redo: the inverse of that pair restores the record without the word (tested, engine and catalog). Snapshot and log replay: tested (catalog tests_format_version). Local's untouched fingerprint serialises the record with the field from its first browse, so it is stable. Virtual copies made here: a "Virtual Copy" step, Person, as before. Duplicate: copies the record's word and edit time with the record; adds a "Duplicate" step for a person's edits only, since the word copied from an original a person later edited would otherwise read NoOne.
4. Size: a new record grows by the serialized key, ,"settings_by_no_one":true = 26 bytes (was +2673). A record read from our own sidecar marked True still carries two steps (Import + Settings from XMP), as in d9; main wrote none for it. A catalogue import over an older record writes that whole record once more in its log record (Remove+Add), about 3 KB per such record, once.
   Diff against main: d9 vs its main: 13 files, +1323 -44 (non-test, non-doc: +202 -35). d10 vs main: 19 files, +1477 -49 (non-test, non-doc: +223 -40, of which the format row, its doc constant, Clear History and the query help are new; convert.rs's count includes the new lens test, 27 lines). The rest of the growth is tests and the v37 fixture.

Neighbour list
- File import, Local browse, Synchronize Folder new files, catalogue file step and retry (start_from_file): changed (field).
- Sidecar read into a new record (settings_by_after_read, was start_history_after_read): changed (field instead of the Import step; Person case unchanged).
- Catalogue rows (new, offline, matching bytes, virtual copies, existing, update_existing): changed (no_one_made_catalog_settings and the record repair).
- Duplicate: changed. Virtual Copy made here: not affected (own step). Clear History: changed. Read Metadata from File: not affected (own step).
- Lens refresh, Reload, relink (lens_ops), pin_import_denoisers, negative_read: not affected; they now leave no stale copy because there is none (tested for lens refresh).
- First edit, undo, redo, history.restore/previous/next, history overflow: main's code, not affected (tested: edit, undo, redo, restore).
- Sidecar writer (lc:edited), DNG packets (same writer): not affected by this round.
- Local forget rule and fingerprint: back to main; field serialised from the first browse.
- Snapshot, log, fixtures, older libraries (Unknown), older release rewriting a record (Unknown): covered (format 37 tests).
- Web worker, GPU, render and preview caches: provenance is not in any render or cache key. Not affected.
- Presets, copy/paste, sync, CLI, control channel, MCP: through develop_op (steps). photo.inspect now shows settings_by_no_one when set (help text says so); history fields equal main.
- cfg(windows/macos/wasm32): searched the whole repository for Photo struct literals and for every removed or renamed function (import_start, is_import_start, start_history, start_history_after_read, history_ops, history_at_catalog_settings): none outside the changed files; Photo is built through Photo::new everywhere. The wasm check passed.
- Failure part way: the field is part of the record or of the batch; a failed commit adds neither.

Tests
- New: going_back_to_import_after_a_lens_refresh_keeps_the_correction (the review's probe: refresh, edit, go to Import, lens still on, as main), a_new_photos_history_stays_empty_until_a_person_edits_it (History, history.list and photo.inspect equal main's; first edit, undo, redo, Clear History both ways), an_older_unedited_record_says_who_made_a_catalogs_settings (older record, reimport, undo), a_photos_word_that_nobody_made_its_settings_is_kept_and_older_records_dont_say (catalog: older library reads Unknown, log, snapshot, undo), fixture v37.
- The who-made table (who_made_a_photos_settings_decides_what_a_catalog_import_keeps): same nine origins, same kept/counted results; its History assertions now expect an empty History and the word instead of an Import step. Changed accordingly: the sidecar-mark test, the Duplicate test, the catalogue-copy test; the "older record" origin is now made by rewriting the record without the word (as_an_earlier_version_wrote).
- Half-right versions, each built and run (one build, toggled by an environment variable, removed afterwards):
  H1 settings_by ignores the field: 12 lightroom tests fail, the table among them.
  H2 no field for a file without a sidecar: the table fails.
  H3 the catalogue import doesn't set the field: the older-record test fails.
  H4 field set but the record not replaced (no op carries it): the older-record test fails.
  H5 Clear History writes its step for a nobody's photo: the new History test fails.
  H6 Duplicate without its step for a person's edits: the Duplicate test fails.
  H7 d9's Import step at import kept besides the field: the table, the History test and the Duplicate test fail.
  The lens test builds its record directly, so H7 doesn't reach it; it fails by construction on d9's design (History non-empty after import).
- The whole fix reverted: the new tests use the new field and don't build on d9; the half-right versions stand in.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: ok.
- Engine lib tests, RUST_TEST_THREADS=2, filters lightroom import sidecar local sync history convert lens undo duplicate camera_looks: 1549 passed, 0 failed.
- Catalog lib tests: 627 passed, 0 failed, 5 ignored.
- lightcraft-mcp tests: 116 + 10 passed, 0 failed.
- cargo xtask wasm: ok.
Not run: the full engine suite, cargo xtask ci (full or --quick), layers, assets, parity, the ui-egui suite (memory), a desktop run (the visible change against main is none: History is main's again), Windows and macOS builds.

Regression pass over the whole diff against main (inputs whose result now differs)
- lightroom_catalog stored_edited (edited.is_some() -> settings_by != NoOne): differs for an edit time with the word and no step (file, sidecar or catalogue settings: now replaced, the issue); no edit time with a step (a Virtual Copy made here of an unedited master: now kept, conservative); no edit time with a chosen lens (now kept, intended).
- preserved: the just-imported exclusion is gone (from d7/d8): a just-imported original whose own sidecar is ours marked True or unmarked is counted (documented).
- packet_on_import_look (d7/d8): a packet with a usable setting, or now a saved Upright as main counts it, on a record nobody edited goes on the import look.
- Record repair condition (kind, or the word): also replaces a record without the word whose settings the catalogue now gives, in the same batch.
- Catalogue virtual copy: no master's History (d9, unchanged).
- Duplicate: a person's edits get a "Duplicate" step; the History cursor is cleared with the History (main left a stale cursor beside an empty History).
- Clear History: a nobody's photo keeps an empty History instead of one "Cleared History" step.
- Lens choice: adds Import (if History is empty) and Lens Corrections steps (d7/d8, unchanged).
- Sidecar: lc:edited written and read (d9, unchanged); a read of our sidecar marked True adds Import + Settings from XMP.
- photo.inspect: shows settings_by_no_one: true when set.
- Rules added this round, at their edges: the field outranks an edit time but never a step or a chosen lens; a record with neither field nor edit time stays NoOne as in d9; Clear History's nobody test uses the same reader.
- Fell away against d9: History "Import" on every new photo, Local's Import-step allowance, the SetHistory ops at catalogue import, the camera_looks test change, the doubled record.

Outside reader's pass
- What's New now says the library records that nobody edited a photo's settings (format 37, older versions can't open an upgraded library), and no longer says History starts with an Import step. docs/lightroom-catalog-import.md likewise; docs/catalog-persistence.md says format 37 doesn't wait. "Settings from XMP" and "Duplicate" are English labels; translations live in craft-i18n.

What's New (docs/whats-new.md, as in the branch)
### Imported catalog edits win over older settings saved in the file
- Importing a catalog now gives each photo the catalog's develop settings, not the older ones saved in the photo's
  own file (a DNG's embedded settings, such as a merged HDR's, or an XMP sidecar). Before, a new library could lose
  every edit made in the catalog since the file was last saved. A photo you edited in LightCraft before the import
  (one whose History lists a change, or with a lens profile you chose) still keeps your edits unless you choose to
  update existing photos. A photo you only imported, browsed, rated or labelled takes the catalog's settings, and so
  does one whose settings came from an earlier import of the same catalog: importing it again now gives it the
  catalog's newer settings instead of keeping the old ones. To tell the two apart, the library now records that nobody
  edited a photo's settings when an import, a browse or a catalog import gives them (catalog format 37: earlier
  versions can't open a library once this one has upgraded it), and choosing a lens profile in the Optics panel adds a
  History step, as other edits do.
  An XMP sidecar LightCraft saves now also says whether you edited the photo's settings in LightCraft: settings you
  edited, read back into a new or rebuilt library, are listed in History as "Settings from XMP" and stay your edits;
  settings you didn't edit take the catalog's. A Duplicate of an edited photo starts with a "Duplicate" step, and a
  virtual copy the catalog import adds no longer lists its master's History. A photo whose library or sidecar was
  saved by an earlier version, with settings but no History, can't say whether you edited it: the import keeps its
  settings and counts it among the photos it kept, as before, so you can import again with "update existing photos"
  if the catalog's settings are the ones you want (#3434).

Thread lines
- PRRT_kwDOU1ac_M7JQY--: The pull request now takes catalog format 37, the next free number after main's 36, with its own row, fixture and guards; the white-balance bit from that older head is long gone. If another pull request lands 37 first, this one moves to the next number.
- PRRT_kwDOU1ac_M7JQY_C: Settled earlier: a packet counts as an edit only when it gives the photo a usable develop setting (packet_edit), and it now shares main's saved Upright check; a packet with only an unusable value leaves the file's look.
- PRRT_kwDOU1ac_M7JQY_F: The import's provenance is now stored on the record itself: a record the file step saved alone says nobody made its settings, so a retry after a lost catalogue step replaces them instead of keeping them; the table runs every origin with the file imported first, which is what that window leaves.
- REVIEW (claude/report-6885-d9-review): Findings 1 and 2 are fixed at their cause: provenance is a one-bool field on the record, not an Import step holding a copy of the settings, so History is main's again, a lens refresh can't leave a stale start, and a new record grows by 26 bytes. The nit about DNG packets: they use the same writer (the review was right); the Clear History nit is fixed.

Follow-ups (not in this change)
- update_existing on a record a person edited replaces develop but keeps History, whose last step holds the person's settings (main does the same; lightroom_catalog.rs, SetDevelop without a History op).
- Read Metadata from File of a sidecar marked False still adds a step (a person's action, as on main).

Draft PR title
Keep a catalog's edits over older file settings, and record who edited a photo

Draft PR body
Fixes #3434

Importing another app's catalog into a new LightCraft library could lose the catalog's edits. A photo's own file (its XMP sidecar, or the XMP a raw or DNG holds) usually has older settings than the catalog. The import read those first and then counted them as edits made in LightCraft, so it kept them and dropped the catalog's newer settings.

The import now asks who made a photo's settings, and the library and the sidecar write that down where the settings are written. What is not written down is unknown, and unknown settings are kept and counted, never replaced silently.

How a photo says who made its settings:
- When an import, a browse, Synchronize Folder or a catalog import gives a photo settings, its record says nobody here made them (a new field, catalog format 37). History stays empty until the first edit, as before.
- Every change a person makes adds a History step, as before: sliders, presets, Paste, Sync, snapshots, commands, the import dialog's preset and adjustments, Read Metadata from File, Clear History. Choosing a lens profile now adds one too, and a lens chosen with an earlier build, which has none, still counts.
- A photo with settings, an edit time and no History that doesn't say was saved by an earlier version, which didn't record this. It is unknown.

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

Catalog format 37 adds the field (left out when not set, 26 bytes when set). It doesn't wait for the library's upgrade: an older version that rewrites a record drops the field, and the photo then reads as unknown, which is kept and counted. Earlier versions can't open a library once this one has upgraded it. If another change takes 37 first, this one takes the next number.

Tests cover a table of where settings came from (another app's sidecar, imported or browsed; LightCraft's sidecar marked True, marked False, or without the word; an earlier catalog import; a record of an earlier version; a person's edit; the import look), each with the catalog import alone and after the file was imported first, as an interrupted import run again leaves it. They also cover a lens database refresh before the first edit (going back to Import keeps the correction), History of a new photo through edit, undo, redo and Clear History, an older unedited record across two imports and undo, the field through the log, the snapshot and an older library, the sidecar mark, Duplicate, catalog virtual copies, Synchronize Folder, and lens choices made before this change.

Checks: cargo fmt; clippy -D warnings for catalog and engine (all targets); catalog lib tests; engine lib tests for lightroom, import, sidecar, local, sync, history, convert, lens, undo; mcp tests; the wasm check.

Report: 6885-d8 (pull request #6885, issue #3434)

Branch: claude/6885-d8
Head: cfcd8bc36285154cc75a8559ffaa201947359dee (one commit on claude/6885-d7, 0cc1bbb1fb0c72961f5193bf99ddd76c1c00b95d)
Base: merge base with upstream main 03aa29a7b89ab009828c6075d562c05d5c4b9a1c (no merge of main, as the brief says)
Non-test code against main (merge base, docs and tests excluded): +102 -32 lines, comments included. This round: +48 -8.

Root cause
- Symptom (review finding 1): a person's LightCraft settings that come back from LightCraft's own sidecar are replaced by a later catalogue import with nothing reported.
  Why 1: the import keeps a photo's settings only when edited_here() (History has a step), lightroom_catalog.rs:1825.
  Why 2: the photo has no step, because the file import's read of the sidecar (start_from_file, import/commit.rs:356) calls merge_into, which sets `develop` and `edited` and adds no step (sidecar.rs merge_develop).
  Why 3: the read does not tell our own settings (lc:settings, DevelopPatch::Full, sidecar.rs:300) from another app's (crs:). So the record says "nobody edited this" about settings that exist only because LightCraft saved them from a person's photo.
  The decision at the bottom: the record is written without the fact the import later asks for. The rule is fine, but the writers did not keep it true.
- Findings 2 and 3 have the same cause on two other writers. Duplicate cleared History (convert.rs:1390), so a person's settings had no step. A catalogue copy cloned its master's History (lightroom_catalog.rs:1836), so it had steps nobody made on it. Finding 4 is the same fault in records written before this change: a lens choice with no step.
- Other symptoms of that cause: a sidecar with LightCraft's settings read by Local browse, by Synchronize Folder's import of a new file, or by a retry of the catalogue import's file step. All four go through start_from_file, so one change covers them. Read Metadata from File and Synchronize Folder's read of a changed sidecar already add a step (sidecar_op, develop_op_supplied, sidecar.rs:1977), so they were not affected.
- What earlier rounds had in common: each round added a check, a flag or a special case to the catalogue import (just_imported, promoted, a format marker, FileOnly, one-record batching) and guessed per path whether settings were a person's. d7 replaced the guesses with one rule read from the record. This round makes the rule true where records are written, and adds nothing to the import. No new state, flag or format: the step is ordinary History, and the only code the import gained is two lines that stop a copy taking its master's History.
- Simpler designs considered. (a) Put the step in merge_develop, the one function every reader calls. That does not work: the catalogue import also calls it for the cached packet and then applies the catalogue's own develop text on top, so the step would hold settings the photo no longer has. For an existing record the catalogue import emits no History op, so the step would also be dropped. The catalogue's packet is another app's state. (b) Count a Full read as edited inside the import: that is the special case the brief rules out.

Decisions the brief asks for
1. LightCraft's own settings read back (finding 1). One function, sidecar::list_own_settings, called from start_from_file, the one place a new record reads its file's XMP. That covers file import, Local browse, Synchronize Folder's new files, a rebuilt library and a retry of the catalogue import's file step. The step is called "Settings from XMP". Under it is the Import step (start: true), which holds the import look, as for any first edit. The History panel lists Import and "Settings from XMP"; clicking Import goes back to the import look. Undo: the read is part of the import's one undo step, which removes the photo. A second read of the same sidecar adds no step: merge_develop changes nothing, so merged.develop is false. Read Metadata then adds no op, and Synchronize Folder sees no news (tested). A sidecar whose settings are the import look adds no step (is_edited() is false; As Shot numbers that differ count as the import look, tested). A sidecar with both LightCraft's settings and another app's newer crs: settings: the reader takes lc:settings (sidecar.rs:300, Full wins), so the step is added, which follows what the reader takes.
2. Duplicate (finding 2). A Duplicate of a photo with edited_here() starts with one step, "Duplicate", holding its settings (as a virtual copy has "Virtual Copy", organize.rs:134). A Duplicate of an unedited photo has none, and its History cursor is cleared too: before, a cursor could be left over an empty History. This reads right in the panel: one step, the photo's settings.
3. A catalogue import's virtual copy (finding 3) starts with an empty History and no cursor. Its row gives it what the rule says.
4. An older lens choice (finding 4). Smallest change that loses nothing: edited_here() also counts a photo whose embedded lens has source Chosen. That one line is inside the rule, not in the import. Local browse already treats a chosen lens as an edit (catalog/src/local.rs:137). A What's New sentence would have lost the choice in libraries written since 2026-11-13 (df23d4edb). No released version has the feature, but main builds do.

Every writer of develop settings (grep for writes of `develop`, `edited`, Op::SetDevelop and Op::AddPhoto in catalog and engine, tests left out)
- Slider, Reset, Paste, Sync, Auto Sync, presets, snapshots, version restore, commands, CLI, control channel, MCP (develop_op_with, lib.rs:3157): person; step; right.
- Slider drag live previews and the end of a drag (lib.rs:2731, 3209, 3278, 3290, 3315): person; the drag commits through develop_op, so one step; silent previews add none; right.
- History step / previous / next (develop.rs:2252): person; moves the cursor, no new step; right.
- Clear History (develop.rs:2186): person; keeps one step; right.
- Lens choice (lens_choice.rs:77): person; step (this pull request), and older choices count through edited_here; right.
- Import dialog preset and adjustments (import/commit.rs:1213, 1230): person; step; right.
- Import default preset and import look (import/defaults.rs:182, 188; presets.rs): not a person; no step; it is the import look; right.
- File import / Local browse / Synchronize Folder new file / retry, sidecar or embedded XMP (import/commit.rs:377, start_from_file): LightCraft's own settings count as a person's and get a step when they are more than the import look (this round). Another app's settings: no step. Right.
- Read Metadata from File and Synchronize Folder's read of a changed sidecar (sidecar.rs:1977, sync.rs:1124): person's action; step ("Read Metadata from File"); right. Synchronize Folder's check for news (sync.rs:827), the rename-template photo (import/job.rs:1660) and the prediction for a negative (negative_read.rs:187): copies thrown away, write nothing.
- Auto white balance settle at import (import/commit.rs:1382, 1404): not a person; part of the step it settles; right.
- Duplicate (convert.rs:1390): person's settings; step when the original was edited (this round); right.
- Virtual copy (organize.rs:134): person; "Virtual Copy" step; right (unchanged).
- Catalogue import, new record, existing record, copy (lightroom_catalog.rs:1155, 2010, 2074, 2250): another app; no step; a copy no longer takes its master's History (this round); right.
- Lens refresh after a decoder update (convert.rs:1088), mask attach before segmenting or a mask edit (segment.rs:597, masks.rs:670), the library upgrade's committed copy (library.rs:630): system writes, applied silently with the edit time they had; no step; right.
- Photo Merge: its result is imported (start_from_file), and its Auto Settings and Auto Crop run as commands (steps); right.
- Demo library (demo.rs:69): generated; no step; right.
- Undo / redo: puts settings and History back together; right.

Neighbour list
- File import, Local browse, Synchronize Folder new files, rebuilt library, catalogue file step and its retry: changed (one call in start_from_file). Tested: import, browse, sync.
- Read Metadata from File, Synchronize Folder reading changed sidecars: covered already (own step), second read tested through sync.
- Catalogue import's cached packet (merge_catalog_xmp): not affected, because a catalogue's packet is another app's state and the catalogue's develop text goes on top of it.
- Embedded XMP of a raw or DNG with lc:settings (LightCraft's own DNG): same path, covered. A rendered file's packet has no develop settings (job.rs:1089): not affected.
- Duplicate: changed, tested edited and unedited. Virtual copy in LightCraft: not affected (already a step).
- Catalogue copies: changed, tested with a master whose History cursor was moved back.
- Lens choice from older main builds: changed (edited_here), tested.
- Local records: untouched_local compares with the fingerprint taken after the browse, which includes the new step, so a browsed record stays untouched until changed. looks_unedited (records without a baseline) already needs develop == import look, so a record with the step had failed that before. Not affected.
- Undo and redo: the step is part of the import's or Duplicate's one undo step. Not affected.
- Web worker, GPU, caches: History is not part of a render key. Not affected.
- Presets, copy/paste, sync: they go through develop_op and add their own steps. Not affected.
- Files written by older versions: libraries with LightCraft sidecars read before this change have no step. A rebuild or new import reads them with one. A photo already in a library is not re-read. Main kept such settings at a catalogue import because `edited` was set; d7 and this head replace them. That is the price of the rule for records written before it, and it is in What's New ("a photo you only imported ... takes the catalog's settings").
- Partial failure: the step is added in memory before the import's one commit. A failed commit adds neither the photo nor the step.

What changed
- sidecar.rs: list_own_settings and the SETTINGS_FROM_XMP label. import/commit.rs: one call in start_from_file.
- cmd/convert.rs: Duplicate gives the copy a "Duplicate" step when the original was edited, and clears the cursor.
- lightroom_catalog.rs: a new virtual copy starts with an empty History and no cursor.
- catalog model.rs: edited_here() counts a hand-chosen lens; its doc lists Read Metadata, LightCraft's own settings read back, a catalogue copy and Duplicate correctly (nit 2).
- docs/whats-new.md: a reimport now replaces what an earlier catalogue import gave a photo you didn't edit (nit 1); the new steps; catalogue copies. docs/lightroom-catalog-import.md: the same rule.

Tests (new)
- lightroom_catalog::tests::lightcrafts_own_sidecar_settings_read_into_a_new_library_stay_a_persons_edits: import, browse, and a sidecar of the import look only (with As Shot numbers that differ). Checks the History labels, the Import step's settings, and a later catalogue import (kept and counted, or replaced).
- lightroom_catalog::tests::a_duplicates_edits_stay_a_persons_at_a_catalog_import: an edited and an unedited original.
- lightroom_catalog::tests::a_catalog_copy_of_an_edited_master_takes_a_reimport: the review's probe, with an on-disk library, the import index, and a master whose cursor was moved back.
- lightroom_catalog::tests::a_lens_chosen_before_it_added_a_step_is_kept.
- tests::sync::synchronize_lists_lightcrafts_own_sidecar_settings_of_a_new_file_once: Synchronize Folder imports a new file with LightCraft's sidecar, then a second synchronize adds nothing.
Without the fix (all four parts taken out at once, run): all 5 fail (labels missing, kept 0, "not the master's steps: [Import, Contrast]", preservedExistingEdits 0).
Half-right versions tried:
- No import-look check in list_own_settings: failed at first ("import look only" passed); the test was made stricter (As Shot numbers that differ) and now fails it.
- Duplicate always gives a step: fails ("nothing to keep: [Duplicate]").
- Copy clears History but not the cursor: passed at first; the test now moves the master's cursor and fails it.
- No Import step under "Settings from XMP": not run; the test compares the whole label list.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: ok (one test lint fixed).
- Engine lib tests, RUST_TEST_THREADS=2, filters lightroom sidecar presets import local sync white_balance history lens_choice convert organize: 1359 passed, 0 failed, 2 ignored.
- Catalog lib tests: 621 passed, 0 failed, 5 ignored.
- cargo xtask wasm (wasm32 check of the wasm-safe crates and the web app): ok.
- ui-egui lib tests, filter history: 57 passed, 0 failed.
Not run: cargo xtask ci (full), the whole engine suite unfiltered, layers, parity, assets, a desktop run (no user-visible screen change apart from History labels).

Regression pass over the whole diff (inputs whose result differs from main)
- d7's list (review of d7, 1a to 1g) holds, except: 1c (LightCraft's own settings restored into a new library) is now kept and counted, as on main, and counted as preserved, which main did not do for a record the file step just added (main's just_imported exception, removed in d7). 1d (Duplicate) is kept, as on main. 1e (older lens choice) is kept, as on main. 1g (copy of a LightCraft-edited master) now takes the catalogue's settings on reimport; main kept them (the #3434 symptom).
- New with this round: a sidecar LightCraft wrote for an unedited photo under other defaults (an older process version, or a default preset the new library lacks) differs from the new import look, so it gets a step and a later catalogue import keeps it and counts it. Main kept it too (edited was set). This is the safe side, the count tells the person, and "update existing" replaces it. I kept it because the sidecar does not record the old import look.
- A Duplicate's History panel shows one step instead of none. A catalogue copy's History panel is empty instead of the master's steps.

Outside reader's pass
- "Settings from XMP" and "Duplicate" are plain labels in English; translation lives in craft-i18n (not touched here).
- A person reading What's New learns: edits made in LightCraft stay, LightCraft's own sidecar settings count, a reimport refreshes settings that came from the catalogue.

Where this meets #6980
- #6980 splits merge_into into merge_metadata and merge_settings (sidecar.rs) and reworks the staging in apply_prepared (added.staged, offline looks). This round does not touch merge_into or merge_develop; list_own_settings takes the Merged value that merge_into still returns. The copy branch change (two lines after `p.deleted = false`) and stored_edited do not overlap #6980's hunks. Whoever lands second must keep: (1) stored_edited = edited_here() and packet_on_import_look; (2) the copy branch clearing History and cursor; (3) start_from_file calling list_own_settings after merge_into (if #6980 ever moves start_from_file to merge_metadata plus merge_settings, the call goes after merge_settings with its Merged). Not checked by building the two together.

Thread lines
- PRRT_kwDOU1ac_M7JQY--: true and settled in d7 (no format change; journal.rs matches main). Unchanged here.
- PRRT_kwDOU1ac_M7JQY_C: settled in d7 (packet_edit: a packet with nothing usable leaves the file's look). Unchanged here.
- PRRT_kwDOU1ac_M7JQY_F: settled in d7 for another app's settings. The gap the d7 review named (a retry of a file step that restored lc:settings) is closed here: the retry's file step goes through start_from_file and lists the settings, so they are kept and reported.
- REVIEW: claude/report-6885-d7-review findings 1 to 4 and both nits addressed as above.

Follow-ups (not in this change)
- Read Metadata from File of another app's stale sidecar adds a step (sidecar.rs:1977), so such a photo counts as edited at a catalogue import. It is the person's own action, the same as on main; worth a sentence in the docs.
- A LightCraft sidecar written under other import defaults counts as edited (see the regression pass). If that proves noisy, the sidecar could record the import look it was written with.

Draft PR title
Keep a catalog's edits over older file settings, and only keep your LightCraft edits

Draft PR body
Fixes #3434

Importing another app's catalog into a new LightCraft library could lose the catalog's edits. A photo's own file (its XMP sidecar, or the XMP a raw or DNG holds) usually has older settings than the catalog. The import read those first and then counted them as edits made in LightCraft, so it kept them and dropped the catalog's newer settings.

Now an edit made in LightCraft is one that History lists. The import keeps those settings unless you choose to update existing photos, and replaces all others with the catalog's. Every place that writes develop settings now keeps that true:
- Sliders, presets, Paste, Sync, snapshots, commands, the import dialog's preset and adjustments, and Read Metadata from File already add a History step. Choosing a lens profile now adds one too. A lens chosen with an earlier build, which has no step, still counts.
- Another app's settings read from a photo's file at import, while browsing or by Synchronize Folder add no step, so the catalog's settings replace them.
- LightCraft's own settings read back from a photo's XMP sidecar (a new or rebuilt library, a browse, Synchronize Folder) add a "Settings from XMP" step above the Import step, when they are more than the import look. They are your edits and are kept and reported. Reading the same sidecar again adds nothing.
- A Duplicate of an edited photo starts with a "Duplicate" step, as a virtual copy does. A Duplicate of an unedited photo has none.
- A virtual copy the catalog import adds starts with an empty History instead of its master's, so reimporting the catalog gives it the catalog's newer settings.
- A reimport now also replaces settings an earlier import of the same catalog gave a photo you didn't edit in LightCraft.

A cached XMP packet that gives a photo a develop setting goes on the photo's import look, so a slider its file set and the packet leaves out doesn't stay. A packet with no usable setting leaves the file's look. The catalog format is unchanged.

Tests cover new libraries with sidecars and embedded XMP, browsed photos, retries after an interrupted import, LightCraft's own sidecars read by import, browse and Synchronize Folder (twice), Duplicate of edited and unedited photos, catalog virtual copies on reimport, and lens choices made before this change.

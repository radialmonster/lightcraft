Report: 6885-d9 (pull request #6885, issue #3434)

Branch: claude/6885-d9
Head: c48c85d37 (full: c48c85d3716a74b11618cc681c25246c2fdca2d0)
Commits on claude/6885-d8 (cfcd8bc36285154cc75a8559ffaa201947359dee): cb7e93b1f merges upstream main f5ebd81e2 (its own commit, conflicts in cmd/convert.rs and lightroom_catalog.rs resolved by keeping both sides: main's deleted_at lines and this pull request's History lines); c48c85d37 is the one fix commit.
Base: upstream main f5ebd81e21b2b4211c521389aca3c63daa6ecdfc (merged). No catalog format, look version or render cache number is taken: this round writes no new state into the library.
Non-test lines this round: +127 -43 in crates (comments included), plus docs.

Root cause
- Symptoms (review of d8). Finding 1: a sidecar LightCraft saved for a photo nobody edited (after a rating with auto-write, or Save Metadata to File) is read into a new library as a person's edit, so a catalogue import keeps stale settings and History claims an edit nobody made. Finding 2: a record an earlier build wrote, whose settings came from LightCraft's own sidecar (or a person's edit before History existed), has settings and an empty History, and d8 replaced it at a catalogue import, silently.
- Why 1: the catalogue import decided "keep" from History alone (edited_here, lightroom_catalog.rs stored_edited).
- Why 2: d8 made the file reader add a "Settings from XMP" step whenever the sidecar had lc:settings (sidecar.rs list_own_settings), and a record with an empty History counted as "nobody".
- Why 3: neither the sidecar nor the record said who made the settings. The writer (sidecar.rs sidecar_packet_with) wrote lc:settings for every saved photo, whatever their origin, and an empty History meant both "nobody edited this here" (a record this build made) and "the build that wrote this never recorded it" (an older record).
- The decision at the bottom: provenance was inferred at read time from data that never recorded it, and "not recorded" was folded into "nobody". Next "why" leaves this code (older builds wrote no provenance).
- Other symptoms of the same cause, and whether this change leaves them: a sidecar written by Export Original with sidecar (same writer: covered); a Duplicate of an older record (copied an empty History, read as nobody: covered, it stays unknown); a sidecar of an older build read into a new library (was guessed a person's: now unknown, kept and counted); a record from an interrupted import run again (thread F: the record itself now says, covered). I could not name one this change leaves.
- What the earlier rounds had in common: each added a reader-side check (just_imported, promoted, a format marker, FileOnly, one-record batching, then History presence, then lc:settings presence) that guessed who made settings. This round removes the guess: the writers write it down (the Import step on every new record; lc:edited beside lc:settings), and the one reader (Photo::settings_by, an exhaustive three-way enum) turns "not written" into Unknown, which the import keeps and counts as main did. list_own_settings is gone; start_history_after_read replaces it at the same call site.
- Simpler design considered: the library time mark (edits_tracked_since in the library's preferences). It needs new state, a write at first open, a date comparison against edit times that other writers set (a silent write with an old time, a clock change), and it cannot help with sidecars, which still need their own mark. The start step needs no new state and is ordinary History. Line counts: start step, as done, about +45 -10 non-test lines in catalog model, import commit, catalogue import and Duplicate (the rest of the +127 is the sidecar mark and comments); time mark, estimated, about +60 (preference field and its read/write, first-open stamp, comparison, its doc), not written.

The start step (finding 2), as the brief asks
- When a file's or a catalogue's settings are put on a new record (file import, Local browse, Synchronize Folder's new files, a retry of the catalogue import's file step, the catalogue's own rows, a catalogue virtual copy), its History is the Import step (start: true) holding those settings. Photo::settings_by: a step other than that Import step, or a hand-chosen lens, is Person; the Import step alone, or no step and no edit time, is NoOne; no step with an edit time is Unknown (only older records, and records read from an older build's sidecar).
- History panel: a newly imported photo lists "Import" instead of "No edits yet.". A click on Import gives the settings the photo was imported with (after a catalogue import that replaced them, the catalogue's). The first edit adds its step above it (the existing "first edit adds Import" code sees a non-empty History and adds only the edit). Clear History still keeps one "Cleared History" step, which counts as a person's.
- Cost: one HistoryStep per new photo in the AddPhoto record and the snapshot: the label and the full settings JSON, about 3 KB for a default raw (estimated from the size of lc:settings for the same settings, not measured in a log). In memory nothing: the step shares the settings' Arc. A catalogue import now also writes SetHistory and SetHistoryCursor for an existing record whose History it restarts.
- An older release with such a record: History lists "Import" (start steps exist since format 22); its catalogue import keeps a record with an edit time, as it always did; its first edit adds only its step; its sidecar save removes lc:edited (lc:* is owned and replaced), which this build then reads as unknown.
- Local: a record without a browse fingerprint counts as untouched when its History is only the Import step (catalog local.rs looks_unedited), as it did with an empty History. tests::forget_local::upgraded_catalogs_forget_nothing_at_first fails without that line.

The sidecar mark (finding 1)
- sidecar_packet_with writes lc:edited beside lc:settings at every save: True for Person, False for NoOne, nothing for Unknown (a record that doesn't say must not make a sidecar say). It is an lc: property, so it is owned and replaced (or removed) on every save like lc:settings, and the merge keeps the other app's properties (tested).
- The reader: True and settings more than the import look give Import (the import look) + "Settings from XMP"; False gives the Import step alone; absent (an older build's sidecar) leaves History empty, so the record is Unknown: kept and counted.
- An older release reading the new property ignores it; its save removes it (tested with the owned-property merge).

Table (issue's acceptance criteria, everything written by this build, with and without the file imported first, which is what an interrupted import run again or a browse leaves)
- Another app's sidecar (import, or browse in Local): catalogue's settings, not counted. History: Import (catalogue's settings).
- Our sidecar, lc:edited True: the person's settings, counted. History: Import, Settings from XMP.
- Our sidecar, lc:edited False (finding 1's scenario: another app's settings saved after a rating): catalogue's, not counted.
- Our sidecar without the word (older build): kept, counted, History stays empty (unknown).
- An earlier import of the same catalogue: the newer catalogue's, not counted.
- An older record (settings, edit time, no History; finding 2): kept, counted.
- A person's edit here: kept, counted.
- Import look only (no sidecar): catalogue's, not counted.
All in lightroom_catalog::tests::who_made_a_photos_settings_decides_what_a_catalog_import_keeps.

Neighbour list
- File import, Local browse, Synchronize Folder new files, rebuilt library, catalogue file step and its retry (start_from_file): changed, tested (table, sync test).
- Catalogue import new records, existing records, virtual copies, offline rows: changed (history_at_catalog_settings, history_ops), tested (table, copy test).
- Duplicate: changed (Person: "Duplicate" step; NoOne: Import step; Unknown: empty), tested for Person and NoOne.
- Virtual copy made here: not affected ("Virtual Copy" step, Person).
- Read Metadata from File, Synchronize Folder's read of a changed sidecar: not affected (own step, Person, a person's action).
- Lens choice, first edit, import dialog preset and recipe: not affected (they add steps; with the Import step present they add only theirs). camera_looks test now skips the Import step when checking that History steps hold the preset's profile: the Import step holds the photo's look before the import's preset, as a first edit's Import step does.
- Sidecar writers (Save Metadata to File, auto-write, Export Original with sidecar): changed (lc:edited), tested.
- Embedded XMP of LightCraft DNGs: the same writer is not used for it; a DNG's lc:settings without the mark read as unknown (safe side).
- Undo/redo: AddPhoto carries the step; a catalogue import's SetHistory ops undo with it.
- Web worker, GPU, caches: History is not in a render or cache key. Not affected.
- Presets, copy/paste, sync, CLI, control channel, MCP: through develop_op, unchanged.
- Older libraries and sidecars: Unknown, kept and counted, as main did. Not rewritten.
- Failure part way: the step is part of the record before the import's one commit; a failed commit adds neither.

What changed
- catalog model.rs: HistoryStep::import_start and is_import_start; SettingsBy and Photo::settings_by; edited_here is settings_by == Person; Photo::start_history. local.rs: looks_unedited allows the Import step alone.
- engine sidecar.rs: SidecarData::settings_edited read from lc:edited; the writer's mark; start_history_after_read replaces list_own_settings. import/commit.rs: a file without a sidecar starts History too.
- lightroom_catalog.rs: keep when settings_by is not NoOne; History restarts at the catalogue's settings on records it replaces; SetHistory ops for existing records. cmd/convert.rs: Duplicate by settings_by.
- docs/whats-new.md and docs/lightroom-catalog-import.md: the Import step, lc:edited, and that older photos with settings and no History are kept and counted, with "update existing" to replace them.

Tests
- New: who_made_a_photos_settings_decides_what_a_catalog_import_keeps (the table, 14 runs), a_saved_sidecar_says_who_made_its_settings (mark True/False/absent, the other app's properties kept, an older build's save removes the mark).
- Changed: a_duplicates_edits_stay_a_persons_at_a_catalog_import and a_catalog_copy_of_an_edited_master_takes_a_reimport now expect the Import step instead of an empty History (the copy test also checks the step holds the catalogue's settings); synchronize_lists_lightcrafts_own_sidecar_settings_of_a_new_file_once makes its saved photo a person's edit; d8's lightcrafts_own_sidecar_settings_read_into_a_new_library_stay_a_persons_edits is replaced by the table.
- Without the fix: the new tests use the new API and do not build on d8; each part was taken out instead (half-right versions below), and every one fails a test.
Half-right versions tried (each run, each failed):
- H1 writer marks every photo True (d8's assumption): table (OurSidecarNotEdited) and the mark test fail.
- H2 writer marks Unknown as False: mark test fails.
- H3 reader reads an absent mark as False: table (OurSidecarUnsaid) fails.
- H4 keep only Person (d8's rule, finding 2): table (OlderRecord) fails.
- H5 no Import step for a file without a sidecar: table (ImportLook) fails.
- H6 no History restart after the catalogue's settings: table and copy test fail.
- H7 no SetHistory op for existing records: table fails.
- Local looks_unedited without the Import step allowance: forget_local::upgraded_catalogs_forget_nothing_at_first fails.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: ok (after splitting two helpers out of apply_prepared and the table test for cognitive complexity).
- Engine lib tests, RUST_TEST_THREADS=2, whole suite: 4355 passed, 0 failed, 12 ignored (covers lightroom, import, sidecar, local, sync, history, convert, undo). Re-run after the clippy split with filters lightroom forget_local who_made a_saved_sidecar: 253 passed.
- Catalog lib tests: 626 passed, 0 failed, 5 ignored.
- lightcraft-mcp tests (lib and integration): 116 + 8 passed, 0 failed.
- ui-egui lib tests, filter history: 57 passed, 0 failed.
- cargo xtask wasm: ok (the wasm32 target had to be installed first; the first attempt failed for that reason only).
Not run: cargo xtask ci (full or --quick), layers, assets, parity, the ui-egui full suite (memory), a desktop run or screenshot of the History panel (the only visible change is the "Import" row).

Regression pass over the whole diff against main (inputs whose result differs)
- Catalogue import without update existing, existing record: main kept any record with an edit time. Now kept: Person and Unknown (same as main for every record an older build wrote); replaced: records this build wrote whose History is the Import step alone (another app's settings read from the file, an earlier catalogue import's, our sidecar marked False). This is the issue.
- A record the catalogue's own file step added (main's just_imported exception): main replaced it without counting except via edited; now decided by the same rule (another app's settings replaced; our sidecar True or unmarked kept and counted).
- Every new photo's History lists "Import" (main: empty until the first edit). Visible in the History panel; the first edit's History looks as on main.
- Duplicate: History "Duplicate" (edited original) or "Import" (unedited) instead of empty. Catalogue virtual copy: "Import" instead of the master's steps.
- Saved sidecars carry lc:edited (new property; other apps ignore lc:).
- Lens choice adds a step (from d7/d8, unchanged here).
- Cached packet on a non-kept record goes on the import look (d7/d8, unchanged here).
- Rules added this round and their edge cases: settings_by's Unknown needs an edit time and no step (a record with no edit time and no step is NoOne: its settings are the import's; tested by the ImportLook row after the step is removed in H5). The Import step is recognised by start flag and label together; an older catalog's unmarked "Import" edit stays an edit (unchanged rule from #4203).

Outside reader's pass
- What's New says in plain words: History starts with an Import step; LightCraft's sidecars say whether you edited; photos from earlier versions with settings and no History are kept and counted, and "update existing photos" replaces them.
- "Settings from XMP", "Import", "Duplicate" are English labels; translations live in craft-i18n.

Thread lines
- PRRT_kwDOU1ac_M7JQY-- (format collision): settled in d7 (no format change). This round merges main (format 36, look 43, render cache 107 on main) and takes no number: nothing new is stored in the format.
- PRRT_kwDOU1ac_M7JQY_C (a packet with no usable edit resets the photo): settled in d7 (packet_edit), unchanged; the table's rows also check a catalogue whose settings are text, and the copy test the cached packet.
- PRRT_kwDOU1ac_M7JQY_F (interrupted import window): d7 made the file and catalogue steps one log record (a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry, still passing). This round persists the import provenance in the record itself, as the thread suggests: a file-step record that survives alone says nobody made its settings (Import step) or that it doesn't know (older sidecar), so a retry replaces or keeps-and-counts accordingly; the table runs each origin with the file imported first.
- REVIEW (claude/report-6885-d8-review): finding 1 fixed at the writer (lc:edited); finding 2 fixed with the Import step and Unknown kept and counted; both nits fixed (docs and the reader's doc comment no longer say every lc:settings is a person's).

Follow-ups (not in this change)
- Read Metadata from File of a sidecar marked False still adds a step, so the photo counts as edited at a catalogue import (a person's action, as on main). It could carry the mark through instead.
- Records other new-record writers make with an edit time and no step (if any remain outside start_from_file and the catalogue import; I found none in engine) would read as Unknown: kept and counted, the safe side.
- The Import step's settings are stored in full per photo (about 3 KB); a compact stored form of a step equal to the photo's settings would remove that cost.

Draft PR title
Keep a catalog's edits over older file settings, and record who edited a photo

Draft PR body
Fixes #3434

Importing another app's catalog into a new LightCraft library could lose the catalog's edits. A photo's own file (its XMP sidecar, or the XMP a raw or DNG holds) usually has older settings than the catalog. The import read those first and then counted them as edits made in LightCraft, so it kept them and dropped the catalog's newer settings.

The import now asks who made a photo's settings, and the library and the sidecar write that down where the settings are written. What is not written down is unknown, and unknown settings are kept and counted, never replaced silently.

How a photo says who made its settings:
- History starts with an Import step as soon as an import, a browse, Synchronize Folder or a catalog import puts settings on a new photo. That step alone means nobody edited them in LightCraft.
- Every change a person makes adds a step, as before: sliders, presets, Paste, Sync, snapshots, commands, the import dialog's preset and adjustments, Read Metadata from File, Clear History. Choosing a lens profile now adds one too, and a lens chosen with an earlier build, which has none, still counts.
- A photo with settings and no History at all was saved by an earlier version, which didn't record this. It is unknown.

What a catalog import does with an existing photo, unless you choose to update existing photos:
- A person's edits are kept and counted in preservedExistingEdits, as before.
- Unknown settings are kept and counted too, as before, so you can import again with "update existing photos" if the catalog's settings are the ones you want.
- Everything else takes the catalog's settings: another app's settings read from the photo's file, LightCraft's settings nobody edited, and settings an earlier import of the same catalog gave. Importing the catalog again now gives the newer settings. History then starts at the catalog's settings, so going back to the Import step gives them.

XMP sidecars:
- A sidecar LightCraft saves now says, beside its settings, whether a person edited them (lc:edited, True or False). It is replaced at every save like the settings, and other apps' properties in the sidecar stay.
- Settings a person edited, read back into a new or rebuilt library (import, browse, Synchronize Folder), are listed in History as "Settings from XMP" above the Import step and stay your edits. Settings nobody edited get the Import step alone. A sidecar saved by an earlier version, without the word, leaves the photo unknown.
- A photo whose record doesn't say who made its settings writes no word, so a sidecar never claims more than the library knows. An earlier version's save removes the word with the settings.

Other records:
- A Duplicate of an edited photo starts with a "Duplicate" step; of an unedited one, with the Import step; of an unknown one, with no History.
- A virtual copy the catalog import adds starts with the Import step, not its master's History.
- A cached XMP packet that gives a photo a develop setting goes on the photo's import look, so a slider its file set and the packet leaves out doesn't stay. A packet with no usable setting leaves the file's look.

The catalog format is unchanged: the Import step is an ordinary History step. It costs one stored step per new photo. Local photos with only the Import step still count as untouched.

What you see: a newly imported photo's History lists "Import" instead of "No edits yet.".

Tests cover a table of where settings came from (another app's sidecar, imported or browsed; LightCraft's sidecar marked True, marked False, or without the word; an earlier catalog import; a record of an earlier version; a person's edit; the import look), each with the catalog import alone and after the file was imported first, as an interrupted import run again leaves it. They also cover the sidecar mark at save, over another app's sidecar and after an earlier version's save, Duplicate, catalog virtual copies on reimport, Synchronize Folder, and lens choices made before this change.

Checks: cargo fmt; clippy -D warnings for catalog and engine (all targets); catalog and engine lib tests (all); mcp tests; ui-egui History tests; the wasm check.


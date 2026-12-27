Report: 6885-d11 (pull request #6885, issue #3434)

Branch: claude/6885-d11
Head: f497c527d7d43778369eb9d16385d2d69ed23832, on claude/6885-d10 5d5aefe742488e62d72ff86f82f758c567aebadb
Base: upstream main 5c895eda8 (merged in d10). No merge of main this step: the head merges with today's upstream main (a8072088c) without conflict, and main's newest catalog format is still 36, so 37 stays free.
Commits: two, not one. 8ae105b01 is the fix and the two tests the brief asks for. f497c527d adds one more test, found by the half-right pass after the first push; it is a second commit because the rules forbid force-pushing. They can be squashed on merge.

Root cause
- Symptom (finding 1 of claude/report-6885-d10-review): Other/copy.ARW has a lens profile chosen by hand. A catalog row names Photos/test.ARW, which has the same bytes and a sidecar with Exposure +1 and Contrast +30. The catalog has only a cached packet with Exposure -0.5. After the import, Contrast stays 30. After a second import, the photo's old settings are kept and counted in preservedExistingEdits.
- Why 1: packet_on_import_look (lightroom_catalog.rs:2226) skips a record that edited_here() calls a person's. On re-import, stored_edited (1860) is settings_by != NoOne, which is true.
- Why 2: the new record says settings_by == Person, but it has no History step and carries the word (settings_by_no_one, set at 2216).
- Why 3: settings_by (catalog model.rs:858) checked embedded_lens.source == Chosen before the record's word. The matching-bytes record copies duplicate.embedded_lens (lightroom_catalog.rs:1915), Chosen included, because the lens is a fact of the bytes.
- The decision at the bottom: a lens fact was ranked above the record's own provenance. That lens fact is a leftover from the days when provenance was guessed. It exists only for records written before choosing a lens added a History step, and those records never carry the word. Copying the lens is correct: a render of those bytes needs the profile. Reading it as provenance is the mistake.
- Other symptoms of the same cause: any record that has the word and inherits or keeps a Chosen lens without a step. I looked for other ways to reach that. Duplicate copies the word and lens together and adds its own step for a person's record, so it is consistent. A catalog virtual copy gets the word, and the master's Chosen lens would make it Person under the old order: same cause, fixed by the same change. A file import whose probe returns no Chosen lens (probe.rs:273 gives only File or Database) is not affected. A lens choice made here adds a History step, which outranks the word.
- Other facts copied between records that a caller reads as "a person did this": settings_by reads history, settings_by_no_one, embedded_lens and edited. History is never copied to a new record (matching bytes: Photo::new; catalog copy: cleared). edited is not copied to a matching-bytes record (Photo::new). The word itself is copied only by Duplicate, where it is right. convert.rs:1397, develop.rs:2212, sidecar.rs:1363 and lightroom_catalog.rs:1860/2226 all read through settings_by. I found none left.
- Earlier rounds: this is the last place where a reader still used a guess (a data fact) ahead of the stored provenance. The change ranks provenance first in the one reader, so no reader needs to know which facts are copied. It removes a precedence, not adds a check.

What changed
1. Finding 1 (crates/catalog/src/model.rs settings_by). The order is now: a History step, then the record's word, then a Chosen lens (records from earlier versions only), then the edit time. The doc comments of settings_by and SettingsBy::Person say this (nit 2).
2. Nit 1: RemovePhoto + AddPhoto is kept. New test repairing_an_older_records_word_keeps_its_albums_stack_versions_and_selection. It builds two libraries that differ only in whether the record carries the word, so only one needs the repair. It checks that photos (word aside), albums with their manual order, the stack (collapsed), versions, keywords, the flag and the selection come out the same as without the repair and as before the import, and that undo restores the whole library snapshot. The flag can't differ by construction: the import's SetFlag from the catalog row follows the repair. A half-right repair that resets the flag still passes, and that is correct.

Neighbour list
- settings_by readers: Duplicate (convert.rs:1397), Clear History (develop.rs:2212), the sidecar writer (sidecar.rs:1363), stored_edited (lightroom_catalog.rs:1860), packet_on_import_look (2226), edited_here callers. They change only for a record with the word and a Chosen lens and no step: now NoOne, as the issue asks.
- Writers of the word: start_from_file (commit.rs:372), the sidecar reader (sidecar.rs:704), the catalog import (2216) and Duplicate (copied). Not affected.
- Lens writers: lens choice adds a step (covered, lens_choice tests). lens_ops (refresh, Reload, relink) adds no step and never writes Chosen. Not affected.
- Storage, snapshot, log, format 37, older libraries and older releases: no field changed. Not affected.
- Web, GPU and caches: provenance is in no key. Not affected. Wasm check run.
- cfg(windows), cfg(target_os = "macos") and cfg(target_arch = "wasm32"): no signature, type or field changed. A whole-repository search for settings_by and SettingsBy found no use under cfg.

Tests
- a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders: new case "same bytes, lens chosen". The lens is set on the other photo, the catalog is imported, then imported again. Both times: the new record carries the Chosen lens, is not edited_here, has the packet's Exposure and the import look's Contrast, and preserved is 0. It fails with the old order (tests.rs:786, "nobody here edited the new record").
- a_lens_chosen_by_an_earlier_version_is_a_persons_but_a_copied_one_isnt (lens_choice.rs): an older record with a Chosen lens and no step is Person, with or without an edit time; the same record with the word is NoOne. It fails with the old order and with the lens rule dropped.
- repairing_an_older_records_word_keeps_its_albums_stack_versions_and_selection: see nit 1.
- Half-right versions tried (one build, switched by an environment variable, removed afterwards):
  old order: the cached-packet test and the lens test fail.
  Lens rule dropped altogether: all 401 tests in the filtered set passed, so I added the lens test (second commit), which fails.
  Repair drops versions: the repair test fails.
  Repair resets the flag: passes, as explained under nit 1.

Checks run
- rustup update stable: rustc 1.101.0. cargo +stable clippy -p lightcraft-catalog -p lightcraft-engine -p lightcraft --all-targets -- -D warnings: ok, after the last change.
- cargo fmt --all --check: ok. git diff --check over the two commits: ok.
- cargo test -p lightcraft-catalog --lib, RUST_TEST_THREADS=2: 627 passed, 0 failed, 5 ignored (after the fix commit; the second commit touches engine tests only).
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lightroom_catalog convert lens_choice lens_refresh history duplicate: 402 passed, 0 failed, on the final head.
- cargo xtask wasm: ok, after adding the wasm32 target to the image.
Not run: the full engine suite, the ui-egui suite (memory; no change there), mcp tests, cargo xtask ci, a desktop run (no visible change), Windows and macOS builds (no cfg code touched).

Maintainer findings of 12-27 16:18, checked on this head
- Format number: main's newest is 36 (upstream journal.rs FORMATS, a8072088c). This branch takes 37 with its row, constant and v37 fixture. The catalog tests_format_version tests passed above.
- A packet with nothing usable must not reset: a_cached_packet_starts_from_the_import_look_only_over_the_files_own_settings and a_later_catalog_row_with_only_metadata_in_its_packet_keeps_the_earlier_rows_settings (Contrast2012="abc" and other non-numeric cases) passed in the filtered set.
- An interrupted import on an older library: a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry (Older::No, UpgradedAtOpen, Deferred) and who_made_a_photos_settings_decides_what_a_catalog_import_keeps (every origin with the file imported first) passed in the filtered set.

Thread lines
PRRT_kwDOU1ac_M7JQY--: The pull request takes catalog format 37, the next free number after main's 36, with its own row, fixture and guards. If another pull request lands 37 first, this one moves to the next number.
PRRT_kwDOU1ac_M7JQY_C: A packet counts only when it gives the photo a usable develop setting. A packet whose only adjustment holds no number leaves the file's look and counts no edit; the non-numeric cases are tested and pass on this head.
PRRT_kwDOU1ac_M7JQY_F: Who made a photo's settings is now stored on the record itself. A record the file step saved alone says nobody made its settings, so a retry after a lost catalog step replaces them. The cut-short test runs on a library upgraded at open and on one whose upgrade was put off, and passes on this head.
REVIEW: The record's own word that nobody made its settings now outranks a lens profile copied onto it from a photo with the same bytes, so such a record takes the catalog's packet on its import look, on the first import and on later ones. A lens chosen with an earlier version still counts as an edit. A test also shows that the record repair keeps albums, their manual order, stacks, versions, keywords, flags and the selection, and undoes cleanly.

What's New: unchanged. It already says a photo "with a lens profile you chose" keeps its edits. That is still true: a choice made here adds a History step, and one from an earlier version still counts.

Draft PR title
Keep a catalog's edits over older file settings, and record who edited a photo

Draft PR body
Fixes #3434

Importing another app's catalog into a new LightCraft library could lose the catalog's edits. A photo's own file (its XMP sidecar, or the XMP a raw or DNG holds) usually has older settings than the catalog. The import read those first and then counted them as edits made in LightCraft, so it kept them and dropped the catalog's newer settings.

The import now asks who made a photo's settings, and the library and the sidecar record the answer where they write the settings. When the answer is missing, the settings count as unknown, and unknown settings are kept and counted, never silently replaced.

How a photo says who made its settings:
- When an import, a browse, Synchronize Folder or a catalog import gives a photo settings, its record says nobody here made them (a new field, catalog format 37). History stays empty until the first edit, as before.
- Every change a person makes adds a History step, as before: sliders, presets, Paste, Sync, snapshots, commands, the import dialog's preset and adjustments, Read Metadata from File, Clear History. Choosing a lens profile now adds one too. A lens chosen with an earlier build, which has no step, still counts as an edit. A lens profile a new record copies from another photo with the same bytes does not, when the record says nobody here made its settings.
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
- lens choices made before this change, and a chosen lens copied to a new record of the same bytes, imported twice.

Checks: cargo fmt; clippy -D warnings with the newest stable for catalog, engine and the desktop app (all targets); catalog lib tests; engine lib tests for the catalog import, convert, lens choice and refresh, History and Duplicate; the wasm check.

Follow-ups (not in this change)
- update_existing on a record a person edited replaces develop but keeps History, whose last step then holds the person's old settings (lightroom_catalog.rs:2128; main does the same).
- The record repair writes the whole record once more in the log. An op that carries only the word would be leaner (review of d10, question 1); the current form is correct and tested.

6885-d7: pull request #6885, redesign after the root review (FIX)

Branch claude/6885-d7, head 0cc1bbb1fb0c72961f5193bf99ddd76c1c00b95d.
Base: claude/6885-d6 ee5b4ed3d (the PR head), plus a merge of upstream main 03aa29a7b as its own commit (efc1b50f3), then the redesign (0376091be) and a follow-up commit (0cc1bbb1f).

Merge of main (efc1b50f3). Conflicted files: crates/catalog/src/journal.rs, crates/catalog/src/tests_format_version.rs, crates/engine/src/lightroom_catalog.rs, crates/engine/src/media/tests.rs, docs/catalog-persistence.md. Main took formats 34 (stated defaults) and 35 (bokeh), so the merge moved the branch's white balance marker to 36 with a FORMATS row. The merge commit was not built or tested on its own: format 36 has no fixture there, so main's fixture guard would fail on that commit alone. The next commit removes the marker, so the branch head has no format change.

Root cause

Symptoms: (a) a catalogue's newer edit lost to the settings a photo's own XMP sidecar or embedded XMP gave it, and counted as a preserved edit (#3434, root review findings 1 and 2, maintainer note 3: a retry after an import cut short); (b) a cached packet merged onto the file's sliders, so a slider the file set and the packet leaves out stays (findings of earlier rounds, root review finding 3: a virtual copy); (c) a packet with nothing usable treated as an edit (maintainer note 2).

The chain of "why":
1. The import keeps the library's settings when stored_edited (main lightroom_catalog.rs:1823, `stored_edited = id.edited.is_some()`; keep_develop at :1935).
2. `edited` is set by a read of the file's XMP exactly as by a person's edit: sidecar.rs:496 (`p.edited = Some(now)` in merge_into), reached from every file import and every Local browse.
3. So the import asks a field that does not say who changed the settings. The packet merge has the same gap: merge_catalog_xmp applies the partial onto whatever develop the record holds (sidecar.rs:486, apply_partial(&p.develop, ...)), not knowing whether that is the file's.
4. The answer is already on the record: every change a person makes adds a History step (lib.rs:3159-3167 for every develop_op, so sliders, Reset, Paste, Sync, Auto Sync, presets, snapshots and commands; import dialog preset and adjustments import/commit.rs:1217-1235; Clear History keeps one step, cmd/develop.rs:2182-2187; trimming keeps the newest 200, catalog lib.rs:101-105; a virtual copy gets its own step, cmd/organize.rs:134). A file read or a catalogue import adds none (root review probes: history 0 in all three; grep of PushHistory/SetHistory in engine). History exists since format 1 (git log -S over crates/catalog finds it in the first commit), so older libraries answer the same.
The next "why" (why the import guessed from context instead) leaves the code: the PR answered it path by path.

Other symptoms of the same cause: the Local white balance marker (format 34/36) existed only to keep the whole-record untouched_local fingerprint usable as a stand-in for "develop not changed"; the one-record batching existed only so a retry would not see the file step's settings as edits. Both go away with the cause.

What the rounds had in common: each added a per-path stand-in (made_by_import, promoted_untouched, untouched_local, still_file_only, catalog_cropped, FileOnly, restored_file_only, StartState.file_only, XmpShape.file_only and catalog_crop, a format, a batching rule) and each review found the next path the stand-in missed (metadata-only row, matching-bytes original, untouched cropped row, restored state, earlier File > Import, rated Local record, virtual copy, retry). The fix is one rule on the record.

Step 1 of the brief, checked: History answers for every path but one. A lens profile chosen in the Optics panel (cmd/lens_choice.rs:75) set the develop settings and edit time with no History step. That change now adds its step (with the Import start step on a first edit, as lib.rs does), so the rule holds; no format and no mark were added. Paths checked: history cleared (one step kept), trimmed (newest kept), Reset (a step), undo to the start (the whole record goes back, history included: correctly the file's), presets at import (import dialog preset adds a step; the default preset is the import look, no step), sync and Auto Sync (develop_op), automation, CLI and MCP (the same commands), an older version's library (History since format 1), virtual copies (own step; a catalogue copy clones its master's History), snapshots (set_develop). Not covered: Duplicate as a new file (cmd/convert.rs:1390) clears History on a copy that keeps edited settings; see follow-ups.

What changed (redesign, 0376091be and 0cc1bbb1f)
- catalog model.rs: Photo::edited_here(), `!history.is_empty()`, the one answer, documented.
- lightroom_catalog.rs: stored_edited = edited_here() for every record alike (new, promoted, Local, earlier File > Import, retry, earlier catalogue import, copy). The preserved count no longer needs its just-imported exception. packet_on_import_look: a packet that gives a usable develop setting, over settings no person changed, goes on the import look (back_to_file_import_look) before it merges. The packet test (packet_edit) is main's library_row_start closure, now one function that both use: a packet with nothing usable after filtering (a caption, a nonnumeric slider, a deferred value) is no edit and the file's look stays (note 2).
- cmd/lens_choice.rs: the choice adds its History step.
- Removed from the PR: made_by_import, promoted_untouched (import types/commit), untouched_local use in the import, still_file_only, catalog_cropped, FileOnly, Staged/restored_file_only, StartState.file_only, XmpShape.file_only and catalog_crop, format 34/36 (Op file_fact fields, following_baseline, omit_deferred_file_facts, its docs and tests), one_log_record batching in lightroom_job.rs, and the media/session.rs and convert.rs edits for file facts.
- Line counts, non-test code: before (PR vs its base aed1672) +257 -44 in 10 files; after (branch vs main) +59 -29 in 3 files. All files: before +1035 -61; after +754 -36 (mostly the PR's tests, kept).
- Docs: lightroom-catalog-import.md says what an edit is (a change History lists); whats-new.md drops the format section and says a rated or labelled photo takes the catalogue's settings and that a lens choice adds a History step. catalog-persistence.md is main's again.

Neighbour list (users of "did a person change the settings", and paths writing develop settings)
- Catalogue import keep_develop and preserved count: changed.
- Catalogue import packet merge for library photos, staged new records, matching-bytes originals, offline records and virtual copies: changed (packet_on_import_look reads the row's starting photo's History: a copy has its master's).
- Settings text rows: not affected; at_text_defaults already resets the text paths (main). updateExisting with a person-edited photo: not affected (no reset when History has steps, main's merge).
- library_row_start (#6298) and AddedRecords::staged: covered; an edited later row restarts from the stored state, and a packet over file-only settings now goes on the import look, so every edited row is the whole edit for library and staged records alike.
- Untouched rows: not affected (their packet's develop is dropped; reset only for !untouched).
- Lens choice: changed (History step). Lens refresh (convert.rs:1088), mask refresh (segment.rs:597, masks.rs:670), library upgrade (library.rs:630), interaction cancel: system writes, no person change, not affected.
- Is_edited, untouched_local (Local forgetting), lens refresh's skip of edited photos: ask other questions (look differs, record untouched), not affected.
- Earlier catalogue import's settings (no History): now replaced by a reimport without updateExisting; edits made in LightCraft since are kept. This is a behaviour change from main, matching the doc's "Existing LightCraft edits are preserved".
- Retry after an import cut at any save: covered by test (cut after each record).
- CPU/GPU/web worker, caches: not affected (no render or cache key change). CLI, control channel, MCP: same engine path.
- Undo: the import stays one undo step; a lens choice and its History step are one batch.
- Failure part way: the import's batch is atomic; nothing new can fail.

Where this meets #6980 (claude/6980-d7): both change apply_prepared around the XMP read (`let mut read_xmp = false;` and the `before` profile in the merge). 6980 fits an offline record's look and tracks the kept profile there; the reset here runs before that block and puts the import look on (file_import_look). The later of the two to merge needs to run the offline look fit after this reset; a textual conflict is likely at that spot.

Tests
- Kept from the PR, behaviour: a_new_library_takes_the_catalog_develop_over_the_files_own_xmp, a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders (now also "imported before" = root finding 1, "browsed, rated" = finding 2), a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry (now cuts after every record the import saved, for all three library kinds), an_untouched_browsed_photo_takes_the_catalog_develop_over_its_sidecars, an_edited_browsed_photo_with_its_original_offline_keeps_its_edit.
- Changed to main's #6298 rule (an edited later row is the whole edit): a_cached_packet_after_untouched_rows_takes_neither_their_crop_nor_the_files_sliders (was ..._keeps_the_crop_..., which expected an untouched row's crop to stay under a later edited row; main's library_row_start already gives the opposite), and a_cached_packet_starts_from_the_import_look_only_over_the_files_own_settings (the after-an-edited-row case now expects the last row alone; adds the nonnumeric Contrast packet = note 2, with no edit counted).
- New: a_virtual_copys_packet_doesnt_keep_its_masters_file_sliders (finding 3); lens_choice test asserts the choice is in History.
- Removed, they pinned only the removed bookkeeping: the format 34 file_fact tests in catalog tests_format_version.rs and tests_local.rs, persist.rs a_white_balance_read_does_not_hold_back_saves_while_the_upgrade_is_deferred, media/tests.rs a_decode_learning_the_as_shot_white_leaves_a_browsed_raw_untouched, and the field edits in the other test files.
- Fixtures: six tests in lightroom_catalog/tests.rs set an edit time to stand for a LightCraft edit; they now also add the History step such an edit has (helper edited_here). They passed either way in the runs below.
- Without the fix (lightroom_catalog.rs and lens_choice.rs reverted to main, tests kept): 8 failed: the three cached-packet tests, the retry test, the new-library test, the virtual copy test, the untouched browsed test, the lens choice test.
- Half-right versions tried: (a) History rule without the packet reset: 4 failed (cached-packet tests, virtual copy). (b) reset on any packet, without the usable-edit test: 2 failed (the note 2 case, and main's a_later_catalog_row_with_only_metadata_in_its_packet_keeps_the_earlier_rows_settings). (c) reset with the old predicate edited.is_some(): 8 failed. (d) an extra sentinel filter in packet_edit was not caught by any test; it was redundant (the reader drops deferred values, crs.rs:305) and was removed rather than kept unguarded.
- Changed-condition review: stored_edited now differs from main for (1) a photo with an edit time and no History (file read, earlier catalogue import, an old lens choice): now replaced, which the issue asks for, and (2) a photo with History but no edit time (Go to the Import step): now kept, the safe side. The preserved count differs from main only through (1) and (2).

Checks run (RUST_TEST_THREADS=2): cargo fmt --all --check: ok. cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -D warnings: ok (first run found apply_prepared over the complexity limit; the rule moved into its own function). cargo test -p lightcraft-engine --lib with filters lightroom sidecar presets import local white_balance wb history lens_choice: 1214 passed, 0 failed, 2 ignored (covers lightroom_catalog and lightroom_job). cargo test -p lightcraft-catalog --lib: 621 passed, 5 ignored (run before the follow-up commit, which changed no catalog code). cargo xtask layers: ok.
cargo xtask wasm: ok (after adding the wasm32 target here). cargo xtask parity: ok (a first run hit a 15-minute limit while building; the second finished).
Not run: the merge commit alone; the full engine suite; ui-egui and mcp suites; cargo xtask ci --quick as a whole.

Follow-ups
- cmd/convert.rs:1390: Duplicate as a new file clears History on a copy whose settings are the original's edits; a catalogue import that later names the copy's path would take them for the file's. Give the copy a step as a virtual copy gets (cmd/organize.rs:134).
- A reimport of a catalogue without updateExisting now replaces settings an earlier catalogue import gave (no History). Worth a line in the release notes if the maintainer wants it called out separately.

Threads
PRRT_kwDOU1ac_M7JQY--: The format marker is gone: whether a person changed a photo's settings is now read from its History, so a white balance read needs no format and the library stays at main's format.
PRRT_kwDOU1ac_M7JQY_C: A packet counts as an edit only when something usable is left after filtering (one function, also used by the row-start rule); otherwise the file's look stays and nothing is counted. Test: the nonnumeric Contrast case in a_cached_packet_starts_from_the_import_look_only_over_the_files_own_settings.
PRRT_kwDOU1ac_M7JQY_F: The retry no longer depends on how the log is grouped: a photo the file step added has no History step, so a retry gives it the catalogue's settings whichever save was lost. The one-record batching is removed, and the retry test now cuts after every record, on a current, an upgraded-at-open and a deferred-upgrade library with a country code.
REVIEW: The repeated-row case (caption row, then a packet) and the other paths the reviews found now go through one rule, the photo's History, instead of per-path flags; tests cover the caption row, an earlier File > Import, a rated Local record and a virtual copy.

Draft PR title: Catalogue import: take the catalogue's settings over those a photo has only from its own file

Draft PR body:
Importing a catalogue gave a photo the settings its own file held (an XMP sidecar or embedded XMP, such as a merged HDR DNG's) instead of the catalogue's newer ones, and reported them as edits kept. The import took any photo with an edit time for one edited in LightCraft, and reading a file's XMP sets that time too.

The import now asks the photo's History: every change made in LightCraft adds a step, and reading a file or a catalogue adds none. A photo whose History lists a change keeps its settings unless "update existing" is chosen; any other photo, whether just imported, browsed in Local, rated or labelled, imported earlier, or a virtual copy of such a photo, takes the catalogue's settings and is not counted as kept. A cached XMP packet that gives such a photo a setting goes on its import look, so a slider the file set and the packet leaves out doesn't stay; a packet with nothing usable leaves the file's look. Choosing a lens profile now adds a History step, as other edits do.

No catalog format change. An import cut short and retried gives the same result whichever save was lost.

Tests: catalogue import into a new library (sidecar, DNG, merged DNG), cached packets after caption, untouched and edited rows, an earlier File > Import, a rated Local record, a virtual copy, a packet with nothing usable, a retry cut after each save on current and older libraries, and the lens choice in History.

Checks: cargo fmt, clippy -D warnings on the engine and catalog crates, engine tests for the catalogue import, sidecars, presets, import, Local, white balance, History and lens choice, the catalog crate tests, cargo xtask layers.

Fixes #3434

Reviewed: 6d255b07b82f0439c799cd1c22b646c7a0e02efb
Verdict: NOT CLEAN

Review of pull request #5593 at claude/5593-d7 against merge base fe6ee4a86 (upstream main). I read the whole diff, then the newest commits (merge 6ddbd24e5 and fix 6d255b07b) closely.

Neighbour list (made before reading the author's report)
- Records whose stored content hash is not the hash of their own file's bytes even though nobody changed the file: Copy as DNG records from released versions (raw's hash on a DNG path, no dng_origin), records of today's Copy as DNG (dng_origin alias), Duplicate's ":dup<id>" hashes, records made by the other-catalog import from a duplicate's hash, Reload/relink/Find Missing updates, preview recovery.
- What Photo.imported means across versions: UTC (releases up to and including v0.9.1, before da275f9c6) and then local civil time; whole seconds; spring-forward gap and fall-back hour; FAT/exFAT 2 s times; network clocks; cp -p and restores; Copy/Move keeping the source's time; files written just before an in-place import (Edit In renders, exports added to the library, tethered Auto Import).
- Readers of the content index: prepare (check_holders, promote_browsed, known sidecars, duplicate verdict, restore checks), commit (existing_hashes -> holder_now), preview (scan.rs seen_hash), sync's import step, Auto Import, other-catalog import, Edit In (prove_match, gone_copy_for, reused_copy, not_added_reason, photo.reload of changed copies).
- Threads: the window's thread runs commit, Edit In (photo.editExternal is executed from menus/files.rs:299) and its synchronous library.import, and control-channel queries such as library.importPreview; workers run prepare and the preview.
- Undo (merge_undo of Edit In), virtual copies sharing a file, Recently Deleted (onDeleted restore/skip/fresh), Find Missing, web (wasm: Unknown), two sessions on one library (memo is per session).
Compared with the author's list: it has no entry for records whose stored hash was never the file's hash (released Copy as DNG records), and none for Edit In's handling of a missing copy with virtual copies against main.

Findings

1. (High) A library made by a released version with Copy as DNG gets a second record for every raw imported again. crates/engine/src/import/held.rs:194-207 (holds_it) and :129-152 (holds).
Released versions (v0.9.1, crates/engine/src/import.rs:1315-1327 at that tag) stored the raw's content hash on a photo whose file is the DNG they wrote, with no dng_origin; main still knows these records (import/job.rs:531, UnverifiedDngPath) and treats the hash as the raw's alias. holds_it only skips the check when stored_hash(p) differs from the matched hash, which is true for today's records (dng_origin alias) but not for these: the matched hash is the stored hash. The DNG was written after the import started, so its modification time is never 2 s before imported; it is read, its bytes are not the raw's, Holds::No, and the raw is imported as a new photo (Copy as DNG makes a second DNG) while the old photo is listed in changed. The preview offers the whole card as new. Every new session reads every such DNG again.
Probe (temporary test, not committed): a record shaped as v0.9.1 leaves it (DNG file at its path written after imported, content_hash = the card file's hash) and the card file imported again. This head: {"changed":[1],"imported":[2]}, preview duplicates=0. Main (fe6ee4a86, same test): {"duplicates":[{"existing":1,"reason":"content"}]}, preview duplicates=1.
Scenario: a person who used Copy as DNG on an earlier release re-inserts a card (or runs Auto Import on its folder) to pick up new shots: every photo already in the library is imported a second time, without its edits, ratings or keywords.
Root-cause fix: the rule's premise, "a stored hash is the hash of that photo's file as read", is false for these records. holds_it must take such a record at its word as main's index does for today's alias: a DNG-format photo without dng_origin matched by a file that is not a DNG (pass the matched file's format to holder from prepare, the preview and commit) is the conversion alias and counts. Test: the probe above with the expectation reversed, in the preview and the import, and the same with a raw that does not match (still imported).

2. (Medium) Edit In again with unchanged edits reads the edit copy on the window's thread. crates/engine/src/cmd/convert.rs (edit_copy_inner: s.execute("library.import", ...) after export) with import/job.rs check_holders using Reading::on_worker and import/job.rs:2023-2028 noting only copies the import wrote.
The render is written just before it is imported in place, so the copy's modification time is within 2 s of its imported and never counts as unchanged; it is not noted in the memo (added in place). The next Edit In whose render matches that copy reads the whole copy (a full-size 16-bit TIFF or PSD) on the window's thread, once per session; main reads only the render it probes. The author's own measurement says so ("again with the copy unchanged 1 read") and lists it as a follow-up; it is behaviour this pull request adds, and the brief requires no read on the window's thread for Edit In. The same holds for any file added in place right after it was written (exports added to the library, tethered Auto Import), on worker threads there.
Root-cause fix: the memo has no record of what an in-place import read because the probe's hash carries no stamp. Take the file's stamp before the probe reads it and compare it after; when they agree, note the file with that hash (in place as well as copies). Edit In's copy is then known and the repeat reads nothing. Test: Edit In twice with unchanged edits, content_memo.reads() unchanged by the second.

3. (Medium) Edit In refuses where main opened the editor: an edit copy whose file was deleted and that has a virtual copy. crates/engine/src/cmd/convert.rs gone_copy_for (requires the copy to be the file's only record) and the held-path rule ("taken") in edit_copy_inner; test expectations at crates/engine/src/tests/xmp.rs:4572-4577 (cases with 1 or 2 virtual copies and the file gone -> Expect::Missing).
With the master kept or removed for good, main wrote the unchanged render at the copy's vacant path, import matched it by path and Edit In reused it (handing back the virtual copy's id, the bug 9888e9592 fixes): the editor opened the file, and master and virtual copies kept pointing at one file that again holds what they stored. At this head the render may not go to that path, gone_copy_for skips the copy because a virtual copy shares the path, and Edit In fails with "a photo with the same content whose file is missing", adding nothing. The difference is not part of #4252.
Root-cause fix: relink the whole family (every record naming that path, master and virtual copies, as Find Missing relinks a file's records together) to the unchanged render in one op, instead of requiring a single record. Test: the five Missing cases expect the master (restored when trashed), with every virtual copy on the render's path.

Root cause
Newest fix (6d255b07b): the d6 rule treated a file that can't be looked at as proof of other content; this head removes that decision (Holds has Yes/No/Unknown, only a read that differs is No) rather than narrowing it, and adds a stat shortcut from Photo.imported. I agree that this removes the cause of the d6 findings for gone, offline, unreadable and placeholder files: I tried rename, sibling folder, empty mount point and offline in the author's test and they stay duplicates. It is not the deepest layer, though. "A read that differs proves the file changed" is only true when the stored hash was ever the hash of that file, and finding 1 reaches the same fault (a second record main would not make) by another input: a record from a released version, no file changed. The fix belongs in holds_it as described under finding 1. The browsed-file promotion fix (check_holders called at the start of sort_by_library) and the counted, cancellable reads are fixed at their cause. The stat rule's direction is safe: it can only make a match count (as main), never stop one, so time zones and FAT can only lose the issue's fix, never add a record. Finding 2 is a cost the rule adds because in-place adds are never noted (a symptom of the probe hash having no stamp). Finding 3 comes from an earlier round's held-path rule plus a single-record relink; the cause is relinking one record of a family.

Regression pass (whole diff against main; inputs whose result differs)
- A file whose content a live library photo stored, that photo's file read and now different (saved over after import): imported, photo in changed. Same through Auto Import, sync's import step, the preview and browsed promotion. Intended.
- Same with onDeleted skip and a trashed twin (Edit In's own import): imported. Intended. Restore and Fresh: as main.
- Released Copy as DNG record (raw hash on a DNG): raw imported again, photo in changed; preview offers it. Not intended: finding 1.
- Twin modified after import, same bytes (touched): read once per session, duplicate. Cost only.
- Twin gone, offline, unreadable, not a file, cloud placeholder: duplicate, as main.
- Twin modified before imported minus 2 s: duplicate without a read, as main.
- Records with UTC imported (released up to v0.9.1): west of UTC a save within the offset after import is taken unchanged (duplicate, as main; the issue's fix does not apply); east of UTC an extra read. Not a regression.
- Several photos with one stored hash: existing is the newest one still holding it, not the newest by id, only when that newest was read and changed. Intended.
- Commit-time lookup (a batch file's owner not added): failed "import the file again" when the memo already knows every holder changed; main: duplicate. Neither imports; acceptable.
- Edit In, editor saved over the copy: render added, own copy reloaded, other photos left with a warning. Intended.
- Edit In, unchanged edits, copy present: reused as main, plus one read of the copy on the window's thread. Finding 2.
- Edit In, copy file gone, single record: relinked to the render (main reached the same by writing at the vacant path). Same result.
- Edit In, copy file gone with virtual copies: refused; main reused the file when the master was kept or removed for good. Finding 3.
- Edit In, a record at the render's path with other content: render gets the next name, a new copy (main: reused a record with stale facts). From an earlier round, not #4252, but an improvement.
- Edit In of several photos: one undo step for all; warnings also in an error's text. Not in the issue (see scope).
- ImportReport gains changed (omitted when empty); photo.editExternal gains warnings and restored. Additive.

Nits
- import/commit.rs holder_now stats library files on the window's thread (Reading::NONE still calls std::fs::metadata); rare path (a batch file whose owner was not added), but a stat of an offline network volume can block. Same in prove_match.
- library.importPreview sent over the control channel to the running app runs scan_report on the window's thread (cmd/library/specs.rs:1983) and can now read library files there with a cancel flag nothing sets; main already probes the candidates there.
- The help text of library.import says "a file not modified since the photo was imported is not read"; it is "modified at least 2 s before".

Scope: parts not needed for #4252
- The rule that the render is never placed at a path a record holds (taken/name_key/same_place) with gone_copy_for, reused_copy's relink and not_added_reason's texts: these answer #3617/#3628/#6158-shaped cases main already handled differently, and are where finding 3 comes from.
- The toast timing change (c63b3323b) and the 15 s Edit In toast.
- merge_undo of a whole multi-photo Edit In into one step and with_warnings in error texts.
The export numbering refactor (matches_export_name) and the reload of the own copy are needed.

Out-of-scope follow-ups
- Photo.imported does not say whether it is UTC (releases up to v0.9.1) or local: any rule reading it as an instant (this one, smart collections by import date) is off by the zone offset for old records. crates/engine/src/import/commit.rs:1556 (system_clock) on main.

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-engine --lib -- import external_edit missing (RUST_TEST_THREADS=2): 721 passed, 1 ignored at this head, besides my probe.
- Probe for finding 1 (temporary test in tests/import.rs): fails at this head ({"changed":[1],"imported":[2]}), passes on main fe6ee4a86 (duplicate). Not committed.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
Not run: ui-egui tests, mcp/cli end-to-end tests, wasm check, the app, Windows and macOS. Findings 2 and 3 are from reading the code and the pull request's own tests and measurements, not from a new probe.

# 1401-w8: a fresh study of issue #1401 on current main

Base: claude/main-1230 = upstream main 13f7f1613fd78c4037f7b968bdde587d51fb91fa. Read only; no code committed.
The issue text itself was not in the lane data (oldest-issues.json has no #1401, gh is unavailable), so "the issue"
below means what the commit history and the replaced pull request say it asks: show what a duplicate matches, and
let a person import a duplicate on purpose.

## Conclusion
- Part (a), saying what a duplicate matches, is about half solved on main. The scan already knows the matched photo
  (`existing`, `duplicate: path|content`), and the review greys the file out with "In library" / "Duplicate" /
  "In Recently Deleted". But neither the badge nor the tooltip names the photo or its path, the summary still lumps
  "same content elsewhere" with "same path" as "already in the library", and nothing in the review leads to the photo.
  This is a display change over data the scan already returns, plus one ranking rule. It needs no new disk reads.
- Main has a real naming bug here (shown below). When a live photo and a newer photo in Recently Deleted have the same
  content, the scan names the deleted one, and the default Restore brings it back. Part (a) must fix the ranking
  in the one place the scan and the job share, or its new text would name the wrong photo.
- Part (b), importing anyway, is missing: no field, option or command exists. It can be much smaller than in #1425.
  Main's own rules already make it safe if (1) a ticked file is never removed by a Move (it is copied), (2) it is
  checked for being the same file only against the few photos with the same content (`same_file_identity`, already
  on main), and (3) the new photo gets the `:dup<id>` content hash that Photo ▸ Duplicate already uses. Then no
  whole-library file index (#1425's known.rs) is needed.
- #1425 (claude/1425-w6) is outdated in its structure. Its base is 2026-12-27, and main has since reworked the review
  layout (1cf7d984d, 704b37728, 37ca7d715) and added `content_owner` (41ed6b6a5), which covers part of its ranking.
  Its wording and about 10 of its 41 tests are worth keeping (listed in section 4).

## 1. How import works now (the parts that matter)
- Scan (`crates/engine/src/import/scan.rs`). `library_files` matches by path: "path", or a promotable browsed record.
  `library_hashes` (scan.rs:72-98) matches by content against every non-Local photo, deleted ones included. Where
  several photos have one content, the later one wins (`insert`), except that a virtual copy counts as its original
  (`content_owner`, scan.rs:30). A second file with the same content in the source gets `content` + `existing: None`.
- Job (`import/job.rs` `look_up_library` 1290-1352) builds its own `by_hash` the same way (later wins). With Fresh,
  it leaves deleted photos out, which the scan cannot know. Content duplicates become `PreparedItem::Duplicate`
  (job.rs:1654) and are never committed. Move keeps their sources (parity LR-IMP-MOVE; S4 below).
- Review (`ui-egui/src/dialogs/import.rs`): `importable` (228) is false for any duplicate unless it is in Recently
  Deleted. The badge (`body.rs:845-858`) says "In library" (path) or "Duplicate" (content). The tooltip
  (`candidate_tip`, body.rs:773) gives only the file's own path, size and date. The summary (`dup_counts`, body.rs:115)
  counts "already in the library", "identical copies" (in the source) and "in Recently Deleted". The cells are
  `pointer_only()` (body.rs:813), so there is no keyboard tick (1401-w9 judges this).
- After an import that added nothing (`task.rs:959-968` `show_existing`), the app selects the matched photos in All
  Photos (or Recently Deleted) with a toast. A drag-and-drop or direct import reaches this. The review cannot,
  because its Import button has nothing ticked.
- Recently Deleted: `OnDeleted` Restore (default) / Skip / Fresh (types.rs:23). The review marks such files
  `trashed` (`dialogs/import/scan.rs:459-467`, from `existing`'s `deleted` flag).
- Photo ▸ Duplicate (`cmd/convert.rs:1394`) gives the copy `content_hash = H:dup<id>`, so it never matches by
  content. `sync::base_hash` (sync.rs:531) and `missing::stored_hash` strip the suffix where the file's own bytes
  matter (relink, restore).
- Synchronize Folder (sync.rs:472, 562) and watched folders (`import/watch.rs:67`) reuse the scan and job and count
  or skip duplicates. Browse (Local) lists a content duplicate anyway. Its Add to My Photos then goes through
  `promote_browsed` (job.rs:1425), which reports it as a duplicate. MCP and CLI use `library.importPreview`
  (specs.rs:2005, returns the candidates) and `library.import` (duplicates `[{path, existing, reason, existingDeleted?}]`).
- Commits since 2026-10-13 that matter (from 336 in these paths): 41ed6b6a5 (virtual copy stands in for its
  original in content lookups); cf9a6a7c0 (#6863); 02b1300a1 / 9b731052a (#6903, `same_file_identity`);
  204a10a62, 094d9b78d (`restore_refused` for deleted DNGs); b18f8f3e2 (#2690, deleted date).
  - f42001560, 5f3f4352b, 6816af47c, 6d4c305f5: browsed photos are offered, `browsed_twin`.
  - 752065dd9, b6b4662dc (#2589): Lightroom import keeps records of its own for content duplicates.
  - 1cf7d984d, 704b37728, 37ca7d715: review layout.
  - ab130ae1d (#7208), 89a7375dd: Move cleanup checks again before removing.

## 2. #1401 as a person meets it today (scratch test in import/, not committed)
Files with identical bytes, real content hashes, library built in the test:
- S1: library photo A at lib/a.jpg; import src/x.jpg and src/y.jpg. The scan gives both `duplicate: content, existing: 1`.
  The review shows "Duplicate", greyed and unclickable, and the tooltip shows only src/x.jpg. The summary says "2 already
  in the library", although neither path is in the library. `library.import` returns `duplicates: [{existing: 1, reason:
  content}]` and imports nothing. No option exists to import it.
- S2: A live (older) plus B in Recently Deleted (newer), same content. The scan names B (`existing: 2`), so the review
  shows "Will be restored", checked. Importing with the default Restore returns `restored: [2]`: B comes back beside the
  live A, and the person now has two photos for a file they meant to skip.
- S2b: the same library with Import as new. The job reports a duplicate of A (`existing: 1`), while the review had said
  "Will be replaced". The review and the import disagree.
- S3: a newer virtual copy of A. The scan names A (`content_owner` works).
- S4: Move of a content duplicate. Nothing is imported and the source is kept.
- S2 arises e.g. after a Lightroom catalog import (#2589 makes several records with one content) and a delete.
Solved: the duplicate is found and the source is safe on Move; the matched id is in the scan/MCP data.
Half solved: finding the photo (only after an import that added nothing, and only by selection, not by path).
Missing: the matched path or state in the review; summary counts that tell path and content apart; import anyway.

## 3. Related work for the orchestrator to look up
- #1425 (the replaced PR).
- #2034 and #5236: not named in any commit or doc on main or on claude/1425-w6. Look them up.
- From the history, in this area: #298, #706, #1285, #2589, #2690, #2954, #3342, #4319, #6863, #6903, #7208, #7211.
- Open lanes on the same code: 1401-w1 (part a, running now) and 1401-w9 (Move by link, Fresh over several trashed
  copies, cell keyboard).

## 4. Design: the smallest change on today's main
(a) Say what a duplicate matches. No disk reads, no change to what is imported.
- Engine: one ranking rule, used by both `scan::library_hashes` and `job::look_up_library`'s `by_hash`: live
  before deleted, then the original before a virtual copy (`content_owner`, already there), then later before
  earlier as now. This fixes S2/S2b at their cause, the two "later wins" inserts. Add `ImportCandidate.earlier:
  Option<String>` (the path of the earlier file here with the same content, which the scan already has in `seen_hash`
  as a key; extend the value). The matched photo's path and deleted state come from `existing` in the catalog in the
  UI, so the wire grows by one field only.
- UI: a `match_line` for the tooltip, first line, the path last so a long path wraps, not cut: "Same content as a
  photo in the library: <path>" / "…in Recently Deleted: <path>" / "Same content as <path>, earlier in this import" /
  "Already in the library at this path". The badge stays short: "In library" / "Duplicate" / "In Recently Deleted"
  as now. Split `dup_counts` into in library (path) / same content as a library photo / repeated in this import /
  in Recently Deleted. Pass the same text as the cell's accessible name (`Target::new(name).tooltip(tip)` already
  carries it).
- Must not touch: commit.rs, import_move.rs, what job.rs decides other than the ranking, keyboard/focus.
- Tests: one scan test per kind (path, content-library, content-deleted, content-earlier, live-before-deleted,
  virtual copy names original); the summary counts add up to the duplicates; a dialog text test per kind.
(b) Import a ticked duplicate anyway.
- Options: `ImportOptions.import_anyway: HashSet<String>` (and `importAnyway` on `library.import`, MCP), only for
  `duplicate == "content"` candidates; never "path", never a `trashed` one (that has Restore/Fresh).
- Job: a ticked content duplicate goes on as a new file, except when `same_file_identity(file, p)` is `Some(true)` or
  `None` for any library photo p in the content's group (the same base hash), or for an earlier ticked file. Then it
  stays a path duplicate. This works because two names of one file share its content; the group is a handful of photos.
  The one gap: a record whose stored hash is out of date. That file is then not a content duplicate at all, so
  import anyway adds no new case (pre-existing, 1401-w9 item 1).
- Move: a ticked file is copied, never removed (the job records it like a "kept" source with a reason). This rules out
  the only way to lose a file: a ticked file that is really a library photo's file under another name.
- The new photo gets `content_hash = H:dup<id>`, as Photo ▸ Duplicate does. Then later scans still name the original
  (S1 order holds by itself), and restore, relink and Synchronize Folder already use `base_hash`/`stored_hash`.
  Check `imported_raw_hash` and the preview key for a `:dup` hash (Duplicate already lives with both).
- UI: a ticked "Duplicate" cell is importable. It is unchecked by default, ticked by click, and not by Check All or
  the type toggles (as for Recently Deleted with "Leave them"). The badge says "Import anyway".
- Cases that could lose a file or an edit, and what rules them out:
  - Move removing a library photo's file: ticked files are only copied.
  - Two records of one file in place, so two writers of one sidecar: the identity check against the content group.
    An unknown identity (`None`) refuses.
  - Recipe/preset on an existing photo: not touched; the new photo is new.
  - Undo: one step, as any import.
  - A photo switch or a closed library mid-way: unchanged, the job's existing checks apply.
- Must not touch: Restore/Fresh, Synchronize Folder, watched folders (they never send `import_anyway`), Local browse.
- Tests: import anyway in place and as Copy; Move copies and keeps the source; a hard link or symlink to the library
  file is refused (unix); `./` spelling refused; a later scan names the original; an earlier ticked file in the same
  batch is not imported twice.
Main does not make either part unnecessary. `content_owner` and `base_hash` make (a)'s ranking and (b)'s hash rule
cheap, and `same_file_identity` makes (b) possible without known.rs.

## 5. claude/1425-w6: what is outdated, what to keep
- Outdated:
  - known.rs, a whole-library file index (404 lines plus tests, names/sizes/folders listed): replaced by the
    per-content-group identity check above.
  - Its Move changes in import_move.rs and commit.rs: the w8 rule "a ticked file is copied" needs none, and main
    changed these files since (89a7375dd, ab130ae1d).
  - `ContentRanks`/`index_hash`: partly covered by `content_owner`; keep only "live before deleted".
  - body.rs hunks: they conflict with the new review layout.
  - The Fresh change "delete every trashed record with that content": a separate behaviour (1401-w9 item 2), not #1401.
- Worth keeping, rewritten to main's shape: content_duplicates_name_their_match_and_can_be_imported_anyway,
  import_anyway_keeps_the_duplicates_own_sidecar, import_anyway_in_a_batch_keeps_the_first_file_as_the_original,
  a_later_import_batch_names_the_surviving_import_anyway_copy, reloading_an_import_anyway_copy_keeps_its_own_content_key,
  import_anyway_never_takes_a_library_file_under_another_spelling, a_hard_link_is_the_file_it_links,
  a_trashed_original_never_hides_a_live_copy, import_tool_imports_a_named_duplicate_anyway (MCP),
  a_content_duplicate_can_be_ticked_by_hand_but_a_path_duplicate_cannot, the_summary_counts_the_three_kinds_apart,
  a_match_in_recently_deleted_is_named_as_such.
- Wording to reuse: "Same content as {path} in the library / in Recently Deleted / earlier in this import",
  "· {n} copies of library photos", "· {n} repeated in this import".

## Checks
Scratch test only: `cargo test -p lightcraft-engine --lib w8_study` (debug test profile) ran and printed S1-S4. No
fmt, clippy or wasm check (nothing committed). The issue text was not read (not available).

# 1401-w9: three points left out of the #1425 replacement (read only)

Judged on claude/main-1230 = upstream main 13f7f1613fd78c4037f7b968bdde587d51fb91fa. No code committed. Scratch tests
were added to crates/engine/src/tests/import_move.rs in a throwaway worktree, run with
`cargo test -p lightcraft-engine --lib w9_ -- --nocapture` (RUST_TEST_THREADS=2, Linux, cargo 1.98.1), then thrown away.
Only those scratch tests ran; no fmt/clippy/wasm (nothing to change). Item 3 is from reading the code; the app was not run.

## 1. Import with Move of a library file under another spelling: REAL

Steps (scratch test): import lib/a.png (Add). Change the file afterwards (rewrite it with other pixels), so the record's
stored content hash is outdated. Import with Move, destination out/, giving the same file under another name.
Results:
- `lib/./a.png`: not a duplicate; moved=1; lib/a.png is REMOVED. The library photo now points at a missing file; a second
  photo is added at out/a.png.
- folder link `alias -> lib`, file `alias/a.png`: same, lib/a.png is REMOVED.
- symbolic link to the file itself: kept ("a symbolic link ... the link and its target stay"), library file intact.
- hard link card/b.png to lib/a.png: moved; only the second name is removed, lib/a.png stays. Not harmful.
- control: `lib/./a.png` while the record is current is found as a duplicate by content and nothing moves.
What goes wrong: the bytes survive (as the moved copy), but the old photo, with its edits, loses its file and shows as
missing, and the library gets a second photo of the same file.
Root cause: whether a library photo uses the file is decided by the path string and the stored hash only.
`look_up_library` keys `by_path` by the record's raw path string (crates/engine/src/import/job.rs:1306) and
`sort_by_library` looks the import path up by that string (job.rs:1382); the content lookup uses the record's stored hash
(job.rs:1328-1336), which is outdated here. After that, nothing asks again: `finish_moves`
(crates/engine/src/import/commit.rs:1560-1604) calls `import_move::finish` (crates/engine/src/import_move.rs:691-705),
which only compares the source with its placed copy before `remove_file`. Open issue #6158 ("Edit In and import compare
paths as strings") names the same string comparison; this is its worst outcome and may be filed there instead.

Issue text:
Title: Import with Move can remove the file of a library photo given under another path name
What happens: 1. Import a photo with Add. 2. Change the file outside the app (other pixels, or metadata written into the
file). 3. Import with Move and give the same file through another path name: `folder/./photo.jpg`, or the folder through a
linked folder. The import does not see the file as already in the library, moves it, and removes the original. The first
photo now shows as missing, with its edits, and the library has a second photo of the same file.
Cause: the import tells a library file by its path text and stored content hash (crates/engine/src/import/job.rs:1306,
1382), and the Move's last step (crates/engine/src/import_move.rs:691, from commit.rs:1587) removes the source without
asking whether a library photo uses that file.
Proposal: before removing a Move's source, resolve it and the library's file paths to the file itself (as the cleanup in
commit.rs:470-490 already does with `canonicalize` for copies) and keep any source a library photo uses, reporting it as
kept.

## 2. Import as new over several deleted photos with one content: REAL for a virtual copy; NOT REAL for a Duplicate

Steps (scratch test, Add and Copy mode alike): import a.png; make a virtual copy (or a Duplicate); delete both; import
a.png again with "Import as new" (onDeleted fresh).
- Photo + virtual copy: the virtual copy (id 2) is deleted for good; the original (id 1) stays in Recently Deleted. In
  Add mode it and the new photo both point at lib/a.png. A person sees the photo they just imported as new still in
  Recently Deleted; restoring it gives two photos on one file, the old edits on one of them.
- Photo + Duplicate: the original is replaced; the Duplicate stays in Recently Deleted. NOT REAL: a Duplicate is its own
  file (a-copy.png) and its own photo; its stored hash carries `:dup<id>` on purpose (crates/engine/src/cmd/convert.rs:1418,
  "no duplicate-content clash"), so the import of a.png has nothing to replace there.
Root cause: `fresh_replacement_targets` (crates/engine/src/import/commit.rs:846-859) indexes the deleted records by hash
and by path in maps with one id per key; `photos()` runs in id order, so the last record wins (lines 851, 854). A virtual
copy shares its original's path and hash and has the higher id, so it replaces the original in both maps, and only it is
purged (commit.rs:1106, 1175). Related, not the same: #7386 (which record a file belongs to under Restore).

Issue text:
Title: Import as new removes a deleted virtual copy and leaves its original in Recently Deleted
What happens: 1. Import a photo and make a virtual copy of it. 2. Delete both. 3. Import the same file again and choose
Import as new. The virtual copy is gone for good, but the original stays in Recently Deleted, pointing at the same file
as the new photo. Restoring it gives two photos of one file.
Cause: crates/engine/src/import/commit.rs:846-859 keeps one deleted record per content hash and per path; the copy, made
later, overwrites its original in both.
Proposal: keep every deleted record per hash and per path and replace all of them that the imported file stands for,
the virtual copies together with their original.

## 3. The import review's photo cells by keyboard and screen reader: REAL

crates/ui-egui/src/dialogs/import/body.rs:806-818: each cell is a host target built with `.pointer_only()`, which gives
it no Tab stop (crates/ui-egui/src/panels/detail/host.rs:263-267, Sense::CLICK without FOCUS, lines 72-80). No key
handling for the grid exists in dialogs/import.rs or dialogs/import/*.rs. By keyboard a person can only use Check All,
Uncheck All and the per-type toggles (body.rs:263-310); one file cannot be ticked or unticked.
Accessible name: `Target::new(c.name)` is the file name only (body.rs:813); the cell is a button whose ticked state is
`selected`. The badge ("Duplicate", "In library", "In Recently Deleted", "Unreadable", "Will be replaced"; body.rs:851-863)
is only painted, and the tooltip (`candidate_tip`, body.rs:774-792) holds the path, size and an error but not the badge's
words, so a screen reader hears neither that a file is a duplicate nor why it can't be ticked. Cells that can't be
imported are announced as enabled (host.rs:285, `ui.is_enabled()`). AGENTS.md rule 21 asks for both.
Root cause: the port to the framework (#4750) kept the old pointer-only cell ("no Tab stop as before", body.rs:806-807)
and names it from the file name alone.

Issue text:
Title: Import review: single photos can't be ticked by keyboard, and a screen reader doesn't hear their state
What happens: 1. Open Import and scan a folder with several files, one already in the library. 2. Press Tab: focus goes
from Check All / Uncheck All to the options; no photo cell takes focus, so one file can't be ticked or unticked without
a pointer. 3. With a screen reader, a cell reads only its file name; "Duplicate" or "Unreadable" on its badge is not said,
and a cell that can't be imported is announced as available.
Cause: crates/ui-egui/src/dialogs/import/body.rs:813 makes each cell pointer-only and names it with the file name only.
Proposal: make the cells one focusable, selectable list (Tab into it, arrows move, Space ticks, Shift extends as a click
does), name each cell with its file name followed by its badge text, and mark cells that can't be imported as disabled.

## Not done / follow-ups
- Item 1 was not tried on Windows or macOS (case or another mount). Item 3 was not checked in the running app or its
  accessibility tree.
- #6158 and #7386 bodies could not be opened from here (only search results); whether item 1 belongs under #6158 is a
  maintainer's call.

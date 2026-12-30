# 1401-w1: the import review says what each duplicate matches

Branch claude/1401-w1, head 94148080263f7eb01c1eb78b57ad56677c67023a, base 13f7f1613fd78c4037f7b968bdde587d51fb91fa (upstream main, = claude/main-1230). One commit.

## Root cause
Symptom: a greyed-out duplicate in the import review only says "In library" or "Duplicate", and the summary puts files
the library has and files that only share a library photo's content under one "already in the library" count.
- Why no detail in the cell? `candidate_cell` (crates/ui-egui/src/dialogs/import/body.rs) only has the candidate's
  `duplicate` reason and the `existing` id; it never resolves the id to a file, and for a repeat inside this import it
  has nothing at all.
- Why nothing for a repeat? `scan_files` (crates/engine/src/import/scan.rs) records a content no library photo has as
  `seen_hash[h] = None` and drops which file it was, so a later file with that content becomes
  `duplicate: content, existing: None` with no pointer back.
- Why one count? `dup_counts` (body.rs:115 on main) sums every non-trashed library duplicate into `dups`, path or
  content alike.
- The decision at the bottom: the scan result is the one owner of "what does this file match", but it carries only
  an id and a reason, so every reader (review, `library.importPreview`, MCP) has to re-derive or go without. The fix
  puts the facts in the scan result once (`existingPath`, `existingDeleted`, `earlier`) and the review reads them.
- Other symptoms of the same cause: `library.importPreview` (and so MCP `command_run`) could not say which photo or
  earlier file a duplicate matched either; the accessible name of a cell was only the file name, so a screen reader
  heard nothing of the badge. Both are covered here.
- First round; no earlier reports for this PR.

## Neighbour list
- scan.rs `scan_files`, both branches (a file the library has by path, incl. a browsed one; a new file): changed.
- `library.importPreview` (CLI, control channel, MCP `command_run`): changed (fields + description).
- Import review dialog (desktop, web build of the same ui-egui; camera/card import opens the same review): changed.
- sync.rs Synchronize Folder (calls `scan_files`): not affected; it reads only `duplicate`/`error`, and its `new`
  list holds candidates with no duplicate, which get no new fields.
- import/job.rs, import/commit.rs, import_move.rs, `library.import` report (`duplicates[].existingDeleted` already
  there): not affected; nothing reads the new fields, no decision changed.
- `library_hashes` / `content_owner` (which photo is named): not changed; commit.rs uses `library_hashes` too.
- Saved/older data: `ImportCandidate` has `serde(default)`; JSON without the fields reads as before. No catalog,
  cache or settings format touched. Undo/redo, copy/paste, presets, GPU, web worker wire: not involved.
- A scan stopped part way: unprobed files carry `error`, no duplicate, so no new fields.
- Struct literals of `ImportCandidate` across the repo (incl. tests, cfg(windows)/macos/wasm32 code): all use
  `..Default::default()`; plain-text search found none without it. `dup_counts`'s new shape: all callers updated
  (body.rs and the dialog's tests).

## What changed
- engine: `ImportCandidate` gains `existingPath`, `existingDeleted` (a duplicate of a library photo: its file and whether
  it is in Recently Deleted) and `earlier` (a content repeat of a file earlier in this list). The scan fills them;
  the `library.importPreview` description lists them.
- ui-egui: a duplicate's tooltip starts with what it matches ("This file is already in the library", "This file's
  photo is in Recently Deleted", "Same content as a photo in the library:" / "...in Recently Deleted:" / "...a file
  earlier in this import:" with the path on its own line, so a long one wraps). The badge stays as it was (short). The
  cell's accessible name is now "name, badge", and its description is the tooltip. The summary adds "N same as library
  photos", apart from "N already in the library", "identical copies" and "in Recently Deleted". The badge choice
  moved into `cell_badge` unchanged, so the name and the drawing share it.
- docs: whats-new entry, LR-IMP-DUPES row and revision line.

Files and lines (without tests): scan.rs +19, types.rs +10, specs.rs 1, body.rs +63/-28, docs +10/-1. About 93 changed lines without tests and docs.
Tests: tests/import.rs +78, dialogs/import.rs +34/-6, tests/import_matches.rs new (+58), tests.rs +1.

Brief point not taken: "a live one is named before one in Recently Deleted". The import (job.rs look_up_library,
commit.rs prepared_hashes) names the later photo of a content, live or not, and acts on it (restores it by default).
If the review named a live photo instead, it would show "In library" and leave out a file the import would have
restored, so what the GUI imports would change, which the hard limits forbid. The scan therefore names the photo the
import acts on. "An original before a copy" already holds on main: a virtual copy is named as its original
(`content_owner`), and a Duplicate's own `:dup<id>` hash never matches by content; its file path is its own.
Follow-up below.

## Tests (each fails without the change)
Run with the change taken out (scan fills nothing; match_line returns nothing; counts not split; name without badge;
the new struct fields kept so tests compile): all fail; with it: all pass.
- engine tests/import.rs: the_scan_names_the_library_photo_a_file_already_is, the_scan_names_the_library_photo_with_the_same_content,
  the_scan_says_the_matching_photo_is_in_recently_deleted (by path and by content), the_scan_names_the_earlier_file_a_later_one_repeats.
  All go through `library.importPreview`, the automation path.
- ui-egui dialogs/import.rs: each_kind_of_duplicate_says_what_it_matches (five texts, distinct, paths present, Recently
  Deleted only where it is); copies_within_the_source_are_not_counted_as_in_the_library now asserts the split and
  that the four counts add up to the files left out.
- ui-egui tests/import_matches.rs: a_duplicate_says_which_library_photo_it_matches_even_with_a_deep_path (accessible
  name ends with the badge, description has the path, the deep path's last row is inside the window).
Half-right versions considered (by reading, not run one by one): a path without the Recently Deleted flag fails the
trashed test (asserts existingDeleted); splitting the count without taking it out of "already in the library" fails
the add-up assertion; a badge in the name without the tooltip line fails the description check. Not covered by a test:
`earlier` on a browsed file that repeats another browsed file (same code line as the covered branch).

## Checks
Ran (toolchain 1.98.1 unless said):
- cargo fmt --all --check: ok.
- engine lib tests filtered `import`: 649 passed, 0 failed, 1 ignored.
- ui-egui lib tests filtered `import`: 333 passed, 0 failed, 1 ignored.
- mcp tests (lib + tests/it): 118 + 10 passed.
- clippy -D warnings --all-targets with stable 1.101.0 (rustup update stable) on lightcraft-engine, lightcraft-ui-egui,
  lightcraft-mcp and the desktop app lightcraft: clean.
- cargo xtask wasm: passes (warnings only, all in files this change doesn't touch).
Not run: cargo xtask parity (stopped at my 10-minute limit while building xtask, so no result); cargo xtask ci --quick;
the full ui-egui suite (runs out of memory here); the app itself / ui.screenshot (no display run in this lane);
Windows/macOS builds (no platform-specific code touched).

## Follow-ups / new issues
- Live vs trashed photo with one content: when the library has a live photo and one in Recently Deleted with the same
  content (e.g. after a catalog import that kept a duplicate by content, then deleting one), importing a file with that
  content restores or skips depending on which photo comes later in the library, not on which is live
  (crates/engine/src/import/job.rs:1336, crates/engine/src/import/scan.rs:88 library_hashes `insert`, commit.rs:815).
  Expected: a live photo wins, so the file is reported as already in the library. Main has it too.

## Pull request
Title: Import review: say what each duplicate matches

Body:
Part of #1401.

In the import review, a file greyed out as a duplicate now says what it matches, in its tooltip and to screen
readers: the same file already in the library, a library photo with the same content (with that photo's path),
whether that photo is in Recently Deleted, or an earlier file in this import (with its path). The summary line counts
files already in the library apart from files that only have the same content as a library photo. The badge on the
thumbnail stays short.

`library.importPreview` returns the same facts for each candidate: `existingPath`, `existingDeleted` and `earlier`.

How files are imported does not change.

Tests: the scan names each kind of match (same file, same content, Recently Deleted, earlier file); the summary
counts add up to the files left out; the dialog has a distinct text for each kind, and a deep matched path stays
inside the window in the tooltip, with the badge in the accessible name.

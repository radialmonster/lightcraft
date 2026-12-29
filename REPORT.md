# 1425-w5 report (FIX)

Branch claude/1425-w5, head 713539e3d136f5c991b0460e84e97e4bec8ac467, base f7e20a97f84541278ccd1ef91d2fa3a0abce1222 (PR #1425 head). One commit, no merge of main.

Confirmed first: the new test fails on f7e20a97 with the ticked browsed copy reported as {"duplicates":[{"reason":"content"}],"imported":[]}.

## Root cause
Symptom: Add with importAnyway naming a distinct file already browsed in Local, whose content a library photo has, returns a content skip.
Why: sort_by_library sends an unchanged browsed file straight to promote_browsed (job.rs:1357-1360), never to the probe loop where the override is applied (job.rs:1644-1650, tell_anyway).
Why: promote_browsed decided "content duplicate" from by_hash alone (old job.rs:1440) and never asked self.anyway, so the override lived in only one of the two places that decide a file's content match.
Fix: promote_browsed asks the same identity check (tell_anyway -> KnownFiles::same_file, which skips Local records and the file's own path): distinct file -> promoted and noted in Prepared::anyway; the library's file under another name -> path duplicate; can't tell -> content duplicate as before. The commit's Promote arm then runs the same import_content_hash the Ready arm uses, so the promoted photo gets its own `:dup<id>` key (SetContent, other fields unchanged) and counts in importedAnyway.
Other symptoms of the same cause: the review (scan) already labelled the file a content match and offered the tick, so the dialog, CLI, control channel and MCP all reached this one decision; all are fixed by it. None left that I can name.

## Neighbour list
- Probe-loop path for non-browsed files (job.rs:1644-1716): covered, unchanged, same tell_anyway rule now shared.
- Browsed file changed on disk, or convert_dng (job.rs:1338-1348): not affected, goes through the probe loop which already honours the tick.
- Commit Promote arm (commit.rs:1160): changed (own key + count).
- prepared_hashes (commit.rs:903): not affected, or_insert keeps the library photo as owner of the base hash.
- check_promotions / restore_checks of promoted files (commit.rs:1060, job.rs:1958-1975): covered, verifies the base hash as before.
- Watch import (watch.rs:68): not affected, skips Promote.
- Undo/redo: SetContent is part of the same import op group, so undo restores Local + base hash (catalog SetContent is invertible).
- Faces: SetContent with a new hash marks content replaced (lib.rs:1758), but a Local photo is never searched for faces (face_recognize.rs:391 in_library), so nothing is dropped.
- Web/wasm: shared code; wasm check compiles. No cfg(windows)/macos/wasm uses of promote_browsed (only caller job.rs:1359, private fn).
- Restore of a deleted library match: as for a non-browsed ticked file, the tick imports a copy rather than restoring (unchanged rule).

## Tests
New: tests::import::a_content_duplicate_browsed_in_local_is_imported_anyway_only_when_ticked (unticked: content skip, stays Local; ticked: promoted, same id, rating and stack kept, `:dup<id>` key, importedAnyway 1, no new record; a link to the library photo's file browsed in Local, ticked or not: path duplicate, stays Local).
Fails without the fix (reverted job.rs+commit.rs: (0,1) vs (1,0)). Half-right versions tried, all fail: job.rs only without the commit key (importedAnyway missing); tick honoured without the identity check (the link is imported, (1,0) vs (0,1)).

## Checks
Ran: cargo fmt; cargo +stable clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); RUST_TEST_THREADS=2 engine lib tests filtered import/anyway/browsed/promot: 691 passed, 0 failed; cargo check -p lightcraft-engine --target wasm32-unknown-unknown (compiles; its warnings are pre-existing, none on changed lines).
Not run: full engine suite, ui-egui and desktop clippy (no file there changed), cargo xtask ci.

## Reply to thread PRRT_kwDOU1ac_M7J6VU6 (job.rs:1359)
Fixed in 713539e3d: promote_browsed now applies the identity-checked override itself, so a distinct file browsed in Local and ticked is promoted under its Local ID (edits and stack kept) with its own content key and counted as imported anyway; the library's own file under another name stays refused, and an untold file stays a content duplicate. Covered by a_content_duplicate_browsed_in_local_is_imported_anyway_only_when_ticked.

## Text changes
docs/parity-checklist.md LR-IMP-DUPES, sentence now: "A browsed file at the same path is offered by the scan (not "In library") and promoted with its edits, unless a library match or an earlier promotion already has its content (ticked to import anyway, a distinct file is promoted all the same, as a second photo); ..."
PR body: no sentence becomes wrong. What's New: unchanged (its #1401 line already covers ticking a content duplicate).

## New issues
None found.

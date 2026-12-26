# Review of claude/6977-r1 (ad280bd57, one commit on abbe8f200), PR #6977, issue #5769

Verdict: NOT CLEAN (one low-severity finding; the fix is one line)

The round reaches the root of both causes it names. The list of replaced copies now belongs to the open library and is emptied only by a save of prefs.json that succeeds, whichever command makes it. Removal checks that the session no longer names the copy at the moment the saved prefs equal the session, so "a copy the saved prefs name" and "a copy a profile in the session names" are the same check. Orders checked and found safe:
- Failed import, then another command's save that succeeds: the old copy goes (test 1).
- Failed import, then a second reimport (v1 or v3): write_copy skips existing names while own is Some, so a pending copy's name is never reused. Every pending copy goes with the next save that succeeds.
- Failed import, then delete the profile: remove_luts saves first. A failed save is undone by save_prefs_or_undo and the list stays. A save that succeeds removes the pending copy and then the profile's own copy.
- Pending copy, then the profile is deleted and imported fresh under the same id (own None writes stem.xmp again, the pending copy's path): named_by_a_profile keeps the new profile's file.
- save_prefs_or_undo rollbacks (rename, delete, print, map, hold view): the removal runs only after a write succeeds, so a rollback never sees one.
- Library switch or close before a save succeeds: the list goes with the Library, and the copies stay, named by the prefs on disk. Reopening loads those prefs, and register_all normalises the files to Profiles/<name>, the same form write_copy and library_file produce. A prefs.json blocked at open is never written, so nothing is removed.
- dcp_profiles::import_files can't return Err in practice, so the `?` between look_profiles::add and the list push doesn't drop the list.
- Dry runs (preset.import dry) produce no replaced copies.
- Profile references in photos, presets and sidecars are by id, not by file. Render jobs hold the table in memory.

## Findings
1. (Low) crates/engine/src/library.rs:2033. A second process on an unlocked library still loses a copy its prefs name. LibraryLock::acquire opens the library unlocked when the file system can't lock (crates/catalog/src/lock.rs:148,156, warning kind Unlocked), for example on some network shares. Then two processes can have the library open:
   - Process 2 opens it while prefs.json names copy A.
   - Process 1 reimports the Look, its save succeeds, and save_prefs removes A. named_by_a_profile looks only at process 1's session.
   - Process 2 saves any preference. prefs.json names A again (last writer wins).
   - On the next open, the profile warns that its colour table "can't be read now" and renders without it. On main, A was overwritten in place, so it still existed (with the mismatched table #5769 is about).
   The same happens with any save that removes a pending copy, so this round widens it. Root-cause fix: in save_prefs, remove the pending copies only when this library holds its lock (lib.lock is Some and LibraryLock::held()). Otherwise keep them, as a closed library does. A test can open a library whose catalog.lock is a folder (refused_entry, not held), reimport, save, and check that the old copy stays.

## Nits
- docs/whats-new.md:12: "removed by the next save of the preferences that succeeds" should add "while the library stays open". The report's own note says a library closed first keeps the copy.
- crates/engine/src/look_profiles.rs:626: the doc comment breaks after "and", leaving a short line. Rewrap it.
- crates/engine/src/library.rs:2031: the `self.prep.unfinished_save_at = None;` line moved below the extract_if. The borrow checker doesn't need the move (disjoint fields), so it's churn.
- The commit message says "the copy of a deleted profile is now removed only when no profile still names it". That covers deleteImported and deleteGroup, not profile.deleteCamera (see the follow-up). Say "an imported Look or LUT profile".
- A new copy written by an import whose save failed, in a library then closed without a save that succeeds, is left in Profiles/ unnamed forever. On reopen the prefs name the old copy, and a later reimport skips the orphan's name. That's harmless, but nothing ever removes the orphan (from abbe8f200, not this round).

## Out-of-scope follow-ups
- profile.deleteCamera removes a copy before the save and without the shared-copy check (upstream/main crates/engine/src/cmd/dcp_profiles.rs:191 and :201). If prefs.json can't be written, the command fails with the copy already gone, while the saved prefs still name it. After reopening, the camera profile isn't loaded. Two dcp entries can also name one copy in a hand-edited prefs.json, and deleting one removes the other's file. Fix: save first with save_prefs_or_undo, then remove the copy unless a profile still names it (as remove_luts now does).
- Path equality in named_by_a_profile (crates/engine/src/cmd/lut_profiles.rs:782) is exact. On a case-insensitive volume (macOS, Windows), a hand-edited prefs.json can name the shared copy in another letter case, outside the library_copy normalisation. That alias then doesn't count, and the copy is removed. This needs a hand edit, so it's low priority.

## Checks
Ran:
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib tests::look_profiles: 89 passed. The temp dirs are unique per test and per process.
- Revert run with the production files back at abbe8f200 and the new tests kept: both tests fail, test 1 at look_profiles.rs:376 and test 2 at :415, as the report says.
- Hygiene: no CRLF, no other vendor names in added lines, no scratch files. The report's PR body matches the diff, apart from the docs nit above.
Not run:
- The wasm check: the wasm32 target isn't installed here.
- The full engine lib suite, cargo xtask ci --quick, and the ui-egui, mcp and CLI suites.
- My own partial revert of only the remove_luts filter (the report's claim that it fails at :417 isn't re-verified).
- No test was written for finding 1.

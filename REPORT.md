Reviewed: c0e644950fec204423bd74d5cc59a875ddc2a919
Verdict: NOT CLEAN

review-6977-d9: PR #6977 (issue #5769) as a whole, branch claude/6977-d9 compared with its merge base b51c8c56f (upstream main).

Neighbour list (made before I read the author's report)
- Code that writes copies: profile.import (.cube with new ids, XMP Looks new or updated, .dcp with new ids), preset.import (Looks in packs, dry run), the desktop app's file.importProfiles/file.importPresets, MCP command_run/command_batch, lightcraft-cli run.
- Code that reads copies: library open (register_all, which re-roots a saved path by file name through dcp_profiles::library_copy, and reload_table), cube same_copy/already_imported, write_copy's same-text check, dcp register_all.
- Code that removes copies: remove_luts (deleteImported, deleteGroup), profile.deleteCamera, the save_prefs cleanup, the immediate removal of never-saved copies.
- Save points: save_prefs from any command, the persist retry, close and switch (refused while prefs_error stands), quit anyway, a crash.
- Lock states: lock held, opened unlocked, blocked prefs.json, damaged prefs set aside (prefs_unread), missing prefs.json.
- Libraries: legacy names (<stem>.xmp, <stem>_n), a library moved to another path or OS (saved paths re-rooted by file name only when the file is there), two processes, an in-memory or web library.
- Presets: presets.json is saved apart from prefs.json, and the refresh at open.
- Undo: profile and preset import aren't undo steps. Sidecars store the profile id, not the path.
The author's list covers all of these except the moved library whose copy is missing at open. That case is finding 1.

Design
Naming each copy after its content removes the cause of the reported mix-up. A name can no longer come to hold other bytes, so preferences that name a copy (saved by this session, by another process, unreadable at open, or restored by hand) find it missing or exactly as saved. This is smaller than d8: the held-names set, the numbered names and the saved-names list are gone, about 58 fewer non-test lines. The removal side still depends on lists kept in step by hand: replaced_copies, unsaved_copies and prefs_unread. They decide whether "the saved preferences may name this file" by comparing exact path strings. The opener decides the same question by file name. Finding 1 comes from that mismatch.

Root cause
- Reported symptom: a reopened library pairs v1's settings with v2's colour table. Cause: the copy's name didn't depend on its content, so a reused or missing name could take other bytes. d91f20392 removes this at the place it starts (copy_name and write_profile_copy, crates/engine/src/cmd/lut_profiles.rs:427-468). I tried to reach the mix-up by other paths: unreadable prefs, a second process, a racing writer, legacy names, .cube, .dcp, a hand-edited file at the name. Each now ends as "missing" or "refused", never mixed. This part is a root fix.
- The removal rule is not settled at its root. remove_copies_after_prefs_save (crates/engine/src/library.rs:2159) decides that a written copy was "never saved" when its path isn't in replaced_copies. A copy goes into replaced_copies only if write_copy found the profile's saved path to be exactly dir.join(file name) (crates/engine/src/look_profiles.rs:329). The opener reads a saved path by its file name in the Profiles folder, whatever comes before it (crates/engine/src/cmd/dcp_profiles.rs:75, used by register_all). So for a library whose saved path has another spelling (moved, or made on another OS) and whose copy is missing at open, the copy restored under the very name the saved preferences resolve to counts as never saved, and the next version removes it. The author's fix C (the replaced_copies check) is a special case of the same question. It handles the exact spelling only, so it treats the symptom found in d8 rather than the cause. Fix at the cause: decide which copy a saved path stands for by the opener's rule, the file name after the last / or \ in the Profiles folder, also when the file is missing. Use that in write_copy's `own`, so the replaced entry is recorded and the restored copy is the saved one. Better still, re-root the saved path in register_all whether or not the file exists, so every later comparison sees one spelling.

Findings
1. (Data: a copy the saved preferences need is removed) crates/engine/src/look_profiles.rs:329 with crates/engine/src/library.rs:2159-2167.
   Scenario: a Look is saved in a library whose prefs give its copy as C:\Users\x\Lib\Profiles\<name> (made on Windows, or moved: /Volumes/Old/Lib/Profiles/<name>), and the copy is missing. The library is opened on this machine and prefs.json can't be written. Import v2, then v1 again, which restores <name>, the file the saved prefs resolve to. Then import v3: the restored copy is deleted at once. Quit after the failed saves and reopen: the profile has v1's settings and no colour table, although the file was back on disk.
   Probe (a test added locally, not pushed): "after v1 again.xmp: saved name present true", "after v3.xmp: saved name present false", reopened: table false. The same steps with the exact spelling (the author's a_restored_copy_the_saved_preferences_name_stays_while_saves_fail) keep it.
   Fix: as in Root cause. Add the probe as a test for the moved-library and Windows-path forms.
2. (Copies nobody needs stay for ever, and the app gives no way to remove them; main had none for replacements) crates/engine/src/library.rs:2120-2133 and 2163, test an_unlocked_library_keeps_a_replaced_copy (crates/engine/src/tests/look_profiles.rs:719).
   Scenarios:
   - Library opened without its lock (a file system that can't lock): every changed reimport of a Look leaves the old copy for good. The replaced list is dropped at the next save. Main rewrote the copy in place, so nothing piled up.
   - A crash or "quit anyway" between writing a new copy and a save that lands, or between the save and the removal.
   - A copy kept as Unsure, whose list is dropped when the library closes.
   Nothing reconsiders these files later. Reimporting the same bytes reuses one, but no command lists or removes the copies no profile names. Keeping them while unsure is right; never coming back to them is the defect.
   Fix: content names now make orphans recognisable, so derive removal from state instead of lists. When a library opens with its lock held and its prefs read, and after each save that lands, remove every file in Profiles of the form <stem>-<16 hex>.<ext> whose stem is one of the library's profile ids and that no profile names (NamedFiles). Keep the files a set-aside prefs.json.corrupt-* may name while one exists. This would also replace unsaved_copies and most of replaced_copies.

Nits
- crates/ui-egui/src/tests/preset_import.rs:337-338: a fixed two h.step() after the save lands. It is deterministic today, but it is the fixed frame count the outside reader's pass asks about. A settle-until condition would be sturdier.
- The copy_name doc says names "only meet within the copies of one profile id". A legacy copy of id lut:a-<16 hex> (<stem>.xmp) has the same form as a content name of lut:a. A clash needs 64 matching hash bits: harmless, but the sentence is too strong.
- After an older release overwrites a content-named copy in place, reimporting the version that name stands for is refused until another version is imported. The author documents this in the report only. A row-level hint in the error would help.

Regression pass (whole PR compared with main, inputs whose result differs)
- .cube/.dcp/XMP copy names: <stem>.<ext> → <stem>-<hash>.<ext>. A file with other bytes at the name is no longer overwritten: that file fails with a row. Intended.
- Changed XMP reimport: a new copy, and the old one goes after a save that lands, only with the lock held and the prefs read. Intended. Unlocked: the old one stays for ever (finding 2).
- Same text, copy present: nothing written (main rewrote it). Same text, legacy copy missing: content name instead of the legacy name. Intended.
- Same text, copy missing under a foreign spelling, then a newer version while saves fail: the restored copy is deleted (finding 1).
- profile.import/preset.import with a failing save: Ok + notSaved instead of Err. The rest of the batch (cameras, presets, effects) is now added. Intended.
- mask.importEffects: saves only when changed, as before.
- result_not_saved: now also counts a result with an `imported` array, or with `profiles`, that carries notSaved. No other command returns `imported` with notSaved (checked map.rs and trash), so no false failure.
- remove_luts: a copy another profile names (path, identity, link) is kept. A copy whose identity can't be read and has the same length is kept and reported. Intended.
- Library open: profile_refs::refresh re-resolves presets' look references. Presets with a look reference whose saved id differs from the current resolution change in memory. It heals when the profile comes back. Intended. The refresh filter added (profile.look present) is equivalent to apply()'s own early None.
- UI toast: the save error is said separately and taken off when a save lands. Intended.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib with filters look_profiles (110 passed), lut_profiles (6), dcp (41), profile_refs (6): all pass.
- Half-right variant: the prefs_unread early return removed → 2 tests fail (a_copy_is_kept_when_the_prefs_could_not_be_read_at_open, a_saved_copy_survives_a_session_whose_prefs_could_not_be_read). The tests do catch it.
- The probe for finding 1 fails on this head, as described.
- cargo fmt --all --check: ok. cargo clippy -p lightcraft-engine --all-targets -D warnings: ok. No CRLF in the diff, no scratch files.
- cargo test -p lightcraft-mcp --lib not_saved: 2 passed. The wasm check did NOT run: the wasm32 target is not installed here.
Not run: the full engine suite, the ui-egui tests (memory limit here), cargo xtask ci, Windows and macOS legs.

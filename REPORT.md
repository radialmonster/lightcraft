Reviewed: 65707df500d114c49a9612d9cc749642fea2d3e8
Verdict: NOT CLEAN

PR #6977 (issue #5769) as a whole at claude/6977-d8 against merge base 47d9fef1 with upstream main. Commits up to
80b50d71 were reviewed CLEAN in report-6977-d7-review; I rechecked that regression list against the diff. The newest
commit, 65707df5, answers thread PRRT_kwDOU1ac_M7JQZDm. I read all of it and probed it.

Neighbour list (made before I read the author's report)
- Writers of copies into Profiles/: look_profiles::write_copy (profile.import and preset.import Looks, from zips and
  folders too; dry runs write nothing), .cube import (lut_profiles import), .dcp import_files. Nothing else writes
  there (grep).
- Where the held names come from: prefs.json read at open in each form: missing; read; damaged and set aside;
  unreadable (read error, so blocked); damaged and couldn't be set aside (blocked); ids refused by trusted(); empty
  file fields; entries pointing outside Profiles (older libraries); Windows paths in a library moved between systems.
  Also: a save that lands, a save that fails, a save refused because prefs.json is blocked, save_prefs_or_undo,
  close, switch, reopen of the same folder, an in-memory or web library, and a second process on an unlocked library.
- The session's own entries: profiles added earlier in the same batch (one snapshot per batch), deleteImported,
  deleteGroup and deleteCamera with a failed save, and rename.
- Matching: case, Unicode lowercasing against slug stems, `\` against `/`, the MAX_COPY_NAMES limit.
- Cleanup: replaced_copies, unsaved_copies and the Unsure retry against a held name that a new copy reuses later.
- An ordinary restore: the same text reimported while its copy is missing.
The author's list covers all of these except the ordinary same-text restore (nit 2). It names the unreadable-prefs
case and the two-process case only as follow-ups. That is finding 1.

Regression pass (inputs whose result differs from main, whole diff)
- profile.import / preset.import with a failing prefs save: main returns Err; now Ok with every row plus notSaved
  (intended). mask.importEffects: same answer as main (it still saves and errors itself).
- preset.import: one save after the batch, skipped when nothing changed (intended).
- Reimport of a changed Look: main overwrote the copy in place. Now the copy goes to a new name, and the old copy is
  removed after the next save that lands while the lock is held, unless a profile names it (intended).
- A name that already holds a file, or that gets one between the check and publication: main replaced the file; now
  the next name is used (intended).
- New in 65707df5: a name that no file has but that the prefs on disk or the session's entries hold now goes to the
  next name. For a changed version this is intended. For the same text reimported while its copy is missing, main and
  80b50d71 wrote it back under the saved name; now it goes to _2 (nit 2).
- New in 65707df5: a name held in another letter case, or under a Windows path, is skipped too. On a case-sensitive
  volume that costs one name and does no harm.
- deleteImported / deleteGroup: a copy another profile names (also under an alias) is kept; uncertain ones are kept
  and listed in failed (intended).
- command_batch / cli run: imported + notSaved counts as failed, also one level down under `profiles` (intended).
- Library open: a preset's Look id is resolved again against the loaded profiles (intended). The new pre-filter in
  profile_refs::refresh (`profile.look` present) matches what apply() already returned None for, so no result
  changes.

Findings

1. (data mixed up; the #5769 symptom by another path) When prefs.json can't be read at open, a new copy still takes
   the name of a copy those prefs name.
   crates/engine/src/library.rs:2083-2093 (held_copy_names, empty saved_copies when prefs are unread, set at
   library.rs:1302) and crates/engine/src/cmd/lut_profiles.rs:419-448 (write_profile_copy).
   Scenario, reproduced by a probe test on this head (not committed):
   - Import Look v1 and close the library.
   - Its copy Profiles/probe-batch-probe-profile.xmp goes missing.
   - Reopen while prefs.json can't be read (a read error; in the probe, a folder at that path). profile.import of v2,
     same UUID: the copy is written to probe-batch-probe-profile.xmp (notSaved: prefs.json couldn't be read).
   - Once prefs.json reads again, reopen: the saved entry has v1's settings and reads v2's table.
   The author's doc and report call this a follow-up. It is in code this PR adds, and REVIEW.md counts it as a finding.
   The same cause has a second form, an unlocked library open in two processes: a name held only by the prefs the
   other process saved is invisible here.
   Fix: see Root cause. Minimum if that is too large: while prefs.json is blocked, write no copy (fail each row with
   the blocked message). No save can land in that session anyway, so such a copy is never named and only does harm.

Root cause
I worked out the cause before reading the author's report. A copy's file name says nothing about its content, so
one name can be reused for other bytes. Any prefs that name the path then read the wrong content.
The newest commit does not remove that. It adds a list, saved_copies, kept in step by hand with what prefs.json
holds, and treats a name as taken when the list or the session names it. That is the symptom-fix pattern REVIEW.md
describes: a list to keep in step by hand. It covers only prefs this session has read or written. It cannot cover
prefs it couldn't read (finding 1, probe above), prefs another process saved, or a .corrupt copy the user puts back.
Fix at the cause: name each copy after its content, `<stem>-<short hash of the bytes>.<ext>`. Leave the existing
names in old libraries as they are; the prefs keep their paths.
- Any prefs, readable or not, from any process, that name such a path either find the file missing or find exactly
  the bytes they were saved with.
- A same-text reimport writes back the very name the saved entry has, which repairs it.
- write_profile_copy only needs the existing "never replace a file" rule: if bytes are already at the hashed name, the
  copy is that file.
- saved_copies, HeldNames and their tests can go.
The author's report says the cause is "who owns a name was read from the disk, not from the prefs". That is one layer
up: the prefs that own a name aren't always readable, so the ownership list can't be complete. Content-named copies
don't need it.
Points the commit does settle: the thread's exact scenario with readable prefs (Look and .dcp), names freed by a save
that lands, matching in any case, Windows separators.

Nits
1. tests::look_profiles::a_missing_copys_name_stays_the_saved_preferences (tests/look_profiles.rs:438) still passes
   when held_copy_names returns only the session's names (I ran it). Its doc says "Across a reopen too: the names
   come from the preferences as read", but only the .dcp test proves that. The reverted fix fails both tests (I ran
   that too).
2. Ordinary case changed: the same text reimported while its copy is missing now goes to <stem>_2. While saves fail,
   or with blocked prefs, the reopened library still reports the table missing; main and 80b50d71 restored it in
   place. Content-named copies (Root cause) remove this.
3. docs/whats-new.md:17 and the PR body draft say a new copy never takes the name the saved preferences give a missing
   copy. Not true when they couldn't be read at open. Make the sentence say that, or fix finding 1.

Reply lines
- PRRT_kwDOU1ac_M7JQZDm: true for readable prefs.
- REVIEW: it states the unreadable case honestly, but calls the fix "at its cause". See Root cause.

Out-of-scope follow-ups (main behaves the same, in code this PR doesn't change)
- profile.deleteCamera removes the copy before its save (crates/engine/src/cmd/dcp_profiles.rs, delete).
  Scenario: the save fails and the app closes; the reopened library lists a camera profile whose file is gone.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- Engine lib tests filtered look_profiles|lut_profiles|dcp|profile_refs (RUST_TEST_THREADS=2): 157 passed. My
  probe, added only for this run, failed as finding 1 says.
- Revert checks: held_copy_names emptied makes the Look and .dcp tests fail; session-only names make the .dcp test
  fail and let the Look test pass.
- No CRLF; no scratch files; no other vendors' names in new prose.

Checks not run
- wasm check, mcp and ui-egui tests, the full engine suite, cargo xtask ci, Windows and macOS.

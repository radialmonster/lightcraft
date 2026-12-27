Reviewed: a2b2a99563e1cb583e9447a773ff6df0650d21ad
Verdict: NOT CLEAN

Review of PR #7029 as a whole at claude/7029-d3 (c24e923, b7c4b73, 7c3fa1f, a2b2a99) against merge base 1052e8cf2. The newest commit, a2b2a99, got the closest reading.

Neighbour list (made before reading the author's report)
- Entry points of Paste, Paste from Previous and Sync: menu bar, shortcuts, grid context menu, bottom bar, Paste Selected Settings, control channel and mcp --connect (pending answer), CLI and headless MCP (run_here in place), the web build (job runs inline, panic=abort).
- The AI-mask paste (sam): Pending::new, the queue, check_current, finish, and the time between the measurement and the delayed commit (a queued paste can wait minutes).
- What the worker's Auto depends on: the decode (camera profile id AND the profiles' content, infrared, hot pixels, chosen lens, denoise spec), the conversion, the thumbnail level, normalize_wb.
- Shared code with Convert Negative of a selection and the roll: Unchanged, read_batches, profile freshness.
- Journal: record at start, forget on stop/refusal/dying worker, NotSaved kept, the 10,000 drain.
- Undo/redo (rewinds, also failed ones), take_back, library switch, remove/relink, camera profile change, kept-own-profile notes, interaction serial.
Compared with the author's list: the same ground, except the camera-profile change during the AI-mask stage, which the author's list covers only up to PasteRun::apply (finding 1).

Findings

1. Medium. An AI-mask paste stores the worker's Auto white balance (and the measurement) after the camera profiles changed, though the PR says such a write is refused.
   a2b2a99 makes the AI path take the worker's Auto: Pending::finish commits through commit_with_worked_out_wb with self.auto_wb (crates/engine/src/segment/paste.rs:468), and refresh_auto_wb_in takes an entry when auto_reads_alike holds (crates/engine/src/lib.rs:602-604, 2784). auto_reads_alike compares profile.id only, not the profiles' content. The profiles key is checked once, in Unchanged::check at PasteRun::apply (crates/engine/src/cmd/negative.rs:716), which for an AI paste runs when the Pending is created, not when it writes. Pending::check_current (segment/paste.rs:474-495) checks rewinds, library, the targets' settings and content, but not crate::camera_profiles::profiles_key().
   Scenario: copy Convert Negative (without Negative Measurement) with a Describe mask from a negative whose camera profile is an imported one; paste onto 20 unmeasured raws on Auto. The scans are measured, the paste is queued behind another AI paste. Meanwhile the user replaces that profile file in the camera-profiles folder (same id, other data). When the masks finish, the paste commits the measurement and the Auto numbers made from pixels decoded with the old profile, without a read, while every render now uses the new profile. Before a2b2a99 the AI path read Auto again at commit (with the current profiles); main measured synchronously but also re-read Auto at commit. docs/convert-negative.md ("a change of the camera profiles meanwhile" writes nothing) and the reply to PRRT_kwDOU1ac_M7JGjMl ("the write is refused when the profiles changed since the plan") are not true for this path.
   Fix at the root: let Pending carry the profiles key of the plan (Unchanged::profiles, passed through PasteItems or paste_commit) and refuse in check_current when it differs, with the same "No settings were pasted; try again" wording as the undo/redo refusal; that also covers the stale measurement. Test: a sam test like an_ai_mask_paste_commits_the_auto_white_balance_its_worker_worked_out with the Pending's recorded key flipped (as with_other_profiles does), expecting no change and the redo history kept. Established by reading; no probe was run (the key is process-wide).

Regression pass over the whole diff (inputs whose result differs from main)
- Any paste/sync from the app while a measuring paste runs is refused with a toast, also one that measures nothing and has disjoint targets. Main had no such refusal. Intended by design (documented); noted, not a finding.
- A paste/sync that brings a conversion without its measurement onto unmeasured photos: app answers {pending: true, frames} instead of the result; wait: true, CLI and headless MCP unchanged. Intended.
- An ended interaction serial: still refused (now before planning); a live serial is stripped before journaling. Same as main.
- Journal: measuring pastes journal at start; stop, refusal, dying worker forget it; NotSaved keeps it. Main journaled only on success (NotSaved included). Intended.
- AI-mask paste: an undo or redo (failed ones too) between the paste and the end of the mask compute now refuses it; main committed and dropped the redo history. Intended by thread PRRT_kwDOU1ac_M7JGjMp.
- AI-mask paste: require_model and check_paste_queue are checked before measuring and again at commit; same errors as main, earlier.
- Empty target list: {"changed": 0} as main.
- Sync: same ops (develop_op_carried) and result as main's paste_ops; ai=false as before.
- refresh_auto_wb_in: only commits given worked_out (measuring pastes) behave differently; every other commit passes GivenWb::NONE / kept as before. With worked_out, a target matching on profile id, infrared, hot pixels and conversion takes only the worked wb; others read as before. Finding 1 is the one input where this differs wrongly.
- Kept-own-profile notes re-added in PasteRun::apply; a set, so the in-place path counts once (verified by the existing test).
- Dying worker: was journal kept + generic "failed" toast; now forgotten + specific toast. Intended.

Nits
- None beyond the above.

Out-of-scope follow-ups
- Convert Negative of a selection still works out Auto on the UI thread at commit (crates/engine/src/cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in). Scenario: convert 50 raws on Auto; the window stalls after the activity row ends. Already listed by the author.
- An AI-mask paste on main already stores a measurement made before a camera-profile change during the mask compute (segment/paste.rs check_current); the fix of finding 1 covers it.
- tasks::poll (crates/ui-egui/src/tasks.rs:149) runs no `done` for any other worker that dies; a catch_unwind in tasks::start would cover all tasks.

Checks
Ran (RUST_TEST_THREADS=2, at a2b2a99, engine with --features sam):
- cargo fmt --all --check: clean.
- lightcraft-engine lib tests, filters negative (161 passed), paste (53 passed, incl. the new sam test), auto_wb (42 passed), journal (6 passed).
- lightcraft-ui-egui lib tests, filter tests::negative: 36 passed.
- Diff hygiene: no CRLF, no other vendors' names in the diff or commit messages.
- Reverted the catch_unwind around the paste worker (negative_task.rs:137): a_background_paste_whose_worker_dies_leaves_the_journal fails at the journal assertion (tests/negative.rs:980); restored after.
Not run: clippy, the wasm check, the full suites, cargo xtask ci, GPU tests, desktop control-channel and MCP runs, a probe for finding 1 (by reading).

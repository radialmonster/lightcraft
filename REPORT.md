# 7029-d8 report (fix step)

Branch claude/7029-d8, head a243d8d9c (a243d8d9cab2658a186b28c664da35f53757b1ff).
- Base: claude/7029-d7, 10c559575 (the merge with upstream main a85c3e7a0).
- Main was not merged again: upstream main (39 commits newer) still merges into this branch with no conflict (git merge-tree, checked at the start).
- Commits: d3a7a8062 (the fix, its tests and docs) and a243d8d9c (the module doc sentence of the second note).
- No catalog format, look version or render cache version is touched.

## Root cause

Symptom (the maintainer's P2, 12-27 16:19). Paste a negative conversion onto A in the app, then set Exposure on B while the paste measures, let it finish, and Undo. Live, Undo takes back the paste. A replay of the journal [paste A, Exposure B, undo] takes back the Exposure instead.

The chain of "why":
1. The journal lists the paste before the Exposure, but the undo stack holds them the other way round. On d7, crates/ui-egui/src/negative_task.rs:156 called record_call when the worker started. The write came later, at :141, through execute_fn, which does not journal.
2. Why was the call journaled at its start? It was the call as asked ({groups}), and that call means "paste onto the selection, from the clipboard / the previous photo / the active photo". It means that only against the session at the moment it runs. d7 put it where its inputs still held, the start; the comment at d7 negative_task.rs:96-97 says so ("they may change the selection it pastes onto"). Journaled at the write instead, the same call would paste onto whatever is selected then. The maintainer's own scenario selects B, so it would paste onto B.
3. The decision in the code: the journal took the call as asked, not a call made of what the plan had captured (its targets and its source). No single position in the journal is right for the call as asked: at the start the order is wrong, and at the write the meaning is wrong. The next "why" leaves this code: the journal itself just replays calls in order (Session::execute; journal.list, cmd/query.rs:638).

Other symptoms of the same cause:
- A replay through the app's control channel ran the paste in the background again (the journaled call had no wait), so the replayed calls after it overtook it once more.
- Paste from Previous and Sync, replayed, take their settings from the previous or active photo at replay time, which differs when the user switched photos while the paste read.
- A paste that wrote nothing needed a second mechanism, forget_call, to take its entry out again. That function removed the last entry equal by value, so it could remove a different, identical entry.
- Copy again while a paste reads: the live paste writes the old clipboard, and a replay at the write position would paste the new one.
The fix leaves none of these.

Earlier rounds of this pull request (d1 to d7, threads PRRT_..ZKV and ..ZKX, and the profiles rounds) had the same shape. The plan, made when the paste starts, and the write, made later, each read the session on their own and so disagreed: the Auto source, the AI-mask settings, the camera profiles. Each was fixed by making the plan's capture the one owner. This finding is that pattern again, for the journal. Fixed the same way: the plan makes the journaled call from what it captured, and the write is checked against it.

The fix (one owner, one rule, in one place):
- PastePlan::new builds the call to journal from the plan's own What (crates/engine/src/cmd/paste.rs, What::call). It is the asked call without its interaction serial, with:
  - ids: the photos the plan pastes onto,
  - from: the photo the settings come from, for Paste from Previous and Sync,
  - wait: true, so that a replay through any frontend writes it in place, at that position.
- The app writes the finished paste through the new Session::execute_call(id, call, apply) (crates/engine/src/lib.rs). That is run_command with the call, the same place that journals every command run in place. So the entry goes in at the moment of the write, in the order of the undo steps. It goes in also when only the save failed (run_command records before persist), and never when apply refuses or the worker was stopped or died.
- The one rule, in PasteRun::apply: the write is refused unless the journaled call, planned again against the session now (What::of + What::same), plans the same paste: same command, photos, pasted settings, source profile, source photo and Upright source. Targets that were edited are refused by Unchanged, as before. This rule adds the source side: Copy again, or an edit of the copied groups of the source photo while the paste reads. An edit outside the copied groups still lets the paste land (a_paste_lands_after_changes_to_other_photos edits the Sync source's exposure, and it passes).
- Removed: record_call at the start, forget_call (from the engine and its three callers), and finish()'s bool. finish() is main's again, plus an Option for the call to journal.
- To make the call self-contained, develop.pastePrevious gained `from`, and develop.sync gained `ids` and `from`. Both now have explicit_targets: true, so a call that names its photos is not held back by the selection, as with other commands that take ids.

Simpler designs tried and why they don't work:
- Journal at the write the call as asked: the selection and the active photo moved, so the replay pastes onto other photos. This is the maintainer's own case.
- Carry the pasted settings in the call: the write also depends on the source's profile (carried_onto) and its orientation and file (Upright), so the call would have to carry a second paste format. Refusing when what is pasted changed is narrower than refusing on any edit in between, and it matches the rule Unchanged already applies to the targets.
- Refuse the paste whenever another edit came in between: the brief prefers journal order, and the maintainer's scenario would then lose the paste.

## Every command whose edit is committed later than its journal entry

- Background Paste, Paste from Previous, Sync that measure: fixed here.
- AI-mask paste (crates/engine/src/segment/paste.rs, the pending and queued paste). The command returns {pending: true}, run_command journals the call then, and the edit is written when segmentation finishes (poll, around :545-575). Main has this too: follow-up. A paste that measures and then computes AI masks is journaled at its measured write, which is when the AI phase starts, exactly as main's in-place paste with AI masks is.
- Not journaled at all, on main as here: Convert Negative of several photos and Measure Selection as a Roll (negative_task::start, execute_fn), Auto Settings, Find Film Defects, Find Similar, photo reload, metadata read, import batches, Lightroom catalog import. That is a different fault (missing, not misordered): follow-up.
- folder.synchronize (crates/ui-egui/src/sync.rs:729) already journals when the run ends. It is the one place that did this; this change does the same through run_command instead of a separate record_call.
- Edit In comes back as its own later command, so it is not affected.

What a replay does with the recorded call:
- When a target's settings differ at replay: it is an ordinary in-place paste of the same settings from the same source onto the same photos, so it measures each target that has no measurement then. In a faithful replay the targets are as they were live, because Unchanged refused the write otherwise.
- A paste that was refused, stopped or whose worker died is not in the journal.
- Several pastes at once: the app refuses a second paste or sync while one measures. Two in flight (made through measure_paste directly, in the test) are journaled in the order they were written.
- CLI, headless MCP and wait: true run in place. run_command journals the asked call at the same moment as the write, unchanged from main. mcp --connect and the control channel go through the app path above.

## Neighbour list

- negative_task::paste / measure_paste (app background paste): changed.
- In-place paste commands (cmd/develop.rs, PastePlan::run_here): covered. They are journaled by dispatch as on main. The What recheck also runs there, but nothing moves between plan and write, so the result is unchanged (engine paste/segment/negative tests pass).
- Web (wasm): the same negative_task code, with the work run at once and done on the next frame: changed the same way. The wasm check is listed under Checks.
- AI-mask pending and queued paste: follow-up (above).
- Convert and Roll background jobs: not affected; they still pass None (execute_fn), as on main.
- Undo or redo, another library, a target edited or removed while the paste reads: Unchanged refuses as before; nothing is journaled (test a_paste_that_is_stopped_or_overtaken_writes_nothing).
- Unsaved write: journaled (test a_background_paste_that_is_applied_but_not_saved_stays_in_the_journal).
- interaction serial: stripped from the call (test a_background_paste_checks_the_interaction_serial_and_journals_without_it).
- Copy and clipboard, the previous photo, the active photo: now part of the rule (test a_background_paste_whose_source_changes_while_it_reads_writes_nothing).
- Older versions and files on disk: none. The command journal is in memory only (Session.journal; journal.list); the catalog log is untouched.
- Caches, CPU/GPU, presets, Auto Sync: not affected; no read or render path changed.
- cfg search: execute_fn, record_call, forget_call, measure_paste, finish, PastePlan, PasteRun and What across the whole repository, cfg(windows), macos and wasm32 code included. forget_call had no other user. execute_call is new. measure_paste's signature is unchanged. finish is private to negative_task.rs. None of these is behind a cfg.

## Tests

New or changed in crates/ui-egui/src/tests/negative.rs:
- a_replay_of_a_background_paste_and_an_edit_while_it_reads_undoes_what_was_undone_live (the review's case, for Paste, Paste from Previous and Sync). Paste onto two photos; while it reads, select a fourth photo and set its Exposure; finish; Undo. Live, the paste is taken back and the Exposure kept. The journal as it stood before the Undo, replayed on a fresh session followed by Undo, gives the same settings for all four photos. After Redo on both, the same again.
- two_background_pastes_that_finish_in_the_other_order_replay_in_that_order: two pastes started in one order, the first held until the second is written. The journal lists them in write order. Undo takes back the first started, and a replay plus Undo ends in the same state.
- a_background_paste_is_journaled_where_it_is_written (replaces a_background_paste_keeps_its_place_in_the_journal). Not journaled while it reads; after it, the order is [library.select, paste], with ids and wait: true. A stopped paste leaves no entry.
- a_background_paste_whose_source_changes_while_it_reads_writes_nothing: Copy again (Paste), or an edit of the copied group on the source (Paste from Previous). Nothing is written, the toast says why, and there is no entry.
- a_background_paste_whose_worker_dies_leaves_the_journal and ..._checks_the_interaction_serial_...: changed only where they asserted an entry while the paste reads.

On d7 (its five source files checked out, these tests kept), four fail:
- is_journaled ("not journaled while it reads"),
- source_changes ("nothing is written"),
- a_replay (the journaled call goes pending in the replay),
- two_background ("in the order they were written").

Half-right versions tried, all in one build switched by a temporary environment variable (removed before the commit):
- call without from: is_journaled and a_replay fail. Paste from Previous is refused live, because the source moved with the selection.
- call without wait: is_journaled, a_replay and two_background fail.
- no recheck at the write: source_changes fails (Paste).
- recheck that ignores the pasted settings (only photos and source): source_changes fails (Paste from Previous).
With the real code, all five pass.

## Inputs whose result differs from main (regression pass over this round's diff)

- develop.sync with ids: main ignored them and synced to the selection; now it syncs to them. With ids and an empty selection, main refused (Disabled); now it runs.
- develop.pastePrevious with ids and no active photo: main refused (Disabled); now it pastes from the previous photo when there is one.
- from on either command: new.
- Background paste: refused when what it pastes changed while it read (above). Journaled at the write, as the pinned call.
- Calls without ids or from, and every in-place paste: no difference.

Outside reader's pass:
- The extra work at the write is What::of: a clipboard clone and extract_groups, no file read, on the UI thread as on main.
- The reply and the journal come from the job's own plan.
- forget_call, a delayed cleanup by value, is gone.
- The test waits poll with a timeout (headless::test_wait) and use no fixed counts.

## Second note: "nothing is converted without a measurement"

True only for a paste that stops or is refused. A target whose scan doesn't read, or has no tonal range, converts from the preset's levels and is listed in notMeasured, as in place. Corrected in the module doc of crates/engine/src/cmd/paste.rs and in the body below. docs/convert-negative.md already said it right.

## Threads

- PRRT_kwDOU1ac_M7JQZKV: the d6 answer holds on a243d8d9c. This round does not touch Session::auto_wb_reads, MeasurePlan or the Thumb source choice. Engine filter "paste" passes, a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it included.
- PRRT_kwDOU1ac_M7JQZKX: the d6 answer holds on a243d8d9c. auto_reads_alike and the AI-mask commit are unchanged, and the engine segment filter passes.
- REVIEW (maintainer 12-27 16:19, journal order): true. Fixed at its cause. The paste is journaled by the session's command wrapper when it is written, in undo order, as a call that names its photos and source and runs in place. The write is refused if that call would now plan another paste. Tests: the review's case live vs replay plus Undo, two pastes finishing in the other order, and a stopped paste with no entry. All fail on d7.

## Checks

Ran (RUST_TEST_THREADS=2):
- lightcraft-engine lib, built with --features sam, filters negative|paste|segment|journal|undo|sync: 532 passed.
- lightcraft-ui-egui lib, same filters: 312 passed, 1 ignored (an existing #[ignore]).
- The tests::negative filter alone: 39 passed.
- The d7-revert run and the half-right runs above.
- cargo fmt --all --check: clean.
- cargo +stable clippy (rustc 1.101.0, after rustup update stable) -p lightcraft-engine --features sam -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings: clean. Its only warnings are cargo's unused workspace dependency notes from main's Cargo.toml.
- cargo xtask wasm: passes. None of its 42 warnings is in a file this round changed.

Not run:
- cargo xtask ci.
- The full engine and ui-egui suites (the ui-egui suite runs out of memory here).
- GPU tests.
- The desktop app driven over the control channel.
- The engine tests without the sam feature (the sam build includes them).

## Follow-ups

- The AI-mask paste (pending or queued, crates/engine/src/segment/paste.rs) is journaled when it is asked and written when segmentation finishes. A replay of [AI paste, edit of another photo, undo] undoes the edit. Main has this.
- Background jobs written through execute_fn are never journaled: Convert Negative of several photos, Roll, Auto Settings, Find Film Defects, Find Similar, reload, metadata read, imports. They could use Session::execute_call with a call that names their photos.
- Carried over from d6/d7, unchanged:
  - Convert of a selection still works Auto out on the window's thread at its commit.
  - The in-place paste caches neither its scans nor its Auto reads.
  - Nothing checks a lens database reload between read and write.

## Pull request body (full draft)

Title: unchanged.

Pasting a negative conversion without its measurement onto photos that have none measures each photo on its own scan. That read a raw per photo on the UI thread. Paste, Paste from Previous and Sync now work the way Convert Negative of several photos does: the command is split into a plan, a run on a worker and an apply. In the app, an activity row (Measuring pasted negatives, kind pasteNegatives) counts the reads and stops with its ✕. The paste is written as one undo step when the last read is done. A call with wait: true, the CLI and headless MCP run it in place. Pastes that measure nothing run in place as before.

A paste that is stopped or refused writes nothing, so no photo is left converted halfway. A photo whose scan can't be read or has no tonal range converts from the preset's levels and is listed in notMeasured, as in place. The paste is refused by any of these changes before the write:
- an edit of a target, its removal or relinking, or a change of its file,
- a change of what it pastes: Copy again, or an edit of the copied groups of the photo the settings come from,
- an undo or a redo,
- another library,
- a change of the camera profiles when the paste had a raw to read (whether that read loaded, failed, or was refused because the profiles changed under it; a JPEG or TIFF scan is developed with none).

This also holds while AI masks pasted with the conversion are computed, and while the paste waits in the queue behind another. A toast says which change it was. Convert Negative of several photos and Measure Selection as a Roll follow the same rule for the camera profiles. Rating or editing other photos meanwhile does not refuse it.

The command journal lists a background paste when it is written, in the order of the undo steps, so a replay undoes what Undo undid. It is listed as a call that names its photos (ids) and, for Paste from Previous and Sync, the photo the settings come from (from), with wait: true. A replay therefore pastes the same settings onto the same photos, whatever the selection then. develop.pastePrevious accepts from, and develop.sync accepts ids and from. A paste that writes nothing is not listed. One that is written but cannot be saved yet is.

A target on Auto white balance may need a new Auto: when it is measured, or when its conversion changes. That Auto is read on the worker too, from the same pixels Auto reads everywhere else. Session::auto_wb_reads is the one choice refresh_auto_wb and every commit now make: a thumbnail-level source in memory, else one fitted from a larger one in memory, else the file. A target whose pixels did not load keeps its white balance and is listed in autoWbKept, as when a commit's own read fails. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read. Photos that keep their own camera profile are still reported. The Upright correction a paste brings from its source photo is settled when the paste is planned, as in place.

(Keep the existing Fixes line of the pull request unchanged.)

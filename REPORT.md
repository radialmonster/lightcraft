# 7029-d5 report

Branch claude/7029-d5, head c95ef1839c204a0a24249edc00b897b3a88c7cef, base a8cd2bd21eebd7f37e89936ad13d395cce9ea58b (claude/7029-d4). One commit on top. Main was not merged in.

## Root cause

Symptom (report-7029-d4-review finding 1): a measuring paste stores an Auto white balance on a target that differs from what refresh_auto_wb gives the same photo, when a thumbnail-level source of the photo is in memory.
- Why does it differ? The worker worked Auto out on its scan fitted to thumbnail size (d4 cmd/negative.rs:514, `src.fit(Thumb)`), while refresh_auto_wb reads sources_with(Thumb) (d4 lib.rs:2737), and the commit stores the worker's numbers without a read (d4 lib.rs:2784).
- Why do the two read different pixels? sources_with(Thumb) goes through MediaCache::source_ref_plain (media/cache.rs:624), which takes a cached Thumb source first, then a fit of a cached Preview or Full, then the file. The worker did not ask that function; it repeated one branch of it (the fit of the Preview) by hand.
- The decision in the code: there were two owners of "where does Auto read this photo from": source_ref at Thumb level, and a copy in MeasurePlan::run. Next "why" leaves this code.
Other symptoms of the same cause, found by probe (see Tests): only a Full source in memory (refresh fits it, the worker fitted the scan: (6160, 17) against (50000, 102)); nothing in memory (refresh reads the file at thumbnail size, the worker fitted the preview-size read: (6160, 17) against (6155, 16)). Not probed, same cause: a photo with a denoised picture (source_ref never fits a thumbnail from a larger source then), a cached source refused by the lens or hot-pixel fit.
Item 2 has a second, related cause: the worker read Auto only for the photos it measured, and kept no result for a read that failed. So the commit still read, on the window's thread, a target that kept its measurement but needed a new Auto, and a target whose read failed.

What the rounds had in common: d2 to d5 each found one more place where the worker's copy of a commit-time decision differed from the commit's: which photos need Auto (d2), AI-mask settings (d3), the profile check at the delayed write (d4), the source of the pixels (d5). The fix makes the worker use the commit's own pieces instead of copies:
- one source choice, `Session::auto_wb_reads` (media/session.rs), which is frame_reads at Thumb level. refresh_auto_wb and every commit (refresh_auto_wb_in, through `auto_wb_here`) and the paste's plan all call it. What is in memory is settled at the plan; a file is read only when a read is loaded, on the worker.
- one set of facts, `Session::read_facts`, now also used by sources_with itself (load_reads), and one calculation, work_out_auto_wb.
- one rule for who takes a new Auto: the commit's needs_own_auto in refresh_auto_wb_in decides, as before; the plan only reads ahead for every candidate (measured, or needs_own_auto against the current settings).
- one outcome handler, `settle` in refresh_auto_wb_in, for a read made in place and one made ahead, failures included: a failed read ahead keeps the photo's white balance and lists it in autoWbKept, exactly as a failed read at the commit does.
Removed code: the hand-written fit in MeasurePlan::run, and DecodedSource::fit (folded back into load_source, as on main). Added state: `WorkedWb.failed` (a failure must be carried to the commit, or the commit would read again) and `Reads.profiled` (nit 3). The simpler design, letting the commit read Auto as on main, is what the issue's reviewers asked to remove (a read on the window's thread). Keeping the decoded scans for the commit to fit would hold a preview-size image per target in memory until the commit, unbounded for a large selection.

## Neighbour list

- refresh_auto_wb (single photo: develop.wb auto, Auto Sync, presets via commit): changed, now through auto_wb_here; same source, facts and numbers as before (it was sources_with(Thumb) + work_out_auto_wb; now frame_reads(Thumb) + load_reads + the same facts).
- refresh_auto_wb_in (every commit with AutoWb::Refresh): changed; read path as above, outcome through settle. Same results for every commit that is given no read-ahead.
- sources_with (scans, pickers, Auto Sync's own_auto_wb, other callers): changed internally (split into frame_reads + load_reads, facts from read_facts); same expressions, same cache insert and learning.
- own_auto_wb (sync_same.rs:113, Auto Sync): not affected, it does its own read through sources_with; same source choice already.
- Paste, Paste from Previous, Sync that measure (app worker; wait:true, CLI, headless MCP, web in place through run_here): changed, Auto read in MeasurePlan::run for all candidates.
- Pastes that measure nothing: not affected, no plan reads, the commit reads in place as on main.
- AI-mask paste (Pending, active and queued): covered; it commits through commit_with_worked_out_wb with the same WorkedWb list, failures included.
- Convert Negative of a selection, Roll: changed only by nit 3 (profile check counts only when a raw was read). Their commit still reads Auto at write, as on main (follow-up).
- Camera profiles: a stale decode on the worker is refused (read_batches), for the Auto reads too; the write is refused when they changed since the plan and a raw was read.
- Caches: the worker's Auto reads are not stored (as its scans); in place they are stored as before. The cache can change between plan and write; the paste uses what was in memory at the plan (as the brief asks).
- GPU and web worker wire: not affected (CPU Auto); web runs in place.
- Undo, redo, library switch, edits, removal, file change: covered by Unchanged/Pending as before.
- Stop part way: the Auto pass checks the cancel flag between batches; a stop writes nothing.
- Activity row progress: its total now counts the Auto reads after the scans; the `{pending, frames}` answer still counts scans.

## What changed

- media/session.rs: `auto_wb_reads` (the source choice), `auto_wb_read` (its facts for a worker, `AutoWbRead::work_out`), `auto_wb_here` (load on this thread and work out), `load_reads` (sources_with's loading, facts from read_facts).
- lib.rs: `WorkedWb {id, settings, failed}`; refresh_auto_wb and refresh_auto_wb_in read through auto_wb_here; one `settle` for a read made here or ahead; needs_own_auto pub(crate).
- cmd/negative.rs: MeasurePlan plans Auto reads (auto_wb_reads) for each target on Auto that is measured or needs_own_auto, when the paste measures; run does a second read_batches pass after the scans, with the measurement found, recording failures; fill hands WorkedWb to the commit. read_batches returns `Reads {learned, profiled}`; Unchanged::check counts a profiles change only when profiled (Convert, Roll, paste). Pending's profile key is set only when profiled.
- media/source.rs: back to main (DecodedSource::fit removed).
- docs/convert-negative.md, docs/background-tasks.md: Auto source, failure, profiles only for raws.

## Tests

New (crates/engine/src/tests/negative.rs), replacing a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read:
- a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it: four memory states at the plan (own Thumb beside the scan, only the scan, only a Full, nothing: the demo file), each with the target already on Auto and with the paste bringing Auto. A different thumbnail is put in memory before the write. Asserts equality with refresh_auto_wb on the state of the plan, and that a read at the write would differ.
- a_measuring_paste_reads_the_auto_of_a_target_that_keeps_its_measurement_on_the_worker: the target keeps its measurement, its conversion changes; equality with refresh_auto_wb, decoy thumbnail at the write.
- a_measuring_paste_of_a_tiff_reads_its_auto_from_the_file_and_ignores_the_camera_profiles: imported TIFF scan, nothing in memory; written despite a profiles change (with_other_profiles); equality with refresh_auto_wb from the file.
- a_target_whose_auto_read_failed_on_the_worker_is_not_read_again_at_the_write: TIFF removed before the run, back before the write; autoWbKept names it, its white balance is kept, notMeasured lists it.
- segment::paste test an_ai_mask_paste_commits_the_auto_white_balance_its_worker_worked_out updated to the WorkedWb type.
Against d4's code (engine sources of a8cd2bd, new tests): all four fail (thumb case (6637,-6) vs (13511,-14); kept-measurement (6221,5) vs (5852,2); failed read: no autoWbKept; TIFF: refused "camera profiles changed"). Case by case on d4: "only the scan" passes (d4 handled it), "only a Full" and "nothing" each fail alone.
Half-right versions, one build: Auto planned only for measured targets (kept-measurement test fails); failures dropped from the read-ahead (failed-read test fails); profiles counted for every read (TIFF test fails). The where-refresh test passes there, as it should. The d4 run is the half-right "fit the scan except a cached thumbnail".

## Regression pass (inputs whose result differs)

From d4 (this commit):
- A target on Auto with a thumbnail, Full source or nothing in memory: its pasted Auto is now refresh_auto_wb's (was the scan's fit). Intended (finding 1).
- A target on Auto that keeps its measurement and needs a new Auto, in a paste that measures: read on the worker, not at the write. Same number as before when the cache did not change between plan and write; when it did, the plan's memory wins (intended by the brief).
- A target whose Auto read fails on the worker: kept white balance + autoWbKept, even if the file is back by the write. Before: read again at the write. Intended (item 2).
- Convert, Roll, paste where no read was a raw (JPEG, TIFF, PNG, demo, smart preview) or every read failed: a profiles change no longer refuses. Intended (nit 3). A run with a raw read is refused as before.
- Activity row of a measuring paste with targets on Auto: total is scans + Auto reads; the reply's `frames` is scans only.
- Cost: a target on Auto with nothing in memory is decoded twice on the worker (scan at preview size, Auto at thumbnail size), where main decoded once and fitted the stored scan on the window's thread. Off the window's thread.
- Every other commit, refresh_auto_wb, sources_with: same results (same functions, rearranged).
Whole PR against main: the d4 review's list still holds, with the Auto line now "same as refresh_auto_wb at the plan's memory".

Outside reader's pass over my diff: work on the UI thread at the plan is frame_reads (cache lookups; the existing smart-preview candidate check only for a known-offline original) and read_facts, once per candidate. No success message after no work. The failure recorded on the worker is used at the write, not re-derived. The reply is built from the job's own run. No delayed cleanup, no second job. The tests drive plan/run/apply directly, no frame counts or waits.

Wording check: "the write reads no file" holds for every target the plan read ahead, which is every target the commit's rule can pick unless its settings at the write differ in what Auto reads from those planned; the checks before the write refuse an edit, so that is only a profile refit at develop_op_with, which a paste already made at the plan.

## Nits of the d4 review

- Overclaiming texts: rewritten below and in the docs.
- Camera-profile check: fixed (nit 3 / item 3).
- The in-place paste does not store its decoded scans (nor its Auto reads) in the cache, so the loupe decodes again: not fixed; Convert does the same on main, and storing from the worker needs a bounded hand-back. Left as is.
- forget_call matches by value after the 10 000 entry trim: practically unreachable, not changed.

## Checks

Ran (RUST_TEST_THREADS=2, final head):
- cargo fmt --all --check, git diff --check: clean. No CRLF, no other vendors' names in the diff or message.
- cargo clippy -p lightcraft-engine --lib --tests -D warnings, with --features sam and default: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- lightcraft-engine lib, default features: negative 165, paste 32, auto_wb 43, journal 6, all pass.
- lightcraft-engine lib, --features sam: segment::paste 32, negative 165, paste 58, auto_wb 43, journal 6, all pass (segment::paste rerun after updating a_measuring_paste_with_ai_masks_records_the_camera_profiles_of_its_plan, which failed once because it read only a demo scene: that paste now records no profiles key, as nit 3 asks; the test now covers a raw read and a non-raw one).
- lightcraft-ui-egui lib: tests::negative 36, kept_profile 9, pass (at the final product code; only an engine test changed after).
- cargo xtask wasm: passes; no warnings in touched files.
- The reverted and half-right runs listed under Tests.
Not run: cargo xtask ci, the full engine and ui-egui suites, ui-egui clippy --tests, GPU tests, desktop control-channel and MCP runs, a benchmark of the second decode on the worker.

## Follow-ups

- Convert Negative of a selection still works Auto out on the window's thread at the commit (cmd/negative.rs ConvertRun::apply through refresh_auto_wb_in). Scenario: convert 50 raws on Auto, and the window stalls after the activity row ends. It can now plan auto_wb_reads the same way.
- A lens-database update or a preview_only change between read and write is checked nowhere (d4 report).
- tasks::poll runs no `done` for other workers that die (crates/ui-egui/src/tasks.rs:149).

## Thread lines

PRRT_kwDOU1ac_M7JGjMn: Fixed: a measuring paste reads the Auto white balance of every target its commit may need one for (measured, or its conversion changed) on the worker, from the same source refresh_auto_wb and every commit choose (Session::auto_wb_reads: a thumbnail-level source in memory, else one fitted from a larger one in memory, else the file), with the same calculation. The commit takes those numbers, or the failure of a read that did not load (the photo keeps its white balance, autoWbKept), so writing the paste reads no file on the window's thread. Tests check equality with refresh_auto_wb for each memory state, a target that keeps its measurement, a TIFF scan and a failed read, and fail without the change.
PRRT_kwDOU1ac_M7JHxlR: Fixed for the paste, background and in place, with or without AI masks: Auto is read on the worker for every target that may need it, from the source refresh_auto_wb itself chooses, and a failed read is recorded instead of read again, so the commit reads no file. Convert Negative of a selection still works Auto out at its commit; that is left for its own change.
PRRT_kwDOU1ac_M7JGjMl: Fixed: the worker's reads refuse a raw decoded with other camera profiles than the current ones (the frame is listed as not measured). The write is refused when the profiles changed since the plan and a raw was read (a JPEG or TIFF scan is developed with none), also when AI masks pasted with the conversion are computed in between or the paste waited in the queue. Each part is tested and fails without its fix.
REVIEW: The commits since 7c3fa1f (d3 to d5): a dying paste worker leaves the journal, and every write of a measuring paste, also the delayed commit of an AI-mask paste and a queued one, is refused when the camera profiles changed since the plan and a raw was read, or a target's file changed. The paste's Auto white balance is read on the worker from the source refresh_auto_wb itself chooses, for every target the commit may need it for, and a failed read is kept as a failure, so the write reads no file. Each case is tested and fails without its fix.

## Pull request body (full draft)

Title: unchanged.

Pasting a negative conversion without its measurement onto photos that have none measures each photo on its own scan. That read a raw per photo on the UI thread. Paste, Paste from Previous and Sync now do it as Convert Negative of several photos does: the command is split into a plan, a run on a worker and an apply. In the app an activity row (Measuring pasted negatives, kind pasteNegatives) counts the reads and stops with its ✕, and the paste is written as one undo step when the last one is done. A call with wait: true, the CLI and headless MCP run it in place, and pastes that measure nothing run in place as before.

Nothing is written converted without its measurement. Stopping writes nothing. So does an edit of a target, its removal, relinking or a change of its file, an undo or a redo, another library, or a change of the camera profiles when a raw was read, before the write. This also holds while AI masks pasted with the conversion are computed, or while the paste waits in the queue behind another. A toast says which. A paste that is written but cannot be saved yet keeps its journal entry. One that writes nothing (stopped, refused, or its worker failed) leaves it.

Each target on Auto white balance that may need a new Auto (measured, or its conversion changed) has it read on the worker too, from the pixels Auto reads everywhere else (Session::auto_wb_reads, the one choice refresh_auto_wb and every commit now make: a thumbnail-level source in memory, else one fitted from a larger one in memory, else the file). A target whose pixels did not load keeps its white balance and is listed in autoWbKept, as when a commit's own read fails. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read. Photos that keep their own camera profile are still reported.

(Keep the existing Fixes line of the pull request unchanged.)

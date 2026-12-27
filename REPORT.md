# 7029-d6 report

Branch claude/7029-d6, head 12878029722d5bed83ff1d353ccdf64655f07580, base c95ef1839c204a0a24249edc00b897b3a88c7cef (claude/7029-d5).
Two commits on top:
- 65a9cc758, a merge of upstream main 51efa7e9b.
- 128780297, the fix.
Upstream main was merged first, as its own commit. The merge bumps no version number: this pull request changes no catalog format, look version or render cache version.

Head sha 12878029722d5bed83ff1d353ccdf64655f07580; base sha c95ef1839c204a0a24249edc00b897b3a88c7cef; upstream main merged at 51efa7e9b7cbe2e69a5a95d62014c6578d3c7dce.

## Merge

There were three conflicts. Both sides were kept in each.
- crates/ui-egui/src/menus/run.rs: main's Find Film Defects dispatch comes first, then the negative_task dispatch, which still includes this PR's develop.paste, develop.pastePrevious and develop.sync.
- docs/background-tasks.md: this PR's rows for Paste and for Convert/Roll stay, and main's new Find Film Defects row is added.
- crates/engine/src/segment/paste/tests.rs: both tests are kept. One is this PR's a_measuring_paste_with_ai_masks_records_the_camera_profiles_of_its_plan; the other is main's a_profile_imported_between_two_selections_gets_its_own_answers.

Main also changed files this PR touches: media/session.rs, lib.rs and segment/paste.rs. Those changes are look decodes (needs_look, source_ref_temporary), from_proxy in LearnedFacts, and a model key built per selection. They merged without conflict. None of them touches the source choice for Auto, read_batches or the profiles check. All of this PR's engine tests pass on the merge.

## Root cause

Symptom (finding 1 of report-7029-d5-review): the camera profiles change after the plan, before the worker loads a raw decode that the plan found in memory, or while a file decode runs. Every such raw read is refused as stale. The paste is then written unmeasured with its Auto kept, where a later change would have refused it.

The chain of whys:
- Why is the paste written? Unchanged::check counts a profiles change only when `profiled` is true (d5 cmd/negative.rs:763), and profiled was false.
- Why was profiled false? read_batches set it only on the Ok branch, from `source.developed_with()` of a decode that loaded (d5 cmd/negative.rs:838 and :849). A read refused as stale returns Err before that point, and so does a read that failed.
- Why is that the wrong place? "This run depends on the camera profiles" is a fact about what was asked: a raw developed from its sensor data. It was derived from how the read turned out instead. The outcome itself depends on when the change lands, so the answer depended on timing.

The next why leaves this code.

Other symptoms of the same cause:
- A raw read that failed for another reason (file gone, decode error) followed by a profiles change: the paste was written.
- An offline raw served from its smart preview: profiled was false, so the paste was written.
- The AI-mask paste's recorded key (`items.profiles`, set from the same flag) was None in each of these cases, so its delayed commit was not checked either.
- Convert and Roll used the same flag, with the same timing dependence.

The fix leaves none of these.

The fix: FrameRead::profiled (media/session.rs) decides it from the read as planned.
- A decode in memory, plain or fitted, counts by its own developed_with.
- A file read counts when the photo develops a raw (Photo::develops_raw, the catalog's rule).
- Demo, smart preview and none do not count. The match is exhaustive, so a new source kind must decide.

read_batches takes `profiled` from its reads before loading any. That is one place for scans and Auto reads, and for paste, Convert and Roll. The per-load third tuple field is removed.

So the same change of profiles gives the same answer whenever it lands:
- before the worker's load (the read is stale and refused, and the run is profiled),
- during a decode (the decode is stamped with the old key, refused, and the run is profiled),
- after the reads (they loaded, and the run is profiled).
In each case the write is refused with "the camera profiles changed while the frames were read ... try again", for paste, Convert and Roll.

A raw read that failed for another reason (file gone) with the profiles moved: the write is now refused, where d5 wrote it. This is right for three reasons:
- The read was of a raw, so its result (and the write's plan for that photo) depended on the profiles had it loaded. Whether it failed before or after the change is timing, as above.
- Nothing is written, and the toast says to try again.
- The retry reads with the current profiles. If the file is still gone, the retry does what an unchanged run does: paste and Roll list the frame as not measured, and Convert fails as for one photo.
The cost is one extra retry in a rare double event. The other choice, counting only reads that did not fail for some reasons, would bring back a list of error kinds, and the answer would again depend on how the read ended.

Is this the third or a later round? Yes. Rounds d2 to d5 each found one more place where a worker-side copy of a commit-time decision differed from the commit's. Nit 3 of d4 was fixed in d5 by adding a flag derived from outcomes, which is a check one layer above the decision. This round moves the decision to the one owner of "what is read" (the FrameRead, made at the plan). The flag can no longer disagree with what was asked. No retry, timeout or special case is added. One field of the per-load result is removed, and one 7-line function is added.

The simpler design would be to count every read, with no flag. That refuses TIFF and JPEG pastes on any profiles change, which is nit 3 of d4, settled in d5. So it does not work.

## Neighbour list

- Paste, Paste from Previous and Sync (PastePlan -> MeasurePlan::run -> PasteRun::apply), app worker and in place (wait:true, CLI, headless MCP, web run_here): changed, through read_batches.
- The AI-mask paste's recorded key (`items.profiles = measured.profiled().then(..)`, checked at the delayed and queued commit): changed with it. A failed or stale raw read now records the key. The test a_measuring_paste_with_ai_masks_records_the_camera_profiles_of_its_plan still passes (raw in memory: key; demo only: none).
- Convert Negative of several photos (ConvertRun::apply) and Roll (RollRun::apply): changed, same flag.
- The scan reads and the Auto reads: one place (read_batches), covered.
- Each read's own stale refusal (fits_profiles in read_batches): unchanged.
- refresh_auto_wb, sources_with, load_reads, read_fitting (in-place reads that re-read a stale decode): not affected. They do not use Reads and they re-read instead of refusing.
- learn_from_reads and LearnedFacts::still_hold: not affected. Each read still teaches by its own decode's key.
- Find Film Defects (main's, cmd/film_defects.rs): not affected. Its own plan and check do not use this flag.
- Unchanged::check's other conditions (library, rewinds, files, settings): unchanged.
- Kinds of source: a raw decode in memory (Loaded, Fit), a raw from its file, TIFF/JPEG/PNG from file or memory, a raw with an embedded preview only, a smart preview, a demo scene. Each is covered by the unit test, except the smart preview, which goes through the exhaustive arm with the demo.
- GPU, web worker wire, caches and their keys, journal, undo/redo, library switch, stop part way: not affected. Only the boolean passed to Unchanged::check changes. A stop still returns None before any write.
- MeasurePlan::new and run (nit): the look-up of measured items is a HashSet at the plan and a HashMap in run. It was a linear scan per item.

## What changed

- media/session.rs: FrameRead::profiled (exhaustive match). Test-only FrameRead::with_profiles_moved.
- cmd/negative.rs: read_batches sets Reads.profiled from its reads, and the per-load flag is gone. The HashSet and HashMap replace the quadratic look-ups. Doc lines are updated. Test-only with_profiles_moved on MeasurePlan, ConvertPlan and RollPlan.
- cmd/paste.rs: test-only PastePlan::with_profiles_moved.
- docs/convert-negative.md and docs/background-tasks.md: "a raw was read" becomes "had a raw to read, whether it loaded, failed or was refused".

## Tests

- tests::negative::a_stale_raw_read_refuses_the_paste_the_conversion_and_the_roll. The profiles move after the plan: each in-memory raw decode of the plan is stamped with another key, and the plan's recorded key differs. Four cases:
  1. A paste whose scan is a raw.
  2. A paste whose scans are rendered sources and whose one raw read is the Auto of a target that keeps its measurement.
  3. Convert of two raws.
  4. A Roll of two raws.
  Each must be refused with the Unchanged message, with nothing written and the commit count kept. Then the same paste with the profiles there were is written.
- media::tests::a_read_depends_on_the_camera_profiles_by_what_it_was_asked. Six photos at Preview and at Thumb (fitted) level: a raw file whose file is gone (counts, and its load fails), a TIFF file, a raw with an embedded preview only, a demo, a raw decode in memory, and a rendered source in memory. Expected: [true, false, false, false, true, false].

Reverted (d5 behaviour: the flag from loads that succeeded, and the file arm not counted), one build: both tests fail.
- The paste is written: {"changed":1,"notMeasured":[{"reason":"the camera profiles changed while the photo was read: try again"}]}. That is the finding.
- The unit test gives [false, ...] for the gone raw file.

Half-right versions, one build:
- Only the scans count (the Auto pass's flag is dropped): the stale test fails at case 2. The paste is written with autoWbKept.
- A fitted decode does not count: the unit test fails at the Thumb level ([.., false, ..] for photo 5).

## Regression pass

Inputs whose result differs from d5, all under a camera profiles change between plan and write:
- A raw read refused as stale: the write is now refused. It was written unmeasured. Intended (finding 1).
- A raw read that failed (file gone, decode error): refused. It was written. Intended (see Root cause).
- An offline raw read served from its smart preview: refused. It was written. Conservative and consistent with "what was asked". A retry writes.
- The AI-mask paste in these cases now records the key, so its delayed commit refuses on a change. Intended.

Inputs that do not differ:
- A TIFF, JPEG, PNG or demo read: not refused, as in d5.
- No profiles change: there is no difference.
- The nit change: the same set membership and positions, because asked holds each item index once.

Against main the d5 review's whole-PR list holds, with the profiles line now: "a change of the camera profiles refuses a run that had a raw to read, loaded or not".

Outside reader's pass over the whole diff:
- No success message after no work.
- No delayed cleanup and no second mechanism. The flag is computed once from the plan's own reads and is not re-derived at the write.
- Work on the window's thread at the plan is now linear in the selection.
- Tests drive plan/run/apply directly, with no waits or frame counts.
- Test helpers are cfg(test) only.

## Checks

Ran at the final product code, RUST_TEST_THREADS=2:
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --features sam --lib --tests -D warnings: clean.
- cargo clippy -p lightcraft-engine --lib -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- lightcraft-engine lib --features sam, filters negative, paste, auto_wb, journal, media::tests: 268 passed. The exhaustive-match edit came after that run; the targeted rerun after it (new tests plus media::tests) gave 46 passed.
- The reverted and half-right builds above.
- lightcraft-ui-egui lib: tests::negative and kept_profile, 45 passed.
- cargo xtask wasm: passes, after installing the wasm32 target. Its warnings are all in files this change does not touch (immich, import, dialogs, panels).
Not run:
- cargo xtask ci and the full engine and ui-egui suites (the ui-egui full suite runs out of memory here).
- ui-egui clippy --tests, GPU tests, desktop control-channel or MCP runs.
- The engine tests without --features sam (the sam run includes them).

## Follow-ups

- Convert Negative of a selection still works Auto out on the window's thread at its commit (cmd/negative.rs ConvertRun::apply through refresh_auto_wb_in). Carried over from d5.
- The in-place paste stores neither its scans nor its Auto reads in the cache. Carried over.
- A lens database update or a preview_only change between read and write is checked nowhere. Carried over.

## Thread lines

PRRT_kwDOU1ac_M7JQZKV: Checked on 1287802. A target on Auto with its own cached Thumb beside a separately decoded Preview gets the Auto that refresh_auto_wb gives from the plan's memory: the Thumb, not a fit of the Preview. The worker asks the same source choice (Session::auto_wb_reads) as refresh_auto_wb and every commit. The test a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it covers this case, both with the target already on Auto and with the paste bringing Auto, and it checks a new measurement. It passes, and a decoy thumbnail in memory at the write changes nothing.
PRRT_kwDOU1ac_M7JQZKX: Checked on 1287802. The scenario is a paste of a conversion together with AI masks onto a raw target on Auto, committed after the masks are computed. The new segments are kept, the target is measured, and its Auto is the one worked out on the worker from the plan's memory, so the commit reads no file. The commit compares only what Auto reads (auto_reads_alike) and takes only the white balance. Covered by the segment::paste tests, which pass on this head.
REVIEW: Finding 1 of the d5 review is fixed at its cause. Whether a run depends on the camera profiles is now decided by what each read was asked (FrameRead::profiled), not by whether it loaded. A raw read that is refused as stale, or that fails, refuses the paste, Convert or Roll on a profiles change, as one that loaded does. TIFF and JPEG reads still don't. The first nit (quadratic look-ups at the plan) is fixed. Tested, and the tests fail without the fix and with the half-right "scans only" version.

## Pull request body (full draft)

Title: unchanged.

Pasting a negative conversion without its measurement onto photos that have none measures each photo on its own scan. That read a raw per photo on the UI thread. Paste, Paste from Previous and Sync now work the way Convert Negative of several photos does: the command is split into a plan, a run on a worker and an apply. In the app, an activity row (Measuring pasted negatives, kind pasteNegatives) counts the reads and stops with its ✕. The paste is written as one undo step when the last read is done. A call with wait: true, the CLI and headless MCP run it in place. Pastes that measure nothing run in place as before.

Nothing is written converted without its measurement. Stopping writes nothing. Neither does any of these changes before the write:
- an edit of a target, its removal or relinking, or a change of its file,
- an undo or a redo,
- another library,
- a change of the camera profiles when the paste had a raw to read (whether that read loaded, failed, or was refused because the profiles changed under it; a JPEG or TIFF scan is developed with none).

This also holds while AI masks pasted with the conversion are computed, and while the paste waits in the queue behind another. A toast says which change it was. Convert Negative of several photos and Measure Selection as a Roll follow the same rule for the camera profiles. A paste that is written but cannot be saved yet keeps its journal entry. One that writes nothing (stopped, refused, or its worker failed) leaves it.

A target on Auto white balance may need a new Auto: when it is measured, or when its conversion changes. That Auto is read on the worker too, from the same pixels Auto reads everywhere else. Session::auto_wb_reads is the one choice refresh_auto_wb and every commit now make: a thumbnail-level source in memory, else one fitted from a larger one in memory, else the file. A target whose pixels did not load keeps its white balance and is listed in autoWbKept, as when a commit's own read fails. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read. Photos that keep their own camera profile are still reported.

(Keep the existing Fixes line of the pull request unchanged.)

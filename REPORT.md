# 7029-d1 report

Branch claude/7029-d1, head b7c4b73dd (one commit on top of the pull request head c24e923a24; no merge or rebase onto main).

## What changed, per finding

1. Applied but not saved paste drops out of the journal (maintainer P2, PRRT_kwDOU1ac_M7JGjMx, PRRT_kwDOU1ac_M7JHxlJ). `finish` in crates/ui-egui/src/negative_task.rs now returns whether the change was applied: true for Ok and for ErrorKind::NotSaved (the change stays in memory and queued, as the app already treats it at app.rs:791). The paste removes its journal entry only when nothing was written. The error toast is unchanged. Test: a_background_paste_that_is_applied_but_not_saved_stays_in_the_journal (opens a library on a store whose appends fail, finishes a background paste while full, checks the journal, recovers, checks the save and the journal again).
2. Kept-own-profile notice lost (PRRT_kwDOU1ac_M7JHxlG). `PasteRun::apply` (crates/engine/src/cmd/paste.rs) notes `items.kept_profiles` again inside the command that writes the paste; the notes made at plan time in the app are outside any command and are dropped by the next one. The session keeps them in a set, so the in-place command counts each photo once. Test: a_background_paste_says_which_photos_kept_their_own_profile (camera-restricted profile plus conversion without measurement, background paste onto two photos of another camera, toast is the kept notice).
3. Refusal while another paste measures shows nothing (PRRT_kwDOU1ac_M7JHxlK). The refusal is toasted where it is made and still returned as an error for scripts. Test: a_second_paste_is_refused_and_wait_pastes_in_place now also checks the toast.
4. Interaction serial (PRRT_kwDOU1ac_M7JGjMt, PRRT_kwDOU1ac_M7JHxlO). `paste` calls `check_interaction_param` first and hands a failing call to the engine (which refuses it with its error kind); the call is planned, journaled and forgotten without the `interaction` key, as `Session::dispatch` does. Test: a_background_paste_checks_the_interaction_serial_and_journals_without_it (ended serial refused for all three commands with nothing read and nothing journaled; live serial on Sync is pending and journaled without the key).
5. Auto white balance decoded again on the UI thread (PRRT_kwDOU1ac_M7JGjMn, PRRT_kwDOU1ac_M7JHxlR). For targets on Auto, `MeasurePlan` takes the read's facts at plan time (`Session::read_facts`, the same facts `sources_with` gives) and the worker works out Auto on the scan it just measured (with the measurement, or the preset's levels when the frame was flat). `Measured::fill` stores those numbers and lists the photos in `PasteItems::auto_wb`; `paste_commit` and the AI-mask `Pending::finish` commit with `commit_keeping_wb_of`, so the commit reads no file. No pixels are kept past the read. The in-place command benefits the same way (no second read). Test: a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read (plan, run, the scan leaves memory, apply: same Auto as the in-place paste, no autoWbKept). Convert Negative of a selection commits the same way; left as a follow-up.
6. Stale camera profiles in a cached decode (PRRT_kwDOU1ac_M7JGjMl). `read_batches` (shared by the paste, Convert Negative of a selection and the roll) refuses a decode that does not fit the current camera profiles, as `read_fitting` does for `sources_with`: the frame is reported not measured with "the camera profiles changed while the photo was read: try again". `Unchanged` also records the profiles key at plan time and refuses the write when it changed ("the camera profiles changed"). Test: a_frame_decoded_with_other_camera_profiles_is_not_measured. The Unchanged part has no dedicated test (it needs the global profile folder to change during a test, which would race other tests).
7. Undo or redo during the AI-mask stage (PRRT_kwDOU1ac_M7JGjMp). `Pending` stores `Session::rewinds` when it is created and `check_current` refuses ("An undo or a redo happened while the AI masks were computed. No settings were pasted; try again.") when it moved, so the redo history stays. Test: an_undo_while_the_ai_masks_are_computed_writes_nothing.
8. Low: docs/convert-negative.md said the toast reports "the selection changed". Reworded to name what happened (edit, removal, move, relink, undo, redo, another library, camera profiles) and that the toast says which; the paste paragraph and docs/background-tasks.md mention the profiles check, the Auto white balance on the worker, the journal rules and the refusal toast.

Each new test was run with its fix reverted (all fixes reverted at once, tests kept, rebuilt): all seven failed at their intended assertions; with the fixes all pass.

## Checks

Ran:
- cargo fmt --check for lightcraft-engine and lightcraft-ui-egui: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -- -D warnings: engine lib and tests clean, ui-egui lib clean; ui-egui tests fail only on the known clippy drop_non_drop errors in existing widget/panel test files (none in files touched here).
- Engine lib tests (RUST_TEST_THREADS=2) with filters negative, segment::paste, cmd::paste, kept_profile, camera_profiles, media::tests: 259 passed; filters paste, persist, auto_wb, journal: 167 passed.
- ui-egui lib tests with filters tests::negative::, tests::kept_profile, app::paste: 46 passed.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: passes (its warnings are all in files this change does not touch).

Not run: the full engine and ui-egui suites, cargo xtask ci, the GPU tests, desktop control-channel and MCP runs.

## Thread replies

PRRT_kwDOU1ac_M7JGjMl: Fixed: the worker's reads now refuse a raw decoded with other camera profiles than the current ones (the frame is listed as not measured, try again), and the write is refused when the profiles changed since the plan.
PRRT_kwDOU1ac_M7JGjMn: Fixed: Auto white balance of each target on Auto is now worked out on the worker from the scan it just measured, and the commit stores those numbers without reading the file again; no pixels are kept.
PRRT_kwDOU1ac_M7JGjMp: Fixed: a pending AI-mask paste records the undo/redo count when it is created and writes nothing, keeping the redo history, if an undo or redo happened before it commits.
PRRT_kwDOU1ac_M7JGjMt: Fixed: the serial is checked before planning (a failing call goes to the engine, which refuses it with its error kind), and the call is journaled without `interaction`.
PRRT_kwDOU1ac_M7JGjMx: Fixed: a paste that fails only with NotSaved keeps its journal entry and still shows the save error; a test drives it through a library whose appends fail, then recovers.
PRRT_kwDOU1ac_M7JHxlG: Fixed as suggested: PasteRun::apply notes the kept photos again inside the writing command; a test checks the kept-profile toast after a background paste.
PRRT_kwDOU1ac_M7JHxlJ: Fixed: finish now reports NotSaved as applied, so the journal entry stays; covered by a failing-append test.
PRRT_kwDOU1ac_M7JHxlK: Fixed: the refusal is toasted where it is made and still returned as an error; the existing test now checks the toast.
PRRT_kwDOU1ac_M7JHxlO: Fixed: check_interaction_param runs first (a failing call is handed to the engine), and the same stripped parameters are used for record_call and forget_call.
PRRT_kwDOU1ac_M7JHxlR: Fixed for the paste (both the background and the in-place path): Auto is worked out on the worker and committed without a second read. Convert Negative of a selection commits the same way and is left for its own change.
REVIEW: The applied-but-unsaved journal entry is kept now, tested with a store whose appends fail through recovery; the docs paragraph on the background conversion now names what changed instead of "the selection changed".

## Pull request body

The body could not be read from this session. Add to it (or replace any sentence that says otherwise): "A paste that is written but cannot be saved yet keeps its journal entry. Photos on Auto white balance get their Auto worked out on the worker from the scan just measured, so writing the paste reads no file. A frame decoded with other camera profiles than the current ones is not measured, and a change of the camera profiles before the write refuses it, as an undo or a redo does. An undo or a redo while the AI masks of a paste are computed makes it write nothing. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read." Title unchanged.

## Follow-ups

- Convert Negative of a selection still works out Auto white balance on the UI thread at commit: ConvertRun::apply commits through refresh_auto_wb_in (crates/engine/src/cmd/negative.rs, the commit in ConvertRun::apply), which reads each target on Auto with sources_with. Scenario: convert 50 raws on Auto in the background; after the row finishes the window blocks while each is decoded again.
- The profiles check added to Unchanged also refuses a Convert Negative or roll of non-raw scans when the camera profile folder changes during the read; harmless but stricter than needed.

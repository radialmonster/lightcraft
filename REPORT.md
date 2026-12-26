# 7029-d2 report

Branch claude/7029-d2, head 7c3fa1feeafa7524c7cc1fb799c59fcd7d97290e, base b7c4b73dd (claude/7029-d1). One commit on top; no merge or rebase.

## Root cause

Both review findings came from the same shortcut in d1: the worker stored the Auto it worked out as the photo's white balance and told the commit to keep it as it was. That skipped the commit's own rules. (1) The worker used the scan at preview size, while every other Auto, refresh_auto_wb included, uses thumbnail-level pixels. (2) The kept list also skipped needs_own_auto, so photos that need no new Auto got one anyway.

## What changed

1. One fitting rule. The fit SourceRef::Fit made inline is now DecodedSource::fit (crates/engine/src/media/source.rs): Lanczos to max_edge, alpha fitted the same way. SourceRef::Fit calls it, and so does the paste worker (MeasurePlan::run in crates/engine/src/cmd/negative.rs). The worker fits the scan it read to SourceLevel::Thumb.max_edge() before it works out Auto, using the fitted source's facts and alpha. It is the same input refresh_auto_wb reads when the scan is in memory.
2. One rule for which photos get a new Auto. The worker no longer writes d.wb. Measured::fill puts the worker's settings, with Auto worked out, in PasteItems::auto_wb (now Vec<(PhotoId, DevelopSettings)>). paste_commit and the AI-mask Pending::finish commit with the new Session::commit_with_worked_out_wb. refresh_auto_wb_in (crates/engine/src/lib.rs) still picks the photos that need their own Auto with needs_own_auto. For each of them, it takes the precomputed numbers without a read when the op's settings equal the worked-out ones apart from the white balance, and otherwise reads as before. The photos that need no new Auto keep their stored Auto. commit_op's kept list and the new precomputed list travel together in a small GivenWb struct, which keeps clippy's argument limit.
3. Docs: docs/convert-negative.md and docs/background-tasks.md say Auto is worked out on the scan fitted to thumbnail size and used only for targets that need a new Auto.

## Tests

- a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read (rewritten). The scan is 1500x1000 with fine grain of another colour, and only the preview level is in memory. The test plans, runs, drops the scan and applies. It then compares the stored Auto with refresh_auto_wb on the same settings, read from the thumbnail level fitted from the scan. It also asserts that the full-scan Auto differs from the thumbnail one, so the test cannot pass by chance.
- pasting_the_same_conversion_again_onto_an_unmeasured_photo_on_auto_changes_nothing (new). A flat scan stays unmeasured, and the thumbnail gives another Auto. The test converts by paste, works out Auto again from the thumbnail, then repeats the paste through plan, run and apply. The photo's settings must be unchanged.
- Run with the fixes reverted (worker on the unfitted scan, fill writing d.wb again), tests kept: both failed at their intended assertions. The first stored 7112/3 against the photo's own 6637/-6. In the second, the stored Auto 3565/60 was replaced by 6500/0. With the fixes, both pass.
- Brief deviation: the brief asked that the repeated paste make no op, undo step or sidecar write. The settings are unchanged now, but the paste still records a History step and writes the unchanged settings. That is by design on main: develop_op_with (crates/engine/src/lib.rs, the `carried.is_some_and(...)` check) records a carry of a photo's own settings unless the camera rule kept its profile. The review's "before, nothing changed: no op" holds only for the settings. Making an identical paste a no-op would change that rule for every paste and sync, so it was not done here (follow-up below).

## Checks

Ran:
- cargo fmt --check for lightcraft-engine and lightcraft-ui-egui: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. ui-egui --tests clippy was not run: known drop_non_drop errors in existing test files, per d1.
- Engine lib tests (RUST_TEST_THREADS=2), filters negative, paste, auto_wb: 182 passed.
- Engine lib tests with --features sam, filters an_undo_while_the_ai_masks and segment::paste: 29 passed, an_undo_while_the_ai_masks_are_computed_writes_nothing included.
- ui-egui lib tests, filters tests::negative::, app::paste, paste: 115 passed.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: passes, no warnings in the touched files.
- The two new or changed tests with both fixes reverted: both fail (see Tests).

Not run: the full engine and ui-egui suites, cargo xtask ci, GPU tests, desktop control-channel and MCP runs.

## Thread replies

PRRT_kwDOU1ac_M7JGjMl: Fixed: the worker's reads refuse a raw decoded with other camera profiles than the current ones (the frame is listed as not measured: try again), and the write is refused when the profiles changed since the plan.
PRRT_kwDOU1ac_M7JGjMn: Fixed: the paste works out the Auto white balance of targets on Auto on the worker, on the scan it just measured fitted to the thumbnail level, which is what refresh_auto_wb reads. The commit uses those numbers, without reading the file, for the photos its usual rule says need a new Auto. A test checks the stored number against refresh_auto_wb on a scan larger than a thumbnail.
PRRT_kwDOU1ac_M7JGjMp: Fixed: a pending AI-mask paste records the undo/redo count when it is created. If an undo or redo happens before it commits, it writes nothing and keeps the redo history.
PRRT_kwDOU1ac_M7JGjMt: Fixed: the serial is checked before planning (a failing call goes to the engine, which refuses it with its error kind), and the call is journaled without `interaction`.
PRRT_kwDOU1ac_M7JGjMx: Fixed: a paste that fails only with NotSaved keeps its journal entry and still shows the save error. A test drives it through a library whose appends fail, then recovers.
PRRT_kwDOU1ac_M7JHxlG: Fixed as suggested: PasteRun::apply notes the kept photos again inside the writing command. A test checks the kept-profile toast after a background paste.
PRRT_kwDOU1ac_M7JHxlJ: Fixed: finish now reports NotSaved as applied, so the journal entry stays. A failing-append test covers it.
PRRT_kwDOU1ac_M7JHxlK: Fixed: the refusal is toasted where it is made and still returned as an error. The existing test now checks the toast.
PRRT_kwDOU1ac_M7JHxlO: Fixed: check_interaction_param runs first (a failing call is handed to the engine), and record_call and forget_call get the same stripped parameters.
PRRT_kwDOU1ac_M7JHxlR: Fixed for the paste, background and in-place: Auto is worked out on the worker from the scan fitted to thumbnail size, the same number the commit would get by reading. It is applied only to the photos that need a new Auto, so the commit reads no file. Convert Negative of a selection still works Auto out at commit; that is left for its own change.
REVIEW: Both commits together: the paste of a conversion is measured off the UI thread, and its Auto white balance matches refresh_auto_wb for the same settings, decided by the same needs_own_auto rule. Journal, kept-profile, refusal, serial, stale-profile and undo-during-AI-mask cases are each tested and fail without their fix.

## Pull request body

Final sentences (replace the Auto sentence of the d1 proposal): "A paste that is written but cannot be saved yet keeps its journal entry. Photos on Auto white balance that need a new Auto get it on the worker, from the scan just measured fitted to thumbnail size: the same number Auto gives everywhere else. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured, and a change of the camera profiles before the write refuses it, as an undo or a redo does. An undo or a redo while the AI masks of a paste are computed makes it write nothing. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read." Title unchanged.

## Follow-ups

- A paste or sync of settings identical to a photo's own still records a History step and writes the sidecar (crates/engine/src/lib.rs, develop_op_with, the carried no-op check). Scenario: paste the same conversion twice onto an unmeasured photo; the second adds an unchanged History step. This is pre-existing; whether an identical carry should be a no-op is a separate decision.
- Convert Negative of a selection still works out Auto on the UI thread at commit (crates/engine/src/cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in). It can now hand worker numbers to commit_with_worked_out_wb, fitted with DecodedSource::fit.
- When the thumbnail level is not cached and must be decoded from the file (a reduced raw decode), its Auto can still differ slightly from the worker's fit of the scan. The worker matches refresh_auto_wb whenever the scan is in memory; when refresh_auto_wb would decode the thumbnail from the file instead, the two can differ by a few units.

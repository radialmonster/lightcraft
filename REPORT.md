# 7029-d3 report

Branch claude/7029-d3, head a2b2a99563e1cb583e9447a773ff6df0650d21ad, base 7c3fa1feeafa7524c7cc1fb799c59fcd7d97290e (claude/7029-d2). One commit on top; no merge of main.

## Root cause

1. The commit took the worker's Auto only when the photo's whole settings equalled the worker's apart from the white balance. An AI-mask paste fills in each mask's `seg` after the worker ran (segment/paste.rs, Pending::store), so the settings never matched and every target on Auto was read again on the UI thread at commit. The deeper cause is that the match compared settings Auto does not read. Auto reads the decode (camera profile, infrared, hot-pixel removal: what sources_with and frame_reads take from the settings) and the negative conversion of the positive it measures (converts_alike). Nothing else.
2. The paste journals its call when the worker starts, and only the task's `done` takes it out. A worker that panics never sends `done` (tasks::poll drops it on Disconnected), so the entry stayed.
3. No test reached Unchanged::check's camera-profiles branch.

## What changed

- crates/engine/src/lib.rs: new auto_reads_alike(a, b) (profile id, infrared, removes_hot_pixels, converts_alike). refresh_auto_wb_in uses it to match a worked entry. It takes only the worked white balance into the op's settings, so the rest of the settings (the computed masks) stay. Worked entries are looked up through a HashMap by PhotoId (nit 1).
- crates/ui-egui/src/negative_task.rs: the spawning and done handling moved into measure_paste(app, id, p, cancel, work). `work` runs under catch_unwind. A worker that dies gives `None` to `done`, which forgets the call and shows "Measuring the pasted negatives failed, nothing was changed". The stop path is unchanged.
- Test-only helpers Unchanged::with_other_profiles and PasteRun::with_other_profiles flip the recorded profiles key. The real key is process-wide and changing it in a test would race.
- Docs: docs/convert-negative.md says AI masks pasted with the conversion do not change the background Auto (nit 2). docs/background-tasks.md says the same and lists a dying worker among the cases that leave the journal.

## Neighbour list

- Plain paste, Paste from Previous and Sync through paste_commit (menu, shortcuts, grid menu, bottom bar, Paste Selected Settings, control channel, mcp --connect, CLI and headless MCP in place via run_here, web inline job): covered, same refresh_auto_wb_in. The engine paste and auto_wb tests pass.
- AI-mask paste, active and queued: changed. Each Pending carries its own auto_wb, and the new sam test covers the active one.
- Convert Negative of a selection and Measure Selection as a Roll: not affected. They pass no worked_out. Their tasks journal on write through execute_fn, not at start, so a dying worker leaves no entry.
- folder.synchronize: not affected. It journals at the end and has its own crashed flag.
- Other spawn_tracked tasks: not affected. They do not journal, and the generic Disconnected toast stays.
- Import's own Auto for negatives (import/negative_read.rs): not affected, separate path.
- Undo and redo: covered. The worked white balance goes into the op through write_refreshed, as before, so the History step carries it.
- Kept camera profile (paste keeps the target's own profile): covered. A profile id that differs from the worker's fails the match and takes the read path, as before.
- Caches and keys: not affected. Nothing is read or stored. GPU: not affected, Auto is CPU-only. Old libraries and sidecars: not affected, no format change.
- Library switch, relink, remove, undo or redo between plan and write: covered by Unchanged::check (existing tests). Camera profiles change: now tested for the paste. Convert and roll share the same branch.
- A paste stopped part way, or failing with NotSaved: unchanged paths, covered by the existing ui-egui tests.

## Tests

- segment::paste::tests::an_ai_mask_paste_commits_the_auto_white_balance_its_worker_worked_out (sam feature; it builds and runs here). Five demo targets get an AI-mask paste on Auto. Each gets worked settings with marker numbers, taken from the pending's own pre-mask settings, as Measured::fill gives them. The first target matches. The others each differ in one thing Auto reads: conversion, profile, infrared, hot pixels. The first must store the marker numbers with masks computed, and the others must not.
- tests::negative::a_paste_is_refused_when_the_camera_profiles_change_before_it_is_written (engine). Plan, run, flip the recorded profiles key, apply. The result must be a "camera profiles changed" error, settings unchanged and no commit. A fresh plan with the real key then writes.
- tests::negative::a_background_paste_whose_worker_dies_leaves_the_journal (ui-egui). Starts measure_paste with a worker that panics. The call is journaled while it runs, gone after, there is a "failed" toast and no photo changed.
Run against reverted or half-right code (each restored after):
- d2's whole-settings match: the sam test fails ("the worker's Auto").
- The match always true: fails at target 1. Without the profile check: target 2. Without infrared: target 3. Without hot pixels: target 4. Without converts_alike: target 1.
- The camera-profiles branch removed from Unchanged::check: the refusal test fails (unwrap_err on Ok).
- No catch_unwind around the worker: the dying-worker test fails at the journal assertion. Its toast assertion alone would pass, because tasks::poll also toasts "failed", so the journal assertion is the one that guards.

## Regression pass over the whole diff (changed conditions)

- refresh_auto_wb_in, which entry is taken. Against d2, these inputs now differ: (a) AI-mask paste targets, whose op settings differ from the worker's only in `seg`. They now take the worker's Auto, which is what the issue asks. (b) A target whose op settings differ from the worker's only in something Auto does not read: crop, geometry, masks, tone, anything outside the decode and conversion. It now takes the worker's numbers instead of reading. Same pixels, so same number. Only pastes that measured reach this. (c) The stored result is the op's settings with the worked wb, where d2 stored the whole worked settings. In every case d2 matched, those are equal. Against main: only commits given worked_out (measuring pastes) behave differently. Every other commit passes an empty list.
- Matching edges: worked on another wb mode is not taken (kept). A worked entry for a photo needs_own_auto does not pick is ignored (unchanged rule). Two entries for one id cannot occur: fill pushes one per asked photo. With a HashMap the last would win, where find took the first.
- The paste's done handler. Normal finish, stop, refusal and NotSaved take the same branches as before. Only a panic in the worker changes: before, the journal entry stayed and poll toasted "Measuring pasted negatives failed". Now the entry is removed and "Measuring the pasted negatives failed, nothing was changed" is toasted. On wasm the job runs inline under panic=abort, so nothing changes there.
- record_call still happens only when the task started (the `?` on spawn_tracked).

## Checks

Ran (RUST_TEST_THREADS=2, at the committed code; comment-only wording edits were made after the test runs):
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings, default and --features sam: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. With --tests: only the 20 known drop_non_drop errors, in test files this PR does not touch (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker/interaction_tests).
- lightcraft-engine lib tests, filters negative, paste, auto_wb, journal: 189 passed (default features), 213 passed (--features sam).
- lightcraft-ui-egui lib tests, filter tests::negative: 36 passed.
- cargo xtask wasm: passes, no warnings in the touched files.
- The reverted and half-right runs listed under Tests.
Not run: the full engine and ui-egui suites, cargo xtask ci, GPU tests, desktop control-channel and MCP runs.

## Thread replies (corrected lines only)

PRRT_kwDOU1ac_M7JGjMl: Fixed: the worker's reads refuse a raw decoded with other camera profiles than the current ones (the frame is listed as not measured: try again), and the write is refused when the profiles changed since the plan. Both are tested and fail without their fix.
PRRT_kwDOU1ac_M7JGjMn: Fixed: the paste works out the Auto white balance of targets on Auto on the worker, on the scan it just measured fitted to the thumbnail level, which is what refresh_auto_wb reads. The commit uses those numbers, without reading the file, for the photos its usual rule says need a new Auto, when their settings agree on what Auto reads, so a paste with AI masks uses them too. Tests check the stored number against refresh_auto_wb, and an AI-mask paste against numbers worked out for other pixels.
PRRT_kwDOU1ac_M7JHxlR: Fixed for the paste, background and in-place, with or without AI masks: Auto is worked out on the worker from the scan fitted to thumbnail size, the same number the commit would get by reading. It is applied only to the photos that need a new Auto, so the commit reads no file. Convert Negative of a selection still works Auto out at commit; that is left for its own change.
REVIEW: All three commits together: the paste of a conversion is measured off the UI thread, and its Auto white balance matches refresh_auto_wb for the same settings, decided by the same needs_own_auto rule and matched on what Auto reads, AI-mask pastes included. A paste that writes nothing, a dying worker included, leaves the journal. Journal, kept-profile, refusal, serial, stale-profile (read and write) and undo-during-AI-mask cases are each tested and fail without their fix.

## Pull request body

Replace the d2 final sentences with: "A paste that is written but cannot be saved yet keeps its journal entry; one that writes nothing (stopped, refused, or its worker failed) leaves it. Photos on Auto white balance that need a new Auto get it on the worker, from the scan just measured fitted to thumbnail size: the same number Auto gives everywhere else, also when the paste brings AI masks. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured, and a change of the camera profiles before the write refuses it, as an undo or a redo does. An undo or a redo while the AI masks of a paste are computed makes it write nothing. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read." Title unchanged.

## Follow-ups

- Convert Negative of a selection still works out Auto on the UI thread at commit (crates/engine/src/cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in). Scenario: convert 50 raws on Auto; the window stalls after the activity row ends. It could hand worker numbers to commit_with_worked_out_wb.
- An identical paste still records an unchanged History step and writes the sidecar (crates/engine/src/lib.rs, develop_op_with, the carried check). Pre-existing.
- tasks::poll (crates/ui-egui/src/tasks.rs:149) runs no `done` for any worker that dies. Every task with cleanup in `done` would need its own guard, as the paste now has. A generic catch_unwind in tasks::start would cover all of them.

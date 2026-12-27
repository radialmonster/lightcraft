# 7029-d4 report

Branch claude/7029-d4, head a8cd2bd21eebd7f37e89936ad13d395cce9ea58b, base a2b2a9956 (claude/7029-d3). One commit on top. Main was not merged in.

## Root cause

Review finding 1 (report-7029-d3-review). The paste's plan records the camera profiles key (Unchanged::profiles), but only PasteRun::apply checked it. For an AI-mask paste, apply creates the Pending and the write happens later, in Pending::finish, or when a queued paste starts in submit_next. Pending::check_current compared the history, the library, the targets' settings and their content. It did not compare the camera profiles, so after a profile change it wrote the measurement and the worker's Auto that were made with the old profiles.
Going one step deeper: the plan's file check (Unchanged::file_of) compared only deleted and source. A file whose content changed at the same path (Op::SetContent from a reload or a reconnect) passed apply. Pending compared content_key, so the two lists did not match.

## What changed

- PasteItems::profiles (crates/engine/src/cmd/develop.rs): the plan's profiles key, set by PasteRun::apply only when the run read a scan (Measured::read_any). A paste that reads nothing reads Auto at commit, so it does not need the key. A pure AI-mask paste therefore behaves as it does on main.
- Pending::profiles (crates/engine/src/segment/paste.rs). check_current refuses with "The camera profiles changed while the AI masks were computed. No settings were pasted; try again.", which matches the wording of the undo/redo refusal. check_current runs when a queued paste starts, before each later selection, and in finish, just before the write. A refusal writes nothing, so the redo history stays.
- Unchanged::profiles_moved(key) (crates/engine/src/cmd/negative.rs) is the one comparison both use. Unchanged::check calls it, and so does Pending.
- Unchanged::file_of now also records crate::media::content_key, so the apply check compares the same file identity Pending does. The message reads "one of its photos was removed, moved or relinked, or its file changed". This applies to Convert Negative of a selection and the roll as well, which share Unchanged. This PR added their file check.
- Docs: convert-negative.md (paste paragraph and background conversion paragraph), background-tasks.md (paste row).

## Neighbour list

- Plain paste, Paste from Previous and Sync without AI masks (menu, shortcuts, grid menu, bottom bar, Paste Selected Settings, control channel, mcp --connect, CLI and headless MCP via run_here, web inline): covered. They write in paste_commit inside the same apply that just ran Unchanged::check, so nothing can move in between. items.profiles is unused there.
- AI-mask paste, active, background or in place (the while loop in paste_commit): changed. finish → check_current.
- AI-mask paste, queued: changed. It is checked when submit_next activates it, and again at finish.
- A pure AI-mask paste (no scan read): not affected. profiles is None, as on main.
- Convert Negative of a selection, Measure Selection as a Roll: covered by the shared Unchanged, and changed by the content key.
- Copy/paste of presets, sync: Sync has ai=false, so it never makes a Pending. Covered by apply.
- Caches and keys: not affected. Nothing new is stored. profiles_key() is the throttled key render jobs already use, and it is called only for pastes that read scans.
- GPU and web worker wire: not affected. Auto and measurement run on the CPU. On the web the paste runs inline and the key cannot change mid-call.
- Old libraries and sidecars, journal: not affected. There is no format change. A refused AI paste goes through the existing "nothing written" path.
- Undo, redo, library switch, photo switch part way: covered by the existing rewinds and library checks, unchanged.
- Failure or stop part way: a refusal writes nothing and leaves no Pending or queue entry (tested).

What the plan records or assumes, and whether each is checked at every write. The three write moments are apply, the delayed AI commit (finish) and a queued paste that starts late (submit_next).
- Library: Unchanged (generation) at apply, Pending library_identity at activation and finish. Checked at all three.
- Rewinds (undo/redo): Unchanged at apply, Pending rewinds at activation and finish. All three.
- Camera profiles: Unchanged at apply, and now Pending at activation and finish for pastes that read scans. All three (this change).
- Targets' settings, including the conversion source, denoise, lens choice, infrared and hot-pixel settings, the wb mode: value equality at apply, Arc identity at activation and finish. All three.
- Removed (Recently Deleted) or relinked: Unchanged deleted and source at apply, Pending deleted and content_key. All three.
- File content at the same path (catalog content hash or size): Unchanged at apply (this change), Pending at activation and finish. All three.
- An interaction on a target: finish refuses an open interaction. An ended serial is refused before planning.
- Not checked at any moment, on main either: bytes on disk that changed without the catalog knowing; a lens-database update (lens_key) between read and write, which changes a raw's starting colour; a preview_only change (embedded preview versus raw decode) with the same content. Listed as follow-ups.

## Tests

- segment::paste::tests::a_change_of_the_camera_profiles_while_the_ai_masks_are_computed_writes_nothing (sam). Three cases: active with the key flipped, queued with the key flipped (its masks not yet computed, so it starts on the poll), and active with the real key as a control. A flipped key gives no change, the "camera profiles changed" message, nothing pending or queued, the target as before, and the redo length and commit count kept. The control writes.
- segment::paste::tests::a_measuring_paste_with_ai_masks_records_the_camera_profiles_of_its_plan (sam). Goes through PastePlan, run and apply with background on: a paste that measures hands profiles_key() to the Pending, and one that reads nothing hands None.
- tests::negative::a_paste_is_refused_when_a_photos_file_changes_before_it_is_written. Plan and run, then SetContent with another hash at the same path, then apply: "its file changed", nothing written, no commit. A fresh plan then writes.
Reverted and half-right runs (each restored after; sam build):
- H1, no profiles check in Pending and no content key in Unchanged: the AI test fails (paste written) and the file test fails (unwrap_err on Ok).
- H2, profiles checked only at the final commit, not when a queued paste starts: the AI test fails at the queued case's message assertion.
- H3, apply does not pass the key on: the record test fails.
- H4, the key passed on for every paste, including those that read nothing: the record test fails (the measures=false case).

## Regression pass over the whole diff

Changes from d3 (this commit):
- check_current: a Pending with Some(key) refuses when profiles_key() differs. Only AI-mask pastes that read a scan get a key. Pastes with no scan read, Sync, and AI pastes on main never had one and are unchanged. Before this commit such a paste wrote numbers made with the old profiles, which is the issue.
- Unchanged file identity now includes content_key. Inputs that now differ: a target whose content hash or size (size only when it has no hash) changed at the same path between plan and apply. Convert, roll and paste refuse it. An odd edge: a photo with no hash that gets its first hash from a reload during the run is refused once ("try again"), though its bytes are the same. Pending already behaved this way. A reload that finds the same content does not change the key.
Whole PR against main (unchanged since the d3 review, which listed: refusal while a paste measures, pending answer, ended serial, journal at start and forget on refusal, stop or dying worker, undo/redo during AI masks, require_model and queue checked early, empty targets, Sync ops, worked Auto matched on what Auto reads, kept-profile notes): those entries still hold. The camera-profile case of the AI path, finding 1, is now refused.

Outside reader's pass over my diff:
- UI-thread work: profiles_key() in check_current. It is the throttled key and scans the folder at most every RESCAN_EVERY, as render jobs and Unchanged::check already do. It is called only for pastes that read scans. Acceptable.
- Success message after no work: none. The refusal goes to the poll's messages, and Polled.changed is false.
- A value saved by one path and used unchecked by another: the plan's key is now carried to the delayed write.
- A reply built from current state instead of the job's own: the key is the plan's, not one read at Pending::new.
- A delayed cleanup acting on something reused, or two jobs on one folder: no new cleanup.
- Fixed frame counts or waits in tests: none. The tests poll once, synchronously.

## Checks

Ran (RUST_TEST_THREADS=2, at a8cd2bd):
- cargo fmt --all --check: clean.
- lightcraft-engine lib tests with filters negative, paste, auto_wb, journal: 216 passed with --features sam, 190 passed with default features.
- cargo clippy -p lightcraft-engine --lib --tests -D warnings, with --features sam and with default features: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- lightcraft-ui-egui lib tests, filter tests::negative: 36 passed.
- cargo xtask wasm: passes, no warnings in the touched files (the wasm32 target had to be installed first; the first attempt failed only for that reason).
- The half-right runs listed under Tests.
Not run: the full engine and ui-egui suites, cargo xtask ci, ui-egui clippy --tests (20 known drop_non_drop errors in untouched files), GPU tests, desktop control-channel and MCP runs.

## Thread replies (final wording; lines whose posted text is not true now, and the three asked for)

PRRT_kwDOU1ac_M7JGjMl: Fixed: the worker's reads refuse a raw decoded with other camera profiles than the current ones (the frame is listed as not measured: try again). The write is refused when the profiles changed since the plan, also when AI masks pasted with the conversion are computed in between or the paste waited in the queue. Each part is tested and fails without its fix.
PRRT_kwDOU1ac_M7JGjMn: Fixed: the paste works out the Auto white balance of targets on Auto on the worker, on the scan it just measured fitted to the thumbnail level, which is what refresh_auto_wb reads. The commit uses those numbers, without reading the file, for the photos its usual rule says need a new Auto, when their settings agree on what Auto reads, so a paste with AI masks uses them too. Numbers made with camera profiles that changed since are never written: the paste is refused. Tests check the stored number against refresh_auto_wb, and an AI-mask paste against numbers worked out for other pixels.
PRRT_kwDOU1ac_M7JHxlR: Fixed for the paste, background and in place, with or without AI masks: Auto is worked out on the worker from the scan fitted to thumbnail size, the same number the commit would get by reading. It is applied only to the photos that need a new Auto, so the commit reads no file. Convert Negative of a selection still works Auto out at commit; that is left for its own change.
PRRT_kwDOU1ac_M7JGjMp: Fixed: a pending AI-mask paste records the undo/redo count when it is created. If an undo or redo happens before it commits, it writes nothing and keeps the redo history. A change of the camera profiles in that time is refused the same way.
(The other posted replies, JGjMt, JGjMx, JHxlG, JHxlJ, JHxlK and JHxlO, are still true.)
REVIEW: The commits since b7c4b73: the paste's Auto white balance matches refresh_auto_wb, decided by the same needs_own_auto rule and matched on what Auto reads, AI-mask pastes included. A paste that writes nothing, including one whose worker dies, leaves the journal. Every write, including the delayed commit of an AI-mask paste and a queued one that starts late, is refused when the camera profiles, the history, the library or a target's settings or file changed since the plan. Each case is tested and fails without its fix.

## Pull request body (full draft)

Title: unchanged.

Pasting a negative conversion without its measurement onto photos that have none measures each photo on its own scan. That read a raw per photo on the UI thread. Paste, Paste from Previous and Sync now do it as Convert Negative of several photos does: the command is split into a plan, a run on a worker and an apply. In the app an activity row (Measuring pasted negatives, kind pasteNegatives) counts the scans and stops with its ✕, and the paste is written as one undo step when the last scan is measured. A call with wait: true, the CLI and headless MCP run it in place, and pastes that measure nothing run in place as before.

Nothing is written converted without its measurement. Stopping writes nothing. So does an edit of a target, its removal, relinking or a change of its file, an undo or a redo, another library, or a change of the camera profiles before the write. This also holds while AI masks pasted with the conversion are computed, or while the paste waits in the queue behind another. A toast says which. A paste that is written but cannot be saved yet keeps its journal entry. One that writes nothing (stopped, refused, or its worker failed) leaves it.

Photos on Auto white balance that need a new Auto get it on the worker, from the scan just measured fitted to thumbnail size: the same number Auto gives everywhere else, also when the paste brings AI masks. Writing the paste therefore reads no file. A frame decoded with other camera profiles than the current ones is not measured. A paste refused while another measures says why in a toast, and an ended interaction serial is refused before any scan is read. Photos that keep their own camera profile are still reported.

(Keep the existing Fixes line of the pull request unchanged.)

## Follow-ups

- Convert Negative of a selection still works out Auto on the UI thread at commit (crates/engine/src/cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in). Scenario: convert 50 raws on Auto, and the window stalls after the activity row ends.
- A lens-database update between the read and the write is checked nowhere (crates/engine/src/media/quick.rs:234 lens_key; Unchanged and Pending). Scenario: a lens-profile reload during a measuring paste changes a raw's starting colour, and the measurement and Auto made before it are written. The same holds on main for Convert Negative.
- A change of preview_only (embedded preview versus raw decode) with the same content is not part of content_key, so neither check sees it (crates/engine/src/media/quick.rs:221). Scenario: a raw promoted from its embedded preview during a measuring paste.
- tasks::poll (crates/ui-egui/src/tasks.rs:149) runs no `done` for any other worker that dies. A generic catch_unwind in tasks::start would cover all of them.
- An identical paste still records an unchanged History step (crates/engine/src/lib.rs, develop_op_with). Pre-existing.

Reviewed: 5195f63bf9429701c0e2c483c65c4b45757a5dc9
Verdict: CLEAN

PR #7034 at claude/7034-d8. FINISH NOW scope: commits since the last review (d6 review judged b752d8494): 002b07091, 4506883a1 (d7) and 5195f63bf (d8). Also checked: the d6 review's finding and nits, maintainer note 4 (slideshow), and the direct callers of the changed lines.

Neighbour list (mine): drop_ahead_work and its callers (look_ahead::leave, look_ahead::clear), take_ahead_dropped (look_ahead::update is its only reader, including the unsettled-plan return, where made_for=None forces a full re-ask on the next frame), Attempts::clear (renderer reset, epoch in the plan key), finished()/note_ahead_outcome (online-only stale answer, the deferred fallback), neighbours_pending (Linux repaint tick), request_thumb_with (grid, filmstrip, look-ahead), compare::prepare / detail_hidden, slideshow::show (frame.rs:778 fullscreen branch, icon_button_tests.rs:478), the second window (panels::second::show, its own slot).

Findings: none that block.
- d6 finding 1 (Unreadable as a second failure record): settled at the root. The Unreadable outcome, request_thumb_unless, the skip closure and the revision are gone. A finished thumbnail leaves no entry, and its outcome is the renderer's, which follow_files and retry_online_only already clear. A step re-asks every planned thumbnail (`all` is true when the plan changes), so the re-read on a step is the same as on main.
- d6 nit any_pending: fixed. any_in_flight now counts only our entries whose slot is in pending (render.rs:1907).
- d6 nit bump on every frame: gone. The revision no longer exists.
- Maintainer note 4 (slideshow from Detail keeps Detail's stages): fixed by compare::detail_hidden (compare.rs:614), called from compare::prepare and from slideshow::show (slideshow.rs:357). The slideshow only uses Slot::Slide, which only_in_detail keeps. The test fails without the call (preview_limit.rs:615).

Root cause
The d7 symptom was a return re-reading an unreadable neighbour's preview. The cause was that "dropped" had no single meaning: it was noted after every branch of drop_ahead_work, including the let-go branch whose job runs on and whose result the renderer keeps. d8 makes each branch say whether its work is lost and notes only those (render.rs:1420-1441), so the signal now means "will not run, or nobody gets its result". I tried other paths: a job trimmed outside Detail (noted, re-asked, correct), a renderer reset (list cleared, epoch re-plans), an unsettled plan (full re-ask next frame), and a let-go job still running on return (reclaimed by retain_* on the next re-plan). None reaches the fault.

Regression pass (d7+d8 vs d6/main)
- Return with dropped thumbnails only: only those photos' thumbnails are asked for again. Before (d6) all planned thumbnails were. Intended.
- Return with a dropped stand-in or decode: submit_ahead again, no thumbnail asks. Intended.
- A running thumbnail or decode at leave: not re-asked on return, however it ends. Same as main (main never re-planned on return).
- A neighbour's unreadable preview on a step: read again, as on main (d6 had skipped it).
- Slideshow started from Detail: stages, windows and queued Detail work are freed. Finished pictures (Main, Before) are kept. Started from the grid: a cheap no-op.
- Trashed, hidden and duplicate items: no condition on them changed.

New issues: none.

Notes
- The author's follow-up (adopted thumbnail entries whose queued job the grid's scroll trim drops are only swept at the next remember_ahead_thumbnails) is still open. It's harmless now that neighbours_pending checks pending.
- render.rs:1809: the take_ahead_dropped doc line is longer than its neighbours (rustfmt leaves comments alone).

Checks run (on 5195f63bf, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui --lib -- -D warnings, rustc 1.101.0: clean (only cargo's unused workspace-field warnings).
- lightcraft-ui-egui lib tests, filters a_thumbnail_running_when_detail_is_left, a_slideshow_started_from_detail, look_ahead, leaving_detail, leaving_the_loupe, render::ahead: 29 pass.
- Revert run: slideshow call removed and drop_ahead_work noting every branch. Both new tests fail (thumbnail_tests.rs:4163, preview_limit.rs:615).
Not run: clippy --all-targets and of the lightcraft app crate, the full ui-egui suite (memory), lightcraft-web tests (not changed), cargo xtask wasm, cargo xtask ci, a desktop or browser run.

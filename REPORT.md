# Review of claude/6209-fix (9dcb5c6ef) for #6209

Verdict: NOT CLEAN (one medium and one low finding; the main fix is sound)

The fix goes to the root cause: the paste/sync measurement moves off the UI thread through the same plan/run/apply split
as the batch conversion. It also fixes a deeper bug in the shared stale-result guard: an undo did not move the commit
count. CLI and MCP-without-a-window results match main: the three engine commands are PastePlan::new(..)?.run_here(s),
paste_items has no other caller, and sync's commit and label are the same as before. A photo is never left converted
without its measurement. Stop, undo, redo, an edit of a target, switching or closing the library, and a second paste
were all checked: none applies wrong settings. The findings are about what is discarded or recorded.

## Findings

1. Medium: any unrelated change while the paste measures throws the whole paste away, and the message blames the
   selection.
   crates/engine/src/cmd/negative.rs:666 (Unchanged::check, `s.commits() != self.commits || history != self.history`).
   Scenario, checked with a throwaway headless test: paste a conversion onto two frames, then while it measures rate
   a photo that is not a target (photo.rate {ids:[other], rating:3}). When the job ends, nothing is written. The toast
   says "invalid parameters for `develop.paste`: the selection changed while its frames were read, so nothing was
   changed; try again". The selection did not change, and the toast says it was invalid parameters. Rating, flagging, keywording or
   editing another photo while a long roll is read is exactly what the background row invites. A finished AI-mask
   paste or an import batch that commits meanwhile has the same effect. On main the paste froze the window but always landed.
   The commit-count test predates this branch (batch conversion), but the branch extends it to the three paste commands.
   Root-cause fix: refuse only what actually invalidates the plan. That means a target's settings changed (already
   compared), another library, or an undo or redo. Track undo and redo with their own counter, because a commit to another photo also
   changes undo.len(). Let commits that leave every target unchanged through. Give the refusal its own words ("an
   undo, a redo or an edit of these photos happened while...") rather than BadParams/"selection changed".
   Add a test that rates or edits a non-target photo while the paste reads and asserts that the paste still lands.

2. Low: the journal records a background paste out of order, so a replay pastes onto the wrong photos.
   crates/ui-egui/src/negative_task.rs:115 (record_call when the job finishes).
   Scenario, checked with a throwaway test: Cmd+V on frames B and C (pending), then select A, then the job lands on B
   and C. The journal tail is [library.select {A}, develop.paste {groups}]. Replaying it pastes onto A. develop.sync is
   the same, and it has no ids param at all.
   Fix: record the call when the job starts, in order (as the engine does for an AI-mask paste that answers pending).
   Or record it with the resolved targets as `ids` (paste, pastePrevious). Sync needs the selection recorded with it.

## Nits
- crates/engine/src/segment/paste.rs:92: with copied AI masks and no SAM 3 model, the job reads every frame and then
  fails with ModelMissing. The order is the same as main, but the wait is now a background job that writes nothing. A
  require_model check in paste_prepare (crates/engine/src/cmd/paste.rs:94) would refuse it before any read, and the
  download offer would come at once.
- negative_task.rs:103: every app paste that measures nothing builds the plan twice: PastePlan::new here, then again
  in the engine. That is paste_items for every target and the AI-mask preparation, on the UI thread, for every
  ordinary Cmd+V. Hand the built plan to run_here instead of returning None.
- The PR body says "the CLI and MCP still run in place". An MCP session with --connect, and control-channel scripts, drive
  the app and now get {pending: true, frames} without `wait: true`. The docs row (background-tasks.md) says this for
  the conversion. The PR text should say it for paste too.
- docs/convert-negative.md: the added sentences are joined to the existing paragraph on one very long line.
- The refusal, the "still measuring" message and "Measuring the pasted negatives stopped..." go through tr; fine.
  The engine refusal text is English-only engine text (pre-existing pattern).

## Out of scope follow-ups
- Unchanged's commit-count test discards Convert Negative of a selection and Measure Selection as a Roll after an
  unrelated rating or edit too (crates/engine/src/cmd/negative.rs on main, Unchanged::check). Same fix as finding 1.
- read_batches (crates/engine/src/cmd/negative.rs on main) has no read_fitting re-read when camera profiles change
  during a read, unlike Session::sources_with. Paste now inherits this, so a frame read under stale profiles is
  measured anyway.
- Decoded scans read in the background are not kept in the source cache, unlike main's sources_with path; the branch
  report notes this too.

## Conflicts
claude/2683-r2 (catalog lock, library.rs test) and PR #6963 (window_place) touch none of the changed files: no conflicts.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-engine --lib filtered paste/sync/negative (RUST_TEST_THREADS=2): 282 passed.
- cargo test -p lightcraft-ui-egui --lib tests::negative (RUST_TEST_THREADS=2): 30 passed.
- Reverted the non-test changes to the merge base, keeping the test file and the PASTE_LABEL const:
  pasting_a_conversion_measures_in_the_background_and_commits_once, a_paste_that_is_stopped_or_overtaken_writes_nothing
  and a_second_paste_is_refused_and_wait_pastes_in_place FAIL; the_bottom_bar_paste_keeps_the_not_measured_toast passes
  on both (it was only changed to wait for the job).
- Two throwaway headless tests (not committed) confirmed findings 1 and 2.
- Race: the new tests use their own app and session per case, with no shared ids or globals.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the new text, and the commit message matches the diff.
Not run: clippy for ui-egui, the sam feature, the wasm check, mcp and lightcraft-cli e2e tests, the full ui-egui suite, and the windowed app.

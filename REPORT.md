Reviewed: a243d8d9cab2658a186b28c664da35f53757b1ff
Verdict: NOT CLEAN

Review of PR #7029 at claude/7029-d8, FINISH NOW scope: the commits since the last reviewed head 128780297 (d6 review, CLEAN): 10c559575 (merge of main, not judged), d3a7a8062 (background paste journaled at its write, as a call naming ids/from, with a recheck of What at the write) and a243d8d9c (module doc). Finding answered: the maintainer's journal-order P2 (12-27 16:19).

Neighbour list (mine): the three app pastes through negative_task::measure_paste (and the wasm path, same code); the in-place commands (PastePlan::run_here, which now also runs the What recheck); replay through Session::execute and the control channel (wait: true); the enabled() checks of develop.paste / pastePrevious / sync, now also run at the write by What::of; explicit_targets on pastePrevious and sync (dispatch, lib.rs:1342); Convert/Roll finish() callers (None: unchanged); run_command journaling (only on Ok, before save, depth 0); the AI-mask pending paste (journaled at the measured write).

Findings
1. A background Paste (develop.paste) is refused, with a false reason, when the selection is empty at the write. crates/engine/src/cmd/paste.rs:262 re-plans the journaled call through What::of, which runs the command's enabled() unless spec.explicit_targets (paste.rs:67-69). develop.paste is not explicit_targets (develop.rs:1815) and its has_clipboard starts with has_selection, so the recheck fails whenever nothing is selected then, although the call names its photos. Steps: copy a negative conversion, select two unmeasured scans, Paste; while "Measuring pasted negatives" runs, clear the selection (library.select {ids: []}; also an Empty Recently Deleted, which sets Selection::default()). Result (probe test, run): no commit, the toast says "Paste Settings: the settings it pastes changed while the frames were read, so nothing was changed; try again", the scans were read for nothing. On d7 and on main the paste is written. Paste from Previous and Sync land in the same probe (explicit_targets). The doc comment at paste.rs:255 ("the selection does not count: the call names the photos") says the opposite. Fix at the cause: make develop.paste explicit_targets as the other two (What::of then checks the clipboard itself when ids are named), so the journaled call, live recheck and replay all ignore the selection; a test that empties the selection while the paste reads.

Root cause
The maintainer's finding came from the journal taking the call as asked ("paste onto the selection") at the start, while the undo step was written later, so journal order and undo order disagreed. d8 removes that cause: the plan builds a self-contained call (ids, from, wait) from what it captured, run_command journals it at the write in undo order, and the write is refused unless that call plans the same paste now, which is exactly what a replay at that position would do; forget_call is gone. The one gap is that "plans the same paste" still includes develop.paste's selection-based enabled() check, so the new rule refuses a paste for a state (the selection) that the self-contained call was made to be independent of (finding 1).

Regression pass (this round vs d7/main)
- develop.sync with ids: syncs to them (main ignored ids); with ids and empty selection it now runs (main: Disabled). Intended.
- develop.sync / pastePrevious with only `id` (no ids): enabled() is now skipped (names_photos counts id), sync still falls back to the selection. Note only.
- pastePrevious with ids and no active photo: now runs. Intended.
- Background paste: refused when the clipboard, the copy groups or the copied groups of the source changed while it read (intended), and when the selection is empty at the write for develop.paste (finding 1, not intended).
- Journal: entry at the write in undo order, ids/from/wait named, interaction and id stripped; nothing for stopped/refused/died; entry kept when only saving failed. Intended.

New issues (do not block)
- AI-mask pending/queued paste is journaled when asked and written when segmentation ends (segment/paste.rs ~545-575); a replay of [AI paste, edit, undo] undoes the edit. Main has it.
- Background Convert/Roll/Auto Settings/Find Film Defects are written through execute_fn and never journaled. Main has it.
- A Sync is refused if the active (source) photo's copied groups change while it reads, e.g. the user keeps adjusting it; the toast says to try again. Intended by the rule, but worth a sentence in the toast/docs.

Notes
- The module doc fix (a243d8d9c) matches docs/convert-negative.md.
- No CRLF, no scratch files, no other vendors' names in the new prose.

Checks
Ran: a probe test (empty selection while each of the three pastes reads; removed after); lightcraft-ui-egui lib filter tests::negative at RUST_TEST_THREADS=2: 40 passed (39 + the probe); cargo fmt --all --check: clean (apart from the probe, before it was removed); cargo +stable clippy (rustc 1.101.0 (4fe83d837 2026-12-22)) -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: clean (default features, not --features sam, not the desktop app crate).
Not run: engine lib tests, cargo xtask ci, wasm check, the full ui-egui suite, the desktop app, a revert run of the author's tests (the author's d7 run was not repeated).

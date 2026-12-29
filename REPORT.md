Reviewed: 625dd157b86eb1635c1cfbe94645127d373d29fe
Verdict: CLEAN

Scope: the one commit 625dd157b on the PR head 1d330fa27 (already reviewed), against thread PRRT_kwDOU1ac_M7J6VNQ
(masks.rs:487, mixed continue modes replace the wrong stroke). Thread PRRT_kwDOU1ac_M7Jf88V (format number) is not
part of this step.

Root cause
`continue: true` resolved through Mask::last_live_stroke, which took the greatest stroke number, but a continue by
number keeps the stroke's old number, so "greatest number" stopped meaning "latest send" once an older stroke was
continued. The commit numbers every send from the existing session counter and stores the send next to the stroke
number on what the send places (LiveMark(stroke, send)), and last_live_stroke now picks the stroke of the greatest
send on that mask (develop/settings.rs:2249-2250, engine/cmd/masks.rs:497-502). That removes the cause in one place,
on the mask's own strokes, so Undo/Redo (marks are restored with the settings), a deleted stroke, a photo switch and
a reload (marks never saved) answer from what the mask holds with no extra session state; not a symptom fix.

Neighbour list (own)
- develop/settings.rs: LiveMark Default/forget_live/take_back_live (by .0 only)/has_live_marks (.0) - unchanged meaning.
- engine cmd/masks.rs brushStroke: continue validation (1..=serial), LiveMade by stroke id, connected pieces
  (copy the whole mark), take_back_live across masks - consistent.
- ui-egui panels/detail/masks.rs:1590,1615: sends only numbers the command returned - unaffected.
- catalog shared.rs / tests_shared.rs: keyed on .0 - unaffected; test constructor updated.
- XMP, presets, catalog, web wire: LiveMark is serde-skipped - unaffected. Whole-repo grep: no cfg(windows/macos/
  wasm32) uses of LiveMark or live.0/live.1.

Regression pass (vs the PR head)
- continue:true after a continue by number of an older stroke: now that stroke (intended by the thread).
- Stroke numbers returned are no longer consecutive (continues consume a number). A number in range that was only a
  continue's send is still accepted by `continue: <n>`: it takes nothing back and places a new stroke under n, which
  no other stroke can hold. No caller sends such a number (the UI sends what was returned). Not harmful.
- New strokes, Shift-click connect, erase routing, made-mask take-back: same results as before.

Findings
None.

Reply text check
The author's reply for PRRT_kwDOU1ac_M7J6VNQ is true of the code: sends are numbered in order, the mark carries both
numbers, Undo/Redo/delete/photo switch answer from the mask's strokes, and the named test covers both orders and Undo.

Notes
- Test continue_true_follows_the_latest_send_after_a_continue_by_number: fails without the fix (reverted only
  last_live_stroke to the greatest stroke number: "A continued by number, left: 2, right: 1", mask_geometry.rs:2191);
  a session-side "last send per mask" map that ignores Undo would also fail its after-Undo part. Asserts relations to
  the returned ids; no shared globals.

New issues
None.

Checks run (rustc 1.101.0 stable)
- cargo fmt --check develop, engine, catalog: clean.
- cargo clippy -D warnings --all-targets develop, engine, catalog: clean.
- cargo test engine --lib mask_geometry: 71 passed; develop + catalog --lib live: 3 passed.
- cargo check --target wasm32-unknown-unknown develop, engine: ok.
Not run: cargo xtask ci, full engine/ui-egui suites, desktop app clippy (the app does not use LiveMark), GPU tests
(no GPU code changed).

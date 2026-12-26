# 6866-b: Find Subject requests travel with undo and redo (option B)

Branch: claude/6866-fix, head 2cba846ee96467af626e5a525a7f826c3cb7c45e
Base: storytold/lightcraft main 47d9fef1ba0863ad34ed246e7f08b36e9cc82767

## Root cause
A waiting Subject / Background component is an empty Object in the settings. The request it waits for lived only in
Segmenter::subjects. History steps hold full settings snapshots, so any step that brought the waiting component back
had no request for it: a failure removed the component only from the current settings (#6866); undo forgot the request
and redo brought the component back without it; and the fill was its own undo step, so undoing it returned a waiting
component that nothing filled (#6276). There was no deeper cause: the waiting state is not in the settings by design,
and option B ties it to history instead.

## What changed
- UndoEntry gets `subjects: Vec<segment::Waiting>`: the requests the settings it brings back wait for. Commits, undo
  and redo record them; merge_undo keeps those of the oldest folded step; a partly applied step's remainder gets none.
- Session::settle_subject (segment.rs) is the one place a result or failure is applied. It fills or removes the
  component in the current settings and in every undo and redo step holding the request, and moves the records of
  later components when one is removed. It replaces drop_waiting and follows the same rule: no undo step of its own,
  redo history kept. Filling is no longer a step either, so Add Mask is one step and undoing it takes the mask away.
- Undo and redo call reconnect_subject_requests: the step's records come back, then stale ones are forgotten as before.
- A Subject result arriving while its mask is undone still finds the request in the redo step. The "object at the
  point" fallback clicks now carry their request (PendingClicks.request), which replaces SubjectFill.at.
- Docs: docs/ai-masks.md said "two undo steps"; updated. What's New entry added.
- Saved format unchanged.

## Tests
New, in crates/engine/src/segment.rs:
- a_failed_subject_leaves_no_waiting_mask_in_the_history (#6866)
- a_redone_subject_mask_is_still_filled_by_its_request (#6276; result before and after the redo; undo then removes
  the mask)
Both were run on main with the fix removed (SubjectFill given its old `at` field): both FAILED. With the fix they pass.
Adjusted: a_foreground_failure_leaves_the_cleanup_to_the_caller now calls settle_subject; the fallback test checks
that the pending clicks carry the request instead of SubjectFill.at; test constructions of UndoEntry and
PendingClicks and the red-eye flow test's expected Debug string gained the new field. No test weakened or removed.

## Checks
Ran:
- cargo fmt --all --check: clean
- cargo clippy -p lightcraft-engine --all-targets -D warnings, with and without --features sam: clean
- cargo test -p lightcraft-engine --features sam --lib (RUST_TEST_THREADS=2): 4185 passed, 0 failed, 12 ignored
- cargo test -p lightcraft-ui-egui --lib red_eye_controls_flow: 11 passed
- cargo xtask wasm: passes (after installing the missing wasm32 target in this container)
Not run: cargo xtask ci --quick, the full ui-egui suite (runs out of memory here), engine lib tests without the sam
feature, mcp and cli end-to-end tests, the app itself.

## Stays open
- Restart and virtual copy: a waiting component is saved or copied as an empty Object with no request (option A).
- Lens Blur's Find Subject: its fill now also reaches undo and redo steps (same code). On failure it still keeps its
  waiting mask, as before, in the current settings and in history.
- Paste (segment/paste.rs:261) still says "Object mask … needs an include point" for a waiting Subject. Pending::new
  does not know the source photo, so the right message needs more than a few lines; not taken.
- No way to cancel a Subject search (worker never supersedes Subject jobs).

## Follow-ups
- segment.rs, Tag::Clicks without a request: clicks a user gives a waiting Subject / Background take its place and its
  record is dropped before the "Object Mask" commit, so earlier steps still hold the waiting component with the
  request. Undo then reconnects a request the worker no longer answers. Scenario: add Background, click the waiting
  mask before the search ends, undo the click.
- #6951: settle_subject removes a component without moving the armed eyedropper index, like drop_waiting did.
- Worker restart: pending fallback clicks are cleared when the worker is idle; their Subject record then waits forever.

## Draft PR
Title: Keep Find Subject requests with the undo and redo steps that bring their mask back

Body:
A Subject or Background mask waits as an empty Object while its subject is found. The request was kept only for the
current settings, so undo and redo could bring back a mask that nothing would fill: after a failed search (#6866),
after undoing and redoing Add Mask, and after undoing the fill (#6276).

Each undo and redo step now records the Find Subject requests its settings wait for. A result or a failure is applied
in one place, to the current settings and to every step holding the request: the mask is filled, or removed as before
when a Subject or Background search fails. Undo and redo reconnect a request that still runs. Filling the mask is no
longer an undo step of its own, so Undo after Add Mask removes the mask. The saved format does not change.

Still open: a mask waiting at restart or copied to a virtual copy has no request (that needs the waiting state in the
saved settings); Lens Blur's Find Subject keeps its waiting mask on failure, as before; pasting a waiting Subject
reports it as an Object mask without an include point.

Tests: two new engine tests fail on main and pass here. Ran fmt, clippy -D warnings (engine, with and without sam),
engine lib tests with sam, the red-eye ui-egui flow tests and the wasm check. Not run: the full ui-egui suite, mcp and
cli end-to-end tests.

Fixes #6866
Fixes #6276

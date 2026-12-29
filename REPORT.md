# 5582-w5 report (slot C, FIX)

Branch claude/5582-w5, head 625dd157b, base 1d330fa27ba74a604d1c7fc7dd6b624711ccd278 (PR #5582 head). One commit; no merge of main.

## Finding confirmed
Thread PRRT_kwDOU1ac_M7J6VNQ (masks.rs:487). New test continue_true_follows_the_latest_send_after_a_continue_by_number
fails on the PR head: "A continued by number, left: 2, right: 1" (mask_geometry.rs:2191): `continue: true` replaced B.

## Root cause
- Symptom: send A, send B, continue A by number, continue:true -> B is replaced.
- Why: `continue: true` resolves through Mask::last_live_stroke (develop/settings.rs:2246 before), which took the
  greatest stroke number on the mask.
- Why: a stroke number says which stroke, not when it was sent; a continue by number keeps the number
  (masks.rs:497-503 before: only a new stroke drew a number), so "greatest number" equals "latest send" only while
  nobody continues an older stroke. The marks carried no send order at all: that is the one decision.
- Other symptoms of the same cause: the same wrong pick for any mix, e.g. send A, B, connect/continue A by number from
  the UI and then an automation/MCP continue:true; after Undo the answer also came from numbers, not sends.
- Fix (one rule, one place): every send draws a number from the existing session counter; a new stroke takes it as
  its stroke number, and the LiveMark on what a send places carries (stroke, send). last_live_stroke returns the
  stroke of the greatest send on that mask. The fact lives on the strokes of that mask, so Undo/Redo (settings
  restored with their marks), a deleted stroke (gone from the mask), a switch of photo (per-photo settings) and a
  library/journal replay (marks never saved: nothing to continue, a new stroke, as today) all answer from what the
  mask holds. No new session state; a session-side "last send per mask" map was the alternative and would need its
  own undo/delete/photo-switch handling.

## Neighbour list
- develop/settings.rs LiveMark: Default, forget_live (copies), take_back_live (matches .0 only), has_live_marks (.0) - changed/covered.
- catalog/src/shared.rs (marks make settings non-shareable, keyed on .0.is_some) - not affected; tests_shared.rs constructor updated.
- engine/lib.rs LiveMade (claims by stroke number, live_send) - not affected, stroke ids unchanged.
- ui-egui panels/detail/masks.rs:1590,1615 sends the returned number - not affected.
- MCP/CLI/control: same command - covered. XMP, presets, web wire: marks are skipped (serde skip) - not affected.
- cfg(windows/macos/wasm32): whole-repo grep for LiveMark/.live.0 finds no other uses.

## Tests
- New: continue_true_follows_the_latest_send_after_a_continue_by_number (both orders: A by number then true -> A;
  B by number then true -> B; then two Undos -> true continues B and leaves A). Fails without the fix (above).
- Half-right tried: send numbers kept but last_live_stroke still by greatest stroke number -> fails (2 vs 1).
- Ran: engine --lib mask_geometry (71 ok), engine --lib "brush stroke live" (58 ok), develop --lib (110 ok),
  catalog live_stroke (1 ok).

## Checks
- cargo fmt (develop, engine, catalog): clean.
- clippy -D warnings --all-targets on rustc 1.101.0 stable for develop, engine, catalog: clean. Desktop app crate not
  run (it does not use LiveMark).
- wasm: cargo check --target wasm32-unknown-unknown for develop, catalog, engine: ok. Full `cargo xtask wasm` not run.
- Not run: cargo xtask ci, full engine/ui-egui suites.

## Inputs whose result differs from the PR head
- continue:true after a continue by number of an older stroke: now the latest send (the fix).
- Stroke numbers are no longer consecutive (continues use numbers too). A number up to the counter that was a
  continue's send, never returned as a stroke, is accepted as before for any in-range number: it takes nothing back and
  places a new stroke under that number (no other stroke can hold it). Before, every in-range number had been a stroke.

## Reply to thread PRRT_kwDOU1ac_M7J6VNQ
Fixed: every send is now numbered in order and what it places carries that number next to its stroke's, so
`continue: true` takes back the stroke most recently sent to the mask, however it was sent. It is kept on the mask's
strokes, so Undo, Redo, a deleted stroke and a photo switch answer from what the mask holds. Test:
continue_true_follows_the_latest_send_after_a_continue_by_number (both orders, and after Undo).

Thread PRRT_kwDOU1ac_M7Jf88V (format number): not part of this step.

## PR text / docs / What's New
The command help (masks.rs:458, "true: the last stroke `mask.brushStroke` sent to the mask...") was already right and
is unchanged. PR body not read here (outside this session's repository access); any sentence saying
`continue: true` takes "the stroke with the greatest number" would now be wrong.

## New issues
None found.

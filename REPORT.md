Reviewed: 8a00935609bb9a7d776ed44c1e1efe87b3463f84
Verdict: NOT CLEAN

Review of PR #5582 (claude/5582-d8) against upstream main 076d19650, whole diff; newest commit 8a0093560 read closely.
The maintainer's two cases of 12-27 16:18 were not in the data branch (mrev/threads hold the bot review of 4f7d56d and
thread PRRT_kwDOU1ac_M7JQY8X only); point (3) was checked against the thread's two Alt cases and every routing case below.

## Neighbour list (made before reading the author's)
- Live mark: mask.brushStroke (number, bare true, false), UI live stroke and release (detail/masks.rs:1576-1621),
  control channel / MCP (same command), lensBlur.brushStroke (own strokes, unmarked).
- Where a marked value travels: catalog shared values (shared.rs), undo/redo history Arcs, virtual copies/versions
  (Arc clones), copy/paste and sync (JSON partial, segment/paste.rs: mark dropped), XMP sidecar (full settings JSON:
  dropped), catalog log/snapshot (serde: dropped), presets (JSON: dropped), web wire (JSON: dropped), Debug logs
  (printed, harmless), equality users (lib.rs:676 refreshed-step swap, lib.rs:3255 carry no-op, sidecar.rs:665,
  sync.rs:511, catalog lib.rs:1263).
- Other commands that change a mask a live stroke made or uses: mask.adjust/rename/refine/sectionEnabled/
  addComponent/component (delete, duplicate, op, invert)/duplicate/delete/select/add, AI results (segment.rs fill,
  failed-subject rollback via remove_component, active_mask set at segment.rs:1049).
- first_by_op: remove_component (all callers: mask.component delete, take_back_live, failed Find Subject rollback),
  first_as_is (grows_selection, routing), toggle_invert, append_component, duplicate_component,
  retain_interior_inversions, selects(), CPU evaluate_one, GPU render.rs (op 0 for first), mask.wgsl, alpha_key,
  format 37 guard, preset dedupe, serde default/skip, Masking panel markers (masking.rs:552), sequential deletes.
Compared with the author's: the author's list has no "other commands editing the made mask" and no "several
deletes in a row"; both give findings below.

## Findings
1. Medium. Deleting two shapes gives a selection that depends on the order of the deletes; first_by_op covers only a
   pair that cancels at position 0 at the moment of the delete. crates/develop/src/settings.rs:2201-2211.
   Scenario: radial A, Invert, radial B, Invert, radial C Subtract (prefixes {1,2}). Delete A then B: prefixes {},
   first_by_op true, mask selects nothing. Delete B then A: B's delete cancels the pair at 1 (interior, nothing
   recorded), A's delete then finds no boundary at 1, first_by_op stays false, and C is "used as is": the mask
   selects C. Same original mask, same two shapes deleted, same visible list (one "− C" row, no marker), different
   selections (probe: sums 0 vs 16 on an 8x8 frame). The PR's own model in removing_any_shape_leaves_the_mask_without_it
   (`expression`) says nothing for both; a two-removal variant of that proptest fails at once (minimal case above).
   The new test removes one shape only, so it cannot see this.
   Root-cause fix: the delete throws away the cancelled pair everywhere except at 0. Keep it: record cancelled pairs
   at every position (e.g. inverted_prefixes as counts, parity renders, a non-zero count at the first shape means
   "an Invert came before it"; or a second shifted set of cancelled positions of which first_by_op is the entry at
   0), so that the information survives later deletes in any order. Extend the proptest to remove two shapes in
   both orders.

2. Low. A mask the live stroke made is deleted with other senders' changes to it when the stroke moves to another
   mask. crates/develop/src/settings.rs (Mask::made_live_and_empty, ~2168) and crates/engine/src/cmd/masks.rs:565.
   Scenario (probe test, fails): no mask selected, UI stroke n makes mask 1; an agent runs mask.adjust {id:1,
   exposure 1.5} and mask.rename {id:1, "Sky"}, then mask.add (selects the new mask 2, as an AI result does via
   segment.rs:1049); the next continue n takes the stroke back, routes it to mask 2 and deletes mask 1 with the
   agent's exposure and name. made_live_and_empty looks only at components, while the PR says "everything else stays
   as it is now, whoever changed it" (control-protocol.md, PR body). d7 kept a made mask that had changed.
   Fix at the cause: a made mask is n's only while nothing but n's strokes changed it: any other edit of a mask
   (masks_edit and the mask-effects path for every command but brushStroke n) clears that mask's mask-level mark,
   so the mask then stays (empty brush) like any mask someone else has touched.

## Nits
- first_by_op is not canonical: it is set when a boundary at 0 remains (prefixes {1} with A deleted) and when the
  first shape is Add, where it changes nothing. Equal selections then compare unequal in the preset dedupe
  (presets.rs:632: a preset mask is added again) and in the format guard (an edit waits for format 37 needlessly).
  Clearing it where it is inert would remove that; finding 1's fix may make it moot.
- Marks stay on finished strokes for the session; settings of every brushed photo, and virtual copies made from it,
  are never shared afterwards. The cost is small (such values are unique edits) but a finished gesture could drop its
  marks (e.g. on develop.endInteraction) if bare `true` did not rely on them.

## Root cause
- d7 finding 1/3 (preview stored twice after another change to the mask, or after eight other strokes): cause is
  identifying the preview by comparing stored copies. Removed at the cause: the preview is found by its mark on the
  strokes; nothing is compared or evicted. I tried other paths: AI result on the same mask, another sender's stroke,
  twenty strokes, undo then resend, mask copy mid-drag, photo switch, Alt both ways (paint->erase on a shape mask:
  Add brush taken back via remove_component, Subtract brush placed; erase->paint the reverse; user brush; inverted
  mask whose invert became a boundary at len and comes back as invert on take-back; inverted empty mask with a
  boundary at 0) - all hold. The shared-value rule is a needed consequence of a mark that equality ignores (verified:
  without it the catalog test and two engine tests fail); I found no other equality-as-identity place that swaps a
  marked value (lib.rs:676 and 3255, sidecar.rs:665 keep or carry marks). Settled at the root, except the made mask
  (finding 2), where "what n placed" is decided by looking at components only.
- d7 finding 2 (delete between two inversions at the start): first_by_op stops the reported form only. The cause is
  that remove_component discards a cancelled pair; the fix re-adds the information only for a pair at 0 at delete
  time, so the same fault comes back by another order of deletes (finding 1). Symptom fix: NOT CLEAN.

## Regression pass (whole diff vs main; differences and whether intended)
- Mask render: masks without boundaries, first_by_op, accumulate or joins_previous render as on main (first=!false;
  unmarked-stroke bit-for-bit tests pass). Differs: masks with the new fields (intended); invert with no shapes
  stored as boundary 0 (intended, old files unchanged).
- Routing: strokes into the visible selection; a from_stroke brush only takes strokes of its intent; user brushes as
  main (intended). first_as_is now also false under first_by_op (intended, but see finding 1).
- remove_component: masks without boundaries as main (A, B-Subtract: delete A leaves B as is, as main). With
  boundaries: pairs cancel, invert at end goes back to the whole mask, pair at 0 sets first_by_op (intended; order
  issue, finding 1). Callers: component delete (empty mask removed as main), failed Find Subject rollback, take-back.
- continue n: takes back strokes marked n on the active photo, from-stroke brushes left empty, a made mask left with
  empty brushes (finding 2 for a changed made mask). continue true: was "brush's last stroke" on main; now the
  highest mark in the target mask; none -> new (main replaced a library stroke: better). With mask.select mid-drag,
  bare true replaces the newly selected mask's last stroke of this session, as main replaced its last stroke.
  A number never given: refused (main had none).
- Catalog: format 37 row and guard (first_by_op included), deferred upgrade at 34/35/36; v36 fixture unchanged;
  sharing differs only for marked settings. Presets: dedupe compares prefixes and first_by_op (nit above).
- Lens blur brush: `..d` keeps accumulate/joins/live at defaults (same as main).
Outside reader's pass: no UI-thread work or folder probe added; reply carries the send's own number; take-back runs
inside the send; no delayed cleanup; tests drive commands with no frame counts or waits. A follow-up about code the
PR added: none listed as follow-up here; both such points are findings.

## Out of scope (main does the same)
- Bare `continue: true` from a client after another sender's stroke on the same mask replaces that stroke
  (crates/engine/src/cmd/masks.rs:487-490; main replaced the brush's last stroke the same way).
- Session-wide active_mask changed by an agent's mask.add redirects a UI stroke (cmd/masks.rs:272, main too).

## Checks
Run at 8a0093560, RUST_TEST_THREADS=2:
- cargo fmt --all -- --check: pass.
- cargo test --lib -p lightcraft-develop 110 passed; -p lightcraft-pipeline 684 passed, 3 ignored; -p
  lightcraft-catalog 631 passed, 5 ignored; -p lightcraft-engine -- mask brush stroke undo: 333 passed.
- Revert check: shared.rs has_live_marks rule dropped -> a_live_stroke_mark_is_never_shared,
  a_stroke_sent_again_after_its_undo_keeps_its_own_number and a_continue_with_no_preview_never_takes_another_stroke
  fail; restored.
- Probes (not committed): two-removal proptest (fails), delete-order test (0 vs 16), made-mask edit test (fails).
- cargo +stable clippy (rustc 1.101.0) -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-catalog -p lightcraft-engine
  -p lightcraft-gpu --all-targets -- -D warnings: pass (only a cargo manifest warning, not clippy).
- Searched cfg(windows/macos/wasm32) files for field-by-field Mask/BrushStroke literals: none without `..`.
Not run: cargo xtask ci, wasm check, ui-egui tests, mcp tests, full engine suite, GPU equivalence (no adapter here),
Windows/macOS builds.

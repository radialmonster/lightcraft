Reviewed: 2807f7f3f7ec82591bfc183f284fda7b835be120
Verdict: NOT CLEAN

Review of PR #5582 at claude/5582-d7 against merge base 1abf8c58 with upstream main. Focus: the two newest commits
(782e0095d line rule + re-routed live stroke; 2807f7f3f numbered live-stroke records).

## Neighbour list (mine, before the author's)
mask.brushStroke continue senders: masks panel live preview and release, control channel, MCP (headless and
--connect beside the user), released scripts sending bare continue: true. Things that change a mask between two
previews: another sender's stroke (same or other mask), segment_poll results (Find Subject / Object / Detail fill a
waiting component of a mask through set_develop, segment.rs:902/1019/1137/1149/1170), mask.update / mask adjust from
another sender, undo/redo, mask.select, photo switch, mask delete / remake with a reused id, Lens Blur focus_mask.
Record list bound (8) and eviction; numbers across sessions. Line rule: connected_strokes, CPU LineCoverage, mask.wgsl,
format 36 guard, older readers. Inversion boundaries: toggle_invert, append_component, remove_component, duplicate.
Compared with the author's: the author lists "an AI result on this mask" but treats it as the two-sender case and
accepts the doubling; that case is a regression against main (finding 1).

## Findings
1. Medium (edit doubled; regression vs main). crates/engine/src/cmd/masks.rs:528-529 (`take_back` only when
   `current.masks.contains(&l.after)`). The preview is identified by its mask, but taken back only if the WHOLE mask
   is still byte-equal to `after`. Any change to another part of the same mask between two previews defeats it: the
   earlier preview stays forever and the stroke is placed again. Scenario (single user, no agent): Select Subject on
   mask A, then at once paint an erase on A while the model runs; the result fills A's waiting component mid-drag
   (set_develop); every later preview and the release add the stroke anew, so the first part of the erase is stored
   twice (two accumulate strokes in the Subtract brush) and erased twice. Same with an agent changing A's amount or a
   shape. On main the continue replaced the brush's last stroke and the stroke was stored once.
   Probe (appended to crates/engine/src/tests/mask_geometry.rs, fails at the head, both numbered and bare true):
   big_radial(false); erase [[.4,.5],[.45,.5]] size .1 feather 0 -> n; set_develop with components[0] radial
   feather .1; erase [[.4,.5],[.45,.5],[.5,.5]] continue n; strokes of mask 1 = 2 (expected 1):
   [(2 pts, accumulate), (3 pts, accumulate)].
   Root-cause fix: take back the preview's own contribution, not a snapshot of the whole mask. Record what the
   preview changed (the strokes/components it appended and the boundary move) and, on continue, merge three ways per
   component: a component the preview did not touch keeps its current value; the preview's own additions are removed
   when still as placed. Only fall back to "place as new" when the preview's own components were changed by someone
   else. The author weighed this as option (b) and left it; the test a_live_stroke_keeps_a_stroke_another_sender_put_on_its_mask
   encodes the doubling as intended.
2. Low (selection changed on delete). crates/develop/src/settings.rs:2111-2118 (remove_component), with the render
   rule at crates/pipeline/src/masks.rs:520-524 (first shape used as is, its op ignored). The bot's Low 1, still
   unanswered (no reply line in d6 or d7). Boundaries at 0 and 1, shapes [A Add, B Subtract] select nothing
   (full, invert, minus B). Delete A: the two boundaries collapse to 0 and cancel, B becomes the first shape and is
   used as is: the mask now selects B. Probe (crates/pipeline/src/masks/tests.rs, fails at the head): toggle_invert,
   append A, toggle_invert, append B Subtract: sum 0; remove_component(0): prefixes {}, sum 32 of 64.
   Fix at the place: cancelling two boundaries is only right at n > 0; at 0 a collapse must keep the "starts from
   nothing" meaning for a following Subtract/Intersect (keep one representation that renders empty, e.g. keep the
   boundary pair as a boundary at 0 over an explicitly inverted start, or have the renderer honour the first shape's
   op after an explicit empty start).
3. Low (same class as 1). crates/engine/src/cmd/masks.rs:621-626: the record list keeps finished strokes and evicts
   the oldest at 8. Eight strokes from another sender (an agent painting a pattern) between two previews of the
   user's drag evict the user's record; its next continue places the stroke as new and the earlier preview stays
   (doubled erase). Fix: keep the records of strokes still being continued (evict finished/oldest-unused first), or
   drop a record once its gesture is released.

## Root cause
- 2807f7f3f: the d6 review's cause (no identity for a preview) is removed for other masks and other senders: the
  number names one record of one mask. But the identity stops at the mask: "still as the preview left it" is checked
  on the whole mask, so a change to the same mask that is not the preview is treated like a conflicting one. That is
  the same fault as d6 finding 2, one level down (mask instead of mask list); it resembles an earlier round's finding
  and is a symptom-level guard. Reached by another path: an AI result on the stroke's own mask (probe above).
- 782e0095d line rule: one tapered line is many overlapping strokes; the commit ties "piece of a line" to the line
  (StrokeRule, continues_line) in CPU, kernel and Auto Mask path. Unmarked strokes render as before. Settled at the
  root. The junction dab with the previous stroke (bot's Low 2) counts twice, as an erase after an erase does on
  main: consistent, not a finding; it has no reply line though.
- 782e0095d re-routing on continue (Alt thread): restore-then-route is the right place; it is what finding 1 limits.

## Regression pass (whole diff vs main)
- continue: true (released clients): main replaced the target brush's last stroke. Now: restores the last record to
  the target mask if that mask is unchanged. Same as main for an ordinary drag. Differs: the mask changed between
  sends by anything (finding 1: main stored once, now twice); no record in this session (main replaced a committed
  stroke, now adds: intended); mask.select between sends to a mask with an older record still unchanged: that older
  committed stroke is taken back, as main did (same); Alt between sends: whole stroke re-routed (intended).
- continue: number: new. String / 0 / past the serial: now an error and nothing placed (was: a new stroke). A client
  carrying a number across an app restart gets the error: acceptable, actionable.
- Result gains `stroke`: additive.
- Mask::selects replacing !components.is_empty() at every gate: differs only for new data (boundary at 0, no shapes).
- Routing past inversions, Subtract brush with accumulate, format 36 guard, preset dedupe, radial invert once,
  failed Subject keeps an older mask: as reviewed in earlier rounds; nothing new found.
- connected_strokes marks all pieces: paint lines render the same; erase/add lines count once (intended, new only).
- remove_component with boundaries: finding 2.

## Nits
- a_live_stroke_keeps_a_stroke_another_sender_put_on_its_mask asserts the doubling as correct behaviour; it should
  change with finding 1.
- Reply text for the Alt thread ("other senders' strokes are never taken back") is true; it should not claim the
  preview is always taken back.

## Follow-ups (out of scope)
- XMP sidecars read by an older build compound erase lines and drop accumulate (crates/engine/src/sidecar.rs, no
  format gate), as noted in earlier rounds.

## Checks
Run (RUST_TEST_THREADS=2, head 2807f7f3f): cargo fmt --all --check pass; cargo clippy -p lightcraft-develop
-p lightcraft-pipeline -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings pass; lib tests: develop
110 ok, pipeline 673 ok, catalog 624 ok, engine --lib mask 160 ok; probe for finding 1 FAILS (2 strokes), probe for
finding 2 FAILS (sum 32); probes removed afterwards. No CRLF, no stray files in the diff.
Not run: ui-egui tests and clippy (memory), gpu equivalence (no adapter), wasm check, xtask ci, the author's tests
reverted, Windows/macOS. Finding 3 by reading only.

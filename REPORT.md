Reviewed: 782e0095d8182c167b59a39680ff0c1fba61237f
Verdict: NOT CLEAN

Review of PR #5582 at claude/5582-d6 (782e0095d) against merge base 1abf8c58 with upstream main. Focus: the newest
commit (line rule for every stroke; live stroke that takes its previous preview back).

## Neighbour list (mine, made before the author's)
connected_strokes (engine); rasterize_brush + LineCoverage (CPU); mask.wgsl kind 4 kernel and brush_aux codes; GPU
Auto Mask stroke-by-stroke path; alpha cache key; ui brush_live tint (one stroke, never a line); lensBlur.brushStroke
(own command, unmarked strokes); spots/healing (dabs only); catalog format guard and deferred 34/35 libraries; XMP
sidecar read by an older build; presets dedupe / copy-paste / sync (serde whole strokes); web wire; undo and the
gesture interaction; every continue sender (masks panel live preview + release, control channel, MCP, an agent with
--connect while the user paints); background mask changes between previews (segment.rs poll: Find Subject, Object
Mask, AI Mask Detail all land through set_develop); mask.select / photo switch between sends; mask limit; Lens Blur
focus_mask following a recreated mask. Compared with the author's list: the author's misses the second sender and the
background results; both give real scenarios (findings 1 and 2).

## Findings
1. Medium (edit lost). crates/engine/src/cmd/masks.rs:501-504 and :570. The live-stroke record is session-global
   and matches on the whole photo's mask list, so `continue` takes back "the last brushStroke anybody sent", not the
   gesture's own preview. Scenario: the user drags a live stroke on mask 1; an agent connected to the same app sends
   a plain mask.brushStroke on mask 2; that becomes the record; the user's next preview (continue) sees masks ==
   record.after, restores the masks from before the agent's stroke and routes the user's stroke there: the agent's
   stroke on mask 2 is gone, and the user's earlier preview stays as an extra stroke. On main, continue only replaced
   the last stroke of the brush the user's stroke went into, so a stroke on another mask was never touched.
   Probe (fails at the head): probe_live_stroke_keeps_another_senders_stroke, below.
2. Low-medium (edit doubled). Same lines. Any unrelated change to any mask between two previews (an AI result landing
   by poll, segment.rs:902/1019/1137/1149/1170) breaks the equality, and the next continue adds the stroke as new while
   the previous preview stays. For an erase on a shape mask (stored as accumulate paint in the Subtract brush) the
   overlap is erased twice; after an Alt change the wrong-mode preview stays. On main and in d5 the continue replaced
   the last stroke and nothing doubled. Scenario: Select Subject on mask A, then at once paint on mask B while the
   detail pass runs. Probe (fails at the head: 2 strokes, expected 1):
   probe_live_stroke_after_unrelated_mask_change_leaves_no_preview.
   Fix for 1 and 2 at their cause: the record must belong to the gesture and to the mask it touched. Store the target
   mask id with that mask's before/after (not the whole list), key it to the gesture (the interaction serial the panel
   already opens with develop.beginInteraction, or a token the first send returns and continue sends back), and on
   continue restore only that mask when it still equals its `after`; other masks are never written. A plain stroke
   from another sender must not replace a gesture's record. Tests: the two probes.

Probe code (crates/engine/src/tests/mask_geometry.rs, appended):
  probe 1: brush on mask 1 (0.5,0.5 size .3); stroke {"id":999,...} makes mask 2; stroke on mask 1 [[.2,.2],[.25,.2]];
  stroke on mask 2 [[.8,.8],[.85,.8]]; record mask 2; stroke on mask 1 [[.2,.2],[.3,.2]] continue:true; assert mask 2
  unchanged -> fails (agent's stroke gone).
  probe 2: big_radial(false); erase stroke [[.4,.5],[.45,.5]] size .1 feather 0; set_develop adds an empty mask 4242
  ("Find Subject"); erase stroke [[.4,.5],[.45,.5],[.5,.5]] continue:true; count strokes in mask 1's brushes == 1 ->
  fails (2).

## Root cause
- Line rule (R1 of d5 review): my own cause, found before reading the author's: one tapered line is stored as up to
  64 overlapping strokes and each stroke combined with the brush by itself; for erase o(1-a) and add o+a-oa that is
  not idempotent, so overlaps compound. The commit ties "a piece of a line" to the line, not the stroke kind:
  StrokeRule + continues_line() in develop, one marking in connected_strokes, and the same open-line logic in the
  CPU, the kernel and the Auto Mask path. That removes the cause; I found no other path that combines line pieces
  stroke by stroke. A deeper alternative (store a tapered line as one stroke with per-dab feather) would change the
  saved format; not required. Settled at the root.
- Saved masks: for unmarked strokes the CPU arithmetic is unchanged (erase o*(1-a) with a>=0; max as before; order
  of combination the same: an open line is combined at the start of the next stroke or at the end), the kernel's
  by_rule(v, max(0,sa), 1) equals the old v*(1-sa), and main has no joins_previous field, so every mask any released
  version saved renders the same on CPU (pipeline test asserts bit identity for mixed unmarked strokes). GPU identity
  not verified here (no adapter).
- Live stroke (maintainer's Alt thread): the author's cause is right (placement decided once at the first preview;
  continue replaced in place) and restoring then routing anew removes it for Alt, the Erase toggle and agent mask
  selection. But the new mechanism identifies "the previous preview" by equality of the whole session mask list,
  which is a symptom-level stand-in for the gesture's identity: it gives the wrong answer for another sender's stroke
  (finding 1) and gives up for unrelated changes (finding 2). Cause of both: no identity tying the record to the
  gesture and its mask. Fix as above.

## Regression pass (whole diff vs main)
- selects() replacing !components.is_empty() (bridge, finish grain/dehaze/highlights, haze, hs_range, lens_blur,
  visualize overlay, ui edit.rs grain, detail.rs): differs only for a mask with no components and a boundary at 0
  without legacy invert: new data. A saved mask with invert and no shapes is still skipped. Intended.
- mask.brushStroke routing: differs on masks with inversion boundaries and for erase on shape masks (Subtract brush,
  accumulate). Intended by #2677.
- continue: main replaced the target brush's last stroke. Now: Alt/erase change moves the whole stroke (intended);
  mask.select between sends moves the stroke instead of replacing mask B's last stroke (better than main); another
  sender's stroke between previews is taken back (finding 1); an unrelated mask change makes the preview stay
  (finding 2); undo between sends adds as new (as documented).
- connected_strokes: erase/add lines now marked (new strokes only, intended); paint lines marked, render the same.
- rasterize_brush / kernel / Auto Mask path: unmarked strokes identical (above).
- format guard: accumulate || continues_line; paint marks allowed in 34/35 (older readers ignore the field; BrushStroke
  is serde(default) without deny_unknown_fields on main). Intended.
- next_mask_id moved to a free function: identical.
- Earlier rounds (failed Subject keeps an older mask, radial invert once, preset dedupe ignoring from_stroke): as
  reviewed before; nothing new found.

## Nits
- Cost: each brushStroke now clones the photo's masks three more times and compares them once (masks.rs:501, 504,
  569). Small against a render (one preview every 0.12 s, Arc'd seg grids), but with many long strokes it grows with
  every point of every mask; the per-mask record of finding 1 also removes most of it. Not measured.
- GPU equivalence for the new erase-line cases skips without an adapter; CPU/GPU agreement of the line rule is by
  reading only.

## Outside reader's pass
No UI-thread work added; the UI test waits by a simulated clock (headless set_simulated_clock), not wall time.
Findings 1 and 2 are "a reply/decision built from the current state instead of the job's own".

## Follow-ups (out of scope)
- XMP sidecars read by an older build compound erase lines and drop accumulate (sidecar has no format gate);
  crates/engine/src/sidecar.rs, same class as earlier rounds' accumulate.

## Checks
Run (RUST_TEST_THREADS=2, head 782e0095d): cargo fmt --all --check pass; cargo clippy -p lightcraft-develop
-p lightcraft-pipeline -p lightcraft-catalog -p lightcraft-engine -p lightcraft-gpu --all-targets -D warnings pass;
lib tests develop 110 ok, pipeline 673 ok; engine --lib mask 152 ok; catalog --lib format/mask 92 ok; engine
a_live_stroke*/a_tapered* ok; the two probes FAIL (as above).
Not run: ui-egui tests and clippy (memory), GPU equivalence on an adapter, wasm check, xtask ci, benchmarks, the
author's tests reverted, Windows/macOS.

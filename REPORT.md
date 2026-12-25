Review of claude/2556-spots (782e35837, one commit on upstream main cc863a3bb), for a new PR, Part of #2556

Verdict: NOT CLEAN

Findings

1. (medium) A crop gets around the limit. crates/develop/src/settings.rs, Spot::area (about line 1960), and rendered_spots.
   Each spot's area is measured against the whole uncropped photo. A render covers only the crop, and it is scaled up to
   fill the output, so a spot that counts 1/128 can cover the whole output. Scenario: a sidecar, preset or agent sets a
   10% crop (rect 0.45..0.55) and adds 8,192 dots of size 0.044 at its centre. All 8,192 render, and each one heals almost
   the whole output. I timed a scratch probe (release build, 512x512 output, not committed): 64 whole-frame spots with no
   crop took 0.77 s, the same 8,192 spots with no crop took 2.45 s, and with the 10% crop they took 99.9 s, about 130
   times the budget. Export cost grows with the output's pixel count, so a 24 MP export takes hours again. That is the
   stall #2556 is about.
   Root-cause fix: measure each spot's box clipped to the crop rectangle, in squares of the crop's long edge. The crop is
   in the settings, so the area still comes from the settings alone and every renderer leaves out the same spots. The
   pipeline test should add a tight-crop case.

2. (low) Nobody is told when a photo is past the limit, unless they used spot.add or a Find command.
   - crates/engine/src/cmd/masks.rs: spot.update (around line 1324) does not check the limit. On a photo near the limit,
     enlarging or extending a spot makes the spots at the end of the list stop rendering, and the command still succeeds.
   - Spots that come in from a sidecar, paste, sync or a preset past the limit are dropped without a message. The Remove
     overlay still draws their pins, and selecting or moving one changes nothing on the image.
   - This is rule 15: partial behaviour is shown as success.
   - Real edits hit this rarely. Many long diagonal strokes over wires each count a whole square, so 64 of them reach the
     limit. A film scan needs about 20 Find Film Defects runs of 400 spots to pass 8,192.
   Fix:
   - Refuse a spot.update that would make fewer spots render than before.
   - Report how many spots render and how many do not, in ui.inspect or the spot list, and mark or dim the overlay pins of
     spots that do not render.

Nits
- crates/engine/src/cmd/masks.rs:1471: spot_limit() went in between the doc line "Spot radius limits (fraction of the long
  edge)." and SPOT_SIZE. That line now documents spot_limit(), and SPOT_SIZE has no doc comment.

What holds up
- The preview, a zoomed window (window_for_reads_checked and session.rs:597), export, the CPU spot stage and the GPU all
  use the same prefix. plan_with truncates the list before sources are picked.
- The pre-NR cache key is built from the truncated settings. Edits to spots that do not render invalidate it, which is
  needless but harmless.
- The export memory estimate (prepare.rs:513, snapshot_bytes, then effective, then rendered) follows the limit.
- Deleting a spot can make spots that did not render render again. That is consistent and undoable.
- With no crop, 4,000 dust spots, 40 spots of the largest size and 20 strokes across the photo all render as they do today.
- The draft PR text matches the diff, apart from the crop gap above.
- No CRLF, scratch files or other vendors' names.
- A simpler rule, such as a count cap alone, would not stop a few whole-frame spots. An area budget is the right shape; it
  needs to be measured in the crop.

Follow-ups (out of scope)
- The number of points in one stroke is still unbounded: per-pixel cost grows with it. The draft already says so.

Checks run
- cargo fmt --check: passed.
- clippy -D warnings --all-targets for develop, pipeline, engine and gpu: passed. clippy -D warnings for the ui-egui lib:
  passed.
- Lib tests at RUST_TEST_THREADS=2: develop 105 passed; pipeline 638 passed (3 ignored).
- Engine lib tests filtered to spot (40), heal (6), remove (72) and hostile (22): all passed.
- ui-egui lib tests filtered to spot (38) and remove (55): all passed.
- Revert checks: with the truncation in plan_with, rendered() in effective and the spot.add check taken out,
  hostile_spot_lists_render_only_the_spots_within_the_area_limit and spot_add_refuses_a_spot_past_the_area_limit both
  fail. Restored afterwards.
- Release-build timing probe for finding 1 (scratch only, removed).

Not run: GPU tests (no GPU here), the gpu lib tests, the full ui-egui suite, xtask layers, parity and wasm, and the full
ci.

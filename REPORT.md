Review lane review-5582-6117 (two reviews, each with its own verdict, then how they merge)

=== (a) claude/5582-r1 at c685e6148 (one commit on PR #5582 head f4a27c256)

Verdict: NOT CLEAN (one medium finding; thread 1 fix is sound)

Thread 1 (legacy empty inverted mask): fixed at the right level. Mask::selects now needs an explicit boundary at 0;
a lone `invert: true` with no components renders nothing as before. Checked: save/sidecar (lc:settings is the serde
JSON, the boundary round-trips; keep_in_range/retain keeps 0), undo (whole-settings snapshots), copy/paste and
presets (clone/serde; add_masks compares inverted_prefixes), remove_component of the last shape (a boundary at the
end folds into invert, then back to {0}: correct both for {0}+shape+invert and {0}+Intersect shape), failed Subject
(drop_waiting -> remove_component restores {0}), bridge planes, lens blur, hs_range, overlays all via selects().
Older versions (main) have no inverted_prefixes field: they ignore it and show the mask uninverted, rendering nothing,
same as they did for the PR's earlier invert:true form. Acceptable; note it in the PR text.
Thread 2: agree it is #6866 on main.

Findings
1. Medium: every erase stroke on a shape mask now adds a component, without bound.
   crates/develop/src/settings.rs:1828 (from_stroke brush takes only paint) with crates/engine/src/cmd/masks.rs:519.
   Scenario: Radial mask, 20 short erase dabs along an edge: 21 components (probe on this branch; 2 with the filter
   reverted). Each is a full-resolution plane on CPU and GPU, a row in the component list, and an on-photo pin
   (component_pin, crates/ui-egui/src/panels/detail/masks.rs:794 pins any brush with a non-erase stroke, and these
   Subtract brushes store erases as paint), and splits the per-brush dab budget. Touching up an edge is ordinary use.
   The r1 report lists it only as a follow-up; it is new in this commit (before, repeated erases shared one brush).
   Root cause: the soft-erase thread is a combine problem (paint coverage combines by max at
   crates/pipeline/src/masks.rs:1081), not a routing problem. Fix: keep one stroke-started Subtract brush and make
   the erases stored in it accumulate (coverage o + a - o*a, e.g. a per-stroke "accumulate" flag, default off so
   saved edits render unchanged, mirrored in the GPU stamp), and test that N erases keep the component count.

Nits
- A file saved by an older version with Invert on and no shapes now shows Invert off and drops the pending invert
  on the first shape (append_component). Rendering is unchanged, which is what the thread asked; worth one line in
  the PR body.
- The GPU fill for an empty mask with a boundary at 0 (crates/gpu/src/render.rs:1916) never ran on a GPU here
  (equivalence tests skip without an adapter), as the author also says.

Tests: both new tests fail with their one-line fix reverted (ran: a_saved_inverted_mask_with_no_components_renders_as_before
panics with the PR head's selects; separate_soft_erases_on_a_shape_mask_accumulate panics with the old filter).
They assert relations; no shared globals.

=== (b) claude/6117-r2 at c9477db5e (one commit on main e50f7bf73), issue #6117

Verdict: NOT CLEAN

The round-1 findings are addressed: paint goes into the user's last brush (Intersect/Subtract after it keep
limiting it), and strokes add at most one Subtract brush per trailing shape run (alternating-strokes test).

Findings
1. Medium: separate soft erases over a shape stop accumulating (the same defect #5582's review thread
   PRRT_kwDOU1ac_M7JDhSh flagged and 5582-r1 fixes).
   crates/develop/src/settings.rs:1843 (erase into the trailing from_stroke brush, stored as paint) with paint's
   max combine at crates/pipeline/src/masks.rs:1081.
   Scenario: Brush, Add Radial, two erases at flow 0.4 on one spot inside the radial: alpha 0.996 after the first,
   0.996 after the second (probe). The same two erases in a lone brush mask: 0.996 then 0.992. So an erase over a
   shape behaves differently from an erase in a brush.
   Fix: as (a)1, make erases stored in the stroke-started Subtract brush accumulate (o + a - o*a), keeping the one
   shared brush; give-back paint stays an erase stroke there (multiplies down).
2. Medium: an erase after a paint stroke on a mask whose shape comes first still does nothing over the shape
   (the issue's bug, reached another way).
   crates/develop/src/settings.rs:1843 (an erase goes into the last component when it is a brush) and
   crates/develop/src/settings.rs:1861 / crates/engine/src/cmd/masks.rs:538 (paint on a mask with no user brush
   starts an Add brush with from_stroke false, so it is treated as the user's).
   Scenario: Radial mask, paint a spot outside it, then erase inside the radial: alpha stays 1 (probe;
   components [Add radial, Add brush]). Same for an Object or Gradient mask. The docs/whats-new say an erase over a
   shape now unselects the spot. (Main routes it the same way; this branch's claim does not hold for it.)
   Root cause: "the user's brush" is decided by from_stroke, but a brush that paint starts after shapes is not the
   user's choice either. Fix, e.g.: mark a brush that paint starts on a mask that already has shapes (a paint
   from_stroke kind that brush_for_stroke still gives paint to, while an erase goes to the trailing Subtract brush), or route an erase there whenever
   the last brush was not made by the user (brush mask's first brush, or Add/Subtract/Intersect ->
   Brush). Test the scenario above.

Nits
- Every paint stroke after an erase adds a give-back stroke to the Subtract brush even far from any erase
  (author's own follow-up); fine for now.
- Erase under a whole-mask Invert still selects the spot (deferred to #5582, same as main).

Tests: stroke_routing 12 pass; author's reverted runs reported, not rerun here.

=== How they merge
They disagree head-on on the erase rule. 5582-r1: every erase starts its own Subtract brush (accumulates, unbounded
components). 6117-r2: erases share one trailing Subtract brush stored as paint (bounded, does not accumulate), and
paint gives back into it. Each fixes the other's defect and keeps its own. The one rule that satisfies both reviews:
a single stroke-started Subtract brush per trailing run, erases in it accumulating (renderer combine o + a - o*a,
CPU and GPU, behind a stroke flag so saved edits are unchanged), paint giving back as an erase stroke there, all
built on #5582's brush_for_stroke_mut / visible_brush / append_component (so inversion boundaries are respected),
not 6117's components.push. Land #5582 first, then redo 6117's erase routing on top of it; 6117's paint rule already
matches #5582's (a user brush in the visible group takes paint with shapes after it). Textual conflicts: settings.rs
stroke methods, the brushStroke block, mask.component, control-protocol paragraph, many identical from_stroke literals.

Out-of-scope follow-ups
- Deleting the first shape can make a stroke-started Subtract brush component 0, which renders as is (erased spots
  selected): crates/pipeline/src/masks.rs first-component handling on main. Scenario: Radial, erase (Subtract
  brush), delete the radial.

Checks run (RUST_TEST_THREADS=2)
(a) cargo fmt --all --check: clean. cargo clippy -D warnings --all-targets -p lightcraft-develop -p lightcraft-pipeline
-p lightcraft-engine -p lightcraft-gpu: clean. cargo test --lib: lightcraft-develop 102 ok, lightcraft-pipeline 549 ok
(3 ignored), lightcraft-engine --features sam filtered mask_geometry/segment/stroke/invert 135 ok. Revert runs of
both new tests: fail as expected. Probe (not committed): 20 erases on a radial -> 21 components.
(b) cargo fmt --check: clean. cargo clippy -D warnings --all-targets -p lightcraft-develop -p lightcraft-engine: clean.
cargo test -p lightcraft-engine --lib stroke_routing: 12 ok. Probes (not committed): findings 1 and 2.
Not run: GPU tests (no adapter), ui-egui suites, wasm check, cargo xtask ci, other platforms, a trial merge of the two.
Hygiene: no CRLF, no other vendors' names in added lines, no scratch files; commit messages match the diffs.

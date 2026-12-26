# Review of claude/5582-d1 (PR #5582), head d720ca2fd

Verdict: NOT CLEAN (one low finding; both review findings are settled at their root)

Reviewed: the merge a31c24bb2 against both parents (e12a075ae, main 5d65e78e5), 512469b2e and d720ca2fd, the author's report and thread replies. Read only; nothing built (see Checks).

## Findings

1. Low - merge missed one of main's mask gates. crates/ui-egui/src/panels/edit.rs:571 (from main, not in the PR head) still gates Grain Size / Roughness on `!m.components.is_empty()`, while the render's own mask-grain gate was moved to `Mask::selects` in the merge (crates/pipeline/src/finish.rs:496, :544). Scenario: an inverted mask whose Subject fails ends as a whole-frame selection with no components and `inverted_prefixes [0]` (crates/engine/src/segment.rs:1507 test shape); give it mask Grain 30 with global Grain 0. The photo renders the mask's grain, but Grain Size and Roughness are disabled, so the user cannot shape grain that is visibly applied. Fix: use `m.visible && m.selects() && ...` there, like finish.rs; a UI test with such a mask. The report's "Semantic merge fixes" lists finish.rs and haze.rs only, so this one was not considered.

## Checked and fine
- Legacy masks (no inverted_prefixes, no accumulate/joins) render the same pixels: CPU evaluate_one_with only complements at listed indices; rasterize_brush closes an empty line (no-op) before every non-joining stroke; GPU header combine 0/1 closes `line` at 0 (v + 0 - 0 = v); Auto Mask path never opens a line without accumulate. `selects()` keeps invert-only empty masks skipped (tests_local.rs:527).
- Main's work kept in the merge: 12-word brush header, flow per dab, pressure kernel (combine moved into word 5 only), alpha cache (alpha_key hashes inverted_prefixes, accumulate, joins_previous; from_stroke and name ignored, correctly: rendering does not read them), evaluated_up_to / past_limit / renderable, fallible shape_alpha_with. No line of main's removed except those replaced on purpose.
- Finding 2 (tapered erase): CPU LineCoverage, WGSL `line` (closes at combine < 2.5 before the bbox skip, like the CPU closes before its empty-bounds skip) and the GPU Auto Mask path agree on every ordering I traced: accumulate A then line P0..Pn, plain stroke between lines, first piece clipped out of frame (it still closes the previous line), dab budget break (line added after the loop). Joins needs accumulate && !erase on both sides, so a hand-edited `joinsPrevious` on other strokes is ignored.
- Consumers of strokes: mask_space remap (crop/rotate) only moves points; duplicate_component, copy/paste, presets, sidecars clone whole strokes (serde, field omitted when false); live drags replace only their own last stroke and never carry `connect`; lens-blur strokes never accumulate (no LineCoverage plane allocated there). No command removes a single stroke, so a line cannot lose its first piece except by clipping, which is handled.
- Format 35: VERSION 35 is right (main is at 34). Guard follows format 33 exactly: predicate over all settings holders, `needs_snapshot_for`, open-time upgrade for older snapshots/log records, fields skipped when default. Number clash with other open PRs is a note only.
- Thread replies and REVIEW reply are true against the code (selects() at settings.rs:1965; #6866 tracking; accumulate erases; tests named exist).

## Nits
- crates/pipeline/src/masks.rs LineCoverage::take_max allocates a full w x h plane for any brush holding an accumulating stroke, even with no ⇧-click line (about 96 MB more at a 24 MP export); it could be sized to the line's bounds. The GPU Auto Mask path likewise allocates a fresh zeroed buffer per accumulating non-joining stroke (crates/gpu/src/render.rs ~2433); one buffer reused and cleared would do.
- `from_stroke` alone (paint on a radial makes an Add brush with from_stroke true, settings.rs:2061) now needs the format 35 upgrade though an older reader would render it identically; this follows the maintainer's request, so not a finding.
- `joins_previous` is only set for accumulating pieces. The author's follow-up (real erase strokes in a user brush, same over-erase on main) will need the mark on erase pieces too, which a format-35 reader would silently ignore: plan another format number for it.
- Proposed PR body sentence says "a library saved with these masks can't be opened by builds from before this change"; more exact: "Libraries this build saves use catalog format 35, which earlier builds refuse to open; edits that carry these masks wait until that upgrade is written."
- The merge commit alone was never built (only merge + fixes); bisect may hit a broken state.

## Out-of-scope follow-ups
- Tapered ⇧-click line of erase strokes compounds per piece: crates/pipeline/src/masks.rs rasterize_brush erase branch and mask.wgsl `v * (1 - sa)` (on main). Brush mask, soft erase, change size, ⇧-click erase: overlap erases more than one piece. (Already listed by the author.)

## Checks
Run: cargo fmt --all -- --check (passes); CRLF scan of the fix diff (none); vendor-name scan of added lines (none); reading of all three commits and the conflict resolutions.
Not run: clippy, any cargo test (catalog, pipeline, engine, gpu), wasm check, revert runs. The brief limits building to doubts reading could not settle, and none remained; the author reports these passing, which I did not reproduce.

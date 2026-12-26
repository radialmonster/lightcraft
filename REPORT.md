# #5349: Selection::contains is a linear scan per grid and filmstrip cell

Result: not fixed here. An open pull request already covers it, so no branch was made for #5349.

Base checked: upstream/main c652b3c1184ce43b6fe732079e085d4a545ceb46.

Proof it is still open on main:
- crates/engine/src/view.rs:115 `Selection::contains` is still `ids.contains(&id)` on a Vec, and `state_of` (view.rs:103) calls it.
- Per-cell callers on main: crates/ui-egui/src/panels/grid.rs:1106 (`state_of` per grid cell), crates/ui-egui/src/panels/detail/filmstrip.rs:190 and :291 (per filmstrip cell).

Proof it is covered: open PR #2414 "PERF-SELECT: a big selection no longer slows every idle frame" (head 8eec5d37e, last updated 2026-12-10). Its description names "the grid also did a linear `Selection::contains` per visible cell", and its diff adds a membership index rebuilt only when the selection's fingerprint changes (`Session::selection_view`, crates/engine/src/selection_facts.rs) and switches grid.rs `cell` / `cell_interaction` / context menus and filmstrip.rs to `selection_view().state_of` / `contains`. It also caches the menus' per-frame selection facts, which is the larger cost.

Not covered by #2414 (for its author or a later change):
- crates/ui-egui/src/panels/bursts.rs:269 calls `selection.state_of(id)` per burst cell per frame: the same linear scan per cell with a big selection in the bursts view. #2414's diff does not touch bursts.rs.

Checks run: none (no code change). The #5354 half of this brief is on claude/5354-fix with its own report on claude/report-5354.

Comment for the issue (under 120 words):

This is covered by the open pull request #2414: it adds a membership index on the session that is rebuilt only when the selection changes, and the grid and filmstrip cells use it for `contains` / `state_of` in constant time. One per-cell caller it does not reach yet is the bursts view (crates/ui-egui/src/panels/bursts.rs, `state_of` per cell), which could move to the same index once #2414 lands.

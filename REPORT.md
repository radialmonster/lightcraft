Review of claude/5837-r2 at 4ab29ff4e (one commit on upstream/main 2c204b43b), for #5713 and part of #5837.

Verdict: NOT CLEAN

What holds (probed headless on the demo library, probes not committed): Tab enters the grid on the active photo;
arrows, Shift+Arrow (extends the selection exactly as with nothing focused), Home, End, rating keys and Cmd+A work on
the focused photo; Escape drops the focus; an empty grid (keyword filter matching nothing) drops the focus cleanly and
Tab then goes on to the sidebar, no panic; with no photo selectable as "none" (library.selectNone keeps the active
photo) Tab still enters on the active one. Accessibility tree: 17 grid list items, all clickable, 1 focusable (the
stop), selected state kept. The four findings of the first review are settled as described. Only the grid uses
grid::cell, so no other view shares the stop.

Findings
1. Medium. Hidden active photo: focus and the acted-on photo drift apart again.
   crates/ui-egui/src/panels/grid.rs:495 (stop_at falls back to index 0 when the active photo is not in the visible
   list). Scenario (probed): active thumb:7 (rating 3), library.filter {"rating":5} leaves 3 photos, thumb:7 hidden
   but still active and selected. Tab lands on thumb:19, which a screen reader announces; pressing 2 rates the hidden
   thumb:7 (3 -> 2), thumb:19 unchanged. This is the drift the roving stop was meant to remove ("the focused photo is
   always the one the photo keys act on" in the commit, PR text and whats-new).
   Root-cause fix: when the fallback stop (stop_at != the active photo's place) gains the focus, make its photo the
   active and selected one (selection follows focus, as a roving list does), or keep no fallback and select the first
   visible photo first. Add the case to photo_focus.rs.

2. Medium-low. Tab into the grid lands on an off-screen photo and does not scroll it into view.
   crates/ui-egui/src/panels/grid.rs:552-560 (stop built off-screen) with follow_focus/mark_photo_focus
   (grid.rs:1196-1215) never scrolling. Scenario (probed): largest thumbnails, Page Down three times (active photo
   unchanged, its row scrolled away, grid_scroll 2286), then Tab from the top bar: the focus lands on thumb:21, whose
   clipped hit rect is empty (off-screen), and grid_scroll stays 2286 after settling. The focus ring is not visible
   and a rating key changes a photo the user cannot see. On main each visible cell was a stop, so Tab always landed
   on a visible photo; this is new with the roving stop.
   Fix: when the stop cell gains the focus (response.gained_focus) and it is outside the viewport, scroll to it the
   way Follow::Active does for an arrow move. Test: the scrolled-away case above asserting the focused cell intersects
   the viewport after Tab.

Nits
- PR text and commit message say "the next Tab leaves the grid". With date grouping it does not: probed sequence from
  the stop is group:2026-09, group:2026-08, group:2026-07, then icon:sidebar. whats-new ("leaves them", the photos) is
  accurate; align the PR text, or say the date headers follow.
- Space on the focused stop with several photos selected selects only that photo (probe: [6,7] -> [6]); plausible
  for a list item, but not mentioned in the PR text.

Out-of-scope follow-ups (also on main)
- Date headers are Tab stops after all photos though drawn above them (grid.rs:929 group_header); with one header per
  visible group, leaving the grid takes one Tab per header. A roving stop for the headers, or ordering them before
  their rows, would fix it.
- Detail filmstrip cells are separate Tab stops before the loupe (panels/detail.rs), as the r2 report notes.

Checks run
- cargo test -p lightcraft-ui-egui --lib photo_focus at RUST_TEST_THREADS=2: the branch's 3 tests pass, plus 8
  uncommitted probes (results above).
- git diff --check and CRLF scan of the commit: clean. No version numbers touched. No other vendors' names in the new
  prose or commit message.
Checks not run (time)
- cargo fmt --check, clippy -D warnings, other lib test filters, the revert check, the wasm check, integration tests,
  a real screen reader, Windows, macOS, Wayland. The r2 report states these ran on its side; not re-verified here.

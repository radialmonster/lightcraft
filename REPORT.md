Reviewed: 47939d199ee3edc9d717e680d249d1afeafd6613
Verdict: NOT CLEAN

Review of PR #7033 (#5713, photos as keyboard focus stops) as a whole at claude/7033-d3, against merge base 3d58ba653. The newest commit (47939d199: Detail ring only after Tab, far stop in list order, miss cache, dead focus move removed) is read with care. No threads/7033.md on the orchestration branch; mrev/7033.md has one review (same-pass Tab+rating on a hidden active photo). That is settled by sync_photo_focus/enter_by_key and its test.

My neighbour list (made before the author's report)
- Grid: the stop cell in view, in the prefetch, far above or below; no active photo; active photo filtered out (fallback to photo 0, the selection changes); empty grid; library switch or filter or sort (generation change); a trashed or deleted active photo under the focus; Shift+arrows (extend); keyword painter clicks; drag and drop onto the far stop; the second window's live hover (second::thumbnail on the far stop).
- Context menu on the focused photo: right click, Shift+F10 or Menu key, in view and out of view.
- Detail: Tab, Shift+Tab, right click then Escape, left click or pan, AccessKit Focus, fullscreen loupe (frame.rs:778 uses detail::show too), crop panel open.
- Shortcuts: keyboard_owned for every other focused control, return_photo_moves event order, Home/End/page keys, ratings in the Tab pass.
- Control channel ui.widgets (far thumb listed), AccessKit list order, thumbnail requests and eviction, wasm build.
- Undo, sidecars, catalog, presets, CLI, MCP: no path touched (UI focus and painting only); library.select from enter_by_key changes the selection only.
Compared with the author's list: the author lists the out-of-view menu as an open item, not a finding. It is a finding (below). Nothing else is missing.

Regression pass (whole diff vs main, inputs whose result differs)
1. Grid Tab: one stop on the active photo (photo 0 when none or hidden) instead of one per built cell. Non-stop cells are pointer-only. Intended.
2. Grid arrows, Home, End, PageUp/PageDown with a focused cell: they used to do nothing; now they act as with nothing focused (move, or for the page keys, scroll) and the focus follows the active photo. Intended. Consequence: the page keys now scroll the focused photo out of view. See finding 1.
3. Tab into a grid that hides the active photo: the selection is replaced by the first shown photo (enter_by_key, grid.rs:1250). A multi-selection is dropped. Intended by the review of a18cb8c; no file or edit is touched. Note only.
4. The grid loop (grid.rs:535 and the prefetch `continue`): differs from main only for the stop index. It is built even when it is far away (no paint or thumbnail request there; listed in ui.widgets as documented).
5. cell(): the `far` guards are false for every non-stop cell. Same as main.
6. keyboard_owned (shortcuts.rs): the arrows are not owned only while a photo stop has the focus. Every other focused control behaves the same as on main.
7. shortcuts::handle: sync_photo_focus and return_photo_moves do nothing unless the focus is on a registered stop. Same as main otherwise.
8. Detail: the photo is now a stop with a ring (only when the framework shows it and a Tab or Shift+F6 came after the last pointer press). The arrows move photos with it focused, and a polite live region says the new photo. Right click then Escape gives no ring now, but the arrows work (main: dead arrows). Intended.
9. Filmstrip, Compare, Survey, Develop canvas: not touched.

Findings
1. (medium, regression vs main) The menu key does nothing on a focused grid photo after a page key, at crates/ui-egui/src/panels/grid.rs:1170 (far stop) together with shortcuts.rs:431 (return_photo_moves gives the page keys back, so they scroll while the focus stays).
   Scenario (probed headless, largest thumbnails, demo library): Home, Tab until the first photo's cell has the focus, then Shift+F10. The menu opens on both main and the branch. Escape, then PageDown three times, then Shift+F10:
   - Main: the page keys did nothing with a cell focused. The cell stays in view (rect inside grid:scroll), and Shift+F10 opens the photo menu.
   - Branch: the view scrolls and the focus stays on thumb:<first>, now out of view. Shift+F10 opens no menu, with no feedback.
   The author found the same at one page (a full cell, not only the far stop), so the cause is the anchor out of the clip, not the far flag. A keyboard-only user loses the photo menu (rename, delete, export...) in a state this PR creates. Per REVIEW.md, behaviour the PR itself added is a finding, not a follow-up.
   Fix at the root: when the context-menu request (Shift+F10, the Menu key) comes to the focused stop and its rect is not inside the grid's clip, scroll it into view first, the way enter_by_key already does for Tab (grid.rs:1198), and open the menu once it is shown. Or anchor the menu to the visible part of the grid. Test: the steps above; assert that the menu opens and the photo is in view.

Nits
- crates/ui-egui/src/render.rs:3208-3211: the new #[cfg(test)] thumb_was_asked sits between thumb_asked's doc line and thumb_asked. thumb_was_asked now carries both doc lines, and thumb_asked has none.
- docs/parity-checklist.md:838: the log row is dated 2026-12-25 and sits below 2026-12-26 rows. It still says "the Detail photo shows a focus ring" without "when Tab brings the focus", which this round changed.
- Tests use the file's key() helper with a fixed 3 steps. The headless clock is simulated and the asserted state is synchronous, so I don't see a race. Noted for the outside reader's rule.
- whats-new does not say that Tab into a grid whose active photo is hidden selects the photo it lands on, dropping a multi-selection.

Reply lines checked
- "Detail ring only when Tab brought the focus": true for the menu-restore and click paths (test fails when the Tab rule is dropped: verified).
- "Far stop keeps its place, asks for no thumbnail": true (test fails with the stop always built before the rows: verified).
- "Hidden active photo searched once per view": true. The key is (generation, active), and visible_shared's global generation counter makes it safe across narrow and unnarrowed lists.
- "Dead focus move removed": no behaviour change found.

Out-of-scope follow-ups
- None beyond the author's note that the Detail photo has no Shift+F10 menu (plain egui widget). Not checked on main.

Checks run (RUST_TEST_THREADS=2, CARGO_TARGET_DIR=target/agent-c)
- cargo test -p lightcraft-ui-egui --lib tests::photo_focus panels::grid::tests::the_stop_lookup: 13 passed on the branch.
- Half-right probes: ring by the framework rule alone, and the far stop always built before the rows. The ring test and the far-stop test each fail.
- Temporary probe tests (not committed), run on the branch and on merge base 3d58ba653: the Shift+F10 menu in view and after PageDown x3 (finding 1).
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- Diff hygiene: no CRLF, no other vendor names in added lines.
Not run: clippy --all-targets (known failures in untouched test files per the author), the full ui-egui suite (runs out of memory), tests/it filters, cargo xtask ci, the wasm check, a native window, a screen reader.

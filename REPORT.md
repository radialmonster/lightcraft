Reviewed: ff9b93c21a529410d6ecd54a94542ffbaa804a5d
Verdict: NOT CLEAN

Pull request #7033 (#5713, photos as keyboard focus stops) as a whole at claude/7033-d4, against merge base 3d58ba653 with upstream main.

Neighbour list (mine, before the author's report)
- Grid: the stop in view, one page away (built cell), far away (far stop), partly in view; date groups; smallest and largest thumbnails; collapsed stacks; empty grid.
- Active photo hidden by a filter or inside a collapsed stack (fallback stop on the first photo, which Tab makes active).
- Same-pass input: Tab or Shift+Tab with an arrow, Home, End, a page key, a rating; two Tabs plus an arrow; starting on the control before or after the grid.
- Detail photo: Tab in, ring, live region, arrows, its menu.
- Keys acting on a focused stop that the page keys or the wheel scrolled out of view: the menu key, Enter, Space, ratings, F2, Delete.
- Menu while waiting: right click, held (repeating) menu key, wheel, view switch, filter, trash, second window.
- Control channel ui.widgets and AccessKit order (far stop), thumbnail requests, measuring passes.
The author's list covers these except Enter/Space as a consequence of the same state (they list it as an open item, see finding 1) and the collapsed stack (nit 3).

Regression pass (whole diff vs main)
- shortcuts.rs keyboard_owned: with a photo focused the arrows are no longer owned by the focus; any other focused control unchanged. Intended.
- shortcuts.rs handle: sync_photo_focus and return_photo_moves act only when a registered photo stop has the focus; otherwise no change. Intended.
- grid.rs show_inner/cell: only the active photo's cell is a Tab stop (main: every built cell); the stop is built even outside the prefetch; far stop paints and requests nothing; ui.widgets lists it (doc updated). Intended.
- grid.rs enter_by_key: Tab into a grid whose active photo is not shown selects the first shown photo alone, replacing a multi-selection. Intended for the filter (What's New says so); also happens for an active photo inside a collapsed stack (nit 3).
- grid.rs cell_interaction menu: in view unchanged (ordinary host::context_menu); a key request on the focused stop wholly out of view now scrolls and opens later (main: nothing opened). Finding 1.
- detail.rs: the loupe registers a stop, keeps the arrows, ring only after Tab, polite live region. Intended.
- host.rs: new read-only context flag and context_menu_open; other targets unchanged. render.rs: test-only.
- Empty grid: no stop, Tab passes by, as main.

Findings

1. (P2, symptom fix) The newest commit ff9b93c21 treats one key of a state the pull request itself creates. crates/ui-egui/src/panels/grid.rs:1374-1429 (KeyMenu, ask_menu_out_of_view, key_menu), grid.rs:1597-1609, host.rs:316-328.
Cause: Page Up/Page Down in the grid only scroll the view (shortcuts.rs:1491, grid-page-scroll), while the pull request keeps the keyboard focus alive on the active photo wherever it is (the far stop, grid.rs:535-552). So keys alone strand the focus on a photo out of view. On main a focused cell scrolled more than a row away is not built and loses the focus, so this state is new.
Same state, another key (probe run on this head): Tab onto photo 1 with photos 1-3 selected, Page Down six times, Enter. Result: the selection drops from 3 photos to 1, the photo stays out of view (cell at y -2831 vs view 90..852), nothing scrolls. Space is the same activation. The author lists this as an open item; it is the same cause, so the menu fix is a special case on one caller.
Cost: about 110 lines of state (a 5-field record with five expiry rules), a second menu path with its own open state, a new HostOutput flag and about 130 test lines, for Tab, then Page Down, then the menu key. It is not needed for #5713.
Fix at the cause: while a grid photo has the focus, Page Up/Page Down move the active photo (and the focus, which follow_focus already moves) by a page of rows and scroll to it, as Home, End and the arrows already do. Then the keyboard can't leave the focus out of view, ff9b93c21 can be dropped, and the menu key and Enter/Space act on a photo the user can see. A wheel-scrolled focused photo is then a follow-up for every scrolled-away widget. If page keys must keep scrolling only, then scroll the stop into view before any key routed to it acts (shortcuts, before dispatch), so one rule covers the menu, Enter and Space.

Root cause
- PRRT_kwDOU1ac_M7JK9Tu / PRRT_kwDOU1ac_M7JQZ7q (Tab plus Right in one batch): cause = the photo focus was recorded only when the cell draws, after the shortcuts read the pass's keys. sync_photo_focus (grid.rs:1267) records the registered stop at the start of shortcut handling (shortcuts.rs:923), before the keys. That removes the cause for the grid, for the hidden-active fallback and for Detail. Ran the scenario from the control before the grid: passes. With the sync_photo_focus call commented out, three tests fail (a_photo_key_typed_with_the_tab_into_the_grid..., an_arrow_typed_with_the_tab_into_a_grid_that_hides..., an_arrow_typed_with_the_tab_into_the_detail_photo...). Settled at its root.
- 47939d199 (ring only after Tab, far stop in list order, one lookup per generation): these change behaviour where the cause is, with no special cases. Settled.
- ff9b93c21 (menu out of view): symptom fix, finding 1.

Reply line
PRRT_kwDOU1ac_M7JQZ7q: Fixed on this head: before the shortcuts read the keys, the grid's registered stop counts as the photo focus as soon as it has the focus (sync_photo_focus). So Tab plus Right in one batch, starting on the control before the grid, moves from the active photo to the next one and the focus goes with it. a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo covers it and fails without the fix.

Nits
1. docs/whats-new.md:27 (and the PR body): "the arrows, Home, End, Page Up and Page Down move between photos". In the grid the page keys only scroll and leave the active photo; in Detail, Home, End and the page keys do nothing (grid_navigation is grid-only, shortcuts.rs:1228). Reword, or make it true with the fix in finding 1.
2. photo_focus.rs:631-634: "in view the menu opens at once" is checked after one_pass's fixed 3 steps, a fixed frame count.
3. An active photo inside a collapsed stack is not in the visible list either, so Tab also selects the first photo there and replaces the selection. What's New mentions only the filter.

Follow-ups (main, not this PR)
- Detail photo: Shift+F10 and the Menu key open no menu (crates/ui-egui/src/panels/detail.rs loupe_context_menu, plain egui widget).

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib -- tests::photo_focus panels::grid::tests::the_stop shortcuts::tests: 72 passed (includes my local probe, not pushed).
- Revert check: sync_photo_focus call commented out: 3 Tab-plus-key tests fail; restored.
- Probe of Enter on a stranded focused photo (local only): selection 3 to 1, photo out of view.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. git diff --check: clean; no CRLF; no other vendors' names in added lines.
Not run: clippy --all-targets, integration tests (tests/it), wasm check (UI-only change), full ui-egui suite (out of memory here), revert of ff9b93c21's tests (the author reports both fail), any native window or screen reader.

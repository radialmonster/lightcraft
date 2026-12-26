Review of claude/5837-fix at ad5dbf489 (one commit, base upstream/main c652b3c11), for #5713 and part of #5837.

Verdict: NOT CLEAN

What holds: with the change, Tab reaches a grid photo or the Detail photo and one arrow press moves exactly one photo
(no doubled press). The grid focus and its AccessKit node follow the selection. A focused search field keeps its
arrows. Space and Enter on a focused cell select it. Escape drops the focus, and the arrows then work as with nothing
focused. Shift+Tab from a focused photo or field moves the focus and hides nothing. With nothing focused, Shift+Tab
still hides the panels, so the branch does not decide the #5837 default. The extra cost per visible cell is two
memory reads, which is negligible on a large grid. There is no platform-specific code.

Findings (most severe first). Each one was observed with headless probes on the demo library, which are not committed.

1. Medium. In the grid, the arrows move from the active photo, not from the focused cell, and the focus then jumps
   back. Code: crates/ui-egui/src/panels/grid.rs:1196 (follow_focus) and crates/ui-egui/src/shortcuts.rs:430.
   Scenario: Tab into the grid lands on thumb:21, which is the active photo. Two more Tabs move the focus to thumb:7,
   the third photo in grid order. A screen reader announces thumb:7. Right then makes thumb:14, the second photo,
   active and moves the focus back to it. The user expected the fourth photo. The rating and flag keys have the same
   split (also on main, but now it is part of the photo-list behaviour the PR advertises). After Tab to thumb:14,
   pressing 3 rates thumb:21 and pressing P picks thumb:21, while thumb:14 is the one announced.
   Root cause: Tab treats each cell as its own focus stop, separate from the selection, so focus and the active photo
   drift apart. Fix: keep the two together. Either make the grid one roving stop, where Tab enters on the active
   photo's cell, the arrows move inside the grid and Tab leaves it, or let the focused cell become the anchor that the
   arrow and rating keys act on. The roving stop is a design choice, but at least one of the two is needed before
   "the arrows move between photos" holds from a cell reached with Tab.

2. Medium-low. Home, End, Page Up and Page Down do nothing on a focused grid cell. Code:
   crates/ui-egui/src/shortcuts.rs:439 hands back only the Back, Forward, Up and Down moves.
   Scenario: Tab to thumb:21 and press End. The active photo stays thumb:21, but with nothing focused End goes to the
   last photo. Home and PageDown also do nothing. Main behaves the same, but this is the same root cause the branch
   fixes for the arrows: the runtime routes these keys to the cell as moves and drops them. The PR report says these
   keys "run as shortcuts", which is wrong, and follow_focus's doc comment (grid.rs:1191-1195) names Home and End as
   keys that move the selection, which they cannot.
   Fix: hand back every untaken navigation move (first, last, page) with its key, and keep follow_focus working for a
   cell that has not been built yet (see the follow-ups below).

3. Low. Detail: when an arrow changes the photo, nothing announces the new one. Code:
   crates/ui-egui/src/panels/detail.rs:472-478 and the name at :484. The focused node keeps its id and only its label
   changes. Screen readers often do not re-read the label of the node that already has the focus (VoiceOver in
   particular). AGENTS.md rule 21 asks for a live-region announcement for this.
   Fix: while the loupe has the focus and the active photo changes, announce "Photo: ..." through a polite live
   region, as panels.rs:228 does for toasts. Not checked with a real screen reader.

4. Low. return_photo_arrows (shortcuts.rs:446-453) appends every arrow press of the pass to the end of input.events.
   It does not limit itself to the presses whose moves it took, and it does not put them back at their original place.
   Scenario: an arrow and a rating digit arrive in one pass (key repeat, fast typing, or a batched control-channel
   script). The digit now runs before the move, so it rates the photo the user was leaving. The arrows also run after
   the Alt+digit and folder-branch keys, which are put back at their places.
   Fix: re-insert only the taken moves' presses at their places from pass_events, as the folder-branch code in
   handle() does.

Nits
- grid.rs:1174 mark_photo_focus keeps the old `active` when the focus returns to the same cell. If the active photo
  changed meanwhile (for example by a click while the focus was elsewhere), Tab back to that cell makes the focus jump
  straight to the active cell. This is a symptom of finding 1.
- detail.rs:477 draws its own 2 pt ring instead of the framework's focus look, so it may not match every other ring.
- tests/photo_focus.rs:88 checks only that Right moved "somewhere". A doubled press, or a move from the active photo
  instead of the focused cell, would still pass. Assert the neighbour in visible order, and start once from a cell
  that is not the active one.
- PR text: correct the line about Home, End and Page keys (see finding 2).

Out-of-scope follow-ups (each also pre-existing on main)
- Grid Tab order is draw order, not reading order (crates/ui-egui/src/panels/grid.rs show_inner). The first Tabs visit
  thumb:21, 14, 7, 6, 20 ... Each photo is its own stop.
- Paging past the built rows: follow_focus moves the focus only to a cell built in that pass, so a large library can
  lose the focus. Not probed, because the demo library fits in one screen.
- Detail filmstrip cells come before the loupe in Tab order (panels/detail.rs:206-236), and arrows on a focused
  filmstrip cell probably do nothing (same root cause). Not probed.
- #5837 remains open: after a click nothing has the focus, so Shift+Tab hides the panels. That is the maintainer's
  choice, and the branch correctly leaves it alone.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo clippy --all-targets -D warnings: only the 20 known drop_non_drop errors, all in test files this change does
  not touch.
- Lib tests at RUST_TEST_THREADS=2, filtered to shortcuts, panel_keys, grid, canvas_keys, scroll_focus, keymap, focus,
  filmstrip, detail, loupe, tab and escape: 943 passed, 0 failed, 2 ignored.
- Revert check: with the three source files reset to main, both new photo_focus tests fail (photo_focus.rs:88 and
  :118). They pass with the change.
- Headless probes (not committed) covered arrows, Shift+Right, Home, End, PageDown, Space, Enter, Escape, the rating
  key 3, the flag key P, E, Shift+Tab and the search field, each with the focus on a cell, on the loupe, in a field and
  nowhere, on both the branch and main.
- cargo xtask wasm: passed.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the new text, and the docs match the diff apart from
  the PR-text point above.
Checks not run
- tests/it integration tests and the full ui-egui suite (out of memory here), and cargo xtask ci.
- Windows, macOS and Wayland runs, and a real screen reader.
- A search of open PRs for overlap. The change bumps no process, look or cache numbers.

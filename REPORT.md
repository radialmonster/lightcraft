Reviewed: 16f02bdd4f1b66b4252462587cbd97ab61e231ee
Verdict: NOT CLEAN

Review of pull request #7033 (photos as keyboard focus stops) as a whole at claude/7033-d6, against merge base 076d19650 (upstream main). Newest commits read with care: 5c36cabfe (merge), 64b37aad1 (the fix), 6cf593453 and 16f02bdd4 (tests).

## My neighbour list (made before reading the author's)
Grid stop wholly in view, partly in view, one page away (built row), beyond the prefetch (far stop); a focus given by Tab, Shift+Tab, a closing menu (right-click + Escape or click), a screen reader's Focus/Click/Show Menu; a focus that becomes unseen by Page keys, wheel, window or thumbnail-size change; a focus that becomes seen by Page Up, wheel, and by the grid's own follow scroll (Tab entry, an arrow across the view's edge, Home/End): the glide in between. Keys: Enter, Space, Shift+F10, Menu, digits, flags, arrows, Home/End, Page keys, Escape, Tab/Shift+Tab, Delete (main's Trash), held keys (repeat). Same-batch Tab + key (#7023 split). Detail stop (always seen) and loupe menu. Filmstrip (unchanged). Control channel ui.key / ui.widgets (far stop now listed), MCP (same events).
Missing from the author's list with a real scenario: the frames while the grid glides the focused photo INTO view after Tab or an arrow (finding 1), and a pointer-made focus brought back into view after a far wheel scroll (note under Regression pass).

## Findings
1. (P2) Enter and Space on the focused photo change meaning by timing, while the grid's own scroll brings it into view.
   crates/ui-egui/src/panels/grid.rs:1164 (`seen` from the cell as last drawn) read by grid.rs:1278 `photo_focus_unseen`, used at shortcuts.rs:452/457 and shortcuts.rs:782.
   Scenario A (probe on this head, three photos selected, active photo paged beyond the prefetch): Tab onto the photo, then Enter 1, 3 or 6 frames later -> Detail opens with three selected (the app's Enter); Enter 10 or 40 frames later -> stays in the grid and selects the photo alone. Same keystrokes, ~100 ms apart, two different results.
   Scenario B (ordinary walking, no paging): focus on a photo in the bottom row in view, Down moves the active photo and the focus to the next row, which is wholly below the view; Enter typed right after -> Detail opens; typed after the glide -> selects alone. Space is the same path (Activate), Shift+F10 / Menu the same (no menu vs menu).
   The author's "Decisions 2" says no key changes meaning while the photo glides in; true for one held key, not for a key typed after the key that started the glide.
   Cause: "unseen" is judged from where the cell was last DRAWN, so a photo the grid is already scrolling to (its own follow scroll: scroll_to from Follow::Active or the new `tabbed_to`, grid.rs:497-500) counts as out of view for the length of the glide. The rule meant "scrolled away by the page keys or the wheel", which is a different state from "on its way into view".
   Fix at that place: judge the stop against where the grid is going, not where it was drawn: count it as seen when its cell is inside the view at the scroll target (the grid's follow target this pass, or the ScrollArea's animation end), or equivalently when the focus arrived or the active photo moved by key and the grid is following it. Test: Tab from far and Down across the edge, each followed by Enter on the next pass, must end like Enter after `still`. Deeper alternative, a product decision: if Activate on a focused grid photo did what Enter/Space do with nothing focused (open the active photo; the author's own follow-up), Enter and Space would mean one thing everywhere and the Activate branch of the unseen rule (shortcuts.rs:457, the `keyed_activations` look-ahead, and `Key::Enter/Space` in shortcuts.rs:782) would go: only the menu keys would need the rule. That would also make the whole smaller (brief item 5).

## Root cause
- Threads PRRT_kwDOU1ac_M7JK9Tu and PRRT_kwDOU1ac_M7JQZ7q (Tab + Right in one batch from the control before the grid): my cause: the photo focus was recorded when the cell drew, after the shortcuts read the keys. `sync_photo_focus` (grid.rs:1288, first in shortcuts::handle, shortcuts.rs:982) records the registered stop from its focus before the keys: the cause is removed for grid and Detail. Since main's #7023 Left/Right after a Tab also arrive a pass later anyway; Home/End/digits still need the sync. `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo` passes here (earlier review ran it reverted: fails). Reply lines true. Settled.
- Maintainer's P2 of 12-26 (digit typed with the Tab onto the fallback stop): settled by the same sync (test passes).
- "Maintainer's case of 12-27 16:19": no note for #7033 at that time exists in threads/7033.md or mrev/7033.md (the 16:19 note in the briefs is #7029's); nothing to judge.
- d5 review finding 1 (right-click, Escape, wheel far, Enter) and finding 2 (Tab, Page Down past the prefetch, Enter/Space/Shift+F10 lost or half-scrolled): the author's cause, that focus and key ownership were one thing for a photo nobody sees, matches mine; removing the scroll-first rule and giving the keys back is at the root, and both scenarios pass at the first press (tests run). Tab entry from far now uses the grid's follow scroll: one press, wholly in view (test run). Settled.
- The new rule itself: removes the cause for "scrolled away", but its notion of "out of view" (last drawn position) also catches "being scrolled into view" (finding 1). Not settled at the root for that path.

## Regression pass (whole diff vs main 076d19650; inputs whose result differs)
- keyboard_owned (shortcuts.rs:781-787): with a photo focus the arrows go to photo navigation (main: owned by the cell, dead keys). Intended (#5713). Unseen photo: Enter/Space not owned (new rule). Every other focused control as main, including #7023's per-stop arrow ownership.
- return_photo_moves: Moves always returned on a photo focus; Activate/ContextMenu only unseen. Screen reader Click kept, Show Menu dropped out of view (main: framework closes it; same visible result).
- Grid: one Tab stop on the active photo, others pointer-only (main: every built cell a stop; AccessKit Focus on another cell no longer works). Intended. Hidden active photo: Tab selects the first shown alone. Intended, documented.
- Far stop built out of view, keeps the focus: main dropped the focus when the cell was unbuilt. Keyboard: intended. Pointer-made focus (closing menu): probe: right-click, Escape, wheel far away, wheel back, Enter -> this head selects the photo alone and stays in the grid; main: focus dropped far away, Enter opens Detail. Same as main's own result when the wheel did not go so far, so a note, not a finding; it disappears with the deeper alternative of finding 1.
- Mouse only (no keys): no difference found; author's mouse test passes; far stop paints nothing and asks no thumbnail (test).
- ui.widgets lists the far stop (doc updated); ui.clickWidget on it fails as for any clipped target. Fine.
- tests/scroll.rs: the grid half of tab_crosses_the_edge now uses arrows (Tab no longer walks cells): intended change, not a weakening; filmstrip half unchanged.
- Detail: stop, ring only after Tab, announcement; #7023 merge: the Tab+arrow Detail test now expects a real move (arrow a pass later): consistent with main.
- Delete to Trash (#7023 era main): Delete not owned by the photo focus in or out of view; acts on the selection as main. Loupe menu merge: `loupe_focus` before `loupe_context_menu(.., &painted_at)`, menu tests pass.
- Keys one page away / far away compared with nothing focused: author's test covers 8 keys at both distances (passes). In view / partly: owns Enter, Space, menu keys (test passes). Held key while scrolling in: arrows and Page keys same both sides; Enter/Space differ by timing (finding 1).

## Outside reader's pass
No file or folder work, no background job, no message; per pass one temp record. No fixed frame count in the new tests (`still` waits for the glide). Finding 1 is "a value judged from one pass's state used in another moment": the drawn position versus the scroll in progress.

## Nits
- photo_focus.rs `key()`/`one_pass()` still step a fixed 3 frames (older helpers; effects synchronous, not flaky).
- Author's report counts the doc line commit as tests only; harmless.

## Checks
Run (RUST_TEST_THREADS=2): cargo test -p lightcraft-ui-egui --lib -- photo_focus tests::scroll returned_photo the_stop_lookup: 45 passed. Three throwaway probes (not committed) for finding 1 A/B and the menu+wheel note, results above. cargo fmt --all --check: clean. cargo +stable (1.101.0) clippy -p lightcraft-ui-egui --lib -D warnings: clean (only workspace manifest warnings).
Not run: clippy --all-targets (known drop_non_drop failures on main in untouched tests), cargo xtask wasm, full ui-egui suite (memory), cargo xtask ci, the desktop app, macOS/Windows, a real screen reader, the half-right variants (the author's list was read, not re-run). Cross-platform: grep of the whole repository for photo_focus_unseen, return_photo_moves, sync_photo_focus, photos_have_focus, PhotoStop, keyboard_owned: only crates/ui-egui grid.rs, detail.rs, shortcuts.rs; no cfg(windows/macos/wasm32) uses.

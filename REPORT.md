# 7033-d7 report

Branch claude/7033-d7: head 96fe1de3cbf13084622b1ae8a137777d8a008c41, base 16f02bdd4f1b66b4252462587cbd97ab61e231ee (claude/7033-d6). One commit, no merge of main (merge base with upstream main still 076d19650).

## Thread lines
PRRT_kwDOU1ac_M7JK9Tu: Fixed (unchanged since d6): the grid's Tab stop counts as the focused photo from the moment it has the focus, before the shortcuts read the keys of that pass (`sync_photo_focus`, first in `shortcuts::handle`), so a Right sent with the Tab moves to the next photo and the focus follows. `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo` (Tab+Right, Shift+Tab+Right, Tab+End from the control beside the grid) passes on this head.
PRRT_kwDOU1ac_M7JQZ7q: Fixed at the cause, the same change as the thread above: the focused photo was recorded only when the cell drew, after the shortcuts had read the keys; it is now recorded as soon as the grid's stop has the focus, and the Tab-plus-Right case starting on the preceding control is in the same test, which passes.
threads/7033-maintainer.md (review 12-27T16:19 at 43bb6fc09): its one P2 is the same Tab+Right finding as both threads; settled by the same change and test. Its conflicts note was settled by d6's merge of main (076d19650); this step does not merge main again (brief).

## REVIEW line
REVIEW: The focus on a photo (the grid's Tab stop, the Detail view's photo) is now only a place for Tab and a screen reader: Enter, Space, the arrows and the other photo keys always do what they do with nothing focused, at any moment, wherever the photo is or while it glides into view. Shift+F10 and the Menu key open the focused grid photo's menu, bringing the photo into view first when none of it is in view. The seen/unseen rule of d6 is gone.

## Root cause
Symptom (d6 review, finding 1): Enter and Space on the focused grid photo opened Detail or selected the photo alone depending on how many frames after Tab or an arrow they came; the menu keys opened a menu or nothing the same way.
Why, with evidence:
1. d6 decided by `photo_focus_unseen`, read from `PhotoStop.seen`, the cell's area in the clip as last drawn (d6 grid.rs:1164/1278). While the grid glides the photo in, it counts as unseen. Probe on d6 (the new table test run on the d6 code): Tab from far, then Enter at 0/1/3/10 frames opens Detail with three selected, at 40 frames selects the photo alone; Down over the edge, then Enter: selects alone at every delay, while with nothing focused it opens Detail.
2. Why there was a seen/unseen rule at all: the photo owned Enter and Space. `keyboard_owned` gave Enter, Space and Tab to every focused stop (d6 shortcuts.rs:782), and the runtime routed Enter and Space to the cell as an activation (a click: select alone). An unseen photo had to give them back.
3. Why it owned them: the photo focus was treated as a control, as main treats every focused stop. Rounds d3 to d6 each changed WHEN the photo owned the keys (d3 acted on an unseen photo, d4 a pending menu, d5 a first press that only scrolled, d6 a rule read from the last drawn frame). What they had in common: each kept the ownership and added a condition, and each condition read a state (view, timing) that the next round found a gap in. The one decision under all of them: a focused photo owns Enter and Space. Removing it makes the wrong state impossible: there is no moment when the photo owns them.
Other symptoms of the same cause, found and fixed here:
- Detail: the photo there is a plain egui widget, and egui turns Enter (and Space) on a focused widget into a click (egui context.rs:1913, FAKE_PRIMARY_CLICKED). Probe/test: Enter on the focused Detail photo toggled the zoom to 100 %, with nothing focused it leaves Fit. Same cause in another form: the photo taking Enter/Space as its own activation.
- Detail with a colour picker armed: the same fake click picked at the pointer's last place (detail.rs point_pick branch, `resp.clicked()` + `interact_pointer_pos`). Fixed by the same rule (`photo_clicked`).
What is left is the menu key. Rule chosen: the menu keys (and a screen reader's Show Menu) on the focused grid photo always open its menu; when none of the photo is in view at the offset this pass draws from, the grid puts it wholly in view at once in that pass (explicit offset, no glide), so the menu hangs from it. Why this one and not "nothing when out of view": it needs no state (no "seen", no target to remember), it gives one result at every frame, and it is what the menu key does in the photo's own terms (the key means "this photo's menu"). Why not "a fixed place of the grid": the menu hangs from its opener and the framework closes a menu whose opener is clipped (overlay `shown`/AnchorGone), so a fixed place would need a made-up opener. The offset is read from the scroll area's stored state (egui `State::load`), not from where the photo was last drawn: judging by the last drawn frame lost the menu after a wheel scroll at 0 frames (variant run below).
The look-ahead for activations is NOT needless: it is what keeps a screen reader's Click (an activation of no press) on the photo. Evidence: replaced by a per-pass check of the pass's events, `a_screen_readers_click_on_the_focused_photo_selects_it_alone` failed (the click's activation can arrive in a pass whose events do not carry the request, and the runtime's `Intents` gives an intent's place only when it is taken). It is kept in its smallest form (one line) and now serves only that.

## Numbers (non-test code: grid.rs, detail.rs, shortcuts.rs, render.rs, against main 076d19650)
Before this step: +403 / -14. After: +427 / -17. This commit in those files: +62 / -41. Removed: `PhotoStop.seen`, `photo_focus_unseen`, the unseen branches for Enter/Space/menu in `return_photo_moves` and `keyboard_owned`, the menu-request drop. Added: the menu jump (`menu_asked`, `into_view`, the offset, ~30 lines with comments) and `photo_clicked` for the Detail photo (~6). The brief asked for a commit that removes code; it removes the seen/unseen mechanism, but the menu rule and the Detail fix add more than that removed, by 21 lines.

## Frame table (after; each row Enter / Space / 1 / Shift+F10 at 0, 1, 3, 10, 40 frames after the lead's last press; "=" means equal frame by frame to the same lead with nothing focused)
Three photos selected, first active, largest thumbnails.
- Tab from far: Enter = (Detail, 3 selected), Space = (Detail), 1 = (rates the 3), Shift+F10: menu at every frame.
- Down over the edge: Enter = (Detail; at 0 frames on a different photo, as with nothing focused: see follow-ups), Space =, 1 =, Shift+F10: menu at every frame (at 0 frames the Down is lost, see remaining difference).
- Page Down: Enter =, Space =, 1 =, Shift+F10: menu at every frame.
- End: Enter =, Space =, 1 = (at 0 frames rates the old selection, as with nothing focused), Shift+F10: menu at every frame (End lost at 0 frames, see below).
- Closing menu (right click, Escape): Enter = (grid at 0-1 frames: the menu is still closing and keeps Enter, the same with nothing focused), Space =, 1 =, Shift+F10: menu from 3 frames on; at 0-1 frames the closing menu does not open again (the framework's menu exit; nothing to do with the view).
- Wheel: Enter =, Space =, 1 =, Shift+F10: menu at every frame.
Before (d6, same test): Tab from far Enter/Space: Detail at 0-10, select alone at 40; Shift+F10: no menu at 0-10, menu at 40. Down over the edge Enter/Space: select alone at every delay (nothing focused: Detail). The full d6 run was stopped after these rows (each row took minutes then).
Remaining difference (not fixed, reported): Down or End typed in the SAME input pass as Shift+F10 (0 frames): the menu opens and the selection stays on the old photo (the move is lost), where 1+ frames later the move happens and the menu opens on the new photo. Every other key and lead has one result per row.

## Neighbour list
- Grid cell (framework host target) Enter/Space: changed (given back to the app always; `keyboard_owned` owns only Tab on a photo).
- Detail photo (egui widget) Enter/Space: changed (given back, and egui's own key click ignored by `photo_clicked`); click-to-zoom by pointer and a screen reader's Click: covered (unchanged, zoom tests pass).
- Detail point pick with a picker armed: changed (same rule).
- space_hand.rs:93 (`click_zoom_and_pan` with the Space hand's own response): not affected in effect, its clicks are pointer clicks; covered by the zoom tests.
- Grid menu keys and screen reader Show Menu: changed (open always; jump when wholly out of view). Right-click (pointer) menu: not affected (no menu intent; mouse test passes).
- Screen reader Click / Focus: Click covered (selects alone, test); Focus unchanged.
- Filmstrip thumbnails, text fields, sliders, dialogs, other focused stops: not affected (`photos_have_focus` false there, `keyboard_owned` as main).
- Page keys, wheel, follow glide: not changed; the jump overrides a glide only on a menu request.
- Same-pass Tab + key (#7023 split): covered by the table (0 frames) and the existing Tab+Right tests.
- Control channel ui.key / MCP: same egui events, same rule. Catalog, undo, presets, CLI, sidecars, web worker: not touched (UI input routing). wasm: same code, wasm check below.
- Other systems: whole-repository grep for photo_focus_unseen, PhotoStop, return_photo_moves, keyboard_owned, menu_asked, into_view, register_detail_stop, photo_clicked, click_zoom_and_pan: all in crates/ui-egui (grid.rs, detail.rs, shortcuts.rs, space_hand.rs; masks.rs has an unrelated private `into_view`); none under cfg(windows), cfg(target_os = "macos") or cfg(target_arch = "wasm32").

## Tests
New or rewritten in crates/ui-egui/src/tests/photo_focus.rs:
- a_photo_key_on_the_focused_photo_does_what_it_does_with_nothing_focused (Enter, Space, 1, Right, End, Page Up; in view, one page, far; each against the same keys with nothing focused). Replaces the out-of-view-only test and "paged back into view owns its keys again".
- the_menu_keys_open_the_focused_photos_menu_wherever_it_is (Shift+F10, Menu, screen reader Show Menu; in view, partly, one page, far). Replaces "in view or partly acts at once" and the Show Menu half of the old screen reader test.
- a_screen_readers_click_on_the_focused_photo_selects_it_alone (in view, one page, far).
- enter_and_space_on_the_focused_detail_photo_do_what_they_do_with_nothing_focused.
- six frame-table tests a_photo_key_after_<lead>_means_the_same_whatever_frame_it_arrives_in (the table above).
Fail without the change / half-right versions (one build with temporary switches, removed before the commit; each run on its test):
- Activate not given back (only moves): keys test fails (Enter).
- `keyboard_owned` still owning Enter/Space on a photo: keys test fails.
- Look-ahead replaced by "always give back" / by a per-pass event check: screen reader test fails.
- Detail photo still clicked by egui's Enter: Detail test fails (zoom 100 % vs Fit).
- No menu jump: menu test fails (one page away).
- Jump judged from the last drawn top instead of the stored offset: wheel table fails (Shift+F10 at 0 frames, no menu).
- Jump also folding this pass's page keys and wheel: the page-down table passed without it, so it was removed (less code).
- On the d6 code (the "before" run): the Tab-from-far and Down-over-the-edge tables fail as listed.

## Regression pass (whole diff against main 076d19650)
- Mouse user: no keys, nothing changes; right-click menu, click, double click, drag unchanged (mouse test, zoom and click tests pass); the far stop paints nothing.
- Screen reader: Tab stop on the active photo, Click selects alone, Show Menu opens the menu (brings the photo into view), Detail announces moves.
- Keyboard on a focused photo: arrows, Home, End, page keys, ratings, Enter, Space as with nothing focused; Tab and Shift+Tab move the focus; menu keys open the photo's menu.
- Filmstrip, dialogs, text fields: not photo stops, as main.
- Changed conditions and the inputs whose result differs from main: `keyboard_owned` (a focused photo owns only Tab: Enter/Space/arrows on a focused grid or Detail photo now reach the app; main: owned by the cell, Enter selected alone, arrows dead); `return_photo_moves` (exists only on this PR); `photo_clicked` (Enter/Space no longer click a focused Detail photo; main: Enter toggled the zoom); the menu jump (only with a menu request on the grid's stop wholly out of view; main: no such stop out of view). All asked for by #5713 and this brief.
- Outside reader's pass: no file or folder work, no background job, no message; per pass one read of the scroll state and of the stop's routed intents; tests assert relations (as with nothing focused, in view), the table runs fixed frame counts on purpose (that is what it measures) and waits with `still` after each key.

## Checks
Run (Linux):
- cargo test -p lightcraft-ui-egui --lib -- photo_focus scroll shortcuts menu headless grid detail (RUST_TEST_THREADS=3): 930 passed, 2 failed, 1 ignored on the code before the last two fixes; the two failures (screen reader Click, Detail Enter) were then fixed and
- cargo test -p lightcraft-ui-egui --lib -- photo_focus zoom click loupe point_pick returned_photo the_stop_lookup (final code, RUST_TEST_THREADS=4): 418 passed, 0 failed, 1 ignored.
- The six frame tables: in the 418.
- cargo fmt --all --check: clean.
- cargo +stable (rustc 1.101.0, the newest stable after `rustup update stable`) clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings (own target dir): clean, exit 0 (only the workspace manifest warnings).
- cargo xtask wasm (after `rustup target add wasm32-unknown-unknown`): passed.
Not run: the full ui-egui suite (memory), cargo xtask ci, the tests/it integration binary, the scroll/shortcuts/menu/headless/grid/detail groups again on the final code (they passed before the last two fixes, which touch only `return_photo_moves`' look-ahead and the Detail click), a native window, a real screen reader, macOS, Windows.

## Follow-ups
- Down or End typed in the same input pass as Shift+F10 on a focused grid photo: the move is lost and the menu opens on the old photo (frame table, 0 frames). crates/ui-egui/src/shortcuts.rs / grid.rs.
- With nothing focused (main too): Down typed in the same pass as Enter or a rating moves to the next photo in reading order instead of the row below; End typed with a rating rates the old selection (frame table 0-frame rows, equal with and without focus).
- A closing menu does not open again for 1-2 frames after Escape (framework menu exit), so Shift+F10 right after Escape opens nothing.
- Detail photo: Shift+F10 and the Menu key open no menu (from d6, unchanged).

## Pull request
Title: Photos as keyboard focus stops in the grid and Detail

Fixes #5713
Part of #5837

## What changes
The grid's photos are now one Tab stop, on the active photo (the first photo shown when none is active, or when the active one is not shown because a filter hides it or it is inside a collapsed stack; Tab then makes that photo the active one, selected alone, so the keys act on the photo you hear). The photo in Detail is a Tab stop too.

The focus on a photo is a place for Tab and for a screen reader. The keys do what they do when nothing has the keyboard focus: they act on the active photo and the selection, which is the photo that has the focus. So on a focused photo the arrows, Home and End move between photos, Page Up and Page Down scroll the grid, the rating, flag and label keys act on the selection (also when typed in the same moment as the Tab), Enter opens the active photo and Space does what Space does in that view. This holds wherever the photo is and at any moment, also while the grid is still scrolling it into view. Before, Enter and Space on a focused photo selected it alone, and the arrows did nothing.

Shift+F10 and the Menu key (and a screen reader's Show Menu) open the focused grid photo's menu. When none of the photo is in view, the grid brings it wholly into view at once and the menu opens at it.

In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to; in Detail a polite live region announces the new photo. The Detail photo shows a focus ring when Tab or Shift+Tab brings the focus to it, not after a click or when its menu closes. Shift+Tab from a focused photo moves to the control before it; with nothing focused, Shift+Tab still hides the panels.

The grid builds its Tab stop even when the active photo is scrolled far away, so Tab still reaches it and brings it wholly into view with that one press. There it keeps its place in the screen reader's list and requests no thumbnail. When the page keys or the wheel scroll the focused photo out of view, it keeps the focus, so Tab and Shift+Tab go on from its place. A screen reader's Click on the photo selects it alone, as a click does. Someone who uses only the mouse sees no change.

## Tests
crates/ui-egui/src/tests/photo_focus.rs:
- each photo key on the focused photo (in view, a page away, far away) is compared with the same key with nothing focused;
- the menu keys open the menu wherever the photo is;
- a screen reader's Click selects the photo;
- Enter and Space on the focused Detail photo;
- a table of six ways to get somewhere (Tab from far away, Down past the edge of the view, Page Down, End, closing the photo's menu, the wheel), each followed by Enter, Space, a rating and Shift+F10 0, 1, 3, 10 and 40 frames later, compared frame by frame with nothing focused.

There is also a unit test in crates/ui-egui/src/panels/grid.rs.

Run: the photo focus, grid, shortcuts, scroll, Detail, menu, zoom and click tests of the UI crate, fmt, clippy, and the wasm check.
Not run: the full UI test suite, a real screen reader.

## Known limits
- If Shift+F10 arrives in the same input pass as Down or End, the menu opens on the photo the focus was on and the move is lost.
- For a moment after Escape closes the photo's menu, Shift+F10 does not open it again.
- In Detail, Shift+F10 and the Menu key open no menu.

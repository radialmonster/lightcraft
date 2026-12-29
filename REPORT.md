# 7033-w5 (fix lane, slot C)

Branch claude/7033-w5, head 1b239c766, base 96fe1de3cbf13084622b1ae8a137777d8a008c41 (the pull request's head). One commit, no merge of main.

## Confirmed first
New test `a_screen_readers_click_and_a_typed_key_in_one_frame_each_act` (crates/ui-egui/src/tests/photo_focus.rs) failed on the base: Click then Enter in one frame left the view in the grid (`left: PhotoGrid, right: Detail`). The finding holds.

## Root cause
- Symptom: a screen reader Click and a typed Enter in one pass, Enter does not open Detail.
- Why: shortcuts.rs:454 (base) `pressed = ...all(keyed)` gives the pass ONE verdict for all its activations; one Click makes it false and no activation goes back to the app.
- Why one verdict: the runtime's activations are equal `Intent::Activate` values; the take predicate sees only the intent, not its source, so the code judged them together instead of one by one.
- Evidence (debug print, removed): in the mixed pass the photo's intents were two `Activate` items with sources at place 0 (the AccessKit request) and place 1 (the Enter key event); `pass_events` lists only the Enter at 1. So each activation's own source tells a key press from a Click.
- Other symptoms of the same cause: Space with a Click (same path; covered by the test), and Detail's photo, which uses the same function (covered by the change, no separate test).
- Earlier rounds: this function had pass-wide gates before (`unseen && keyed_activations`, then `pressed`). They all made one decision for the whole pass. This change decides per activation, so a pass-wide gate is gone and not replaced.

## What changed
- shortcuts.rs `return_photo_moves`: moves are taken as before; activations are taken one by one by `take_activation_where(&mut intents, keyed)`, which returns only those whose own place is a Key event. A Click's activation stays on the photo. Net: the `look`/`pressed`/`returned` gate is removed.
- New helper `take_activation_where`: the activations differ only in their source, which only a take shows, so it finds the first wanted one by its rank among the untaken activations on a copy and takes the same rank from the real intents. It relies only on the same state giving the same order (no assumption about which order).
- Same press reported twice: the code tells by the source. A key activation comes from a Key event in the pass; a Click's comes from the AccessKitActionRequest, which is no key event. If one physical press arrives both ways, those are two events and each does its own part: the Click only selects (it never opens), Enter opens. Nothing runs twice.

## Neighbour list
- Detail view photo (`register_detail_stop`, same `return_photo_moves`): changed, same code.
- Menu keys / ContextMenu: not affected, never returned.
- Arrows/Home/End/pages (`Intent::Move`): not affected, taken as before.
- Click alone: covered, `a_screen_readers_click_on_the_focused_photo_selects_it_alone` passes.
- CLI, MCP, control channel: not affected; `ui.key` sends key events, the same path.
- wasm/web: ui-egui builds for the web app; wasm check passed. No cfg(windows/macos/wasm) uses of the changed function (grep: only shortcuts.rs uses `take_where_placed` and `Intent::Activate`).
- Undo, catalog, caches: not affected (input routing only).

## Tests
- New test: Enter and Space, Click first and key first, in one frame; the key does what it does after a Click in separate frames (view and active photo). Fails without the fix (reverted shortcuts.rs, run: fails at "the key is not lost"); passes with it.
- Each alone: the existing tests cover Click alone and Enter/Space alone.
- Half-right versions: the base's all-or-nothing gate fails the new test (run). Returning every activation, the Click's included, would break the existing Click-alone test (reasoned, not run). Enter only: the test loops over Space too (reasoned, not run).

## Checks
- cargo fmt --check: ok.
- clippy -D warnings --all-targets with rustc 1.101.0 (stable, after rustup update) for lightcraft-ui-egui and the desktop app lightcraft: ok (verified that clippy-driver ran on both).
- cargo test -p lightcraft-ui-egui --lib photo_focus (rustc 1.98.1): 26 passed.
- cargo xtask wasm: ok.
- Not run: full ui-egui suite (runs out of memory here), cargo xtask ci.

## New issues
- Click + Enter (or Space) in one pass: the key now opens Detail (or Loupe), but the Click's selection is lost. Steps: three photos selected, focus on the active one, a screen reader Click and Enter in one frame. Result: Detail opens and all three stay selected. Expected: the photo is selected alone, then Detail opens. Cause: `shortcuts::handle` (shortcuts.rs:986) acts on the key before the grid draws; the grid handles the Click when it draws the cell (`cell_interaction`, grid.rs:1562), and it no longer draws once the view changed. Main: has no photo stop, so not this path; whether a mouse click + Enter in one frame behaves the same there was not checked.
- craft-libs: `Intents` could offer taking an activation by its source/place; `take_activation_where` could then go.

## Reply to thread PRRT_kwDOU1ac_M7J6U-f (shortcuts.rs:454)
Fixed: each activation now goes back or stays by its own source. A typed Enter or Space goes back to the app, and a screen reader's Click stays on the photo. One Click no longer holds back the key. Added a test with Click and Enter/Space in one frame, in both orders.

## Pull request text, docs, What's New
No sentence changes. The What's New line "Enter opens the active photo ... whenever you press them" is now true for this case too.

## Draft PR (unchanged title; body unchanged)

# 7033-w6 (fix lane, slot C)

Branch claude/7033-w6, head 3310549b8c556484289a416684eb645b973ed728, base 1b239c76627b887d242167d84a7f0e96407e8de2 (claude/7033-w5). One commit, no merge of main. Fixes findings 1 to 3 of claude/report-7033-w5-review.

## Root cause
- Symptom (finding 1): three photos selected, focus on the active one, a screen reader Click and a typed Enter in one frame. Detail opens with all three selected, and 3 rates all three.
- Why: the Click acts only when the grid draws its cell (grid.rs cell_interaction, `resp.clicked()`).
- Why it never draws: shortcuts::handle runs before the panels (app/frame.rs:463 on main), and the returned Enter opens Detail there, so the grid is not drawn this pass and the Click's activation is left on a cell nobody reads.
- Why both cannot act: a key and a Click of one pass are handled in two places in two orders (keys in the shortcut pass, the Click in the grid's draw), and whichever runs first can hide the other. w5 moved the loss from the key to the Click; it did not remove it.
- The decision: return_photo_moves gave the key back and left the Click for a draw that a returned key can cancel.
- Other symptoms of the same cause: Space (opens the Loupe, same path), and the keyword painter (the Click's toggle lost the same way). Both covered by the fix and the test.
- Earlier rounds: each round decided in return_photo_moves who keeps the photo's activations, and each made one of the two events lose. This round takes the Click where the key is decided and applies it there, before the key runs, so the order is fixed in one place and neither is left to a later draw.
- What a click does now lives in one function, grid::click_photo (select by modifiers, or the painter's toggle), used by cell_interaction and by the shortcut pass. No second copy of click logic.
- Enter before Click in one pass still loses the Click, as with separate frames (the grid is gone by then). Intended by the brief.

## What changed
- grid.rs: `click_photo(app, id, modifiers)` factored out of cell_interaction's click branch; cell_interaction calls it (mouse click unchanged; the unused `photo` parameter dropped). `focused_grid_photo(ctx)`: the grid stop's photo when the stop has the focus.
- shortcuts.rs return_photo_moves(app, ctx): after taking the keyed activations, notes the earliest key's place; on the grid stop, takes every activation whose place is before it (the Clicks) and, if any, runs click_photo once with the pass's modifiers, before handle runs the key.

## Neighbour list
- Mouse click on a cell: covered, same function, same modifiers read (ui.input); behaviour unchanged.
- Far stop (cell_interaction for screen reader Click out of view): covered, same function.
- Detail photo stop: not affected; focused_grid_photo is None there (focus is on Detail's widget), its Click stays with photo_clicked.
- Click alone, key alone, moves: not affected (no returned key, or no Click to take). Existing tests pass.
- Click after the key: left untaken, as before.
- Keyword painter: covered by test.
- Control channel ui.key / MCP / CLI: same key events path. Web: ui-egui builds for wasm (checked).
- cfg(windows/macos/wasm): grep finds return_photo_moves, cell_interaction, click_photo, focused_grid_photo only in shortcuts.rs and grid.rs; no cfg-gated uses.
- Undo: the select and setMeta go through app.run as before.

## Tests
- Extended `a_screen_readers_click_and_a_typed_key_in_one_frame_each_act` (photo_focus.rs): Enter and Space, painter off and on, Click first and key first; one frame vs the same events in separate frames in the same order: view, active photo, selection and keywords equal. Click then key: the photo is selected alone, and 3 in the opened view rates only that photo; with the painter, the photo is painted.
- Without the fix (Click-taking disabled): fails, "Enter painter false click first true: the selection is that of separate frames", left [21, 14, 7], right [21]. Run.
- Half-right: taking Clicks regardless of place (also after the key) fails at "Enter painter false click first false" (left [21], right [21, 14, 7]). Run. Applying select instead of the painter's toggle would fail the keywords assert (reasoned, not run).

## Checks
- cargo test -p lightcraft-ui-egui --lib photo_focus: 26 passed; --lib grid: 169 passed, 1 ignored (pre-existing). RUST_TEST_THREADS=2, rustc 1.98 default toolchain.
- cargo fmt --all --check: ok.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings, rustc 1.101.0: ok.
- cargo xtask wasm: ok (after installing the wasm32 target); no warnings in changed files.
- Not run: full ui-egui suite (out of memory here), cargo xtask ci.

## Mouse click + Enter in one frame on main (read, not fixed)
Yes, it loses the click, by reading the code: app/frame.rs:463 runs shortcuts::handle before the panels; Enter in the grid opens Detail there, so the grid is not drawn that pass and the cell's resp.clicked() never runs. Not reproduced by test.

## New issues
- Mouse click + Enter (or Space) in one frame loses the click. Steps: three photos selected, click a photo and press Enter within one frame (a slow frame). Result: Detail opens with all three selected. Expected: the clicked photo selected alone, then Detail. File: crates/ui-egui/src/app/frame.rs:463 (shortcuts before panels), panels/grid.rs cell_interaction. Main has it (by reading).

## Reply to thread PRRT_kwDOU1ac_M7J6U-f (shortcuts.rs:454), for both commits
Fixed: each activation on the focused photo now goes back or stays by its own source, so a typed Enter or Space goes back to the app and opens the photo whatever else the pass holds. A screen reader's Click that came before the key in the same pass is taken with it and does what a click does first (selects the photo alone, or toggles the painter's keyword), through the same function as a mouse click, so the key then acts on that one photo. A Click after the key finds the grid gone, as it does in separate frames. The test compares one frame with separate frames, in both orders, for Enter and Space, with and without the painter.

## Pull request text, docs, What's New
No sentence changes.

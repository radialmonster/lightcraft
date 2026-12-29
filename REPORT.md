Reviewed: 1b239c76627b887d242167d84a7f0e96407e8de2
Verdict: NOT CLEAN

Review of PR #7033 at claude/7033-w5, commit 1b239c766 only (on 96fe1de3c, which the d7 review found CLEAN), against thread PRRT_kwDOU1ac_M7J6U-f (shortcuts.rs:454).

## Neighbour list (mine)
return_photo_moves (grid stop and Detail stop), take_activation_where (new), with_returned (place order), shortcuts::handle running before the grid draws, grid cell_interaction click (select replace / keyword painter), Detail photo_clicked, Click alone, Enter/Space alone, moves in the same pass, control channel ui.key (same events). The author's list has these; it lists the lost Click as a new issue, which I judge a finding (below).

## Findings
1. The Click is now the one that gets lost, so a later edit hits more photos than the person chose. shortcuts.rs:458-463 hand the typed Enter back. shortcuts::handle (shortcuts.rs:992) opens Detail before the grid draws, and the Click's activation is left on a grid cell that is no longer drawn (grid.rs:1562 never runs). Steps: three photos selected, the focus on the active one, a screen reader Click on it and Enter in one frame (a slow frame is enough), then press 3 in Detail. Probe run on this head: Detail opens with selection [21, 14, 7], and 3 rates all three photos. With the same Click and Enter in separate frames, the selection is [21] and only that photo is rated. The previous head lost the Enter instead (no harm: stays in the grid with one photo selected). The maintainer asked that neither hide the other, and the brief said "the click does what a click does and Enter opens Detail". Smallest fix inside this change: when a returned key activation comes after a Click activation on the grid stop in the same pass, take that Click as well and let handle apply the grid's click to the stop's photo before the key runs, through one function factored out of cell_interaction's click branch (select replace, or the keyword painter toggle), so one place knows what a click does. Enter before Click may keep losing the Click, as it does in separate frames (the grid is gone).
2. The test proves less than its name says. photo_focus.rs `a_screen_readers_click_and_a_typed_key_in_one_frame_each_act` checks only the view and the active photo, never the selection, so it passes while the Click does nothing. Add `selected(&h) == selected(&apart)`, with the separate-frame run in the same order as each case.
3. The reply's "a screen reader's Click stays on the photo" reads as if the Click still acts. In this case it is dropped. Reword it once finding 1 is fixed.

## Root cause
The reported fault was a pass-wide verdict: one non-key activation kept every activation on the photo. The commit removes it and decides each activation by its own source. That cause is truly gone, and take_activation_where is correct: the rank predicate matches exactly one untaken Activate in index order, so the copy and the real take agree. A deeper cause remains. Key commands run in shortcuts::handle before the grid handles its cell's Click in the same pass, so whichever of the two runs first can hide the other, and the commit only moved the loss from the key to the Click.

## Regression pass (this commit vs the previous head)
Keys only: same (all returned). Click only: same (kept). Moves: same. Activations with no place: kept, as before. Click + key in one pass: the key is now returned (intended), and the Click is lost (finding 1). Place order of returned events: with_returned walks `original`, so the new take order changes nothing.

## Same press reported twice
A key activation's place is a Key event, and a Click's place is the AccessKitActionRequest. If both arrive, there is no double open. The only thing lost is the Click's selection (finding 1).

## New issues
- Mouse click + Enter in one frame: main likely has the same ordering, since shortcuts run before the grid draws. Not checked on main; file it separately if it reproduces.

## Notes
- take_activation_where is quadratic in the activations of one pass (a handful); fine.

## Checks
- cargo test -p lightcraft-ui-egui --lib photo_focus (rustc 1.98, RUST_TEST_THREADS=2): 26 + probe passed.
- Probe test (not committed): the selection and ratings after a mixed Click+Enter, compared with separate frames. Result above.
- cargo fmt --all --check: ok.
- clippy -D warnings --all-targets -p lightcraft-ui-egui with rustc 1.101.0 stable: ok.
- Not run: desktop app clippy (the commit touches only ui-egui), wasm check (no shared code changed), the full ui-egui suite, and a revert run of the new test (the author reports it fails on the base).

7002-w5: folding Local holds an expansion's walk (thread PRRT_kwDOU1ac_M7J6VRd, local.rs:697)

Branch claude/7002-w5, head a178a78fdf10a7425ded5ad515d793b663046a3a, base ac1b898c73c896ffa480a8a037c45372da8ca7d0 (the pull request's head; no merge of main).

Confirmed first: the new test fails on the base at "nothing below it is read": with Local folded, the walk read g05's subfolders once g05 answered.

Root cause
- Symptom: with Local folded, an Expand All walk keeps listing (and keeps its finds in Walk.found, never taken).
- Why: walks are reconciled with the rows only by Walks::follow, called from local_tree (local.rs:697), which runs only inside local_rows.
- Why: local_rows runs only in the Local section's body (left.rs:184), which runs only while the section is open (sections.rs:49-51), inside left::show, which runs only while the Library panel is laid out (docking.rs:1620).
- The decision: "a walk lists only the folders drawn open" was enforced only by the code that draws them, so anything that stops the drawing stops the enforcement. The next "why" (egui runs no body for a folded section) leaves this code.
- Same cause, other symptoms: the Local section hidden from the sidebar menu, the Library panel hidden or missing from the layout, full screen. All are covered by the same rule, because it is keyed on "Local's rows were not drawn this pass", not on any one of these states.
- Earlier rounds (collapse stops the walk; a folder collapsed below the origin stops it there) each added a stop at the row build. This one moves the missing case, "no rows drawn", to one place at the end of the pass, and reuses the existing stop instead of a new one.

What changed
- local_rows marks the UI pass that drew Local's rows (Walks.drawn; not in a measuring run).
- hold_walks_not_drawn (local.rs), called at the end of LightcraftApp::ui (app.rs): when the rows were not drawn this pass, each walk is closed at its origin with Walk::close, the stop a collapsed folder already uses: its queue is dropped, nothing found in hand is queued, workers end. The kept tree is dropped, so the next pass that draws Local builds it and Walks::follow reopens the walk at the folders drawn open; if the walk ended meanwhile, the open rows list themselves, as after any finished walk.
- WalkHandle keeps its origin's folder and depth for that close.
- Docs: library-shortcuts.md and whats-new.md say folding Local or hiding the panel holds the work until Local is shown again.
- Simpler design considered: stop the walks (drop them). Then the finds in hand are lost and the next draw starts a new walk that reads the whole branch again; close keeps both.

Neighbour list
- Local section folded: changed (held).
- Local section hidden, Library panel hidden / not in the layout, full screen: covered (rows not drawn).
- Measuring run (rows::measuring, the flyout's measure run): not affected; it is a closure inside the same pass and the real run follows, and the mark is set only outside measuring.
- Headless snapshots and the control channel: covered, headless.rs:469 runs app.ui.
- Second window viewport: not affected, it draws no sidebar; the hold reads the root viewport's pass.
- Web: not affected, no walks start there (start makes no worker); the hold returns on an empty map. Compiles for wasm32 (see checks).
- Collapsed folders below the origin: covered, the follow after the hold puts back origin.closed (Walk::close reopens only what is no longer closed).
- Origin collapsed or place hidden while folded: covered, the next draw's follow drops the handle as before.
- Named expansion commands while folded: not affected, still deferred (left.rs:534).
- ui.inspect localExpansion: not affected, null while folded (left.rs:343).
- Caches: only the kept tree (local_tree_id) is dropped, so follow runs; listings cache unchanged.
- Undo/redo, catalog, presets, sync: not affected, no document state.
- Failure part way: a listing in hand when Local folds still lands in Walk.found and is taken when Local is drawn again; its subfolders are not queued.

Tests
- folding_local_holds_an_expansion_walk_and_unfolding_goes_on (local.rs): g05 held while the rest of Big is listed; fold: the walk holds at its origin; unfold while g05 is still in hand: the walk no longer holds at its origin; fold again, let g05 go: g05 is read, nothing below it is read, nothing more is read or found in further folded frames; unfold: every folder in Big is listed.
- Fails without the fix (hold disabled): "nothing below it is read".
- Half-right tried: hold kept but the kept tree not dropped (so nothing makes follow run on unfold): the first version of the test still passed (the finds taken on unfold changed the tree anyway), so it was made stricter (fold only once everything but g05 is taken, unfold while g05 is held); it now fails at "the walk no longer holds at its origin".
- Passes 10/10 runs at RUST_TEST_THREADS=2.

Checks
- cargo fmt --all: clean.
- cargo test -p lightcraft-ui-egui --lib panels::left: 54 passed, 1 ignored (as on the base). Full ui-egui suite not run (out of memory here).
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings on rustc 1.101.0 (stable, updated in this run): clean.
- cargo xtask wasm: passes; its warnings are on the base too (none on the changed lines).
- Not run: the full ui-egui suite, cargo xtask ci, the Windows and macOS legs (no cfg(windows)/macos code touched; a text search for WalkHandle, Walks and hold_walks_not_drawn finds only local.rs, left.rs and app.rs).

Inputs whose result differs from the base: only UI passes in which Local's rows are not drawn while a walk exists (the walk is closed at its origin); passes that draw Local return at once.

New issues
- Minimised window: when the window is hidden eframe runs only logic(), not ui(), so a walk is not held while minimised (crates/ui-egui/src/app.rs:1442). Steps: Expand All a large branch, minimise at once. Result: the walk goes on. Expected: debatable, as a visible window scrolled elsewhere also walks. Main has no walks (this pull request adds them), so not on main.
- Unfolding while a listing is still in hand reopens the walk at its origin, so the branch is listed once more from the top (Walk::close's rule for a reopened folder, local.rs:1421). Same on the base for a folder collapsed and reopened below an origin. Not on main.

Reply to the thread (PRRT_kwDOU1ac_M7J6VRd)
Fixed: the walks are now reconciled at the end of every UI pass, not only when Local's rows are built. In a pass that draws no Local rows (section folded or hidden, Library panel hidden, full screen) each walk is closed at its origin, the stop a collapsed folder already uses, so nothing more is read or queued. The next pass that draws Local rebuilds the tree and the walk goes on from the folders drawn open, with no second click. Test: folding_local_holds_an_expansion_walk_and_unfolding_goes_on folds while a listing is held, lets it go, checks nothing below it is read, then unfolds and checks the tree completes.

Pull request text: no sentence becomes wrong. Docs: the library-shortcuts.md and whats-new.md sentences above were extended.

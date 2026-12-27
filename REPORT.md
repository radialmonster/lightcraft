Reviewed: 576bdd5f8cd6faf9db61304c520ab09c1693e0f4
Verdict: CLEAN

PR #7002 redesign (claude/7002-e1) against merge base 2c204b43b. Read the whole diff once (local.rs, rows.rs, widgets.rs, left.rs, import body.rs, docs).

Neighbour list (mine, made first): Alt-click and folder.expandAll/collapseAll (shortcut, menu, control, MCP); plain open/close inside a running expansion; a parent expanded over a child's expansion; overlapping places (Pictures / Home/Pictures); hide or remove a place; Local section or Library panel hidden mid-walk; app quit; hung or offline drive; 32 workers used up; reveal of the browsed folder; measuring passes; headless settle and ui.inspect pending; the availability sweep's lane counters; every other fs_cached user (import source summary, is-dir checks); other long lists in rows.rs (Folders, Keywords, Albums, Collections) and the control channel's clickWidget/hoverWidget on unbuilt rows; wasm. The author's list covers all of these.

Findings
None.

Checks of the brief's points
- No folder count stops anything: the remaining limits are depth (8, unchanged) and concurrency (8 per walk, 32 alive via try_update in Walks::start, local.rs:1531). With 32 workers alive a new walk starts 0 and is marked done; its rows then list themselves through keep_listed's first-listing lane (4 per origin), so it is slower but still complete.
- Stop and Collapse: Walks::follow (local.rs:1509) keeps only walks whose origin is drawn with the same Said stamp; dropping the WalkHandle stops it, clears the queue and wakes idle workers; a worker whose listing returns after the stop drops it and queues nothing (Busy::drop checks stop). Test collapsing_an_expansion_while_it_is_walked_stops_the_walk proves it.
- Workers never hold the window: results wait in Walk::found and are stored by the frame (take_found); workers take no Context lock except request_repaint. Lock order (running map, then walk queue/found; workers never take the map) has no cycle.
- Symbolic links, hidden folders, loops: the walk uses the same list_subfolders (unchanged), depth bounded by MAX_ROW_DEPTH.
- Closing the app or library: a walk is stopped only by its handle; workers hold a Context clone, so on quit they run until process exit (same as main's fs_cached workers). Local is not per library, so a library switch does not concern it.
- Hung drive: holds one worker; the walk stays pending (a_folder_that_hangs_holds_up_only_its_own_worker).
- Renamed/added/removed folders: open rows on screen and the parent of each row on screen are read every 2 s; off-screen rows heal when scrolled to (documented, tested).
- rows.rs: has_row is only ever asked about the lead key (rows.rs:1124, 1167), so replacing the set of all keys by the lead is equivalent. Unbuilt rows lose their hover probe: clickWidget aims at the same off-screen rect (no hit needed) and hoverWidget refuses as before (control.rs:1141-1150).
- Frame-time measurement: reran local_frame_times at 5,397 folders here: opened in 50 ms over 4 frames (worst 26 ms), rows rebuilt 0 times in 800 frames, mean 3.15/2.81 ms, worst 8.4 ms; same order as the author's.

Regression pass (inputs whose result differs from main)
- Expansion past 256 folders: everything opens (intended, #6269).
- Open rows off screen: no longer re-read every 2 s (intended; documented).
- localExpansion.pending: also true while a walk lists (intended). descendantLimit: null instead of 256 (intended, kept for released clients).
- fs_cached: an equal answer no longer replaces the value; callers see the same value (no visible difference).
- Cap toast, capped flag, save-recovery toast machinery: removed back to main's code (intended).
- Duplicate source ids (same folder under two places, one row unbuilt): the built row's probe id is now occurrence 0 instead of 1; widget_hit already picks the last registration, so same target.

Root cause
Listing and row work were driven by the frame and by every open row, so the old code needed a 256-folder budget to bound threads and frame time, and the earlier rounds only dressed that budget's announcement. This redesign removes the cause: a bounded background walk lists the branch, the rows are rebuilt only on change, and only rows on screen are refreshed, so the cap and every state built around it go. I tried other paths to the old symptom (workers exhausted, hidden place, parent over child, measuring pass) and each still opens fully or stops cleanly.

New issues (not blocking)
- A child expansion said after its parent's is walked twice: Alt-click a parent, then a child inside it; the child's branch is listed by both walks (wasted I/O, same result). local.rs:578 (origins); not on main (no walk there). Author lists it.
- Walk keeps listing while Local is hidden: collapse the Local section or hide the Library panel mid-walk; the walk runs to its end (bounded, 8 workers) since follow only runs on a drawn build. local.rs:681. Main stops listing when not drawn.

Notes
- local.rs:148-149 comment still speaks of "closing and reopening a branch shares its limit" for the per-origin first-listing slots; reads as the removed budget.
- The first new test cannot be run on main (it needs the walk); not run reverted.

Checks run: cargo fmt --check (clean); lib tests panels::left::local:: (31 passed, 1 ignored), panels::left:: (52 passed), local_folder_rows_outside*, sweep_yield, expand filters (12 passed), all at RUST_TEST_THREADS=2 on rustc 1.98.1; local_frame_times (ignored, run by hand, 5,397 folders).
cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings with rustc 1.101.0 (after rustup update stable): clean (only workspace manifest notices).
Not run: full ui-egui suite (memory), wasm check, Windows/macOS builds (no cfg-gated code touched besides the author's wasm32 attributes; a text search for every changed name found no other cfg uses).

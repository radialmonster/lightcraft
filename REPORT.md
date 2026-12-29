7002-w6: a walk held while Local is not drawn pauses instead of closing at its origin (finding 1 of report-7002-w5-review; thread PRRT_kwDOU1ac_M7J6VRd)

Branch claude/7002-w6, head 2afed83660018d7f83790c8ec641c170b192b3d3, base a178a78fdf10a7425ded5ad515d793b663046a3a (claude/7002-w5), one commit, no merge of main. Pull request head before both steps: ac1b898c7.

Recheck: the finding stands on a178a78. hold_walks_not_drawn closed each walk at {origin} (local.rs, a178a78:1546); the next draw's follow called close(origin.closed), whose reopen rule puts the origin back in the queue (Walk::close, `reopened`), so the walk listed the whole branch again (the reviewer's probe: 677 -> 1354 reads after one fold and unfold).

Root cause
- Symptom: unfolding Local while a listing is still in hand lists the whole branch again from the origin.
- Why: the hold went through Walk::close at the origin, which drops the queue (todo.retain) and makes Busy::drop discard the folders the listing in hand finds; reopening re-queues the origin.
- Why: the walk had only one way to stop work: "closed", which means "the user collapsed this, forget it". "Not drawn just now" was expressed in that vocabulary, so it inherited the forgetting.
- The decision: no state in the walk for "take nothing now, keep everything". The next why leaves this code.
- Same cause, other symptoms (all gone with this change): a switch to Develop and back, or hiding and showing the panel, re-read the branch the same way; with a folder that never answers, every unfold re-read the branch; each fold also dropped the kept rows (remove_temp), forcing a rebuild.
- Earlier rounds on this thread each added a stop through Walk::close (collapse, collapse below the origin, then not drawn). This one stops using close for something that is not a collapse: the pause lives in the walk's own queue (one owner, WalkQueue.paused), so nothing is dropped and nothing can be listed twice. close() stays only for real collapses, including one made by the first draw after a pause.

What changed (crates/ui-egui/src/panels/left/local.rs, app.rs)
- WalkQueue.paused: while set, workers take nothing from `todo`; a listing in hand still queues its folders (Busy::drop unchanged). A worker that finds the walk paused leaves; it stops counting (WalkQueue.workers) under the same lock, so no thread waits or spins while Local is not drawn, and paused walks take no worker slot and do not hold up the availability sweep (fs_lane_counters counts walk workers).
- hold_walks_not_drawn pauses each walk; it also stops a walk whose place is hidden meanwhile (it now takes the hidden locations from app.rs), since the rows that would stop it are not built while folded.
- local_rows resumes the walks when it draws (not in a measuring run); Walks::staff starts workers up to EXPANSION_WORKERS again, the same start code a new walk uses (start now calls it). With no worker possible, the rows list themselves, as before.
- Removed from the first step: WalkHandle.origin and the close at the origin, and the drop of the kept rows. WalkHandle keeps its place instead.
- Simpler design considered: workers wait on the condvar while paused. It needs no restart code, but idle workers kept their slots under MAX_LOCAL_FS_WORKERS and kept the availability sweep giving way for as long as Local stayed folded, and held threads with nothing to do.

Neighbour list
- Section folded or hidden, Library panel hidden, other module, full screen: changed (paused).
- Pass drawn twice (discard-and-repeat), measuring run, second viewport, headless/control channel: not affected; same drawn stamp as the first step; resume only outside measuring.
- Unfold whose first draw finds the origin collapsed or replaced: covered, resume then follow drops the walk (its new workers stop at once).
- Folder collapsed below the origin while folded: covered, the first draw's follow calls close(), which runs on the kept queue.
- Place hidden while folded (local.hide on the control channel / MCP): changed, stopped in the hold.
- Quit: no thread waits while paused; a listing in hand ends as before. Dropping the walk (handle drop) stops it, paused or not.
- Worker cap and availability sweep: paused walks hold no workers (see above).
- Web: no walks start (no worker); resume/staff compile for wasm32 (see checks).
- Caches: the kept LocalTree is no longer dropped on fold; listings cache unchanged; found in hand is taken on the next draw.
- Minimised window: not affected, still walks (eframe runs no ui()); follow-up below, as before.
- Windows/macOS/wasm: a text search for hold_walks_not_drawn, WalkQueue, WalkHandle, staff and resume finds only local.rs, left.rs and app.rs, none under cfg(windows)/macos.

Tests (local.rs)
- folding_local_while_a_listing_is_held_reads_no_folder_twice: g05 held, fold/unfold/fold/unfold/fold, then g05 answers while folded; unfold: every folder in Big is read by the walk, none twice, and the tree completes.
- folding_local_many_times_quickly_reads_no_folder_twice: fold/unfold every frame for 200 frames during the walk; same checks.
- a_paused_walk_keeps_no_thread_and_ends_when_dropped_or_its_place_is_hidden: folded mid-walk, the workers leave and the queue is kept; dropping the walks, or hiding the place, stops the paused walk.
- First step's test (folding_local_holds_an_expansion_walk_and_unfolding_goes_on): passes; two lines that asserted the old mechanism changed: "holds at its origin" is now "is paused", and "the walk ends while folded" is now "the listing in hand answers while folded", with its folders waiting in the queue.
- Half-right versions tried, each fails: resume without restarting workers (all three folding tests: never settles); paused workers wait instead of leaving (the pause test); a listing in hand while paused loses its folders (all three folding tests: "the walk read ..."); pause drops the queue (all four). Without the fix (a178a78) the reviewer's probe shows the doubled reads; the new tests need the paused field, so they were not run on a178a78 as such.

Checks
- cargo test -p lightcraft-ui-egui --lib panels::left (RUST_TEST_THREADS=2): 57 passed, 1 ignored (54 + 3 new).
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings on rustc 1.101.0 (stable, updated in this run): clean.
- cargo xtask wasm: passes; its one warning in local.rs (ReadUnavailable::Spawn, line 1191) is there on the base too.
- Not run: the full ui-egui suite (out of memory here), cargo xtask ci, the Windows and macOS legs (no cfg-gated code touched).

Inputs whose result differs from a178a78: only passes that draw no Local rows while a walk exists (paused, not closed) and the first pass that draws them again (goes on from the queue instead of from the origin). Passes that draw Local throughout are unchanged.

New issues
- Minimised window keeps walking: eframe runs only logic() while hidden (app.rs:1442). Not on main (main has no walks). Already listed by the first step.

Reply to PRRT_kwDOU1ac_M7J6VRd (both commits)
Fixed in two commits. The walks are now matched to the rows at the end of every UI pass, not only when Local's rows are built. In a pass that draws no Local rows (section folded or hidden, Library panel hidden, another module, full screen) each walk is paused: its workers take no more folders and leave once the listing in hand has queued what it found, so nothing more is read and no thread waits. The next pass that draws Local goes on from that queue, with no second click, and no folder is listed twice; a folder collapsed meanwhile is still left out. Hiding the place while Local is folded stops the walk. Tests: folding_local_while_a_listing_is_held_reads_no_folder_twice, folding_local_many_times_quickly_reads_no_folder_twice, a_paused_walk_keeps_no_thread_and_ends_when_dropped_or_its_place_is_hidden, and folding_local_holds_an_expansion_walk_and_unfolding_goes_on.

Docs: no sentence changes; library-shortcuts.md ("holds it until Local is shown again, when it goes on by itself") and whats-new.md are now true as written. Pull request text: no sentence changes.

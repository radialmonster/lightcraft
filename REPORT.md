Reviewed: 2afed83660018d7f83790c8ec641c170b192b3d3
Verdict: CLEAN

Scope: commit 2afed8366 on PR #7002 (base a178a78, judged NOT CLEAN by report-7002-w5-review finding 1), and both steps together against ac1b898c7 for thread PRRT_kwDOU1ac_M7J6VRd ("stop or suspend Expand All when the Local section is folded ... resume from disclosure state").

Root cause
The re-read came from expressing "not drawn now" with Walk::close at the origin, whose meaning is "collapsed: forget it", so the queue was dropped and the origin re-queued on unfold. 2afed8366 gives the walk its own pause state in the one place that owns the work (WalkQueue.paused, honoured by work() before it pops), keeps the queue and what a listing in hand finds (Busy::drop unchanged), and leaves close() for real collapses. That removes the cause rather than the symptom; I found no other path that re-queues the origin or drops the queue on a fold.

Neighbour list (mine, before the author's): section folded or hidden; panel hidden, other module, full screen; discard-and-repeat pass; measuring run; listing in hand at fold and at unfold; walk finishing while paused; worker cap (global 32, per walk 8) taken by others or by exiting threads; hung listing across many folds; place hidden while folded; walk dropped / app quit while paused; library switch while folded; folder collapsed while folded (control channel); keep_listed skipping rows a "running" walk owns; ui.inspect localExpansion.pending; web (no workers). Same as the author's plus library switch and the resume-before-follow order (note 1).

Hand-over (checked by reading work(), pause(), resume(), staff(), local.rs:1429-1690)
- Worker leaving vs resume: the leave (paused seen, workers -= 1, local.rs:1508-1512) and pause(false) are under the same queue lock, so staff() either sees the worker gone and replaces it, or the worker sees the pause lifted and pops. No window with work queued and no worker; all resume/staff/hold calls are on the UI thread, so they never interleave with each other.
- Cap: staff starts EXPANSION_WORKERS minus those alive (hung listings included), each also bounded by the global try_update; workers is raised before spawn and lowered on spawn failure, Live's drop or the paused leave, never twice (live.1). Probe below: peak 8 concurrent listings.
- Walk finishing while paused: the last Busy::drop leaves busy 0; with todo empty the worker sets done before the paused check; with todo non-empty it leaves; resume then restarts only a walk not done.
- Cap fully taken at resume (four other walks, or exiting threads still holding the global slot): staff falls back to done with the queue cleared and the rows list themselves, the same fallback a new walk had before this PR; slower, nothing lost or read twice.
- Drop or hide while paused: WalkHandle drop stops it (no thread left to stop, or a hung one that returns on stop); hold now retains by hidden place (local.rs:1586). Lock order walks -> queue everywhere; workers never take the walks lock.
- Cost: a pass with no walk does one map lock and an empty retain, as before; a drawn pass adds one queue lock per walk in resume.

Findings: none that block.

Regression pass (both steps vs ac1b898): only passes that draw no Local rows while a walk exists differ (paused, no reads, no threads), and the first drawn pass after them (workers started again from the kept queue). The kept LocalTree is no longer dropped on fold. Passes that draw Local throughout are unchanged; start() behaves as before (same spawn loop, fallback now keyed on workers alive instead of the started count, equivalent).

Reply text check: true of the code. "a folder collapsed meanwhile is still left out" holds for what is queued below it, see note 1 for an in-flight read.

Notes
1. local_rows resumes the walks (local.rs:745) before local_tree runs follow (local.rs:697), so on the first draw after a collapse made while folded (control channel) up to 8 workers may each list one folder inside the collapsed one before close() drops it; children are then filtered. A few harmless extra reads; resuming after the tree is built would avoid them.
2. Quick fold/unfold spawns up to 8 threads per unfold (bounded, exiting promptly); fine at human pace.
3. The first step's test now asserts the paused queue instead of "walk ends while folded": matches the new rule, not a weakening.

New issues (do not block)
- Minimised window keeps walking: eframe runs only logic() when hidden, so hold_walks_not_drawn never runs (app.rs:1442). Not on main (no walks there). Already listed by the author.

Checks run (rustc 1.101.0 stable, updated this run)
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib panels::left: 57 passed, 1 ignored, plus my scratch probe (3000 frames of fold/unfold in a 2:1 pattern on big_tree with a slow listing: peak 8 concurrent listings, workers <= 8, 681 reads, none twice, tree complete); probe removed, not committed.
- cargo fmt --all --check: clean. No CRLF, no scratch files, no other vendors' names.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings: clean.
Not run: the new tests on a178a78 (they need the paused field; the w5 review's probe showed the double reads there), full ui-egui suite (OOM here), wasm check (only ui-egui changed; cfg(wasm32) paths in staff read by eye), cargo xtask ci, Windows/macOS legs (no cfg-gated platform code touched).

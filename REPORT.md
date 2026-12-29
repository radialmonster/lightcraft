Reviewed: a178a78fdf10a7425ded5ad515d793b663046a3a
Verdict: NOT CLEAN

Scope: one commit a178a78 on PR #7002 (base ac1b898, judged CLEAN by report-7002-w1-review), answering thread PRRT_kwDOU1ac_M7J6VRd (maintainer: "stop or suspend Expand All when the Local section is folded ... resume from disclosure state").

Root cause
The walk was reconciled with the rows only inside local_rows, so any pass that draws no Local rows (section folded or hidden, panel hidden, other module, full screen) let it run on; moving the check to the end of every UI pass (app.rs:1612, keyed on "rows not drawn this pass") removes that cause, not one symptom. But the hold is built on Walk::close at the origin, whose reopen rule re-queues the reopened folder itself (local.rs:1431-1436), so "resume" is "restart from the origin": the dropped queue is not kept, and on unfold the origin is listed again with everything below it. The fix for that belongs in the walk: a hold that pauses (workers stop taking from `todo`, the queue and what Busy adds are kept, unfold just clears the pause), not a close that throws the queue away and re-reads the branch.

Neighbour list (mine, made before the author's): section folded; Local hidden via sidebar menu; Library panel hidden / Develop module / full screen; egui discard-and-repeat pass; Local scrolled out of view in the sidebar; measuring run (flyout); second window viewport; headless/control channel; web (no walks); fonts-not-ready early return in ui(); quick fold/unfold; a hung listing (sleeping network drive) during fold; origin collapsed / place hidden while folded; named expansion commands while folded; ui.inspect localExpansion. Same as the author's; the quick-unfold case is the one with a real problem (below).

Checked and fine
- Cost per pass with no walk: one atomic load when Local is drawn; otherwise one map lock and an is_empty (local.rs:1541-1549). While folded with a walk: close() returns at once on an equal closed set, plus one remove_temp. Negligible.
- Pass drawn twice: drawn is stamped with cumulative_pass_nr in each pass that runs local_rows (local.rs:744), and the hold compares with the same pass, so a discarded-and-repeated pass does not hold.
- Local scrolled out of view: the sidebar draws every open section's body inside show_viewport with no culling (left.rs:83, 176-184; sections.rs:49-51), so local_rows still runs and nothing is held.
- Measuring run: not stamped, real run follows in the same pass. Second viewport: per-viewport pass counter, hold only in the root ui. fonts_ready early return skips the hold: harmless.
- Walk ended while folded: on unfold the open rows list themselves; the author's test shows the whole branch is listed with no click.

Findings
1. (P2, ordinary use worse than before this commit) Unfolding while any listing is still in hand re-reads the whole branch from the origin. local.rs:1546 closes at {origin}; on unfold Walks::follow calls close(origin.closed) (local.rs:1583), which re-queues the origin (local.rs:1431-1436), and work() lists everything again. Steps: Expand All on a large folder on a network drive (or one with a folder that does not answer, which this PR explicitly supports), fold Local, unfold it a moment later. Every fold/unfold pair (or a switch to Develop and back) while a listing is in hand lists the whole branch again; with a hung folder the walk never ends, so every unfold does it. Probe (scratch test, not committed): with g05 held, one fold+unfold took the reads from 677 to 1354 (Big and g19 each read twice). The brief's own check "no re-reading of a whole large branch on each unfold" fails, and it contradicts the reply text "the walk goes on from the folders drawn open". Fix at the cause: hold by pausing the walk (a `held` flag in WalkQueue that work() honours before popping; Busy::drop still queues children; unfold clears it), so nothing is dropped and nothing is re-read; keep close() for real collapses. Test: fold+unfold while a listing is held, then assert no folder outside it is read twice.

Reply text check
"In a pass that draws no Local rows each walk is closed at its origin ... nothing more is read or queued" is true. "The walk goes on from the folders drawn open" is not true when a listing is in hand at unfold: it starts again from the origin (finding 1).

Regression pass (this commit vs ac1b898): only passes in which Local's rows are not drawn while a walk exists differ (walk closed at origin, kept tree dropped), and the first draw after that (origin re-queued if the walk had not ended). Passes that draw Local are unchanged.

New issues (do not block)
- Minimised window keeps walking: eframe runs only logic() when hidden, so the hold never runs (app.rs:1442). Steps: Expand All a large branch, minimise. Walk goes on. Not on main (main has no walks). Author lists it too.

Notes
- Test folding_local_holds_an_expansion_walk_and_unfolding_goes_on folds again right after the unfold, which clears the re-queued origin before it is listed, so it cannot see finding 1.
- Docs sentences (library-shortcuts.md, whats-new.md) match the intent; "goes on by itself" is true only once finding 1 is fixed.
- Hygiene: no CRLF, no scratch files, no other vendors' names.

Checks run (rustc 1.101.0 stable)
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib panels::left::local: 33 passed, 1 ignored (+ my probe, failed as above, then removed).
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings: clean.
Not run: full ui-egui suite (OOM here), wasm check (no shared code changed beyond ui-egui), cargo xtask ci, Windows/macOS legs (no cfg-gated code touched).

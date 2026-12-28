# 7002-w1: a collapsed folder below an expansion that stays open

Branch claude/7002-w1, head ac1b898c73c896ffa480a8a037c45372da8ca7d0, base 576bdd5f8cd6faf9db61304c520ab09c1693e0f4 (PR #7002 head) plus one commit. Main not merged.

## Finding confirmed
PRRT_kwDOU1ac_M7Jf9cm holds. Before the fix the new held-listing test fails at "what was queued in the collapsed g19 is dropped": with Big expanded and g19 collapsed, g19's folders stay in the walk's queue and get listed.

## Root cause
Symptom: a child collapsed below an expansion that stays open is still listed, with everything below it. Why: the walk lists g19's folders because they are in its queue (local.rs:1449 before the fix, `queue.todo.extend(self.1.drain(..))`). Why are they there: a worker queues every folder a listing names. Why does it never stop for g19: the walk is given only the origin path and `at` (Origin, local.rs:480). `Walks::follow` (local.rs:1549) checks only that the origin is still drawn with the same `at`, and collapsing a child changes neither. So the walk never learns that a row below the origin is closed. The decision behind it: a walk's scope is "the folder tree on disk below the origin", when it should be "the rows the tree draws open below the origin". The same cause makes two more symptoms: (a) a collapse made by Alt-click or by folder.collapseAll / the control channel / MCP on a child is ignored the same way, because they all only change the tree state; (b) a saved collapsed child inside a saved expansion is walked again on every start. All three go through the fix, because the closed set is taken from the built rows, whatever path closed them. This is the first round on this finding.

## What changed (crates/ui-egui/src/panels/left/local.rs)
- `Origin` carries its place and `closed`: the folders drawn closed below it, with their depth. These are taken from the built rows after each build (local.rs:679). Rows at the deepest level, which have no triangle, are left out.
- `WalkQueue` holds `closed`. A new walk starts with it. `Walk::close` (local.rs:1423) is called by `follow` for a walk that goes on. It drops what is queued in a closed folder, and it queues again a folder that is opened again while the walk still runs (unless that folder is still inside another closed folder). Folders a listing names are queued only if they are not in a closed folder (local.rs:1449). A listing already in hand still lands; only what it names is skipped.
- When a folder is opened again after the walk has ended, its rows list themselves on the usual lane (keep_listed), as before.
- Docs: one sentence in docs/library-shortcuts.md:124 and one line in docs/whats-new.md (below).
Simpler designs tried: keep the walk unchanged and drop its results under closed folders. That still reads the hidden subtree, which is what the finding is about. A single global closed set for all walks would skip a folder that is open in another place's tree, so the set is kept per origin and per place.

## Neighbour list
- Plain click, Alt-click collapse, folder.collapseAll, control channel and MCP: covered (they change tree state; the rebuild derives `closed` and `follow` passes it on).
- An expansion nested in another expansion: covered (a closed row counts for every origin above it in the same place, by folder_within and depth, not only for its walked_by).
- The same folder in a second place's tree: not affected (closed sets are matched by place).
- Collapsing the origin itself: unchanged (the walk stops, the existing test passes).
- keep_listed and the 2-second refresh: not affected. A reopened row whose walk has ended lists itself (the test covers this).
- Web (wasm32): no walk threads; `close` and `in_closed` compile there; `work` keeps its dead-code allowance.
- Windows/macOS: no cfg-specific use of Origin, WalkQueue or follow (grep of the whole repository: all uses are in local.rs). Paths in the closed set and in the queue are the same strings from list_subfolders, and the match uses Path::ancestors.
- Caches: fs cache keys unchanged; listings in hand still land.

## Tests
New: collapsing_a_folder_below_an_expansion_that_stays_open_stops_the_walk_in_it. It holds g05's listing and the level below every g folder. It collapses g05 (in hand) and g19 (queued) while Big stays expanded and the walk goes on, then checks:
- g19's queued work is dropped;
- nothing g05's listing names is queued;
- g05 opened again while the walk runs is queued again and its folders get listed;
- the open folders beside them are listed;
- g19 opened after the walk ended lists its folders.
Reverted fix (in_closed always false): fails ("what was queued in the collapsed g19 is dropped").
Half-right versions, each fails: no update of a running walk (same assert); no re-queue on reopen ("g05, opened again, is queued again"); found folders not filtered ("nothing found in the collapsed g05 is queued"); queued work not dropped ("what was queued in the collapsed g19 is dropped").
Run: RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib panels::left::local: 32 passed, 1 ignored (as before).

## Checks
Rust 1.98.1 (rustup update stable ran; this was the newest). cargo fmt --all --check: clean. clippy -D warnings: lightcraft-ui-egui --lib clean; lightcraft (desktop app) --all-targets clean; lightcraft-ui-egui --all-targets shows only the known drop_non_drop errors in five test files this change does not touch (point_color_controls_tests, history_sdk_action_tests, date_picker/interaction_tests, icon_button_tests x2), none in local.rs.
Not run: the full ui-egui suite (runs out of memory here), the wasm check, cargo xtask ci.

## Reply
PRRT_kwDOU1ac_M7Jf9cm: Each expansion's walk now follows the folders drawn closed below its origin. A collapsed child's queued work is dropped, what its listing names is not queued, and opening it again (during or after the walk) lists it. A held-listing test collapses one child in hand and one queued while the parent stays expanded.

## Changed text
What's New (docs/whats-new.md:10): "Collapsing the branch, or a folder inside it, stops the work there." (was "Collapsing the branch stops the work.")
docs/library-shortcuts.md:124: "Collapsing the branch, hiding its place or quitting stops that work, and collapsing a folder inside it stops the work in that folder until it is opened again; a folder that does not answer ..." (was "Collapsing the branch, hiding its place or quitting stops that work; a folder that ...")
PR body: if it repeats the sentence "Collapsing the branch ... stops that work", use the library-shortcuts wording above.

## New issues
- When a collapsed folder is opened again and its own listing is no longer in the cache, the closed folders inside it are not rows yet, so they are not in the closed set. For one listing round, the walk may list a grandchild that was saved as collapsed. Steps: expand Big, collapse g05/s0, collapse g05, let g05's cache entry expire, open g05 while the walk runs. Result: g05/s0's folders are listed once. Expected: skipped. Place: local.rs:679. Only in this PR (main has no walk).

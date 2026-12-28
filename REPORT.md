Reviewed: ac1b898c73c896ffa480a8a037c45372da8ca7d0
Verdict: CLEAN

Scope: one commit ac1b898 on PR #7002 head 576bdd5f8, answering thread PRRT_kwDOU1ac_M7Jf9cm (12-28: a child collapsed below an expansion that stays open is still walked).

Root cause
The walk was given only its origin path and `at`, and `Walks::follow` only compared those, so a collapse below the origin never reached the walk. The commit takes the closed rows below each origin from the built rows (local.rs:676-686) and hands them to the running walk every build (`follow` -> `Walk::close`, local.rs:1423/1555), which drops queued work, filters what a listing names (local.rs:1448) and re-queues a reopened folder; every collapse path (click, Alt-click, collapseAll, control channel, MCP) only changes tree state, which bumps tree_generation and rebuilds, so all reach it. This removes the cause (the walk's scope now is the rows drawn open, not the disk tree), not a symptom.

Neighbour list (mine): plain/Alt-click collapse, folder.collapseAll, control channel/MCP collapse; nested expansions in one place; same folder in a second place's tree; collapsing the origin itself; reopen during vs after the walk; listing in hand when collapsed; saved collapsed child inside saved expansion at start; keep_listed / 2 s refresh; measuring pass (no follow, no stored tree); wasm (no walk threads); Windows path strings in `in_closed`. Same as the author's list; none missing with a real scenario.

Regression pass (this commit vs its base): only results under a folder drawn closed below a running origin differ (not queued / dropped) - intended by the thread. Rows at MAX_ROW_DEPTH are excluded, as before. Origin collapse, place hide, quit: unchanged (retain by `at`). A walk with an empty closed set behaves exactly as before (`in_closed` short-circuits).

Cost (20,000-folder tree): the closed set is built only inside the rebuild, which is skipped while the signature is unchanged (local.rs:643-645), and `follow` runs only after a rebuild; a frame without a change pays nothing. Per rebuild it adds one pass over the rows per origin (`!m.open` is tested first, `folder_within` only for closed rows) plus a HashMap compare in `close`: same order as the build itself, small next to it.

Reply text check: "A collapsed child's queued work is dropped, what its listing names is not queued, and opening it again (during or after the walk) lists it" - true of the code (local.rs:1431-1436, 1448; after the walk, keep_listed lists rows whose origin is not running).

Findings: none.

New issues (do not block)
- Collapse then reopen while the folder is in a worker's hand lists its subtree twice. Steps: Expand All on a slow folder, collapse child C while C is being listed, reopen C before it answers. `close` re-queues C (local.rs:1434) and the in-hand listing of C, landing after the reopen, also queues C's folders (local.rs:1448), so C's subtree is walked twice. Expected: once. Extra disk reads only; only in this PR.
- A saved collapsed child inside a saved expansion is still partly walked at start: its row exists only after the origin's listing lands, by which time its own listing (and possibly its children's) is already queued or in hand. One level leaks before `close` drops the rest. Same shape as the author's own new issue (local.rs:679). Only in this PR.

Notes
- Test: the check "nothing found in the collapsed g05 is queued" (local.rs:~2643) can pass without the filter in a narrow window, because the worker pushes to `found` before `Busy::drop` extends the queue (local.rs:1478-1483). The revert run still fails at the earlier g19 assert, so the test as a whole is sound; no race at RUST_TEST_THREADS=2 (statics are test-local, waits are deadline loops).

Checks run (rustc 1.101.0 stable)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --all-targets -D warnings: clean (exit 0; the drop_non_drop errors the author saw on 1.98.1 do not appear).
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib panels::left::local: 32 passed, 1 ignored.
- New test with `in_closed` forced false: fails at local.rs:2633 ("what was queued in the collapsed g19 is dropped").
- Hygiene: no CRLF, no scratch files; docs sentences match the code.
Not run: full ui-egui suite (OOM here), wasm check, cargo xtask ci.

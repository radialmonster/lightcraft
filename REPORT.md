Reviewed: 429683a58cee7e0a923ece7c96d7dd58f724220f
Verdict: CLEAN

Review of pull request #7015 (issue #6901) at claude/7015-w1. Only the new commit 429683a58 (test-only). It answers thread PRRT_kwDOU1ac_M7Jf9FK of 12-28 (Trash exit-save test fails on Windows). The base 0812fdace was judged CLEAN in claude/report-7015-d12-review.

Neighbour list (mine): HeldBin struct and its Bin impl (tests.rs:2064-2087), used only by the gated test (tests.rs:2120). Unplugged (tests.rs:1971) is ungated, and the not(macos) tests at 2016, 2172, 2213 (app_over), 2241 and 2267 still use it, so it is not dead code on Windows. The test's `use` lines are local to the test fn. The production gate it mirrors is lightcraft_engine::trash::available() = cfg!(all(unix, not(wasm32))) (crates/engine/src/trash.rs:19-20), which dialog.trashFiles checks first (crates/ui-egui/src/panels/trash_files.rs:131). No cfg(windows), macOS or wasm code refers to these test items.

Findings: none.
- The new gate all(unix, not(target_os = "macos")) is exactly the platforms where trash::available() is true, minus macOS (the earlier gate). On Windows the test was compiled and failed at the trashFiles assert. It is now skipped there, and only there.
- The fixture is gated with the test, so there is no dead_code warning on Windows under -D warnings.
- The other exit-save tests keep their not(macos) gate, so they still run on Windows, as the thread asks.

Root cause
The failure came from the test's gate being wider than the platforms where its precondition holds: dialog.trashFiles refuses before using the injected Bin where the build has no Trash. The commit makes the gate match that precondition, which is the cause, not a skip of a symptom. The product code is unchanged and correctly refuses the Trash on Windows.

Reply text check: the author's reply for PRRT_kwDOU1ac_M7Jf9FK ("This test and its HeldBin fixture now run only on all(unix, not(target_os = "macos")), where the build has a Trash. The other exit-save cases keep their gate and still run on Windows.") is true of the code.
Not handled, as the brief says: PRRT_kwDOU1ac_M7Jf9Hd (drain_index_before_close against main; a conflict with main, not a finding here).

Regression pass (this commit): Linux behaves the same (test runs). Windows: one test fewer, the one that could not pass there. macOS: unchanged (already excluded). No production code changed.

Notes
- The test's 100 ms wait note from earlier rounds still stands (not this commit).

New issues: none.

Checks run (head 429683a58, rustc 1.101.0 stable after rustup update)
- cargo fmt -p lightcraft --check: ok.
- cargo +stable clippy -p lightcraft --all-targets -- -D warnings: ok.
- RUST_TEST_THREADS=2 cargo +stable test -p lightcraft --bin lightcraft (the trash test and the exit-save tests): 6 passed.
- Hygiene: no CRLF, one file changed, no scratch files, no other vendors' names in the commit.
Not run: a Windows or macOS build (this machine has only the Linux target), the wasm check (no shared code changed), the full suite.

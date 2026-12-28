# 7015-w1 report

Branch claude/7015-w1, head 429683a58cee7e0a923ece7c96d7dd58f724220f, base 0812fdace2e308bef46f30ff5bd5c2cd6acd56f3 (PR #7015 head). One commit, test-only. No merge of main.

## Finding (PRRT_kwDOU1ac_M7Jf9FK): Trash exit-save test fails on Windows
Confirmed with a failing test. Probe on Linux: temporarily made lightcraft_engine::trash::available() return false (as on Windows). The test then failed at apps/lightcraft/src/tests.rs:2132 with {"error":"Moving files to the Trash is not available here yet","ok":false}. That is before the GPU loss and the exit save. I reverted the probe afterwards.

Root cause: the test and its HeldBin fixture were gated #[cfg(not(target_os = "macos"))]. But the test needs dialog.trashFiles to succeed. That command first checks the build's Trash support (crates/ui-egui/src/panels/trash_files.rs:130 -> crates/engine/src/trash.rs:19, cfg!(all(unix, not(wasm32)))) and only then uses the injected Bin. The gate did not include that requirement. This decision comes from the platform code outside this test, so the fix is the test's gate.

Changed (apps/lightcraft/src/tests.rs): the test a_trash_result_the_exit_cannot_write_keeps_a_lost_window_from_starting_again, the HeldBin struct and its Bin impl are now #[cfg(all(unix, not(target_os = "macos")))], with a doc line saying why.

Not changed: Unplugged and the other exit-save tests (a_window_closed_on_a_lost_device_*, app_over and the tests after it) keep their not(macos) gate, so they still run on Windows.

Neighbour list (grep for trashFiles, trash::, HeldBin in apps/lightcraft/src):
- HeldBin (2065, 2073): changed (same gate)
- Unplugged (1971): not affected, because other Windows tests use it
- No other test in this crate calls dialog.trashFiles or the trash module.
- No cfg(windows), macOS or wasm code depends on these test items.

Other symptoms with the same cause: none. This is the only test in the crate that uses the Trash.

## Thread not handled
PRRT_kwDOU1ac_M7Jf9Hd (drain_index_before_close when conflicts with main are resolved): left out of this step as the brief says. No change.

## Checks
- cargo fmt -p lightcraft --check: passed
- cargo +stable clippy -p lightcraft --all-targets -D warnings, rustc 1.101.0: passed
- RUST_TEST_THREADS=2 cargo +stable test -p lightcraft --bin lightcraft for a_trash_result_the_exit and a_window_closed_on_a_lost_device: 3 passed
- With the Windows behaviour simulated: the trash test failed (as shown above)
- Not run: a real Windows build and test (this machine is Linux only), the wasm check (no shared code changed), and the full suite

## Half-right versions
- Gating only the test leaves HeldBin unused on Windows, which gives a dead_code warning under -D warnings. So the struct and the impl are gated as well.

## Replies
PRRT_kwDOU1ac_M7Jf9FK: This test and its HeldBin fixture now run only on all(unix, not(target_os = "macos")), where the build has a Trash. The other exit-save cases keep their gate and still run on Windows.

## PR text / What's New
No change: the change only touches a test.

## New issues
None.

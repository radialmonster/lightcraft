Reviewed: 0812fdace2e308bef46f30ff5bd5c2cd6acd56f3
Verdict: CLEAN

Review of pull request #7015 (issue #6901) at claude/7015-d12: only the new commit 0812fdace, which answers the d11 review (claude/report-7015-d11-review, head ab539900b), and the callers of the lines it changes.

Neighbour list (mine): the watch's unsaved slot, which three places write: the loss pass (main.rs:290-294), on_exit's pending mark (main.rs:507-510), and the answer after close_library (main.rs:530-533, now only when closing on a loss). It has two readers: macOS start_again_after_loss (main.rs:388, only when closed_on_loss is Some) and main after run_native (main.rs:1237 after_loss, main.rs:1300 with_unsaved). Other things the commit touches: closing_on_loss (main.rs:366, no cfg, so every platform), notices::unsaved_after_close (notices.rs:389, its only caller is now under that gate), and the Unplugged test double (tests.rs:1968-2007; flush() is new and never fails).

Findings: none that block.
- The 'stopped before it finished saving' mark test fails without the mark. I replaced the mark with `let _ = watch;` and an_exit_that_stops_while_saving_keeps_a_lost_window_from_starting_again failed at tests.rs:2254. It passes at this head.
- An ordinary quit waits for the log once, as on main. A watched window with no loss now writes last_save(None) without a second flush. I restored d11's unconditional unsaved_after_close and an_ordinary_quit_waits_for_the_log_as_often_as_without_the_watch failed at tests.rs:2277. It passes at this head.
- on_exit's loss path still decides on the last save. With closed_on_loss Some, the answer is still read after close_library by the same rule (left_unsaved). a_change_the_exit_writes_after_a_failed_first_save_lets_a_lost_window_start_again passes. The pending mark still covers a panic before the answer on both paths.

Root cause
The d11 cause (the restart decided on an answer written before the exit's catalog writes) stays removed: the slot is written last, after close_library, and the d11 review accepted that. This commit adds no flag that hides a symptom. The gate only skips reading an answer that no reader uses when the window did not close on a loss: the macOS reader returns early, main's non-panic reader needs closed_on_loss, and an ordinary quit is a quit. So ordinary quits do the same work as main again. The mark is now pinned by a test that fails without it.

Regression pass (this commit only)
- Ordinary quit, watched window, no loss: one log flush fewer than d11, the same as main. The slot ends None instead of the close's answer. No reader acts on it (see New issues for the one theoretical path).
- Closing on a loss: unchanged from d11.
- Panic in on_exit before the answer: the mark stays, unchanged from d11.

New issues (do not block)
- Title: a recorded but unchecked loss during a non-person exit ignores the exit's save. What a person does: nothing; the app exits without a quit asked (no close button, Quit or app.quit), the device loss is recorded but no pass has checked it, and the renderer panics in teardown after on_exit. What happens: main.rs:1212 uses watch.lost() on a panic, but on_exit gated the answer on closed_on_loss (main.rs:531), so unsaved is None and LightCraft may restart without naming changes the close could not write. What should happen: gate on `watch.lost().is_some()` (the reader's rule). main without this pull request restarts here with no unsaved check at all, so this is not a regression of main, only of d11. Very rare: it needs an exit nobody asked for.

Notes
- tests.rs:2144-2147: the Trash test's 100 ms wait is still there (a known note).
- Both new tests call on_exit in the test process, which closes the process-wide GPU gate (main.rs:1407 says such tests run in a child). Nothing in the binary failed. This is the same as the d11 nit 3.
- The unwatched half of the flush test asserts on a fresh watch nobody wrote, which is trivially None. The watched half proves the point.

PR body (claude/report-7015-d11 REPORT.md, from line 77): sentences no longer true or now incomplete
- Line 93: "The exit asks once, after Trash work handed back at exit and the library's close (notices::unsaved_after_close ...)". Now it asks only when the window closes on a lost device; an ordinary quit does not ask. Suggest adding "on a window closed on a lost device".
- Line 103: "When the renderer panics before the window could close on the loss, the app ends without the exit's save, and the answer is the last save before it." Still true when the panic comes before on_exit. If the exit ran first (the New issue above), the answer is None, not the last save.
- The Tests section does not list the two new tests (the exit's pending mark; an ordinary quit flushes the log as often as without the watch). That is incomplete, not false.
Everything else in the body is still true.

Checks run (this head, RUST_TEST_THREADS=2, rustc 1.101.0 stable after rustup update)
- cargo fmt --all --check: ok.
- cargo +stable clippy -p lightcraft -p lightcraft-ui-egui --all-targets -- -D warnings: ok.
- cargo +stable test -p lightcraft --bins: 222 passed.
- Revert probes: the mark removed makes the mark test fail. The flush gate removed makes the flush test fail.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the commit.
Not run: macOS and Windows builds (the commit changes no cfg code and closing_on_loss has no cfg), wasm (the commit changes no shared crate), GPU tests, a real device loss.

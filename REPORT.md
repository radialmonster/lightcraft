Reviewed: 41cac3a30424987f9831f9dc7543d67fd950ac06
Verdict: CLEAN

Review of pull request #7001 (fix/issue-5729) at claude/7001-d2, whole diff against merge base 03aa29a7b8 with upstream main. Everything up to 5ef1f541e was reviewed CLEAN in claude/report-7001-d1-review. This round covers the newest commit, 41cac3a30, which has no author's report.

What the newest commit changes
- Only apps/lightcraft/src/control_server.rs, and only the test export_previous_past_the_reply_limit_answers_timeout. `git diff 5ef1f541e 41cac3a30 --stat` shows 1 file, +3 -9. The test's reply limit goes from 300 ms to 3 s (fixes nit 1 of the d1 review). The "never taken before the limit" step (old lines 591-596) is removed (nit 2). The doc comment drops its sentence about that step. No product code, docs or other tests changed.

Neighbour list (own, made before reading the commit message)
- The await_reply branches the removed step went through. A request that is not taken is given up by two different lines. control_server.rs:167 gives it up when frames stall (NO_FRAMES_AFTER, 5 s, HIDDEN_WINDOW_ERROR). control_server.rs:170-173 gives it up at the reply limit ("timeout"), and abandon() there is what stops the app from running it late.
- The taken-then-timeout path the test keeps: request taken, handle() gives Outcome::Later, timeout reply, export still written after tasks::wait, next request on the same connection answered under its own id.
- serve() with the fresh egui::Context in SocketClient: its frame counter never moves. With a 3 s limit and NO_FRAMES_AFTER 5 s, a request that is not taken still reaches the timeout branch first, and a taken one is never given up for stalled frames. So the longer limit does not switch the test to the hidden-window error.

Regression pass (whole diff against main)
Product code is the same as at 5ef1f541e, which the d1 review passed line by line. This commit changes no condition, default or message in product code, so the d1 list holds: Export with Previous through any execute() method now answers after the folder check, or with "timeout" past 60 s (intended by #5729 and documented). Every early-return path, menu, shortcut, ui.key, undo/redo and headless host behaves as on main.

Root cause
- The fault in #5729: the command ends in a worker task, but execute() answered its placeholder {background: true}. The PR hands the request's reply to the task that ends the command (run.rs) and adds the command to the deferring list (control.rs). That removes the cause where the work ends, for every control method and for MCP --connect. I agree with the d1 review's Root cause section and take it over.
- The newest commit fixes a test flake at its cause. The 300 ms limit raced the test thread's take(). The new 3 s limit gives that take() 10 times the slack and keeps the assertion. It does not add a retry or weaken the check.
- No product fix is in this commit, so nothing here can be a symptom fix.

Findings
None.

Nits
1. The commit message is wrong. It says a request never taken before the limit "is covered by a_request_to_an_app_drawing_no_frames_is_given_up_with_a_reason". It is not. That test (control_server.rs:423) gives the request up through the stalled-frames branch (control_server.rs:167: no_frames 50 ms, timeout 10 s). The removed step went through the reply-limit branch (control_server.rs:170-173). I probed this. With `ControlRequest::abandon(state)` at control_server.rs:172 replaced by a no-op, all 16 control_server tests pass at 41cac3a30. With the 5ef1f541e test file and the same no-op, export_previous_past_the_reply_limit_answers_timeout fails at the removed `assert!(!late.take(), "not run late")` (line 595). So nothing tests that a request given up at the reply limit is not run late any more. The product is not affected: line 172 is main's code, and main had no test for it either, so this is no loss against main. Cheap fix without a timing race: a unit test like the named one that calls await_reply directly with no_frames 10 s and timeout 50 ms on an untaken request, then asserts error "timeout" and !req.take().
2. The d1 review's nit 2 said the removed step "repeats" the named test. That was also wrong, for the same reason, and the commit followed it.

Reply line for PRRT_kwDOU1ac_M7JQZFy
The sentence in claude/report-7001-d1 ("...and a request not taken in time never runs") is no longer true of the tests. Corrected line:
PRRT_kwDOU1ac_M7JQZFy: Merged main (only docs/whats-new.md conflicted). Added two tests on a real loopback socket through the desktop control server, which `mcp --connect` also uses. One checks that the deferred answer reaches the caller under its id after the folder check, with the written file. The other checks that past the reply limit the caller gets `timeout`, the export still runs, the late answer reaches nobody, and the next request on the connection gets its own answer. Both fail without the fix. The PR's CI has not run on this head yet.
(Drop "a request not taken in time never runs" unless the direct await_reply test from nit 1 is added. "Both fail without the fix" is the d1 claim; I did not rerun it.)

Out-of-scope follow-ups
- No test covers abandon at the reply limit (apps/lightcraft/src/control_server.rs:172 on main). If that line regressed, a request that the app takes after its caller was told "timeout" would still run, for example a second export after a retry. This is the same on main. See nit 1 for the test.

Hygiene
No CRLF in the diff, no scratch files, English only, no other vendors' names. The comment "long enough that a busy machine takes the request in time" matches the change.

Checks run (worktree at 41cac3a30, Linux, 4 cores)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean.
- RUST_TEST_THREADS=2 lightcraft bin tests, filter control_server: 16 passed.
- Filter export_previous: 10 out of 10 runs passed.
- Filter control_server under 8 CPU-bound spinners: 10 out of 10 runs passed.
- Probe that removes the abandon at control_server.rs:172: passes at the head, and fails with the 5ef1f541e test (see nit 1). The code was restored afterwards.
Not run: lightcraft-ui-egui lib tests, clippy --all-targets for ui-egui, the wasm check, cargo xtask ci, and macOS and Windows. This commit touches none of the shared code those checks build.

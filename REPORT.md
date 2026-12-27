Reviewed: 5ef1f541e8269c98aef3189c85efe201cee749bd
Verdict: CLEAN

Review of pull request #7001 (fix/issue-5729) at claude/7001-d1, whole diff against merge base 03aa29a7b8 with upstream main.

Neighbour list (made before reading the author's report)
- Every control method that reaches execute() in crates/ui-egui/src/control.rs:736-740: engine.execute, ui.menu.invoke, command, engine.executeWith*. All now defer app.exportPrevious alike.
- MCP --connect (crates/mcp/src/backend.rs): same socket, 90 s client wait versus the server's 60 s limit; no resend after a full write, so a slow check can't be sent twice.
- Window menu, Cmd+E shortcut and ui.key: reply_later is None, so the behaviour and toasts are as on main.
- Headless hosts (lightcraft-cli snapshot, mcp without --connect): headless_host path checks in the same call, unchanged.
- Web: no socket server; tasks path unchanged.
- Other reply_later takers: Undo/Redo of Move to Trash (app.rs:715), DNG redo (app.rs:741). They run only for edit.undo/edit.redo, so no reply crosses between commands.
- Early returns before the take (run.rs:2611-2627): no last export, same-as-original, no photo, headless host, check already running. All leave reply_later set and execute answers with wrap(r) once.
- tasks::spawn failing after the take: execute answers the Err; the moved sender is dropped unused. Worker panic or a dropped task: the sender drops and the server answers "the app dropped the request" (control_server.rs:159).
- Library switch or changed settings during the check: done closure answers the refusal and toasts it.
- Background export accepted, queued (at most 100) or refused at its turn: caller gets the acceptance or the error; export.last reports the rest (documented).
- Hidden window drawing no frames: the done closure waits for a frame; the server wakes the window every slice and answers timeout at 60 s. Same as Undo/Redo, documented.
- Two clients or a held key: the second request while the check runs is refused (run.rs:2625), as on main.
The author's list covers the same paths.

Regression pass (inputs whose result differs from main)
- control.rs:660-668, desktop window, app.exportPrevious through any execute() method, saved settings with a specific folder, at least one photo, no check running: main answered {background: true} at once; now the answer comes after the check: {files}, {background: true, total[, queued]}, {dialog: "export"} or the error. Intended by #5729.
- Same case when the check plus frames take more than 60 s: main gave {background: true}; now "timeout" while the export may still run. Documented in docs/control-protocol.md; the same as Undo/Redo.
- No last export, same-as-original, no photo, headless host, check already running, spawn failure: same result as main (reply_later stays set or r is Err, so wrap(r)).
- edit.undo / edit.redo: the condition is the same expression under a new name; unchanged.
- run.rs done closure: toasts the same text in each branch as main (settings/library changed, checked error, finish error); success paths toast nothing new. The reply is extra, not a replacement.
- Menu, shortcut, ui.key: unchanged (no reply waiting).
- serve() now takes the reply limit; production passes REPLY_TIMEOUT (60 s) as before. Headless::control_sender() is a new accessor only.
No unintended difference found.

Root cause
- The fault in #5729: export_previous ends in a worker task but returned a placeholder {background: true}, and execute() answered that placeholder because only edit.undo/edit.redo could hand their reply to a task. The fix hands the request's reply to the task that ends the command (run.rs:2630) and puts the command on the deferring list (control.rs:660). That removes the cause at the point where the work ends, for every control method and MCP --connect, rather than adding a check at one caller.
- The list in control.rs:660 is kept by hand, but it fails safe: a command on the list that doesn't take the reply is answered at once by wrap(r), and a taker not on the list gets None and answers at once as before. No desync can lose or double a reply. I looked for another path to the same early answer: ui.menu.invoke and command go through the same execute() and defer too; menu and keyboard callers have no reply to defer.
- The newest commit (5ef1f541e) changes no product code; it adds the transport tests the maintainer asked for. I agree with the author that no reply is lost or late on this path.

Transport test (maintainer's note)
- export_previous_reaches_a_socket_client_when_the_folder_check_ends (apps/lightcraft/src/control_server.rs:537) uses the real serve() on a loopback TCP socket and the app's own drain_control through Headless::step, with headless_host false so the check runs on a worker. It goes through the desktop transport that mcp --connect wraps.
- Probe, run: I replaced the reply send in the done closure (run.rs:2650) with a drop. Test 1 then fails with {"error":"the app dropped the request","ok":false}. So it fails when the reply is lost. Restored afterwards.
- Waits: test 1 polls with a 30 s cap (normal run about 1 s). Test 2 uses a 300 ms reply limit. Runs: 5 plain runs, 30 runs of test 2 and 8 of both under 6 competing CPU-bound processes on 4 cores: all passed. Under extreme starvation (12 spinners at normal priority, tests at nice 19) test 1 hit its 30 s cap in 5 of 10 runs, which is not a realistic CI load.

Findings
None.

Nits
1. control_server.rs:567-596, test 2 needs the test thread to call req.take() within 300 ms of serve() sending the request (control_server.rs:578), or the server abandons it and assert!(req.take()) fails. That is a timing dependency (AGENTS.md rule 28). It never failed in my contention runs. A limit of a few seconds, or testing the taken-then-timeout case on await_reply directly, removes it.
2. control_server.rs:592-596, the "never taken before the limit" part repeats a_request_to_an_app_drawing_no_frames_is_given_up_with_a_reason (control_server.rs:423) and isn't tied to this command (rule 27).
3. control_server.rs:479, SocketClient gives serve() a fresh egui::Context::default(), not the Headless window's context, so the server's frame counter never moves. Test 1 passes because the first step takes the request well inside 5 s; if a slow first frame took longer, the server would answer the hidden-window error instead. Passing the Headless context would mirror the desktop more closely.
4. Headless::control_sender (crates/ui-egui/src/headless.rs:426) is public API used only by a test in another crate; acceptable, as Headless is already a test/automation host.

Reply lines in the author's report
- "Both fail without the fix": by reading true (without the list entry reply_later is None, test 1 gets {background: true} at once and test 2 fails at Outcome::Later); not rerun by me. The "reply lost" case I did run (above).
- "only docs/whats-new.md conflicted": the merge commit b5fc73f1f has a combined diff only in docs/whats-new.md, both entries kept.
- Corrected PR body: accurate against the code.

Hygiene
No CRLF, no scratch files, no other vendors' product names in the diff or commit messages, English only. Only files the issue needs are changed.

Out-of-scope follow-ups
- Socket-level tests for the other deferred commands (Undo/Redo of Move to Trash, DNG redo, Find Similar, sync) do not exist; SocketClient could be reused (apps/lightcraft/src/control_server.rs tests on main have none).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean (checks the lightcraft-ui-egui lib as a dependency).
- RUST_TEST_THREADS=2 lightcraft bin tests, filter control_server: 16 passed; filter export_previous: 2 passed (repeated, see above).
- Reply-lost probe: test 1 fails as expected.
Not run: lightcraft-ui-egui lib tests (including the PR's headless test export_previous_answers_a_control_caller_when_the_folder_check_ends), clippy --all-targets of lightcraft-ui-egui, the wasm check (shared code changed only in desktop-only paths and a test accessor), the revert-the-list run, cargo xtask ci, macOS and Windows.

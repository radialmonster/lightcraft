# Report 7001-d1 (pull request #7001, fix/issue-5729)

Branch claude/7001-d1. Base (PR head) fd659d458823efe1dde44e5191580cfd3367da76. Main merged: 03aa29a7b89ab009828c6075d562c05d5c4b9a1c.
Commits on top of the PR head:
- b5fc73f1f Merge upstream main into fix/issue-5729 (its own merge commit)
- 5ef1f541e Export with Previous: test its deferred answer through the desktop control socket
Head: 5ef1f541e8269c98aef3189c85efe201cee749bd

## Merge
One conflicted file: docs/whats-new.md. Both sides added an entry at the top of "Unreleased"; both are kept, this PR's entry first. Everything else merged on its own, including crates/ui-egui/src/control.rs, menus/run.rs, tasks.rs and docs/control-protocol.md. After the merge I checked that `reply_later` still has only the takers it had before (Redo of Convert to DNG, Undo/Redo of Move to Trash in app.rs, and Export with Previous in run.rs), so main added no command that could take this reply by mistake.

## The note (PRRT_kwDOU1ac_M7JQZFy)
The maintainer asked for a test through the desktop transport: does the deferred reply reach the caller, and what does a timeout give?

Before this, nothing tested a deferred (`Outcome::Later`) reply through the socket server in apps/lightcraft/src/control_server.rs. That covers this command, Undo/Redo, the DNG redo, Find Similar, the missing-file sweep and sync. The existing tests either call `control::handle` directly or check `await_reply` with a hand-fed channel. So I added the smallest version: two tests in control_server.rs that use the real `serve` on a real loopback TCP socket. `lightcraft-cli mcp --connect` wraps this same server.

1. export_previous_reaches_a_socket_client_when_the_folder_check_ends: a desktop-mode app (`headless_host = false`, so the folder is checked on a worker thread) runs inside a Headless window. Its frames take the request through the real `drain_control`. The client gets exactly one line under its own id: ok, with `files` naming the one PNG written in the saved folder. By then no task is still running, so the answer came after the check and the export, not before them.
2. export_previous_past_the_reply_limit_answers_timeout: here the reply limit is 300 ms. The request is taken, and no frame applies the finished check before the limit. The client gets `{"id":1,"ok":false,"error":"timeout"}`. Once the check is applied, the export still writes its file, as docs/control-protocol.md says. The late answer reaches nobody, and the next request on the same connection gets its own answer (id 2). A request that is not taken before the limit is also answered `timeout`, and the app then skips it (`take()` is false), so nothing is exported for it.

Supporting changes, both kept small: `serve` now takes the reply limit as a parameter (production still passes REPLY_TIMEOUT, 60 s), and `Headless::control_sender()` returns the app's own control channel so a transport can queue requests on it.

## Root cause
The test found no lost or late reply, so I changed no product code. Evidence for each step of the path:
- control.rs (`later` list): for app.exportPrevious, the request's sender is stored in `reply_later`.
- menus/run.rs `export_previous`: the sender is taken just before `tasks::spawn`. Every return before that point leaves it in place, and `execute` then answers with `wrap(r)`, exactly once.
- tasks.rs `start`: when the worker finishes it calls `request_repaint_of(ROOT)` on the context `poll` saved. So a window that is drawing applies the result on its next frame, without waiting for input. Test 1 shows the answer arriving through the frame loop.
- control_server.rs `await_reply`: a taken request waits for the whole limit. On a timeout the receiver is dropped, so the task's late `send` fails without effect (test 2).
- Remaining gap, not caused by this PR: a window that draws no frames (a hidden Wayland window) applies the result only when it draws again, at worst after the 60 s limit. Undo/Redo replies already work this way and docs/control-protocol.md describes it.

Neighbours checked: Undo/Redo and the DNG redo share `reply_later` (covered by tests::dng_redo, run below). MCP `--connect` goes through the same socket and waits 90 s (crates/mcp/src/window.rs CALL_TIMEOUT), longer than the server's 60 s, so an MCP caller sees the server's `timeout` answer, not its own. Headless hosts (`lightcraft-cli snapshot`, `mcp` without --connect) check the folder in the same call, so nothing is deferred there (covered by the existing headless tests). The web build has no socket server.

## Tests and checks
- Both new tests fail when `app.exportPrevious` is taken out of the `later` list in control.rs, which reverts the PR's fix. Test 1 gets `{"id":1,"ok":true,"result":{"background":true}}` at once. Test 2 fails at `Outcome::Later`. With the fix both pass.
- Half-right version reasoned about but not run: putting the command on the `later` list without taking the reply in run.rs. In that case `reply_later` is still set when `execute` checks it, so the caller gets `{background: true}` at once, the same failure as above.
- cargo test -p lightcraft --bin lightcraft -- control_server: 16 passed.
- cargo test -p lightcraft-ui-egui --lib -- export_previous headless::tests::export exportPrevious: 13 passed, including the PR's own test. My `control::tests` filter matched no tests.
- cargo test -p lightcraft-ui-egui --lib -- dng_redo trash_undo trash_redo: 2 passed (the dng_redo tests; the trash filters matched none).
- cargo test -p lightcraft-mcp: 115 lib tests and 8 integration tests passed, 1 ignored.
- cargo fmt --all --check: clean.
- cargo xtask layers: OK. cargo xtask parity: OK.
- Clippy -D warnings for lightcraft-mcp: clean. For lightcraft-ui-egui lib tests: the 20 known drop_non_drop errors in test files this PR doesn't touch (icon_button_tests, tests_text_button, date_picker interaction_tests, point_color_controls_tests, history_sdk_action_tests). Clippy -D warnings for lightcraft (--bins --tests, which includes the new tests) and for the lightcraft-ui-egui lib: clean.
- cargo xtask wasm: clean, once the wasm32 target was installed. The first run failed because the target was missing.
- Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, the macOS and Windows builds.

## Thread and review replies
PRRT_kwDOU1ac_M7JQZFy: Merged main (only docs/whats-new.md conflicted). Added two tests on a real loopback socket through the desktop control server, which `mcp --connect` also uses. One checks that the deferred answer reaches the caller under its id after the folder check, with the written file. The other checks that past the reply limit the caller gets `timeout`, the export still runs, the late answer reaches nobody, and a request not taken in time never runs. Both fail without the fix. The PR's CI has not run on this head yet.
REVIEW: The deferred reply and the timeout are now tested through the transport, and they behave as docs/control-protocol.md describes, so no product code changed. Main is merged.

## PR title and body (full, final)
Title: Export with Previous: answer automation once the folder check is done

Body:
Fixes #5729

In the desktop app, Export with Previous to a saved folder first checks that folder on a worker thread. A control or MCP caller used to get `{background: true}` before the check had even run, so it could not tell whether anything was exported, whether the Export dialog opened, or why it failed.

Now the caller is answered when the check is done, with one of:
- what the export gave: `{files}` for a foreground export. For a background export (settings that came from the Export dialog) this is only its acceptance, `{background: true, total}`, plus `queued` when another export runs or waits; follow the files in `ui.inspect` → `export`.
- `{dialog: "export"}` when the folder is gone and the Export dialog opened to choose another;
- the error: the folder is not a folder or can't be read, the folder is gone while another dialog is open, the export settings or library changed during the check, or what the export itself refuses. The window shows the same toast as before.

Cases that don't wait for a worker answer at once, as before: no photo to export, a "same as original" destination, a headless host. A check that runs past the 60 s reply limit is answered `timeout`, and the export may still run afterwards. A second request while the check runs is refused.

Tests:
- headless: foreground success, settings changed during the check, a saved path that is a file, and a missing folder.
- desktop control socket (the transport `mcp --connect` uses): the deferred answer reaches the client under its own id after the check, with the written file. Past the reply limit the client gets `timeout`, the export still runs, its late answer reaches nobody, and a request not taken in time is never run.

docs/control-protocol.md and What's New describe the answer.

## Follow-ups
- No socket-level test covers the other deferred commands (Undo/Redo of Move to Trash, the DNG redo, Find Similar, the missing-file sweep, sync). `SocketClient` in apps/lightcraft/src/control_server.rs tests can now be reused for them.
- The clippy drop_non_drop errors in ui-egui test files are on main and should be fixed there.

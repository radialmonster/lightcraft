# Review of claude/6988-d1 last commit 5420a788b2a6 (PR #6988), against its parent 3b225e90f1ac

Verdict: CLEAN

The main finding is settled at its root. The flatpak-spawn child is no longer dropped. Each host start is kept in
Found.started (apps/lightcraft/src/editors.rs:43-75). Its exit status, which is the host program's own status, is read
by watch_starts on a tasks::spawn worker (editors.rs:115-148, crates/ui-egui/src/menus/files.rs:349, 449). The UI
never waits on it, the editor is never killed, and there is no --watch-bus, so the editor's life is not tied to
LightCraft's.

Questions from the brief:
- An editor that hands the file to its running instance and exits within the 2 s with status 0 counts as opened
  (editors.rs:123-127). With a non-zero status it is reported as not started, even though the file may have reached the
  running window. That is a judgement call, and the author's report names it as a follow-up. Not a finding.
- A waiting control or MCP caller gets exactly one reply in every path I traced:
  - Watch started: the request is answered by the task's done closure, and the dispatcher returns Outcome::Later
    (control.rs:595-603).
  - The task fails to start: the reply is put back and answered at once (files.rs:355-359, 463-470).
  - Native start, or no watch needed: reply_later is never taken and is answered at control.rs:601-604.
  - The window closes, or the worker dies: the dropped sender gives "the app dropped the request"
    (apps/lightcraft/src/control_server.rs:159).
  - A second Edit In during a watch: it has its own task and its own sender. Nothing is shared.
  - The task has no activity row, so it can't be cancelled.
  - The MCP read timeout is 90 s (crates/mcp/src/backend.rs:87), well over the 2 s watch.
- Result shape: only the window's own call gains `pending: true`. A control caller gets the same object as before:
  Edit In keeps `failed` as a string or null, and Open Original keeps opened/skipped/app/failed. `failed` can now be
  set while some files stay in `opened`, which the docs describe (docs/control-protocol.md:56-60).
- Native starts: open_in and open_all_in are unchanged. start_on_host returns false for non-host launchers. refuses and
  confirm return None for them. The new reply_later for the three ids is never taken on that path.

Each reply line and the corrected PR text checks out against the code: the four thread replies, the REVIEW line,
What's New, control-protocol.md, and the OnHost comment. Both manifests are corrected.

Findings: none.

Nits (none blocks):
1. editors.rs:135: a try_wait error drops the Child without reaping it. Also, a failed tasks::spawn
   (files.rs:355, 463) drops the confirm closure, so its children are never reaped. The result is a zombie
   flatpak-spawn until LightCraft exits; nothing is lost.
2. editors.rs:141: std::thread::spawn panics if no thread can be created. It runs inside the watch worker, so the
   app survives. The window then toasts "Starting the editor failed", and the control caller gets "the app dropped the
   request" although the start worked. Using std::thread::Builder::spawn and ignoring its error avoids this. The same
   pattern is already at editors.rs:527 and 540 on the base.
3. files.rs:349-353: if another library is opened during the 2 s watch, Edit In's finish still toasts "opened for
   editing", and may set toast_once_saved with the earlier library's notSaved text, in the new library. This is
   cosmetic.

Follow-ups, outside this PR's scope:
- The 2 s window (editors.rs:113): an editor that exits non-zero after handing the file to its open window would be
  reported as not started. Watch for reports.

Checks run: read the whole diff, every reply path in control.rs, tasks.rs and control_server.rs, and the headless
and web services. cargo fmt --all --check: clean. CRLF and other-vendor names in added lines: none. The commit message
matches the diff.
Checks not run: no build, no tests, no clippy, no wasm check. I did not re-run the "fails without the fix" claims,
because reading left no doubt that needed a build. No real Flatpak was tested.

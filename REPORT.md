# Review: claude/5729-fix (2a686cc58) and claude/6269-fix (0d0ba3dd9)

Both branches are one commit on 47d9fef1b (upstream/main is 51 commits ahead; none of them touch
export_previous, the reply_later path or the Local expansion code, so no semantic clash found).

## (a) claude/5729-fix, #5729: verdict CLEAN

What it does: control.rs execute() hands app.exportPrevious the request's reply (reply_later, as for
edit.undo/edit.redo); export_previous (menus/run.rs:2608) takes it before spawning the folder check and the
done closure answers with the export's result, {dialog: "export"} or the error, still toasting errors.

Paths that end without an answer, checked one by one:
- Worker panic (check_export_folder): the done closure, and the Sender in it, is dropped with the worker;
  apps/lightcraft/src/control_server.rs:159 answers "the app dropped the request" at once, and tasks::poll
  toasts "<label> failed". No hang.
- Panic inside the done closure on the UI thread: the Sender drops while unwinding, same answer as above.
- Spawn failure: reply already taken, spawn returns Err via `?`, execute() sees no reply_later and r is Err,
  so it answers the error at once (control.rs:601).
- Cancel: the task is started with Cancel::No; there is nothing to cancel.
- Library change: nothing clears app.tasks on a library switch (grep for running.clear/Tasks::default finds
  none); the done closure compares library_generation and answers the refusal. Tested indirectly through the
  settings-changed case, which takes the same branch.
- Quit: the process ends, the Sender goes with it; the client sees a dropped request or a closed socket.
- 60 s limit: the caller gets "timeout" and a late send is ignored (`let _ =`); documented in the new row.
- Two callers at once: the second is refused before reply_later is taken (run.rs:2603), and execute() clears
  reply_later after app.run, so the first caller's Sender is untouched and a stale Sender never leaks into a
  later undo/redo. A person's Cmd+E during a caller's check is refused the same way. No other code path takes
  reply_later from inside a task's done closure (only app.rs:708/734 for undo/redo, which run inside execute).
- Paths that never take the reply (headless host, no saved folder, wasm, no selection, already checking)
  are answered at once as before; the headless host stays synchronous.
- Reply shape: success()/failure() are what wrap() uses, so a late answer looks like an immediate one.

Test: export_previous_answers_a_control_caller_when_the_folder_check_ends passes; with control.rs and
menus/run.rs reverted to main it fails at headless/tests.rs:2401 (the Outcome::Later assertion). Uses a
tempdir and its own app, no globals: safe at RUST_TEST_THREADS=2.

Nits:
1. docs/control-protocol.md:146 mentions the 60 s limit only for the check. When the previous settings were a
   foreground export (set by an app.export without background), the export after the check also runs before
   the answer, so a large batch can be answered "timeout" although it finishes. One clause in the row.
2. run.rs:2653: a gone folder answers ok:true {dialog: "export"} while the window toasts it as an error and
   nothing is exported. Same as the headless host on main and documented, but a caller testing only `ok`
   reads it as success (AGENTS.md rule 15). Not introduced here.
3. The late errors are the translated window text (run.rs:2617 via tr), so a caller in a non-English UI gets
   non-English errors. Precedent exists on main ("already being checked" is translated too).

## (b) claude/6269-fix, #6269: verdict CLEAN

What it does: flatten() records the origin of an expansion whose admission is refused, and the origin row
(visited after its subtree) adds its path to LocalListings.capped (local.rs:630); publish() toasts once per
newly capped expansion and ui.inspect localExpansion.capped lists them; docs/library-shortcuts.md says so.

Checked: refusals are recorded only where the row would really have opened (LocalAbove::allowed calls admit
only then); the listing cache returns the stale value while it refreshes, so the capped set does not flap and
the toast does not repeat every 2 s; measuring passes do not publish; set_branch_open resets the published
state to pending, and the dedup set (Self::id().with("capped")) clears when the branch is collapsed, so a
re-expansion that hits the cap again is told again; collapsed Local section keeps the last state, as errors do.
Cost: one HashSet lookup per row, an insert only on refusal.

Test: the extended recursive_expand_does_not_revoke_opened_siblings_when_listings_complete passes. Reverted
the recording line: fails at local.rs:1928 ("the expansion that ran out of its folder budget is reported").
Disabled only the new toast: fails at local.rs:1929. So both halves are guarded.

Nits:
1. The command reply (panels/left.rs:530) is still a plain success with descendantLimit; the caller learns of
   the cap only by polling ui.inspect localExpansion (pending false, then capped). That is inherent to the
   acknowledge-then-load design and documented, but it is the weaker half of "tell the caller".
2. local.rs:991 uses tr(...).replace("{count}", ..) where the crate's norm is tr_format! (about 410 uses vs 5).
3. capped is keyed by path, not (place, path): the same folder shown in two places (Pictures alone and inside
   Home) is listed once. Harmless for the toast, slightly lossy for ui.inspect.
4. Hygiene: the commit says "Part of #6269" but the draft PR body says "Fixes #6269"; the brief calls this the
   remainder, so pick one (Fixes, if nothing else is left). The PR body says "once for each expansion"; several
   expansions capped in the same frame share one toast.
5. A refused folder that has no subfolders still triggers the message (noted by the author); acceptable.

## Out-of-scope follow-ups
- None new beyond nit (a)2: "Export with Previous to a gone folder answers ok", crates/ui-egui/src/menus/
  run.rs finish_export_previous on main, a caller checking `ok` thinks the export ran.

## Checks
Ran (RUST_TEST_THREADS=2):
- cargo fmt -p lightcraft-ui-egui --check on both branches: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings on both: only the 20 known drop_non_drop errors
  in test files; with -A clippy::drop_non_drop both are clean.
- 5729: cargo test -p lightcraft-ui-egui --lib export_previous (3 passed) and "export dng_redo control:: trash"
  (170 passed, 1 ignored); new test reverted-run fails as above.
- 6269: cargo test -p lightcraft-ui-egui --lib panels::left (49 passed); two reverted runs fail as above.
- Hygiene: no CRLF, no scratch files, no other vendors' names in added lines, no unrelated changes.
- cargo xtask wasm on both branches: passes; its warnings are the same pre-existing ones (local.rs ReadUnavailable,
  tasks.rs:61, detail.rs, engine), none in changed lines.
Not run: full ui-egui suite (OOM here), cargo xtask ci, other crates' tests (none changed), a live app with
the control server or a screenshot of the new toast, search of open upstream PRs (GitHub access here is
scoped to the fork).

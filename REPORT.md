# 7029-w5 report

Branch claude/7029-w5, head b573fe2a315bb01586e289a3df6ac08b41154763, base 70b7675180a95b4d700394a407e3f507a860c553 (PR head) plus one commit. No merge of main.

## Confirmed first
New test a_pending_ai_mask_paste_is_journaled_when_it_commits_and_never_when_cancelled failed on the PR head:
"measured false: journaled before it wrote" (left 1, right 0). The finding holds.

## Root cause
Symptom: a paste whose AI masks are computed in the background is in journal.list when it only answered pending; a
cancel during segmentation leaves it there, and an edit that commits meanwhile is listed after it.
Why: Session::run_command (crates/engine/src/lib.rs, the record_call at depth 0) journals every call that returns Ok.
Why Ok: paste_commit (crates/engine/src/segment/paste.rs:127 on the head) queues a Pending and returns
{pending: true} from inside the command, for both Session::execute (develop.paste / pastePrevious) and
Session::execute_call (the app's measuring paste). The write happens later in poll_mask_paste -> Pending::finish,
which knew nothing of the call. So the one decision: the journal entry was tied to the command's return, not to the
write. Other symptoms of the same cause: a pending paste dropped by a library switch, refused at commit (edit, undo,
profile change, open interaction) or whose worker fails was journaled too; and the in-place command journaled its raw
params (selection-dependent) although it wrote later, under another selection. All are fixed by the same change.
Earlier rounds (d3a7a8062) moved the measuring stage's journaling to the write via PasteRun::call; this is the same
pattern one stage further: the write that happens later owns its journal entry.

## What changed
- Pending carries journal: Option<(command, call)>; paste_commit takes it (PasteRun::apply passes PasteRun::call, the
  call naming ids/from, wait: true). poll_mask_paste records it right after finish succeeds; cancel, drop or failure
  records nothing.
- Session.journal_later: set by paste_commit when it leaves a paste pending; run_command (depth 0) takes it and skips
  its own record. Simpler design considered: journal nothing in run_command for pastes and let PasteRun::apply record
  itself; it does not work because execute/execute_call own journaling for every command and nested calls would double.
- Docs: module doc of cmd/paste.rs, docs/background-tasks.md paste row (one sentence added).
- A paste without AI masks, Sync, waiting mode (CLI, MCP, tests) and the web build (no sam) are unchanged: they
  write inside the command, which journals as before.

## Neighbour list
- Session::execute paste commands: changed (pending ones journaled at commit).
- Session::execute_call, ui-egui negative_task.rs finish: changed via the same flag, no UI code change.
- develop.sync: not affected, ai=false, never pending.
- Waiting mode (segmenter.background false: CLI, MCP, control headless): not affected, finish runs in the command.
- drop_stale_pastes / queued cancel / active cancel / worker failure / check_current refusal: covered, never journaled.
- wasm / no-sam build: paste_commit param unused there (let _), clippy no-sam clean. No cfg(windows/macos) users of
  paste_commit or Pending (grep).
- Undo/redo, caches, saved libraries: not affected (journal is in memory only).

## Tests
One test, both forms (command and measuring execute_call path): cancel during segmentation leaves no entry and no
change; an unrelated develop.set committed meanwhile is listed first and the paste names its ids; replaying the
journal slice in a fresh session gives the same settings for target and source. Fails without the fix (above).
Half-right tried: suppress at start but never record at commit -> fails (["develop.set"] vs [..., "develop.paste"]).
The loop over both forms catches a fix that covers only one path.

## Checks
Ran: cargo fmt --check; rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-engine --all-targets
-D warnings with and without --features sam (clean); engine lib tests --features sam filters paste (64), negative
(169), journal (7), RUST_TEST_THREADS=2, all pass; cargo check -p lightcraft-engine --target wasm32 (ok; one
pre-existing unused-import warning in face_download.rs).
Not run: engine lib tests without sam (build timed out), ui-egui tests, desktop app clippy (ui-egui not changed),
cargo xtask ci.

## New issues
None found.

## Reply to thread PRRT_kwDOU1ac_M7J6VHX
Fixed: a paste left pending for its AI masks now carries PasteRun::call and is journaled as it when the masks
commit (poll_mask_paste), never when cancelled, dropped or refused; the command that left it pending no longer
journals it. Test: a_pending_ai_mask_paste_is_journaled_when_it_commits_and_never_when_cancelled (cancel, an edit
committed in between listed first, replay gives the same settings), for both the command and the measuring path.

## PR text that changes
Add: "A paste whose AI masks are computed in the background is journaled, as that call, when those masks commit, not
when the command returns; one cancelled or refused is not journaled."

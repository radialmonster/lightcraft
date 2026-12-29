Reviewed: b573fe2a315bb01586e289a3df6ac08b41154763
Verdict: CLEAN

Review of PR #7029, FINISH NOW scope: the one commit since the d9 review (head 70b767518): b573fe2a3 "AI mask paste:
journal it when its masks commit", which answers thread PRRT_kwDOU1ac_M7J6VHX (an AI-mask paste journaled when it
only answered pending).

Neighbour list (mine, made first): Session::run_command's depth-0 record (engine/src/lib.rs:1553); paste_commit's
background branch (segment/paste.rs:126) and its inline (waiting) branch; poll_mask_paste's finish (segment/paste.rs:593)
and its cancel / worker-failure / refused-finish exits; drop of queued pastes; PasteRun::apply from Session::execute
(develop.paste / pastePrevious via run_here) and from execute_call (ui-egui negative_task.rs:139); develop.sync
(ai=false, never pending); start_waiting's dispatch(journal=false); nested commands (only mask.add from segment.rs:1026
in production, no nested paste); the no-sam / wasm build. Same as the author's list plus start_waiting and nesting.

Findings: none.

Root cause
The paste's journal entry was tied to the command's return, while a background AI-mask paste writes later, in
poll_mask_paste, or never. The commit moves the record to the write: the Pending carries PasteRun::call and records it
only when finish succeeds, and the command that left it pending skips its own record through a flag that run_command
takes at every depth-0 return. I tried other paths: cancel, worker failure, refused finish and library drop never
reach record_call; the measuring path (execute_call) and the plain command both go through the same flag.

Brief's cases
- Two pastes in a row, first pending: each command sets and takes its own flag; each Pending holds its own call and
  records it when it commits, in commit (FIFO) order. Correct.
- Pending paste, then a paste without masks: the flag was taken by the first command's run_command (unconditional
  std::mem::take at depth 0); the second takes copied_ai == 0 and is journaled by its command. Correct.
- A command that errs after setting the flag (submit_next fails at segment/paste.rs:136, or an error/panic later):
  the take at lib.rs:1553 runs whether r is Ok or Err, and the guard turns a panic into Err first, so the flag never
  reaches the next command.

Regression pass (vs d9 head)
- Background AI-mask paste (command or measuring path): journaled at commit as PasteRun::call instead of at return as
  the raw/measuring call; cancelled, refused or failed ones no longer journaled. Intended.
- Inline (waiting) AI-mask paste, paste without masks, sync, no-sam build: unchanged (journal param unused there).
- A background paste whose finish writes 0 photos is still journaled (harmless no-op on replay).

Reply text: true of the code (poll_mask_paste records only on Ok; the command skips via journal_later).

New issues (do not block)
- None new.

Notes
- journal_later is only taken at depth 0: a paste run nested inside another command (none in production today) would
  make the outer command unjournaled while the inner paste journals itself at commit. A debug_assert or taking it per
  depth would make that explicit; not reachable now.
- Test-only PastePlan::of (call: None) sets the flag with no call to record: such a pending paste is never journaled.
  Test-only, harmless.
- A replay of the journaled call (wait: true) in a session with a background segmenter is pending again; it then
  journals itself at commit, so a replayed journal keeps the same order of entries only after the masks commit.
- cmd/paste.rs:10 doc line is longer than its neighbours (fmt does not wrap comments). No CRLF, no scratch files, no
  other vendors' names.

Checks
Ran: cargo fmt --all --check (clean); rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-engine
--features sam --all-targets -- -D warnings (clean); lightcraft-engine lib tests --features sam filters paste and journal
at RUST_TEST_THREADS=2: 70 passed; the new test with lib.rs, segment/paste.rs and cmd/paste.rs reverted to 70b767518:
FAILED "measured false: journaled before it wrote" (left 1, right 0), passes with the change.
Not run: clippy without sam, wasm check, ui-egui tests or clippy (ui-egui not changed), cargo xtask ci.

Reviewed: 81c70b65d3f5016e563c2c7a107cfb55c651dfa2
Verdict: NOT CLEAN

Review of pull request #6933 at claude/6933-d3 (merge base cc863a3bb), whole diff plus the newest two commits (32021f2ac length check before each record, 81c70b65d finish clears a taken marker). Only startup_stages.rs and README.md changed since d2.

Neighbour list (mine, made before reading the author's)
- Writers: create_marker (header in .new, rename), write_marker via reach and via the watchdog's report, finish (empty, remove).
- Who changes the file's length besides "another copy's scan": the writer's own failed write whose cut-back (truncate_to) also fails; a crash that leaves zeros; a scan on a lock-less share (set_len(0), remove); remove failing after emptying; remove succeeding on Unix while the handle stays open.
- After the writer lets the marker go (Ok(None)): finish no longer sees it; the lock is dropped while the process runs, so another copy's scan treats the file as a dead start.
- The residual window: length check and write are two calls.
- Unchanged since d2 (reviewed there): main.rs hooks, render.rs, docking/frame/people, native_menu.
The author's list misses one: the writer's own torn tail left by a failed cut-back, which the new rule reads as "taken" (finding 1).

Findings
1. Low (new in 32021f2ac). apps/lightcraft/src/startup_stages.rs:168 with :173, :157 and :347. The new rule "the file isn't the length this writer left it at, so another copy took it" compares against `end`, but the writer itself can leave the file longer than `end`: when a write fails part way (full disk) and the best-effort cut-back at :173 also fails, the torn tail stays. The doc at :157 still says "the next record writes over" that tail; now the next record instead returns Ok(None), and write_marker (:347) sets the Marker to None: the lock is released while the process is still starting, a wrong warning names "another copy" and a lock-less share, and finish (:385) has nothing to remove. The file (header, records, torn tail) stays unlocked, so a copy launched meanwhile, or the next launch, reports a start that FINISHED as "did not finish: it stopped while ...". That is the diagnostic giving a false crash report, the one thing it must not do.
   Probes (local tests, not pushed), both fail at the head: probe_own_tail_is_not_taken (a RecordFile whose write fails after 5 bytes and whose truncate fails: the next append_record returns None, not a record); probe_finished_start_after_taken_is_not_reported (begin, reach, length grown by 5, reach, finish, take_leftovers -> [Leftover { stage: Settings }] for a finished start).
   Root-cause fix: `end` now carries two meanings, "where the next record goes" and "the length the file should have". Keep them apart: Marker gets the length the writer last left the file at (end after a success; after a failed write, len_now() on that handle, or the cut-back's success), and the taken check compares with that; the next record is then written at `end` over the writer's own tail as documented. Second part, same cause of forgetting: in write_marker's Ok(None) branch stop writing but keep the path, so finish empties and removes it, exactly the author's own reasoning in 81c70b65d ("the name is this start's alone and the start is over") which today only covers a take after the last record. Test: the RecordFile fault above, plus a journal test that a finished start leaves no marker after any take.
2. Low (test proves less than it says). :1156-1167, a_marker_cut_short_from_outside_gets_no_more_records: the "grown from outside" journal (`other`) finishes but its marker stays and is reported (probe 2); the assertion `left.iter().any(|l| l.stage == Ok(Stage::Settings))` is satisfied by either marker, since both last read as Settings, and `markers(&d).is_empty()` is true only because take_leftovers removes the finished start's file as a leftover. Assert the exact leftovers (one, the dead journal's) and that `other` leaves nothing after finish.

Root cause
- Reported fault (d2 review finding 1): on a lock-less share another copy's scan empties a live marker and the writer appends at its old offset, leaving NULs plus a record no launch reads or removes. My own reading before the author's: the writer trusts its remembered offset and never looks at the file. The length check removes that cause for every path that appends (reach, watchdog marks), and finish now clears a take after the last record. I tried the same fault by other orders: emptied then removed (Unix, records go to the unlinked inode, nothing comes back: covered), emptied before the first record (len 0 != header end: taken), emptied during finish (finish empties and removes its own unique name: fine). Those hold.
- But the check is not the whole rule: "any other length means taken" is false for the writer's own tail (finding 1), so the fix moved the fault to a new input instead of stating the cause precisely (the file's length the writer last left, not `end`). And letting the marker go on Ok(None) is the same forgetting the author removed from finish in 81c70b65d, kept in the other branch. NOT CLEAN on that account.
- Residual window (check and write are two calls): judged. It needs a lock-less share, a launch whose set_len(0) lands in the microseconds between len_now and write_all, and its removal failing (on Unix removal of an open file succeeds; Windows opens with share-delete). Since 81c70b65d the writer's own finish removes the file even then, so a stuck file needs this copy to crash afterwards too. Main has no marker at all and d2 had the fault on every record, so it is no worse than main and much better than d2. Named honestly in the author's report; the PR body bullet ("notices before its next record ... writes nothing more to it") states it without the window: a nit, add "in all but a moment between the check and the write".

Regression pass (whole diff vs main; inputs whose result differs)
- startup_stages.rs, README, what's-new: new code, no main behaviour.
- render.rs: forget_all now clears view_drawn (intended: a reset waits for the view again); variant ageing per drawn frame instead of per poll, so a hidden window's ticks no longer drop variants (intended, #260).
- docking.rs, app/frame.rs: only add note_view_drawn calls; people.rs: new read-only holds_back_faces.
- native_menu.rs: update returns MenuFrame instead of bool; quit unchanged for every item; `chosen` set for every resolved item (intended).
- main.rs: journal hooks only.
No unintended difference from main found; the newest commits touch none of these.

Outside reader's pass on the new code: len_now is one metadata call per record (at most ten) on the thread that reaches the stage, acceptable; no success message after partial work; no delayed cleanup on a reused name (unique create_new name); the "another copy took this start's stage marker" warning is false in finding 1's case.

Thread reply check
- PRRT_kwDOU1ac_M7JQY-3 reply: true for kills, a full disk whose cut-back works, and a take by another copy; not when the cut-back fails (finding 1).
- REVIEW reply: "An emptied marker that stays is removed by the next launch (or by this start's end)": the end removes it only if the take came after the last record; otherwise the next launch does. Accurate as worded loosely; fine after the fix above.

Nits
- PR body lock-less bullet omits the residual window (above).
- README hunk is only the line-break nit fix; fine.

Out-of-scope follow-ups (on main, untouched here)
- apps/lightcraft/src/window_gpu.rs:159 WindowGpu::arm rewrites window-init.marker in place; a kill between set_len(0) and the write loses which renderer failed.
- apps/lightcraft/src/gpu_crash.rs:80 record_gpu_lost uses fs::write, same fault.

Checks run
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bins startup at head plus two probe tests: 34 passed (all of the author's), 2 failed (my probes, finding 1).
- cargo fmt -p lightcraft --check at head: clean. cargo clippy -p lightcraft --bins --tests -- -D warnings at head: clean. No CRLF in the diff.
Not run: cargo xtask ci, wasm (no shared crate changed in the newest commits), ui-egui suites, the full lightcraft suite, a real app run, Windows/macOS, a real lock-less share. The author's revert runs were not repeated.

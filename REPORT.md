Reviewed: 58ace1b48f095897e763624186aecb45e74af4a9
Verdict: NOT CLEAN

Review of pull request #6933 at claude/6933-d2 (merge base cc863a3bb), whole diff plus the newest two commits (97d38fca8 append-only marker, 58ace1b48 drop unused field).

Neighbour list (mine, made before reading the author's)
- Writers of the marker: create_marker (header, rename), Journal::reach and Journal::report (watchdog) through write_marker, Journal::finish (empty, remove).
- Readers/clearers: take_leftovers (this launch), remove_stale_new, another copy's scan of a LIVE marker on a file system without locks (it empties and removes a marker that is still being appended to), an earlier build of this PR reading format 2, format 1 markers.
- Faults: kill at any byte, full disk mid-record, partial write followed by a later record, removal that fails after emptying, power loss leaving zeros.
- Size bound and the "not ours" size check, two copies at once, same pid on two computers, Windows lock refusing reads through other handles, rename of an open file.
- Unchanged by the newest commits: main.rs hooks, render.rs view_drawn/frames_drawn, docking/frame/people, native_menu.
The author's list covers all of these except the live marker emptied by another copy on a lock-less share; that one is finding 1.

Findings
1. Low (new in 97d38fca8). apps/lightcraft/src/startup_stages.rs:329 with :150 and :559. On a file system without locks (module doc line 20) another copy's launch reads a live marker, empties it (set_len(0)) and removes it. If the removal fails, or before it happens, the live copy still holds its old `end` and appends its next record at that offset, so the file becomes a run of NUL bytes followed by `stage library 500\n`. If that copy then dies, every later launch skips the file at :559 (it doesn't start with the magic word): the stage is never reported and the file is never removed, and it counts toward the per-launch scan limit forever. Probe (a test added locally, not pushed): Journal::begin, reach(Settings), empty the file from outside, reach(OpeningLibrary), drop the lock, take_leftovers -> bytes "\0 x62 + stage library 500\n", reported [], file still there. Before this commit the writer rewrote the whole marker from offset 0, so this case healed itself. It also contradicts the module doc (:20, "that copy then keeps its stages in the log only"), which no code implements. Root-cause fix: the writer must notice that its marker was taken. Before appending, compare the file's length with `end` (metadata().len() on the held handle); if it is shorter, the marker was cleared by another copy: drop the Marker and log "stages go to the log only", as the doc says. Add a test that empties the marker from outside and checks that no later record is written and nothing is left behind. Not data loss and needs a lock-less share, hence Low, but it is behaviour the newest commit adds.

Nits
- README.md:549-550: a stray line break after "With `--memory`," leaves a short line in the paragraph.
- "each under 40 bytes" (module doc, MAX_MARKER_BYTES comment): a record with a 20-digit time is 43 bytes; the 1 KiB bound still holds (a_marker_stays_small), only the wording is loose.
- A version that cleans to nothing prints " ()" in the message.

Root cause
- Reported fault (thread PRRT_kwDOU1ac_M7JQY-3): a kill or I/O error between emptying the marker and writing the next record left no complete record. My own reading before the author's: write_marker at d6020c7 did set_len(0), rewind, write_all, so the only record was destroyed before its successor existed; and the header was written with the first record, so a kill during the first write left a file the scan treats as foreign.
- The fix removes that cause rather than guarding it: records are appended after the complete ones, the header is written into the `.new` file before the rename, the reader stops at the last newline, and a failed write is cut back. I tried to reach the same fault by other paths: a kill at every byte of a record (covered by the test), a full disk mid-record (covered), a stale watchdog write with an earlier time (refused by the `written` filter), a partial write that is not cut back followed by a shorter record (the junk tail has no newline and is ignored), finish racing a write (both under the marker mutex). All keep the last complete record. The one path that still loses the stage is finding 1, where the file is emptied from outside the writer; that is a new fault of the append design, not the old one.
- Not a symptom fix: no flag, retry or special case was added; the replace-in-place design is gone. The same class on main (window-init.marker, gpu-lost marker) is correctly left as follow-ups: code this PR doesn't touch.

Regression pass (whole diff vs main; inputs whose result differs)
- render.rs: forget_all now clears view_drawn (intended: a reset waits for the view again). evict_variants runs only when a frame has been drawn since the last aging, and variant demand ages by drawn frames instead of polls: on a hidden window's ticks variants are no longer dropped or trimmed (intended, #260); in a window that draws, aging is per drawn frame instead of per poll, so variants asked once per frame survive extra polls (intended). frame_drawn is called from apply_ui_completion (frame.rs:589), the same path main uses for thumbnails, headless included, so aging still happens there.
- docking.rs / app/frame.rs: only add note_view_drawn calls; nothing on main changes result.
- people.rs: new holds_back_faces, read-only.
- native_menu.rs: update returns MenuFrame instead of bool; quit is unchanged for every item; `chosen` is set for every resolved item, runnable or not (intended by the body).
- main.rs: journal hooks only; reviewed in earlier rounds, not changed by the newest commits.
No unintended difference found.

Thread reply check
- PRRT_kwDOU1ac_M7JQY-3 reply is true for kills and a full disk; it does not hold when another copy on a lock-less share empties the live marker (finding 1).
- PR body: "Only ever added to ... whenever the process is killed or the disk fills, the last complete record is in the file" is true; the lock-less bullet ("that copy then keeps its stages in the log only") is not what the code does (finding 1).

Tests
- New tests assert relations (prefix kept, record before the cut read) and use unique temp dirs per tag; no shared ids, no race at RUST_TEST_THREADS=2.
- Half-right check I ran: removing the cut-back in append_record makes a_full_disk_keeps_the_last_whole_record fail (restored after). The author's other revert runs were not repeated.
- Gap: no test empties a live marker from outside (finding 1).

Checks run
- cargo test -p lightcraft --bins startup with RUST_TEST_THREADS=2 at head plus my probe: 31 passed.
- Mutation above: 1 failed as expected.
- cargo fmt -p lightcraft --check: clean. cargo clippy -p lightcraft --bins --tests -- -D warnings: clean.
Not run: cargo xtask ci, wasm (no shared crate changed in the newest commits), ui-egui suites, the full lightcraft suite, a real app run, Windows/macOS, a real lock-less share.

Out-of-scope follow-ups (on main, untouched here; already listed by the author)
- apps/lightcraft/src/window_gpu.rs:159 WindowGpu::arm rewrites window-init.marker in place; a kill between set_len(0) and the write loses which renderer failed.
- apps/lightcraft/src/gpu_crash.rs:80 record_gpu_lost uses fs::write, same fault.

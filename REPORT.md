# PR #6933, round d3

Branch claude/6933-d3. Base 58ace1b48f095897e763624186aecb45e74af4a9 (claude/6933-d2). Head 81c70b65d. No merge of main.
Two commits, not one: I pushed the first as soon as it compiled, then simplified finish in a second; I can't force-push. Squash 32021f2ac and 81c70b65d (and the d2 pair) when this is taken.

## Root cause
- Symptom (review of d2, finding 1): on a file system without locks, another copy's launch reads a live marker, empties it, and fails to (or has not yet) removed it. The live copy appends its next record at its remembered `end`, so the file becomes NUL bytes plus `stage library 500\n`. If that copy then dies, every launch skips the file as foreign (it doesn't start with the magic word): never reported, never removed, counted against the scan limit forever.
- Why 1: `Journal::write_marker` called `append_record(&mut m.file, m.end, ..)` (startup_stages.rs:329 at 58ace1b), which seeks to `end` and writes, whatever the file now holds.
- Why 2: `end` is the writer's memory of the file. It is right only while nobody else changes the file. With locks, nobody can; without them, `take_leftovers` (:559) may `set_len(0)` and remove it. The writer never compares its memory with the file.
- Why 3 (where it leaves this code): the d2 design made the writer the only one who adds to a marker, so "the file is longer or shorter than `end`" can only mean another process changed it. That single fact was never used. The module doc already promised "that copy then keeps its stages in the log only", but no code implemented it.
- Other symptoms of the same cause: the watchdog's records at 10/30/120 s (same path, `report` -> `write_marker`) write into the taken file the same way; a marker cut short or grown from outside gets records after junk. All three go through `append_record`, so the one check covers them. Reproduced by the reviewer's probe, now the test a_marker_emptied_from_outside_gets_no_more_records.
- Earlier rounds: c2, d1 and d2 each changed how the marker is written (bytes reading, later-time rewrites, append log). d2 removed the in-place rewrite; this finding is the one gap of the append design: the writer trusting its own offset. The fix gives the rule one place: `append_record` writes only if the file's length is `end`; otherwise it writes nothing and returns `None`, and `write_marker` drops the Marker (handle and lock), so no later record, watchdog report or finish can write to it. No flag or retry was added.
- Emptied but not removed: nothing writes to it again, so it stays an empty file. The next launch's scan treats an empty marker as "finished" and removes it unreported. If this copy finishes before its next record, `finish` empties and removes it itself.
- finish: I checked it as asked. It does not need the check: the name is this start's alone (pid + random, create_new), the start is over, and empty-then-remove is exactly what another copy should read. Skipping finish on a taken marker (my first commit) only left an emptied file behind for the next scan, so the second commit removed that branch.
- Residual window, not removed: the length check and the write are two calls. If another copy empties the file in between (microseconds) and its removal also fails, the old fault can still happen. Removing it would need a lock, which this file system doesn't have, or a re-read of the header after every write; I judged that not worth it for a Low case that needs a lock-less share, a concurrent launch in that window and a failed removal.

## Neighbour list
- append_record: changed (length check, returns Option).
- write_marker, used by reach and by report (watchdog): changed (lets the Marker go on None).
- finish: not affected, because emptying and removing a file with this start's unique name after the start is over is right whether or not it was taken (test covers taken then finish).
- take_leftovers: not affected; its empty-then-remove is what the writer now detects. Its reading of empty, foreign and torn files is unchanged.
- create_marker: not affected; the header goes into the `.new` file before it has a name another copy scans.
- RecordFile for File and the FullDisk test file: changed (len_now).
- window-init.marker (window_gpu.rs:159), gpu_crash.rs:80: on main, not in this PR; unchanged follow-ups.
- CLI, MCP, control channel, web, undo, sync, presets: not affected; the journal exists only in the desktop binary.

## Nits
- README: the stray line break after "With `--memory`," is gone.
- "each under 40 bytes" -> "under 50 bytes" (a 20-digit time makes 43); a_marker_stays_small still bounds it.
- A version with nothing printable is now no version: the message has no " ()". Test in markers_read_leniently.

## Tests (apps/lightcraft startup_stages)
- New a_marker_emptied_from_outside_gets_no_more_records (the reviewer's probe): after emptying, reach and the watchdog write nothing, the marker is let go, stages go on; the next scan reports nothing and removes the file; taken then finish leaves nothing.
- New a_marker_cut_short_from_outside_gets_no_more_records: cut mid-record, no record after the cut, the last whole record still reads and is removed; a marker grown from outside is taken too.
- New a_marker_removed_from_outside_leaves_nothing (Unix): emptied-then-removed is taken; removed without emptying, records go to the unlinked file, nothing comes back on disk, finish is fine.
- New an_ordinary_start_keeps_its_marker_to_the_end: all seven stages and three marks are written exactly, and finish removes the marker.
- Revert and half-right runs (each restored):
  - No length check (the d2 behaviour): 3 tests fail.
  - Check only "shorter than end": 1 fails (grown case).
  - Taken detected but the Marker kept: 3 fail.
  - Blank version not filtered: 1 fails (markers_read_leniently).

## Checks
- Run, RUST_TEST_THREADS=2: cargo test -p lightcraft --bins startup: 34 passed. cargo fmt -p lightcraft --check: clean. cargo clippy -p lightcraft --bins --tests -- -D warnings: clean.
- Not run: wasm (desktop binary only, no shared crate changed), cargo xtask ci, full lightcraft and ui-egui suites, a real app run, a real lock-less share, Windows and macOS (the removed-file test is Unix only; Windows refuses to remove an open file).

## Thread replies
PRRT_kwDOU1ac_M7JQY-3: Unchanged since the last reply (records are appended, the last complete line is read). This round also covers a marker another copy empties on a share without locks: the writer checks the file's length before each record and stops writing to a marker that was taken, so no unreadable file is left.
REVIEW: The writer now checks, before every record, that the file is still the length it left it at; if not, another copy took the marker and this start keeps its stages in the log only, as the docs say. An emptied marker that stays is removed by the next launch (or by this start's end), and the three nits are fixed.

## PR body (full)
Startup stages: the log says how far a start got

Part of #260.

When LightCraft closes or stops responding while it is still starting, nothing says how far it got. Now each start logs the stages it reaches: reading the settings, starting the window's renderer, opening the library, setting up the window, the first frame, waiting to draw the photo view, and restoring the last view. Each stage is also added as one line to a small marker in `startup/` in the settings folder until startup has finished.

The next launch reports a start that never finished, for example: "startup: an earlier start of LightCraft (0.24.0) did not finish: it stopped while opening the library, last recorded 12.3 s after it was launched", and removes its marker. A start still going after 10, 30 and 120 s of running time logs its stage and records it again with the time. So a start that hangs and is then ended shows roughly how long it ran, not only when the stage began. Time when the process was paused or the computer slept is not counted.

Finished means the photo view has been drawn with part of it on screen and its own pictures are in. Pressing a key or button, typing or scrolling also counts; on macOS, choosing a menu bar item by click or shortcut counts too. The pointer only moving does not. A renderer that starts over (a new screen profile or another library) waits for the view to be drawn again. The People view counts as drawn only once its unnamed faces have their first order. A quit, a closed window or a relaunch during startup ends it without a report.

The marker:
- One per process, under an OS lock while that copy runs. A locked marker is a start in flight and is left alone. A crash or kill releases the lock.
- Created under a `.new` name, with its header, locked, and only then renamed, so another copy's scan never sees it unlocked or without a header. The random part of the name keeps two computers that share a settings folder apart.
- Only ever added to: each record is a line after the complete ones, so whenever the process is killed or the disk fills, the last complete record is in the file. The next launch reads the last line that ends. A marker holds at most ten records, under 1 KiB.
- Holds the version, process id, stages and times; never a path or a library name.
- Only files with the journal's own names and contents are read or removed. Anything else in the folder stays.
- On file systems without locks, a running copy's marker can't be told from a dead one's. Another copy's launch may report, empty and remove it. The running copy notices before its next record (the file is no longer the length it left it at), writes nothing more to it and keeps its stages in the log only. An emptied marker that could not be removed is removed by the next launch without a report.

With `--memory`, `LIGHTCRAFT_NO_PREFS` or a settings folder that can't be written, the stages go to the log only. The watchdog only writes to the log and never stops anything.

Tests cover a start that died, two copies at once, the same process id on two computers, files that aren't the journal's, a hung start's time, torn and empty last records, a full disk, a marker emptied, cut short or removed by another copy, the watchdog's marks, and when startup counts as finished (view, input, renderer reset, People view).

## Follow-ups
- window_gpu.rs:159 WindowGpu::arm rewrites window-init.marker in place (set_len(0), then write); a kill between them loses which renderer failed. On main.
- gpu_crash.rs:80 record_gpu_lost uses fs::write, same fault. On main.
- Squash the commits on this branch.

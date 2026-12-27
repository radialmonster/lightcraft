# PR #6933, round d2 (maintainer round 12-27)

Branch claude/6933-d2. Base d6020c74d7770e277a5e4503884cc99e5f06379f (the PR head). Head 58ace1b48f095897e763624186aecb45e74af4a9. Main is not merged. There are two commits: the fix, then a one-line follow-up that removes a field clippy found unused. Squash them when this is taken; I can't force-push.

## Root cause
- Symptom (thread PRRT_kwDOU1ac_M7JQY-3): a kill or an I/O error between emptying the marker and writing the next record leaves an empty or partial marker. The next launch then removes it without a report.
- Why 1: `Journal::write_marker` (startup_stages.rs:259 at d6020c7) ran `set_len(0)`, `rewind`, then `write_all` for every record. At some moments the file held no complete record.
- Why 2: the marker was one record that was replaced in place. "Complete record" and "whole file" were the same thing, so any write had to destroy the old record before the new one existed.
- Why 3: the file is created empty (`create_marker`) and only the first stage writes the header. So a start killed during its first write left a `.marker` whose bytes don't start with the magic word. `take_leftovers` treats such a file as someone else's, and it stays forever.
- Other effects of the same cause: a full disk mid-write loses the stage the same way. A watchdog rewrite at 10/30/120 s (added in d1) opens the same window three more times, during the very hang the marker is meant to describe. The window lasted longer here than in other code because the marker is written while the start is slow.
- Earlier rounds: c2 and d1 also changed how the marker is read and written (read as bytes; rewrite with a later time). Each patched one path on top of the replace-in-place design. This round removes that design, so no extra check or retry is needed.

## What changed
- The format is now an append-only log, `lightcraft-startup 2`. The header (magic, version, pid) is written into the `.new` file before it is renamed, so every `.marker` starts with its header. A failure to write it means no marker at all, never a torn one.
- Each record is one line, `stage <key> <ms>\n`, written after the complete records (`append_record`). Bytes before it are never written over. On a write error the partial line is cut back to the last complete record, best effort.
- `Leftover::parse` takes bytes, reads only up to the last `\n`, and keeps the last stage line with a non-empty key. A torn last line, a zero-filled tail, an empty line, or a stage line with no stage are all ignored.
- Size is bounded. Stages only move forward (7) and the watchdog has 3 marks, so a marker holds at most 10 records. Each record is under 40 bytes, and the version is cut to 40 characters. `append_record` refuses to go past MAX_MARKER_BYTES (1024), so a marker never grows into "not ours".
- Start-up cost: one write of about 50 bytes at creation. Each record is now one seek and one write, where it used to be set_len, rewind and write. There is no sync, as before.
- Platforms: only create_new, write, seek and set_len on the handle that holds the lock, which work the same on Windows, macOS and Linux. Nothing is renamed over a locked file.
- Older versions: released LightCraft never reads `startup/`. Format 1 markers, written only by earlier builds of this PR, still read: `after_ms` applies to the stage line before it. An earlier build of this PR reading a format 2 marker sees a magic line that isn't its own. Its bytes still start with the magic word, so it removes the marker without a report. It never crashes and never touches other files.
- The `version` field on Journal is gone, because the header carries the version. The module doc and README say records are only ever added.

## Neighbour list
- `Journal::finish`: empties the marker, then removes it on purpose. Not affected: the start is over, and an empty marker means finished.
- `take_leftovers`: empties the marker before removing it after reading. Not affected (a deliberate clear). Changed: it passes bytes to the parser, and keeps its whole-file UTF-8 and size checks.
- `create_marker`: changed to write the header before the rename.
- `report` (watchdog) and `reach`: both write through `write_marker`. Covered.
- `window-init.marker` (window_gpu.rs:159, `arm`): has the same in-place rewrite (set_len(0), then write). It is on main and not part of this PR, so it is listed as a follow-up.
- GPU lost marker (gpu_crash.rs:80, `record_gpu_lost`): on main, not in this PR's diff; `fs::write` empties and rewrites it. Follow-up.
- Not affected: CLI, MCP, control channel and web. The journal exists only in the desktop app binary. Undo, sync and presets don't touch it.

## Tests (apps/lightcraft, startup_stages)
- New `a_torn_last_record_reads_as_the_one_before`. It cuts the next record at every byte, then tries zero-filled, empty-line, `stage \n` and `stage\n` tails; each still reads the record before it with its time. Through `take_leftovers`, a marker with a torn record is reported, and one whose first record is torn is cleared with no report.
- New `records_are_added_never_written_over`. The header is present before the first stage. Each reach and each watchdog report leaves every earlier byte as it was.
- New `a_full_disk_keeps_the_last_whole_record`. A fault-injecting file runs out of space mid-record. The bytes return to the last complete record, which is what the next launch reads, and once there is room the next record goes after it.
- New `a_marker_stays_small`: the worst case (all stages, three marks, maximum times, a 200-character version) stays under the limit.
- Updated `markers_read_leniently`: format 1, an unknown newer format and stage, byte input.
- Revert and half-right runs (each restored afterwards):
  - Old in-place writer: fails full_disk, hung_start, start_that_died and records_are_added.
  - Reader that keeps the torn last line: fails torn_last_record.
  - No cut-back after a failed write: fails full_disk.
  - Header written with the first record instead of before the rename: fails hung_start, start_that_died and records_are_added.
  - A stage line with an empty key not skipped: fails torn_last_record.

## Checks
- Run, with RUST_TEST_THREADS=2: `cargo test -p lightcraft --bins startup` passes (30 tests, the startup_end tests included). `cargo fmt -p lightcraft --check` is clean. `cargo clippy -p lightcraft --bins --tests -- -D warnings` is clean.
- Not run: wasm (desktop binary only, no shared crate changed), `cargo xtask ci`, the full lightcraft or ui-egui suites, a real app run, a real kill, a real full disk (simulated in a test), and Windows or macOS (the calls used are cross-platform std).

## Thread replies
PRRT_kwDOU1ac_M7JQY-3: The marker is now an append-only log. The header is written before the file gets its name, each record is one line added after the complete ones, and the reader takes the last line that ends, so a kill or full disk at any byte still reports the earlier stage. Tests cut a record at every byte, try zero-filled and empty tails, and simulate a full disk.
REVIEW: The note's cause was that the single record was replaced in place. That design is gone rather than guarded. A start killed during its very first write also no longer leaves an unreadable file that every launch would skip as someone else's.

## PR body (full, final state)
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
- On file systems without locks, a running copy's marker can't be told from a dead one's. Another copy's launch may report and remove it; that copy then keeps its stages in the log only.

With `--memory`, `LIGHTCRAFT_NO_PREFS` or a settings folder that can't be written, the stages go to the log only. The watchdog only writes to the log and never stops anything.

Tests cover a start that died, two copies at once, the same process id on two computers, files that aren't the journal's, a hung start's time, torn and empty last records, a full disk, the watchdog's marks, and when startup counts as finished (view, input, renderer reset, People view).

## Follow-ups
- window_gpu.rs:159 `WindowGpu::arm` rewrites `window-init.marker` in place (set_len(0), then write and sync). A kill or driver crash between the two leaves it empty, so the next start doesn't know which renderer failed and doesn't fall back. This is the same class of fault, but on main and outside this PR.
- gpu_crash.rs:80 `record_gpu_lost` writes its marker with `fs::write`, which empties the file before writing. A kill between the two leaves an empty marker and the reason is lost. Same class, on main.
- The two commits on claude/6933-d2 should be squashed into one.

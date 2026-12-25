# Report: #260 startup stages (Part of #260)

Branch: claude/260-startup-stages
Head: 00f64338dec2fca49afdedf18407201396c38b76
Base: 376b661762951def5a56f2d4f2ea14822c83e4d0 (upstream/main, "Merge pull request #6800")

## Recheck
Not done on main: nothing in apps/lightcraft records stages after the window renderer is up. window-init.marker
(window_gpu.rs) is emptied when the renderer is up; nightly_session.rs is Nightly-only and covers the whole session.
Open PR #3117 (compute device time limit) changes crates/gpu and one comment in gpu_crash.rs; this branch touches
neither, so they don't overlap textually. They also fit in behaviour: #3117 creates compute devices off the UI
thread, so a stuck compute device can't block a startup stage, and its gpu-init.marker stays separate. The watchdog
here only logs; it never times anything out.

## Root cause
A start that dies or hangs after the window renderer is up (opening the library, first frame, restoring the view)
left no record of how far it got: stages were not logged, and no marker outlived the process.

## What changed
- New apps/lightcraft/src/startup_stages.rs (std + log only, no GUI types):
  - Journal: logs each stage ("startup: opening the library (N ms after launch)") and writes it to
    <settings>/startup/<pid>.marker. Each copy holds an OS lock on its own marker while it runs. Stages only move
    forward. The marker holds a format line, version, pid, stage key and ms since launch. It never holds a path or a
    library name. No fsync on stage writes: the page cache outlives a crashed process.
  - At launch, every marker no live copy holds is logged as "an earlier start ... did not finish: it stopped while
    <stage>, N s after it was launched" and removed. A locked marker is another copy's start in flight and stays.
    The scan is capped at 16 markers, reads at most 1 KiB each and parses leniently, so a stage it doesn't know
    (from a newer version) is named, not dropped. Markers are emptied through the locked handle before they are
    removed, so a racing copy never reports a finished start.
  - Watchdog thread: wakes every second and logs "still <stage> after N s; a slow disk or network library can take
    this long" at 10, 30 and 120 s of running time, then exits. It also exits as soon as startup finishes. A gap over
    3 s between ticks counts as paused (sleep, a debugger), not running.
- main.rs: the journal starts after the log file is attached. Its folder is skipped for --memory and
  LIGHTCRAFT_NO_PREFS, as the window marker's is. Stages are recorded at settings, window renderer, before and after
  open_session, and before the first frame; the first drawn frame starts "restoring the last view". Startup ends when
  no non-prefetch render is in flight or on the first press. It also ends on on_exit (a quit during startup) and
  right after run_native returns, covering an error box, a renderer relaunch, a GPU-loss restart or a closed window.
  LightCraft reports all of those itself.
- README Logs paragraph and a What's New entry. The user docs under docs/user are left alone because they describe
  the released version.

Why not extend an existing marker: a leftover window-init.marker makes the next start demote that renderer. Putting
later stages in it would blame the renderer for a library that hung. The Nightly session record is Nightly-only and
covers the whole run, not startup.

Edge cases: a second copy at once gets its own marker, and the first's locked one isn't reported. A read-only,
missing or blocked settings folder logs one warning and keeps stages in the log only. A sleeping or debugger-paused
process isn't counted as slow. A slow network library only gets info lines and is never stopped. On a file system
without locks, a live copy's marker can't be told from a dead one; that is logged and the marker is read as a
leftover. Cost on a normal start: one short-lived thread, one read_dir of an empty folder, about 6 small unsynced
writes and one delete, plus one uncontended mutex check per frame until startup finishes. There is no GUI-less build
of the desktop app; the module itself uses no GUI types.

## Tests
9 unit tests in startup_stages::tests. They use an injected clock and no sleeps, and each test has its own temp
folder:
- a_start_that_died_is_reported_with_its_stage_once
- another_copys_start_in_flight_is_not_a_failure
- a_quit_during_startup_leaves_nothing_and_ends_the_stages
- stages_only_move_forward
- no_writable_folder_still_records_stages
- the_marker_holds_no_path
- markers_read_leniently
- the_watchdog_counts_running_time_and_reports_each_mark_once
- the_slow_start_line_names_the_stage

All of them fail without the change, because the module doesn't exist there. Mutation check: dropping the
lock-in-flight skip fails another_copys_start_in_flight_is_not_a_failure. Dropping the pause handling fails
the_watchdog_counts_running_time_and_reports_each_mark_once.

## Checks
These ran and passed:
- cargo fmt --all --check
- cargo clippy -p lightcraft --all-targets -D warnings
- cargo test -p lightcraft --bin lightcraft (199 passed, RUST_TEST_THREADS=2)
- cargo xtask layers, assets and roots

These failed or did not finish:
- cargo xtask ci --quick stopped at workspace clippy. The errors are drop_non_drop in
  crates/ui-egui/src/widgets/tests_text_button.rs, a file this branch doesn't touch, so they are already on main.
  Its later steps did not run.
- cargo xtask parity hit my 900 s timeout while compiling. The tracker files are not changed here.

Not run:
- wasm check (no shared crate changed)
- the full workspace tests
- the Windows and macOS builds. The Windows and macOS paths use the same std file-lock API as window-init.marker.
- the app itself was not launched; there is no display here.

## Follow-ups
- crates/ui-egui/src/widgets/tests_text_button.rs:485,501: clippy drop_non_drop on the current toolchain fails
  `cargo xtask ci` on main.
- The rest of #260 (one-launch safe start, Help menu notice) is not part of this change. The leftover report is
  ready for it: Leftover carries the stage.

## Draft PR
Title: Desktop app: log startup stages and report a start that never finished

Body:
Part of #260.

When the desktop app dies or hangs after its window renderer is up, nothing recorded how far it got. Now:

- Each start logs the stage it reaches: reading the settings, starting the window's renderer, opening the library,
  setting up the window, drawing the first frame, restoring the last view. The current stage is also kept in
  `startup/<process id>.marker` in the settings folder, which holds no paths. The marker is removed once the first
  frame is drawn and the view's renders are in. It is also removed when the user quits, the window closes or the app
  relaunches during startup.
- The next launch logs any marker that no running copy holds: "an earlier start ... did not finish: it stopped while
  opening the library, 12.3 s after it was launched".
- A watchdog thread logs the current stage if startup is still going after 10, 30 and 120 s. It counts only time
  the process ran, so sleep and debugger pauses don't count. It never stops anything, because a slow network library
  is not a failure.

Several copies at once each keep their own marker under an OS lock, so one copy's start in flight isn't reported as
a crash. With `--memory`, `LIGHTCRAFT_NO_PREFS` or a settings folder that can't be written, the stages go to the
log only. `window-init.marker` is unchanged, because a leftover there makes the next start try another renderer.
This fits with #3117, which only changes compute device creation in crates/gpu.

Not in this PR: a safe start mode or a new dialog.

Tests: 9 unit tests in `startup_stages`, using an injected clock and no sleeps.

Checks:
- Passed: fmt, clippy -p lightcraft --all-targets, the lightcraft bin tests (199) and xtask layers/assets/roots.
- `xtask ci --quick` stops at clippy on an existing drop_non_drop error in ui-egui tests that this PR doesn't touch.
- `xtask parity`, wasm and the Windows and macOS builds were not run.

Note: the commit uses this session's own Co-Authored-By and Claude-Session trailers, not the ones in FIX.md. The
FIX.md lines name another model and session.

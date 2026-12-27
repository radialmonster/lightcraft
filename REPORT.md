Reviewed: ca75faf087a719564284aabf7d141b807bef90ce
Verdict: CLEAN

Pull request #6933 (startup stages, part of #260), branch claude/6933-d4, reviewed as a whole against its merge base with upstream main (51efa7e9b). The newest commit ca75faf08 (no lock, no marker; a scan touches only markers it locked) was read line by line; e208cfd24 is a merge of main with a docs-only conflict.

My neighbour list (made before reading the author's report)
- Writers of a marker: Journal::begin -> create_marker; reach / write_marker (UI thread and creator closure); the watchdog thread's report -> write_marker; finish -> clear_marker (UI thread from note_startup_frame / note_startup_tick / note_startup_input / macOS menu, on_exit, and main after run_native returns).
- Readers and removers: take_leftovers and remove_stale_new of the next launch, of a second copy launching at the same time, and of a copy on another computer sharing the folder.
- File-system rules: Linux flock (local, NFS emulated as whole-file fcntl locks, CIFS, FUSE local-only locks, ENOLCK without lockd), macOS flock (APFS, SMB home folders), Windows LockFileEx (mandatory, per handle, delayed unlock after a kill, delete-pending names, share modes, antivirus handles, redirected AppData on SMB).
- Process ends: clean quit, window closed, macOS menu quit and Finder quit (process::exit after on_exit), panic in the window (caught by run_native), GPU-loss restart and next-renderer relaunch (after finish), kill, OS logout, machine crash.
- Child processes: lock handles are close-on-exec / non-inheritable, so a spawned helper or relaunch never holds the lock.
- Render side: Renderer::forget_all (library switch, screen-profile reset), note_view_drawn (docked and full-screen paths, offscreen screenshots excluded), People view holding back unnamed faces, variant ageing per drawn frame, hidden-window logic ticks.
- Not touched: CLI, MCP, control channel, web (no journal there); catalog, undo, sync, presets, sidecars (no relation); window-init.marker and gpu_crash records (on main, unchanged).
The author's list has the same entries; nothing of mine is missing from it.

Root cause
- The fault of rounds d2/d3 (a FINISHED start reported as unfinished, a torn record no launch removes) came from one place: a lock-less folder was treated as "go on without a lock", so two processes could change one living marker, and each round added a writer-side check (length, "taken", forgetting) to notice the other's change. My own reading found the same cause before reading the author's: take_leftovers at d3 fell through on TryLockError::Error and create_marker kept an unlocked marker.
- ca75faf08 removes the cause, not the symptom: create_marker returns an error when the lock is refused (startup_stages.rs:643-646), take_leftovers continues on Error (:566-569), remove_stale_new returns on any lock error (:617). Now only the lock holder writes, reads-for-report or removes a living marker, so `end` is exact again and the writer-side checks (len_now, Ok(None), "another copy took") are deleted rather than extended. No new flag, retry or wait; the only new function is clear_marker, which is the old finish body made testable.
- Tried to reach the fault by other paths:
  - A second copy launching while this one runs (local disk, all three OSes): the `.new` name is skipped by the scan, locked before the rename (lock follows the inode on Linux/macOS and the file object on Windows), so a scan sees it locked (WouldBlock) or not at all.
  - The window between finish's unlock and its removal: the file was emptied through the locked handle first; a scan that gets the lock then reads zero bytes, Leftover::parse gives None, and it removes the file unreported; finish's own removal then gets NotFound, which clear_marker treats as done.
  - Windows: a scan holding the file open while finish removes it: the default share mode includes delete, so the removal succeeds or the name is delete-pending and a later open fails (skipped); no report either way. A killed copy whose lock Windows has not released yet gives ERROR_LOCK_VIOLATION = WouldBlock: left for a later launch, not misreported.
  - Watchdog writing concurrently with finish: both go through the marker mutex; finish takes the marker out, a later write_marker finds None.
  - Relaunches (next renderer, GPU loss): run after `startup.finish` at main.rs:1055; exits with process::exit(2) all happen before Journal::begin.
  - A clock-skewed share where another computer thinks our fresh `.new` is stale: its lock or removal makes our create_marker fail (no marker), never a report.
  None reaches the fault. THE ONE THING (a finished start is never reported) holds on a local disk on Linux, macOS and Windows; the only exceptions are the ones the text names (emptying and removal both fail, logged; a machine crash before the emptying reaches the disk; a file system that grants locks it does not enforce between computers or drops a held lock).

Findings
None that hold the pull request up.

Regression pass (whole diff against main; inputs whose result differs from main)
- main.rs raw_input_hook: app.raw_input_hook runs exactly as on main; startup only reads the events before and after. No input result changes. Startup None (tests) takes main's path.
- main.rs macOS menu: `quit` is computed as before (map(...).unwrap_or_default() == is_some_and for a bool); `chosen` is new and only ends startup.
- main.rs on_exit and after run_native: one finish call each; after startup ended it returns at once. New work at exit: truncate + unlink of one small file, only if a marker exists.
- main.rs before the window: one read_dir of <settings>/startup, at most 64 journal files opened, one create + lock + rename, one watchdog thread. Skipped with --memory and LIGHTCRAFT_NO_PREFS as on main's window marker.
- frame.rs / docking.rs: note_view_drawn only sets a flag; not called when drawing offscreen (screenshots) or while the People view holds back its unnamed faces. No drawing changes.
- render.rs forget_all: also clears view_drawn; only first_view_waiting reads it. Library switch and screen-profile reset otherwise unchanged.
- render.rs variant ageing: by drawn frames (frames_drawn, bumped in frame_drawn at frame.rs:599) instead of polls. Differs from main for (a) several polls in one drawn frame: variants are no longer aged and the budget no longer reset per extra poll (main could drop a variant asked for this frame after three quick polls; intended); (b) a hidden or minimized window: variant jobs asked for in the last drawn frames stay queued and textures beyond the budget are not trimmed until the next drawn frame (bounded by what the last frame showed; intended by #260 so the People view's faces still arrive while hidden). A visible window with one poll per frame ages exactly as on main.
- people.rs holds_back_faces: new, read-only.
- native_menu.rs: return type only.
- README / whats-new: new text; whats-new conflict resolved with both entries kept.
Every difference is one the issue intends.

New rule at its edges (ordinary cases just inside and outside)
- Lock Ok (every local disk on all three OSes, NFS with lockd, SMB with byte-range locks): unchanged from d3; an_ordinary_start_keeps_its_marker_to_the_end checks every record exactly.
- WouldBlock: skipped as before.
- Error (ENOLCK/ENOTSUP/Unsupported): no marker, nothing touched; one warn line per launch. This is the only input that changed in this commit.

Outside reader's pass
- UI thread: reach(RestoringView) appends one line and finish truncates and removes one file on the UI thread, once per start; on a settings folder on a slow share that is one small I/O stall at the end of startup (main already writes window-init.marker on the same folder at start). Note, not a finding.
- No success message after partial work: finish logs "finished" (the start did finish) and a separate warning when clearing fails, naming the consequence.
- No value saved by one path and used unchecked by another: the marker reader is lenient (other versions, torn lines, hostile text tested).
- Reply built from the job's own state: the leftover report is built from the marker's bytes.
- Delayed cleanup on something reused: finish removes its own random name; reuse would need the same pid and 64-bit random key.
- Two background jobs on one folder: watchdog and UI thread share the marker mutex; other processes only touch locked files.
- Fixed waits in tests: the startup tests drive an injected clock; main.rs a_hidden_window_finishes_startup_when_its_pictures_arrive caps the shown frames at 4 (breaks as soon as the view is drawn; headless fonts arrive on the second frame) and the hidden loop at 60 s wall time as a timeout only. Nit below.

Nits
- main.rs startup_end_tests::a_hidden_window_finishes_startup_when_its_pictures_arrive: `for _ in 0..4` is a frame cap; if a later change made the first draw need a fifth frame the test would fail with a misleading message. Looping until `first_view_waiting().is_some()` with a larger cap would say what it means.
- clear_marker no longer logs a failed removal when the emptying worked. Intended (the empty file is harmless and removed by the next launch), but a leftover empty file on a folder where removal always fails (no delete permission) is then never logged. Harmless.

Notes (rarer cases; whether the text says them)
- A settings folder synced between computers by a file-sync tool while a start is running copies a living marker as a new, unlocked file; the other computer's launch reports it as unfinished and its removal syncs back (the writer then finds NotFound at its end, harmless). Not in the text; needs a sync tool on the settings folder during the seconds of startup.
- Restoring the settings folder from a backup taken during a start brings back a marker reported once. Not in the text.
- File systems that grant locks without enforcing them between computers (NFS local_lock, CIFS nobrl, FUSE without lock support) or drop a held lock: in the module doc, README-level text and the PR body.
- An all-zero `.marker` after a machine crash stays and counts toward the 64-file scan limit: in the author's follow-ups.

Thread and review replies checked against the code
- PRRT_kwDOU1ac_M7JQY-3 reply: true. Records are appended at `end` (append_record :156-167), the reader takes the last complete line (Leftover::parse :197), tests a_torn_last_record_reads_as_the_one_before, a_full_disk_keeps_the_last_whole_record and the relation test cover it, and only the lock holder changes a marker.
- REVIEW reply: true for this head; the length check and "taken" are gone and the relation test runs every injected fault.
- PR body: matches the code (marker rules, lock-less folders, known limits, tests listed exist by name).

Out-of-scope follow-ups (on main, untouched here; as the author lists)
- apps/lightcraft/src/window_gpu.rs:159 WindowGpu::arm rewrites window-init.marker in place (set_len(0) then write): a kill between them loses which renderer failed.
- apps/lightcraft/src/gpu_crash.rs:80 record_gpu_lost uses fs::write: same fault.

Checks
Run, at ca75faf08 with RUST_TEST_THREADS=2:
- cargo fmt --all --check: clean.
- cargo test -p lightcraft --bins startup: 34 passed (all startup_stages tests, startup_end_tests, startup view tests).
- Half-right probe of my own: take_leftovers falling through on TryLockError::Error (reading and removing an unlockable marker, as at d3): without_locks_a_start_keeps_no_marker_and_touches_none fails at startup_stages.rs:1230. Restored.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean.
Not run: the lightcraft-ui-egui tests (not changed by the newest commit; the author ran the targeted filters), cargo xtask ci, the wasm check (no shared code changed in the newest commit), a real app run, Windows and macOS (lock rules checked by reading std's try_lock mapping and the code), a real share without locks.

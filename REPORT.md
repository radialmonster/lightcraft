# Review: claude/260-startup-stages @ 00f64338d (Part of #260)

Verdict: NOT CLEAN (one medium finding, one low; the rest is sound)

## Findings

1. Medium: startup is "finished" only when every non-prefetch render is done, and that includes background grid thumbnails.
   apps/lightcraft/src/main.rs:364-370 (note_startup_frame) uses renderer.in_flight_without_prefetch(). That counts
   Slot::Thumb jobs, and the grid queues those at BACKGROUND_THUMB_PRIORITY to replace embedded previews
   (crates/ui-egui/src/panels/grid.rs:1013-1014). Only a pointer button or key press ends startup early. Scrolling
   (MouseWheel) and hovering don't.
   Scenario: the user opens the app on a grid of unedited raws on a slow machine and scrolls with the wheel without
   clicking. Each scroll queues more background thumbnails, so in_flight never reaches 0. The watchdog logs "still
   restoring the last view after 10 s ... 30 s ... 120 s" for a healthy start. If the app is killed or crashes while
   the user browses, the next launch logs "an earlier start ... did not finish: it stopped while restoring the last
   view". That is wrong information from the feature whose job is diagnostics.
   Root-cause fix: decide when the view is restored from what that view needs on screen: the loupe's Main or Preview
   slot, or the visible grid cells' first textures (quick or embedded thumbs). Leave out background-priority
   replacements. Also count any input event (scroll included) as "the user started working". Add a test for the
   predicate, with a background thumbnail pending.

2. Low: a start can lose its marker when another copy launches at the same moment.
   apps/lightcraft/src/startup_stages.rs:395-397 (create_marker) opens <pid>.marker with create+truncate and only then
   calls try_lock. take_leftovers (startup_stages.rs:358-383) deletes any unlocked marker, empty ones included.
   Scenario: the user selects several photos in the file manager and opens them, which launches several processes at
   once. Copy B's scan opens A's new, empty, not-yet-locked marker. B locks it, empties it and unlinks it. On Unix, A
   then locks and writes an unlinked inode, so if A hangs or dies nothing is reported. If B locks first, A gets
   WouldBlock and logs the wrong reason, "another process holds this process id's marker". The open with truncate,
   done before the lock, can also wipe a live copy's marker on a settings folder shared between machines when the
   pids collide.
   Root-cause fix: create the marker under a name the scan ignores (e.g. <pid>.marker.new), lock it, then rename it
   to <pid>.marker. Or open without truncate, lock, then set_len(0).

## Nits
- main.rs:974-976: a panic caught around run_native during startup is logged as "the window closed before startup
  finished" and the marker is removed. The panic log has the cause, but the startup line contradicts it. Say
  "startup ended (the window closed or failed)" or pass in whether the run panicked.
- startup_stages.rs reach(): it logs and does file I/O while holding the state mutex. The watchdog avoids exactly
  that. Harmless today.
- Filesystems without locks (try_lock returns Error, e.g. some SMB mounts used for a portable settings folder): the
  scan then reads and deletes a running copy's marker. It is logged at info and is rare. Worth a sentence in the
  module docs.
- Draft PR body: the last "Note:" paragraph is about the agent's own trailers and FIX.md, an internal orchestration
  file. It has nothing to do with the change; drop it. The body also leaves out the "or the user starts working"
  finish condition that the commit message and code have.
- Commit message and diff: no CRLF, no scratch files, no other vendors' names in new prose. The whats-new hunk's
  context line names a vendor, but that line was already there.

## Out of scope
- None found.

## Checks
Run on 00f64338d:
- cargo fmt --all --check: passed.
- cargo clippy -p lightcraft --all-targets -D warnings: passed.
- cargo test -p lightcraft --bin lightcraft at RUST_TEST_THREADS=2: 199 passed, including the 9 startup_stages
  tests. These tests use per-test temporary folders, so they don't race at two threads.

Read only:
- The draft PR body against the diff: test count, stages, marker path and the window-init.marker claim match.
- Ordering: the Nightly profile root is set (main.rs:489) before the journal reads config_dir().
- Exit paths: none between Journal::begin and run_native leaves a marker. A quit through the macOS menu goes through
  on_exit.

Not run:
- The revert check. This is a new module, so the tests can't compile without it.
- cargo xtask ci (quick or full), parity and wasm. The wasm build doesn't contain apps/lightcraft.
- The Windows and macOS builds and lock behaviour. They were checked by reading only.
- Running the app to watch the finish timing.
- Issue #260 and PR #3117. They can't be read from this session (repo access denied).

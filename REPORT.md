# Review of claude/260-r2 (c0b17c6c9, on main 376b66176), Part of #260

Verdict: NOT CLEAN (one medium finding; the rest holds up).

## Findings

1. Medium. apps/lightcraft/src/main.rs:358-372 with crates/ui-egui/src/render.rs:2060 (first_view_waiting).
   The end condition treats "the view has asked for nothing yet" the same as "the view's pictures are in".
   Frame 1 only reaches RestoringView. From frame 2 on, the first frame with first_view_waiting() == 0
   finishes startup with "finished". I measured this with a temporary headless probe (Session::with_demo,
   1600x1000, not committed). In every view the first frame requests nothing: (waiting, in_flight) is (0, 0).
   Requests appear from frame 2: grid (2, 19), loupe (2, 19), compare (2, 17), survey (1, 16),
   before/after (3, 20), second window (2, 19). So the condition holds by a one-frame margin, and only if
   the view asks on exactly that frame.
   Scenario: a native frame 2 with no usable view, so the view asks for nothing on it. Examples: a window
   that starts minimized or at zero size, Wayland before the first configure, a sizing or discard pass, or
   any future change that delays a panel's first request. That start logs "finished" before one picture
   was asked for. If the first renders then hang or crash the process (GPU driver, a hostile raw), the
   watchdog has stopped and the marker is gone. The failed start goes unreported, which is the case #260
   is meant to catch.
   Root-cause fix: finish on waiting == 0 only after the view has said what it needs. The renderer (or
   the view) can record that the shown view made its first request pass, or explicitly asked for
   nothing (empty library, map, people, a dialog). Do not infer it from a frame count. Add a test with a
   frame that requests nothing before the real requests.

## Nits
- main.rs:360: after startup every frame still locks the journal's mutex (finished()). The cost is
  negligible. An AtomicBool, or taking the Arc out of HostWindow once finished, makes it zero.
- A healthy start can be logged as slow. A first grid of photos with no quick stand-in (formats without
  an embedded preview, an emptied thumbnail cache, a large screen) keeps every on-screen cell at
  priority 10 until it renders. The watchdog then warns "still restoring the last view after 10 s" on a
  healthy start. Consider counting only until the first pictures show, or say in the message that the
  grid is filling.
- Draft PR text vs diff: "finishes as soon as the user does anything" is not exact, because pointer
  motion does not count (the body's own test line says so). "computers that share a settings folder
  never open or empty each other's markers" holds only for creation: the scan opens every .marker, and
  on a share without locks it empties and removes a live one (the body concedes this later). The test
  counts (11 + 1 + 1) and the listed checks match what I saw.
- Windows: renaming the locked .new file while its handle is open, and Windows locks over SMB, are not
  exercised by any run (the PR says Windows was not built).

## What holds
- Every early exit after Journal::begin is covered. The process::exit calls in main.rs come before it or
  go through on_exit. The GPU-lost restart and the renderer relaunch come after the finish at main.rs ~1010.
- Failed renders clear pending and are remembered in `failed` (render.rs:1304), so an offline original or
  a corrupt file does not keep the end condition false forever. Map, people, slideshow and an empty
  library finish at once. Print-view and compare-strip thumbnails (priority 10 and 30) count, and they
  complete.
- The marker logic (create as .new, lock, rename; random name; empty before unlock) and the watchdog's
  pause accounting look right. The tests use unique directories per tag and an injected clock, so they
  do not race at RUST_TEST_THREADS=2. Tests assert relations.
- No vendor names, CRLF or scratch files in the diff. Main has not touched the changed code. The only
  conflict is docs/whats-new.md (known).

## Out-of-scope follow-ups
- None found.

## Checks
Ran:
- cargo fmt --check: ok.
- cargo test -p lightcraft --bins: 202 passed.
- clippy -D warnings, lightcraft --all-targets: ok.
- clippy -D warnings, lightcraft-ui-egui --lib: ok.
- ui-egui the_first_view_waits_for_its_own_pictures_not_background_work: passes. With first_view_waiting
  reverted to in_flight_without_prefetch it fails at thumbnail_tests.rs:3789.
- startup_end_tests: passes. Its revert case (no MouseWheel) can be checked by reading.
- Headless frame probe across 10 views (described above).
- xtask layers, roots, assets: ok.
Not run:
- clippy on ui-egui's test targets (known drop_non_drop failures).
- The full ui-egui suite (OOM here).
- wasm check (no wasm32 target installed), parity, xtask ci.
- Windows and macOS builds.
- The app on a real display or Wayland.
- A duplicate search of upstream issues and PRs (outside this session's GitHub scope).

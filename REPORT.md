Review of claude/6933-r1 at d7d399eb4 (one commit on ecc1cda51, PR #6933, part of #260)

Verdict: CLEAN

Findings: none.

What I checked:
- Logging under the state lock: AppLogger (apps/lightcraft/src/logging.rs:308) formats the line before taking its sink lock and never touches the journal, so there is no lock-order cycle and no deadlock. finish() and report() take state then the sink; nothing takes them the other way round. The main thread can wait on the state lock while the watchdog writes one line, but only when its own log calls would block on the same sink anyway (stalled disk, full stderr pipe), so this adds no new kind of stall.
- Raw-input hook (main.rs note_startup_input): the RawInput is checked before the hook and then passed on unchanged, so shortcuts get the same events as before. is_user_input leaves out focus changes, pointer moves and releases. Events the control channel injects count as input, as they did before through ctx.input. A key held down from before launch sends repeat events that end startup. That was already true on main, so it is not caused by this commit.
- Startup open for ever: first_view_waiting now counts every thumbnail with no picture and every Variant. A thumbnail that nobody shows leaves pending in evict_thumbs_within (render.rs:3313/3326, priority <= 11; the only higher caller, bursts at 12, is drawn). A variant nobody asked for in the last 2 frames leaves pending in evict_variants (render.rs:2362/2372). Failed renders leave pending too. Anything still pending is a queued job that will run, so it does not hold startup open for ever.
- Windows locks: the tests now read the marker through the journal's own locked handle (startup_stages.rs read_marker). No test reads a live marker through another handle any more. take_leftovers reads only markers whose lock is gone.
- Docs: the README and What's New changes match the code.

Nits: none worth acting on.

Checks run:
- cargo fmt --check: clean.
- clippy -D warnings, lightcraft --all-targets and lightcraft-ui-egui --lib: clean.
- lightcraft bin tests at RUST_TEST_THREADS=2: 211 passed.
- New and startup tests (16) run 10 times: all passed every time.
- ui-egui lib tests, filtered: first_view 3 passed, startup 23 passed, thumbnail 168 passed.
- Revert checks:
  - The old priority/variant filter in first_view_waiting makes the_first_view_waits_for_any_missing_thumbnail_and_its_faces fail.
  - Dropping the pre-hook input check makes input_the_app_takes_for_itself_still_ends_startup fail.
  - Dropping the finished check in report() makes the_watchdog_says_nothing_after_the_end fail.
- No CRLF and no vendor names in the diff.

Not run:
- Full ui-egui suite (runs out of memory here).
- wasm check (the shared change is in ui-egui only, behind code that is not wasm-specific).
- Windows and macOS (no hosts).

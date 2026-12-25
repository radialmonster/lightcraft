Review of claude/260-r4 (84aa43e4e on main ee3ec8a06), Part of #260. Reviewed: the difference from claude/260-r3 (bf5d7d3d5), plus the whole for anything it left inconsistent.

Verdict: CLEAN

What changed since r3: note_startup_tick (checks the end after each logic pass, so a hidden or minimized window still finishes); DrawingView is reached quietly (debug log, no marker write) and is written to the marker by the watchdog when it reports; Renderer::note_view_drawn returns early once set; the headless first_view test now relies on the font-wait first frame instead of a zero-size window; new tests a_hidden_window_finishes_startup_when_its_pictures_arrive and a_quiet_stage_reaches_the_marker_only_when_it_lasts.

The three questions in the brief:
- Ending too early through the check outside ui: no. note_startup_tick calls startup_end(first_view_waiting(), false). first_view_waiting stays None until note_view_drawn has run in a ui pass with part of the view on screen, and view_drawn is never cleared. So the tick can only finish once a drawn view's own requests are all in, which the frame path also accepts. Input cannot end startup there (worked = false). The grid has no limit on thumbnail requests per frame, so a first draw asks for every on-screen cell at once (request_thumb_with, grid.rs:949).
- A hang or crash in the quiet stage: a hang is named. The watchdog takes the stage under the state lock, and on Report write_marker writes DrawingView. write_marker only takes the marker mutex, which the hung main thread doesn't hold, and it never rewinds past a later stage. A hard crash in the first 10 s leaves the last stage written, "first-frame" ("drawing the first frame"). That is accurate enough for the font wait and matches what the commit says.
- Timing-dependent tests: no. In a_hidden_window, waiting > 0 is deterministic because results are only taken in during logic, and the next logic pass comes after the check. The end loop allows up to 60 s and took about 3.5 s here. a_quiet_stage writes through write_marker directly and doesn't use the clock.

Findings: none.

Nits:
- main.rs note_startup_tick also runs on every visible frame, before ui, not only for hidden windows. If a view's second draw asks for pictures its first didn't, the tick can end startup between the two. The frame path has the same window between any two frames, so this changes no outcome in practice.
- the_first_view_has_not_said_what_it_needs_until_it_is_drawn no longer covers a zero-size or minimized window; note_view_drawn's on-screen check (render.rs) now has no direct test.

Draft PR text (REPORT.md on claude/report-260-r4): it matches the diff. The marker holds version, pid, stage and time, no paths; the stage list, end conditions, quiet wait and limits are as implemented. The commit title differs from the draft PR title only by the "(#260)" suffix.

Hygiene: no CRLF, no scratch files, no other vendors' names in new prose. The only other files in the bf5d7d3d5..84aa43e4e diff are main's own changes (grid.rs export toast, render.rs alpha field, whats-new entries).

Checks run (at 84aa43e4e, RUST_TEST_THREADS=2): cargo fmt --check passed; clippy -D warnings on lightcraft --all-targets and lightcraft-ui-egui --lib passed; lightcraft bin tests 204 passed; the new tests (a_hidden_window, a_quiet_stage, startup_end) 10 of 10 runs passed; ui-egui lib tests filtered to first_view and thumbnail 168 passed.
Not run: clippy on ui-egui test targets, the full ui-egui suite, wasm check, xtask ci, macOS and Windows builds, revert-and-run of the new tests.

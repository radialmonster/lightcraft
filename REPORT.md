Review of claude/6933-c1 at 983c8d601 (one commit on PR #6933 head d7d399eb4), against claude/report-6933-c1 and threads/6933.md. Reviewer did not write the change; nothing on the branch was changed.

Verdict: CLEAN

Findings
None that block.

What was checked against the brief
- Variant memory stays bounded with a window hidden or minimised for long. evict_variants (crates/ui-egui/src/render.rs:2363) now runs only after a drawn frame, so while hidden the LRU trim to budget does not run. But hidden ticks ask for nothing new (variant() is only called from drawn views: people.rs:245, person.rs, profiles.rs:440, presets.rs:310, history.rs:67, unnamed.rs:385), and at the last drawn frame every ask older than 2 drawn frames was already dropped from the queue. So textures while hidden are at most the budget after the last trim plus the variants asked in the last 3 drawn frames: bounded by what the views showed, trimmed on the first drawn frame after the window returns.
- No asked face starved. Eviction runs once per drawn frame, so a second poll in the same frame no longer resets variant_want to 0 and evicts down to VARIANT_TEXTURES=96 while the People view wants more (render.rs:2389-2390). Order is UI pass (want_variants, variant asks at frames_drawn=N) -> completion applied -> frame_drawn (N+1, app/frame.rs:589) -> poll -> evict: an ask is age 1 at the first eviction, as before. The second window is an immediate viewport inside the main pass (panels/second.rs:120), so it adds no extra frame_drawn calls.
- No file deleted that isn't the journal's. is_journal_file (apps/lightcraft/src/startup_stages.rs:488) matches exactly the names create_marker makes ("{pid}-{:016x}", startup_stages.rs:522), for both .marker and .new; nonempty markers are emptied only if they start with "lightcraft-startup " and fit the cap.
- Deepest cause: demand aged by poll count rather than by drawn frames; the change moves aging to the drawn-frame counter that thumbnail asks already use. That is the root, not a layer above it.

Nits
1. apps/lightcraft/src/startup_stages.rs:468-474: read_to_string leaves text empty when the file is not UTF-8 or the read fails (e.g. a network volume error), and an empty text counts as a finished start, so the file is emptied and deleted. With the strict name check a foreign file of that exact name is very unlikely, so not a finding; reading bytes (read_to_end) and testing the magic on bytes, and skipping on a read error, would close it.
2. While hidden, variant textures can sit above the budget (see above) until the first drawn frame; bounded, but the doc on evict_variants could say so.
3. The test a_queued_face_outlasts_hidden_ticks_and_holds_startup_open calls frame_drawn() directly instead of through the host completion path; acceptable as a renderer-level test.

Out-of-scope follow-ups
- trim_when_idle (render.rs:3042) only runs with nothing pending. A variant job that can't start while the window is hidden now stays pending (before, it was dropped after 2 polls), so idle trims wait until it runs. Workers keep running while hidden, so this only delays; no concrete stuck case found.

Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check: clean. cargo test -p lightcraft --bins startup_stages: 14 passed. cargo test -p lightcraft-ui-egui --lib filtered on variant, face, first_view, people, thumbnail_memory: 131 passed. cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins -D warnings: clean.
Reverted-fix runs: render.rs back at the PR head d7d399eb4 -> a_queued_face_outlasts_hidden_ticks_and_holds_startup_open fails ("the face is still asked for after hidden ticks", thumbnail_tests.rs:3851). take_leftovers back to the extension-only checks -> files_the_journal_did_not_make_are_left_alone fails (startup_stages.rs:698). Both pass with the fix. Both tests use their own fixture/temp folder (tag + pid), no shared globals, so no race at 2 threads.
Not run: clippy --all-targets, wasm check (render.rs is shared code but the change has no target-specific parts), full ui-egui suite (memory), cargo xtask ci.
Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names in the diff or commit message.

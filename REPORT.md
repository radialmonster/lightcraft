# Report 5563-c2 (PR #5563, thread PRRT_kwDOU1ac_M7JFtkn)

Branch claude/5563-c2, head b7e87394271549bf5d9b0c3313d375d8b0e3b506, base d033197fb564bb64f872e973d1fdee27131d8bbc (PR head). One commit.

Root cause: hdr_whites_preserves_tone_order_and_unaffected_renders (crates/pipeline/src/tests_hdr.rs) looped `for x in 1..192`, the ramp's width, but the render of the 192x8 ramp at fit(240, 240) is wider (the thread says 240x10), so the brightest columns past 192 were never checked against the order and 4.0 ceiling asserts. The thread's claim is right.

What changed: a deep_sized test helper returns the rendered width with the samples (deep calls it); the loop runs 1..width, with width taken from the render, not a number, and a check that the samples hold at least one row of that width. The V40 row of docs/process-versions.md drops the word "again".

Tests: the strengthened test passes on the PR's code (the tail columns hold the order and ceiling). It is a test-coverage change, so there is no failing-before run.

Checks run: cargo fmt; that pipeline lib test (passed). Not run: clippy, the full pipeline suite, ci --quick, wasm check (slot time window).

Follow-ups: none.

Reply line:
PRRT_kwDOU1ac_M7JFtkn: Fixed in b7e873942: the ordering loop now runs over the whole first row of the render, its width taken from the render's DeepImage (not a number), so the brightest tail columns get the order and 4.0 ceiling checks; still passes. Also dropped "again" from the V40 row.

Draft PR body: no change needed beyond noting the HDR Whites ordering test covers the full rendered width.

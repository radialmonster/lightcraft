# 6992-r1

Branch claude/6992-r1, head cfcebbe41, base 824e059c0 (PR #6992 head). One commit on top, not rebased.

## Verdict on the review comment (crates/film/src/strip.rs:1025)
Real. refine_row accepts an edge only when the 35th percentile of the column steps is at least 0.15, so at least 65 % of columns pass the 0.06 share threshold: every found edge has share > 0.5. With each share capped at 0.5, both bands sum to exactly 1.0 and the `>` never holds, so when the 35 mm edges were found and fit their band, the stated 35 mm format was never declined however strong the 120 edges were.

## Change
rival_120_fits compares t.share + b.share uncapped. The confidence's own cap (analyze, `long`) is unchanged.

## Tests
New: strip::tests::the_120_edges_outrank_found_35mm_edges_only_when_they_are_stronger. It builds a synthetic raster with a 120 band that steps in every column and a 35 mm band that steps in 80 % of the sampled columns, and asserts that the 120 band wins there. It also asserts that 120 does not win when the 35 mm edges are as strong. With the cap restored, the test fails at the "weaker 35 mm edges" assert. It passes with the fix.
Existing a_stated_35mm_format_on_a_strip_with_no_holes_is_declined_only_when_120_fits still passes, so all of its 35 mm cases still crop.

## Checks
Ran: cargo fmt --check (film), cargo clippy -p lightcraft-film --all-targets -D warnings, cargo test -p lightcraft-film --lib (80 passed).
Not run: the wasm check (wasm32 target not installed here) and cargo xtask ci.

## Follow-ups
None.

## Reply for the thread
Agreed: a found edge always has share >= 0.65, so the 0.5 cap made both bands tie at 1.0 and 120 could never win once the 35 mm edges were found. The comparison now uses uncapped shares and the confidence keeps its cap. A new test has both bands found with the 120 one stronger, and it fails with the cap.

## PR body
No change needed. The docs line ("more clearly than where 35 mm puts them") now matches the code.

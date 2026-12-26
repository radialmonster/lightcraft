# 6992-r2

Branch claude/6992-r2, head 4b081fdb7, base cfcebbe41 (claude/6992-r1, on PR #6992 head 824e059c0). Two commits on top of the PR head: cfcebbe41 (thread 1, see claude/report-6992-r1) and 4b081fdb7 (thread 2). Not rebased.

## Thread 2 (crates/film/src/strip.rs:1471, Half mismatch through both orientations)
Real gap in the test. For a 120 strip stated as Half, the public result is Uncertain because the reading across the scan finds a weak half frame. The test therefore only asserted is_err(), and that also held if the reading along the strip itself stopped declining the format.

Change (test only): in a_stated_35mm_format_on_a_strip_with_no_holes_is_declined_only_when_120_fits, the Half case still asserts the public error. It also calls read_plane on the plane along the strip and asserts Outcome::Declined(FormatMismatch), once on the scan as rendered and once on the scan turned a quarter (pixels transposed, read with transpose = true). The public result intentionally stays Uncertain, so the decline is asserted at the correct-orientation detector boundary, as the reviewer suggested. The test gives read_plane the strip's known film base instead of the estimated one.

Fails without it: with a Half-only mutation (no rival-120 decline for Half, and the lattice mismatch reported as Uncertain for Half), the old test passes. The new test fails with "120 41.5 stated as Half, turned false: read along the strip, declined: Uncertain". It passes on the real code.

## Review of 824e059c0..cfcebbe41 (does any real 35 mm strip now decline?)
r1 can only change a result when both 35 mm edges are found and fit their band, and the 120 edges are also found and fit. Before r1 that case never declined; now it declines when the 120 shares sum higher. At the 35 mm scale, the 120 edges are sought about 15.9 mm from the centre, in the rebate between the hole rows and the film edge. A positive step there needs a brighter outer side in at least 65 % of the columns at both edges. Plain base, rebate print (dashes, under half of the columns) and bright holes do not give that.
Probe (scratch test, not committed): 72 hidden-hole 35 mm strips stated as 35 mm, each run at 824e059c0 and at cfcebbe41. The cases combine contrast 1, 0.5, 0.35, 0.25, 0.18 and 0.12, with and without rebate print, with soft long edges (fade 0, 0.1, 0.2), and with and without a black holder bar over the hole rows. Every result was identical, so no strip in this set now declines. The existing 35 mm crop cases and the 80 lib tests also pass.
Pre-existing, unchanged by r1: when a holder bar covers the hole rows but the outer rebate shows, a full-contrast frame is declined as FormatMismatch at both commits. The bar's outer edge is a strong step near where the 120 edges are sought. This is a synthetic case; listed below as a follow-up.

## Checks
Ran: cargo fmt -p lightcraft-film --check; cargo clippy -p lightcraft-film --all-targets -- -D warnings; cargo test -p lightcraft-film --lib with RUST_TEST_THREADS=2 (80 passed). The new assertion was run against the mutation above (fails) and against the real code (passes).
Not run: the wasm check (wasm32 target not installed; the change is test-only), cargo xtask ci.

## Follow-ups
- crates/film/src/strip.rs:1048 (rival_120_fits call in analyze): consider a 35 mm strip stated as 35 mm whose hole rows are masked black by the holder while the outer rebate shows. The mask's outer edge, about 15.5 mm from the centre, is read as a found 120 edge with share 1.0 on both sides, so a clear frame is declined as FormatMismatch. This predates r1 (also at 824e059c0) and is synthetic only; needs a real scan to tell whether such holders exist.

## Reply for thread 1 (PRRT_kwDOU1ac_M7JDQgz)
Agreed: a found edge always has share >= 0.65, so the 0.5 cap made both bands tie at 1.0 and 120 could never win once the 35 mm edges were found. The comparison now uses uncapped shares, and the confidence keeps its cap. A new test finds both bands with the 120 edges stronger, asserts that both fit, and checks that 120 wins. It fails with the cap restored.

## Reply for thread 2 (PRRT_kwDOU1ac_M7JDhUI)
Agreed: is_err() also held if the reading along the strip stopped declining. The public result stays Uncertain on purpose, because the perpendicular reading finds a weak half frame. The test now asserts FormatMismatch at the detector boundary: it calls read_plane along the strip with the scan as it is and turned a quarter. It fails when Half's decline along the strip turns into Uncertain.

## PR text
No change needed: both commits keep the documented behaviour, and the second one is test-only.

# Review of claude/6188-r2 (7b9d8e00d, #6188) and claude/6699-fix (82faab2f3, #6699)

Both are one commit on upstream/main 47d9fef1b.

## (a) claude/6188-r2: CLEAN

This was a short review: are the findings from claude/report-6188-review settled, and is anything new?
- Finding 1 (thin, soft and small-gate 35 mm strips refused): settled. The 35 mm reading is now declined only when the 120 long edges are found, fit their band, and are stronger than the 35 mm edges (strip.rs:1008, :1046). Strips that are not declined follow main's path unchanged.
- Finding 2 (the test could not catch the over-refusal): settled. The test now covers plain, thin 0.35 and 0.18, soft long edges, a soft bottom edge, a 23 mm gate, and thin half frame and panoramic strips. It also asserts FormatMismatch for 35 mm and panoramic on 120 strips.
- Finding 3 (docs and PR text): settled. The sentence at docs/convert-negative.md:186 and the PR body now match the rule.
- Nit (share > 0.0 as a proxy): settled with band_fits() and `found`.
Nothing new found. The rival search covers about 15.1 to 16.8 mm (35 mm units) from the centre, which is the rebate between the hole row and the film edge. On a negative, edge print there is darker than the base, so only its outer side gives a step that counts. It needs both long edges to show that step in 65 % of the columns, so normal edge print should not decline a strip; the author's edge-print probes agree. The rival check runs only with a stated 35 mm-family format, two edges and no holes, so there is no cost elsewhere.
Notes:
- strip.rs:1471: the half-frame cases only assert is_err. The comment gives the reason (the transposed reading turns the decline into Uncertain). That reason is the author's follow-up in locate() and is acceptable here.
- Other follow-ups the author listed (locate() Uncertain replacing Declined, thin 120 stated as 35 mm declined as Blank, frame.rs Auto not retrying Picture) are still open and out of scope.
Checks on 7b9d8e00d: cargo fmt --all --check (clean); cargo clippy -p lightcraft-film --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-film --lib (79 passed); the new test fails with the rival check disabled (`if false && ...`), and the other stated-format test still passes; cargo check -p lightcraft-film --target wasm32-unknown-unknown (clean); git diff --check (clean), no CRLF.

## (b) claude/6699-fix: NOT CLEAN

The new counting rule (four neighbours, at least two beside the stroke) is right for broken scratches. The other half of the change makes strokes refused as structure count as neighbours, and that drops real scratches that only lie near structure.

Findings
1. (major) crates/pipeline/src/film_dust.rs:933, :1059, :1193-1212: a real scratch on a calm area is dropped as a "family" because refused structure strokes lie within its reach.
   Scenario: a straight scratch along the strip at y 40-44 (half width 1, depth 0.5, grain as in the tests). Below it, from y 100, a weave of 8 x 8 short horizontal strokes, rows 6 or 10 px apart. The scratch is 56 px or more from the weave, on clean grain. Main finds the scratch on 6 of 6 grain seeds (skipped.parallel 0 or 1). The branch finds it on 0 of 6: it is dropped as parallel, together with the few weave strokes that were accepted. With `&scene` replaced by `&[]` at :1069, the branch finds it on 6 of 6 again, so the refused-stroke neighbours cause the loss. The weave's refused strokes are level with the scratch's middle, parallel within 15 degrees and well over two widths off its line, so each one is "beside". This holds for any structure parallel to the long side of the strip within 80 widths of a scratch's middle: courses, ripples, shelves, text lines, blind slats. That is the direction scratches run.
   Root-cause fix: a stroke belongs to a family only when it is part of the lattice, not when it is merely near one. For example, require the across-distance to its nearest beside neighbour to be no more than about twice the across-spacing between those neighbours' own lines. The outer slat of a blind 22 px from the next slat passes. A scratch 56 px from rows 6 to 10 px apart does not. Another way is to count scene strokes only within a reach of a few such spacings instead of 80 widths. Add the scratch-above-weave case to scene_structure_is_left_alone or to the broken-scratch test, as a scratch that must be found.
2. (minor) Blinds 40 px apart (the scene_structure blind construction, 6 x 6 pieces): main keeps 3 pieces on both seeds tried (15, 41). The branch keeps 8 and 9, so it heals more slat pieces than main. The author's report also measured this (0-1 -> 6-7). Module policy (film_dust.rs:14) prefers missing a faint defect to erasing detail. The PR body only says blinds "at two spacings" are left alone, so it does not mention this trade-off. Spacings 30, 34 and 48 px match main. Either handle it (the detector sees only two slat rows there, which the rule deliberately keeps as two scratches side by side) or state the trade-off in the PR text and docs.

Brief probes, main -> branch (non-speck strokes found, 320 x 240 test grain):
- Broken scratches: one line of 8 dashes, 4 -> 8 (test); two broken lines 20 px apart, 0 -> 16 (both dropped entirely on main); three broken lines, 0 -> 0 (23 dropped as parallel on both).
- Whole scratches side by side: 2 lines, 2 -> 2; 3 lines, 2 -> 2 (one refused as edge on both); 4 and 5 lines 15 px apart, 0 -> 0 (refused as edges before the filter).
- Text, letters of three bars plus a stem: bars 5 px apart 0 -> 0, 7 px 2 -> 2, 10 px 3 -> 2.
- Hatching, diagonal strokes 6, 9 or 14 px apart: 0 -> 0.
- Rain, 60 short near-vertical streaks: 4 -> 1 and 3 -> 2 (better).
- Railing, the 22/26 px blinds and the staggered weave: covered by the branch's tests, which pass.
- Cost: drop_parallel_families alone, release build, 4 cores. 5k findings with no scene 4 ms. 5k findings with 100k random scene strokes over 6000 x 4000: 21 ms at radius 1.5, 35 ms at radius 5. 20k findings with 200k parallel scene strokes at radius 5: 65 ms. 20k collinear strokes with no beside neighbour, so no early exit: 5 ms at radius 1, 22 ms at radius 5. Acceptable for a one-shot command. Scene strokes keep their resampled points until detection ends, bounded by MAX_RIDGE_PIXELS and MAX_CANDIDATE.

Other checks against the brief: findings are written as heal spots when the command runs (engine cmd/film_defects.rs), so there is no render cache or version number to bump. The detector runs on the CPU only; there is no SDR/HDR or output-space path. Nothing is platform-specific. English only, no vendor names, one issue, no scratch files.

Nits
- film_dust.rs:1203: `strokes[j]`, `info[i]` and `findings[i]` index with internal indices. That is safe and matches the old code, but `get` would follow the house style for new lines.

Out-of-scope follow-ups (as the author noted, still open on main): a scratch with gaps of about 10 px loses every dash to the stroke edge test (film_dust.rs analyze, `e.flat < 0.85`, about line 929 on main); blinds 40 px apart get no candidates below their second row.

Checks on 82faab2f3: cargo fmt --all --check (clean); cargo clippy -p lightcraft-pipeline --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test --release -p lightcraft-pipeline --lib (639 passed, 3 ignored); RUST_TEST_THREADS=2 cargo test --release -p lightcraft-engine --lib film (37 passed); cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown (clean); git diff --check (clean), no CRLF. Revert check: with `if all >= 4` instead of `all >= 4 && beside >= 2`, pieces_along_a_line_are_no_family and a_broken_scratch_keeps_its_middle_pieces fail. I did not repeat the author's run of the old file. The probes were scratch tests added to worktrees of main and the branch, not pushed.

## Not run (both)
cargo xtask ci, the workspace tests, the lightcraft-ui-egui suite, xtask parity/layers/assets. No search of open PRs or issues on storytold/lightcraft (GitHub access here covers only the fork). No real film scans: every strip and frame was synthetic.

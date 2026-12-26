# 6188 round 2: stated 35 mm format on a strip with no visible holes

Branch: claude/6188-r2, head 7b9d8e00d, base upstream/main 47d9fef1b (one commit). Replaces claude/6188-fix (753ea38f9) after the review on claude/report-6188-review.

## Root cause
crates/film/src/strip.rs decide(): with both strip edges and no sprocket holes in view, the film's width fits 35 mm and 120 alike. A stated 35 mm, half frame or panoramic format set the 35 mm scale outright and nothing tested the other reading, so a 120 strip was cropped confidently at the 35 mm scale. Round 1 demanded proof of the stated scale (clear long edges at the 24 mm band), which also refused thin, soft-edged and small-gate 35 mm strips that main crops well. The ambiguity is between two scales, so the fix compares them.

## What changed
- Layout.stated (as in round 1): 35 mm scale from the format asked for, two edges, no holes.
- analyze(): when stated, new rival_120_fits() refines the long edges at the 120 scale (s * 35 / 61.5, 56 mm band). The format is declined as FormatMismatch only when both 120 edges are found (step reached the threshold), the 120 band fits within the same 6 % tolerance, and the 35 mm edges either are not both found at a fitting band or show weaker evidence (share sum) than the 120 ones. Otherwise analyze continues unchanged, so every strip not declined crops exactly as on main.
- band_fits() names the existing 6 % band test; found = step reached the threshold (the reviewer's nit).
- docs/convert-negative.md: the sentence now says what happens (declined when the long edges sit where a 120 frame has them, more clearly than at 35 mm; a weak or soft edge alone does not decline).
- Test generator: Strip gets a contrast field (1.0 default; other tests unchanged).

## Tests
strip::tests::a_stated_35mm_format_on_a_strip_with_no_holes_is_declined_only_when_120_fits:
- 120 strips (6x4.5, 6x6, 6x7, 6x9) stated as 35 mm and panoramic must be declined as FormatMismatch; as half frame they must be refused (on 6x6 and 6x7 the transposed reading finds a sub-threshold half frame, which locate() turns into Uncertain, so the reason is not certain there).
- Hidden-hole 35 mm strips stated correctly must crop within 2 % with the stated format: plain, thin (contrast 0.35), very thin (0.18), soft long edges (fade 10 %), soft bottom edge (20 %), small gate (23 mm band), thin half frame and thin panoramic (contrast 0.3).
Reverts: with the rival check disabled the test fails (120 6x4.5 stated as 35 mm cropped, confidence 0.67). With round 1's rule in its place it fails on seven of the eight 35 mm cases (all but plain), the reviewer's finding.
Probe (not committed): 120 strips at contrast 0.5 are FormatMismatch for every stated format; at 0.3 and 0.18, half and panoramic are FormatMismatch and 35 mm falls through to main's path (Uncertain or Blank, never a crop). Hidden-hole 35 mm with edge print and falloff 0.4 at contrast 1 and 0.3: cropped, miss under 0.6 %. Noise variants of the thin cases were not repeated (the generator has no noise level setting).

## Checks
Ran: cargo fmt --all --check; cargo clippy -p lightcraft-film --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-film --lib (79 passed); cargo check -p lightcraft-film --target wasm32-unknown-unknown (clean); cargo xtask layers (OK); git diff --check.
Not run: cargo xtask ci (full or quick), workspace tests, ui-egui tests, xtask parity (no command ids changed). No search of open PRs/issues (no GitHub access to storytold/lightcraft here). No real scans; all strips synthetic.

## Follow-ups
- crates/film/src/strip.rs locate() (about line 1110): a Declined reason from the right orientation is replaced by Uncertain when the transposed reading finds any sub-threshold frame (120 6x6 stated as half frame). The user sees "uncertain" instead of "does not fit the format".
- strip.rs analyze(): a thin 120 strip stated as 35 mm, whose 120 edges are too weak to find, is declined as Blank (main's path); the message says the frame is empty.
- frame.rs about 745 (from the review): Auto never retries the Picture detector after a Holder decline other than NoStructure.

## Draft PR
Title: Decline a stated 35 mm format on a hole-less strip only when 120 fits

Body:
With both film edges and no sprocket holes in view, the film's width alone cannot tell 35 mm from 120. A stated 35 mm, half frame or panoramic format set the 35 mm scale outright, so a 120 strip was cropped confidently at the wrong scale instead of being declined.

The holder detector now also tests the 120 reading in that case: it looks for the frame's long edges at the 120 image band and declines the stated format as not fitting when they are found there more clearly than at the 35 mm band. A weak or soft long edge alone does not decline it, so thin, soft-edged and slightly small-gate 35 mm strips with their holes out of view crop exactly as before.

A new test covers 120 strips stated as each 35 mm format (declined, as a format mismatch where that is the certain reason) and hidden-hole 35 mm strips that are thin, soft-edged or have a smaller gate (still cropped). It fails without the change. The film strip documentation describes the rule.

Fixes #6188

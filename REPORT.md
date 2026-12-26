Review of claude/6262-fix at ea846b3d3 (one commit on upstream/main 47d9fef1b), for #6262.
PR text: claude/report-6262 (REPORT.md "Draft PR").

Verdict: NOT CLEAN

The core fix works. The join is smoothed where it is made, and the photo's own knots now stay within one code of
where smoothing the photo's curve alone puts them (worst 0.66 codes over 1127 synthetic cases). Photos that rendered
fine before stay byte-identical: joined(1.0) is tried first, and in 1127 synthetic cases (3 pooled curves, 4 photo
shapes, ends 0.002-0.4, ratios 0.03-3) plus 63 cases on the bundled D750/D780/D90 pooled curves, no case where the
old 1 EV join already kept the photo's knots changed. Curves stay monotone, with no new plateaus (0 non-monotone; the
new curves have fewer plateaus than the old in 12 cases). The deeper cause is two-sided smoothing with no pairs
(tone.rs:216, colour.rs:231), and the author names it as a follow-up. Fixing it at the join is a reasonable layer.

Findings

1. Medium: the longer fade is not bounded by the span left to the pooled curve's last knot
   proxy.rs:794-796. When the fade the search takes is longer than `span` (proxy.rs:749), the extension stops below
   the pooled curve. Its last knot sits at ratio^(1-w) of it, and everything brighter follows the photo's shoulder
   from there, so pushed tones never reach the camera's curve, which is what the extension is for (#2092).
   Scenario: the bundled NIKON D750 pooled curve ends at 0.325 (steepest segment 1.6, well within the bound). A photo
   at 0.1x that curve ends at 0.2, so the span is 0.7 EV, and the search picks a 1.2 EV fade. Smoothed render, in
   8-bit codes below the pooled curve at +1/+2/+3 EV past the photo's end: 21/-1/-1 before, 56/19/14 after. At ratio
   0.05 the same photo goes from 32/3/2 to 106/71/63. Ending at 0.1, ratio 0.05: +1 EV goes from 2 to 59 codes below.
   Root-cause fix: count reaching the pooled curve in the search. Cap the fade at the span, or treat a fade that
   leaves the end below the pooled curve as failing, and fall back as for no fade. Better still: smooth the join with
   the photo's last knot held as a window end, so the fade does not have to grow at all.

2. Low: the claimed bound on the render change is wrong (docs/camera-preview-colour.md:332, PR body, REPORT.md)
   The claim is "at most about 13 codes past the photo's end for a pooled curve within the fit's bound". On the
   test's own camera_curve (within the bound) the measured change is 27 codes (end 0.4, ratio 0.2), 54 (end 0.2,
   ratio 0.05) and 85 (end 0.1, ratio 0.03). On the bundled D750 it is 35 codes at +1 EV (finding 1). The "up to 64
   codes" for a steep pooled curve is 126 here (steep curve, end 0.1, ratio 0.1, extension dropped). The author's
   sweep only covered ends 0.01-0.1 and ratios of 0.1 and up. Fix: state the measured range, or bound it after
   fixing finding 1.

Nits
- tests.rs (new test): the "steep" pooled curve has a log-log slope of about 6, which fit_profile_tone cannot
  produce. That is fine as a stress case, but no case uses a pooled curve that ends within one fade of the photo's
  end, which is the path in finding 1.
- Cost: extend_tone takes about 2x as long (about 20 us against 10 us a call, measured in a test build). It runs once
  per look fit, so this is negligible.

Out of scope follow-ups
- Smoothing with no pairs always keeps the pinned two-sided window (tone.rs:216 on main via colour.rs:230).
  Scenario: any look curve with a steep segment near its end gets knots far from the segment moved. The author
  already lists this.
- with_dro_off_tone runs after extend_tone (look_fit.rs:57), so extend_tone's smoothing check does not see the curve
  the render smooths. Scenario: a Sony ARW with DRO on and a pooled profile tone. The author already lists this.
- A pooled curve steeper than the bound is possible only from a hand-edited or foreign profile JSON. In that case
  the photo now loses the whole extension (all 38 drops in the sweep were on the steep curve). Consider checking the
  profile tone when it is loaded.

Versions: LOOK_VERSION 41->42 and RENDER_CACHE_VERSION 105->106. Both are needed: smart previews are keyed on
LOOK_VERSION and thumbnails on RENDER_CACHE_VERSION, and #6584 set the precedent. I did not check them against open
upstream PRs.
Rules: English text only, no other vendors' names, no CRLF, no scratch files, no unrelated changes. The commit
message matches the diff. The test asserts relations and uses no shared state, so it is safe at
RUST_TEST_THREADS=2.

Checks run
- New test with proxy.rs reverted to main: fails (0.2 at x=0.0347: 0.01252 vs 0.00775, 0.0267 encoded).
- cargo fmt -p lightcraft-engine --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 4131 passed, 0 failed, 12 ignored.
- Scratch sweeps (not committed): synthetic old/new comparison and the bundled-profile comparison above.
Not run: cargo xtask wasm (the wasm32 target is not installed here and was not added), cargo xtask ci, engine
integration tests, real raw files, and the version-number check against open upstream PRs.

# Report 7013-c1 (PR #7013, issue #6262)

Branch claude/7013-c1, head 35c17e921d9e37d08fe419b5213ac3d12bf45df8, base = PR head 77be1572d90ce8ea256f17e86f57b5fb8e8edb38 (one commit, not rebased).

## Claim checked against the code
Real. pipeline/src/finish.rs base_tone: V1-V3 and V4 render the camera curve with ToneMap::camera_hdr (CameraTone::apply: exponential shoulder in linear light past the last knot); V5 to V17 and V18 to V31 (the latest) with ToneMap::camera_rolloff_hdr (CameraTone::apply_rolloff: roll-off in stops). Below a curve's last knot the two are identical. extend_tone's held join (proxy.rs) can add knots past the pooled curve's last knot (to HELD_PAST_EV past where the window's line meets it) and sampled them with pooled.apply, so the legacy shoulder was baked into knots that V5+ read. Measured on the test's short-ending case (pooled ends 0.3, photo ends 0.2, 20x darker): under V5+ the pushed tones were 6.7 codes off the pooled curve 2 EV past the photo's end, 6.3 at 3 EV.

## Decision
One baked curve can't carry both shoulders: the look is fitted once per photo, independent of process, and the same knots are read by every process. Measured both options on that case: sampling apply (PR head) gives V1-V4 at most 0.4 codes and V5+ 6.7; sampling apply_rolloff gives V5+ at most 0.7 and V1-V4 7.2 (still within the PR's own reach check: gap 2 EV past under a tenth of the gap at the end). Stopping at the pooled curve's last knot (main's limit, each process its own shoulder from there) leaves V5+ 44 codes and V1-V4 35 codes off, defeating the PR's purpose; sampling the average only where the two shoulders agree within a code was worse too (V5+ 10.8). So the added knots and the meeting-point search now use apply_rolloff: V5 on is every new import and every edit since 2026-11-05. Each process still applies its own shoulder past the joined curve's end; only knots added past the pooled curve's end, only in held joins that reach past it, carry V5's to V1-V4. Keeping V1-V4 exact as well would need a second curve per look through CameraLook, SourceInfo and base_tone: not done (a feature, not this thread).

## Changes
proxy.rs: faded() and the meets search sample pooled.apply_rolloff (same as apply below the last knot); comments say which process renders what. tests.rs: smoothing_a_steep_pooled_join_keeps_the_photos_curve_and_still_reaches_the_pooled_one also checks, where a join goes past the pooled curve's last knot, that 2 and 3 EV past the photo's end the V5 render (apply_rolloff of the smoothed curve) is within 2 codes of the pooled curve's V5 render, and that at least one case goes past. Fails on the PR head (-6.7 codes), passes now. docs/camera-preview-colour.md: says which shoulder the added knots follow and what V1-V4 get. LOOK_VERSION/RENDER_CACHE_VERSION not bumped again (the PR's 42/106 are unreleased).

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib camera_preview (166 pass); the changed test reverted-fix run (fails as above).
Not run: wasm check (pure f32 arithmetic in engine), cargo xtask ci, the PR doc's 2,420-photo measurement (its "2 EV past at most 0.6 codes, 3 EV at most 1.7" numbers were measured with the old sampling and not re-run), real-file renders.

## Follow-ups
- Pre-existing, not this thread: a non-held join whose span is under the 1 EV fade ends below the pooled curve at its last knot; under V5+ pushed tones stay off it (the short-ending case at ratio 0.1: 13.8 codes 2 EV past under V5, 2.6 under V1-V4). proxy.rs extend_tone, faded() with span < EXTEND_FADE_EV. Same on main.

## Thread reply
- PRRT_kwDOU1ac_M7JFKWu: Fixed. Knots a held join adds past the pooled curve's last knot now follow apply_rolloff, as V5 and later render it; below that knot nothing changes. One fitted curve serves every process, so V1-V4 read these few added knots too (up to 7 codes on the stress case). The short-ending test now checks the V5 render.

## PR body change
Add after the paragraph on the held window:

Where the held window's line meets the pooled curve only near or past its last knot, the extension follows the pooled curve past that knot as processes V5 and later render it (CameraTone::apply_rolloff); V1 to V4, which render past a curve's end with the older shoulder, read those added knots too.

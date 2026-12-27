# Report 7013-d1 (PR #7013, issue #6262)

Branch claude/7013-d1, head 3937f89d702e18b40e3893f12dc61da493c2d9b8. Base: PR head 35c17e921 plus a merge of upstream/main b51c8c56f (merge commit 85cff125d), then one fix commit.

## Merge
Main took look version 42 (RX1RM3 downsized YCbCr fits) and render cache 106 (RX1RM3 baseline exposure). This branch now takes look version 43 and render cache 107, with history lines for both; docs/camera-preview-colour.md says `LOOK_VERSION` 43. Conflicts were only in the two history comments and docs/whats-new.md (both sides' entries kept). Neither the pooled curve nor the join changed on main. No test or fixture hard-codes either number (all read the constants). Other open PRs that bump these numbers will clash when one lands first; that only needs the next number.

## Root cause
Symptom (#6262): a dark photo's own tones, where its JPEG taught them, were lifted by up to 34 codes once joined to a camera profile's pooled curve.
Why 1: the render smooths every look's curve with no pairs to weigh (colour.rs smoothed_look, applied in starting_colour_at and on the DNG branch). A steep join makes that smoothing centre a window on the fade that reaches down into the photo's last knots.
Why 2: the join (proxy.rs extend_tone) was built without knowing about that smoothing, so the curve was changed in two places and the first one couldn't keep its promise.
Decision in the code: the PR makes extend_tone settle the join on the curve the render will smooth: it checks its result through smoothed_tone (keeps_own) and, when smoothing would move the photo's knots, smooths the join itself with a window held at the photo's last knot (held_join). Smoothing is then a no-op on the photo's knots.
That only holds if nothing changes the curve between extend_tone and the smoothing. I checked every path that fits or stores a look. All callers (import job.rs:1063 with_starting_colour, files/load.rs:191 and :220, export/prepare.rs:643, cmd/convert.rs:256, smart previews via the same load, web via the same engine code in wasm) go through starting_colour_for, then starting_colour_at, then fit_preview_with (the only caller of with_pooled_tone), then smoothed_look. One step sat between them: look_fit.rs:56-57 joined first and then lowered the joined curve to Sony's DRO-off curve (with_dro_off_tone). dro_off takes min(curve, Sony curve) and raises knot 30 for its shoulder guard, so it re-shapes the join after extend_tone has checked it.
Evidence: a probe over pooled curves scaled 1.0-2.0 (DRO JPEGs are brighter), five end/last pairs and ratios 0.5-0.05 moved the photo's own tones, smoothed, by up to 13.5 codes from where smoothing its lowered curve alone puts them (scale 2.0, end 0.2, ratio 0.5). Without DRO the same grid moved them by at most 0.06 codes. The bot review (autocraft-bot 12-26) looked at this order and could not show it breaking a held join; this probe does.
Fix at the cause: the join is the last change before smoothing. with_pooled_tone now takes `dro` and owns the order: it lowers the photo's curve and the pooled curve first, then joins them. fit_preview_with no longer calls with_dro_off_tone after the join. That makes the wrong order impossible for this path rather than adding a check.
Other symptoms of the same cause: none left that I could find. monochrome_look (mono.rs:56) lowers for DRO but never joins. The no-look fallback in with_profile_colour takes the pooled curve whole (extend_tone then returns it unchanged). The DNG fit and the near-black fallback never see a pooled curve. Profile calibration (fit_profile_tone) builds the pooled curve and doesn't join.
Simpler design considered: let smoothed_tone pin the knots the JPEG taught, so no held join is needed. That needs the look to carry where the photo's own knots end (new state in CameraLook and everything that stores it), so it is larger than this fix. Not this round.
Round: this is the PR's second round (c1, then d1). The c1 finding (V1-V4 shoulder) is a different cause.

## Neighbour list
- import (job.rs:1063), load/render (files/load.rs:191, 220), export (prepare.rs:643), convert/Copy as DNG (cmd/convert.rs:256, colour.rs:453 dng_tone_curve): all through fit_preview_with. Covered.
- Smart previews: rebuilt because look version is 43 (smart.rs reads LOOK_VERSION). Covered.
- Thumbnail and render caches: keyed on RENDER_CACHE_VERSION 107. Covered.
- Web: same engine code; wasm check passes. Covered.
- CPU/GPU: the look's curve is data both render from; no shader change. Not affected.
- monochrome_look DRO: no join. Not affected.
- with_profile_colour pooled fallback with DRO: the result is the same as main (dro_off(pooled)). Not affected.
- Fit gates that check the DRO-lowered tone (tone.rs:127, pairs.rs:694): they check the photo's curve, which is lowered the same way as before. Not affected.
- Sidecars, presets, copy/paste, sync, undo: the look isn't part of develop settings. Not affected.
- Fitting fails part way: extend_tone falls back to the photo's curve as before; nothing is saved. Not affected.

## Changes
- Merge commit: versions 43 and 107, history lines, the doc's version mention, and the whats-new entries kept.
- look_fit.rs: with_pooled_tone(look, profile_matrix, pooled, dro) lowers both curves before the join. fit_preview_with calls it with `dro` and no longer lowers afterwards.
- tests.rs: new test a_dro_photos_curve_and_the_pooled_one_are_lowered_before_they_are_joined. The existing with_pooled_tone test passes `false`.
- docs/camera-preview-colour.md: one sentence on DRO in the pooled curve paragraph.

## Tests
The new test checks, over 80 synthetic cases, that the photo's own knots, smoothed, stay within one code of smoothing its DRO-lowered curve alone. It also checks that 2 and 3 EV past the photo's end the curve is never more than half a code above the lowered pooled curve. It asserts that some cases change the join and that some pooled curves sit more than 2 codes above Sony's.
Reverted and half-right versions, each run:
- old order (join, then lower): fails, 2.1 codes on the first case;
- only the photo lowered: fails, 0.52 codes over the lowered pooled curve;
- only the pooled curve lowered: fails, 1.5 codes.
With the fix: passes.

## Regression pass (whole diff against main)
- extend_tone fast path: identical to main for every join smoothing already left alone (apply_rolloff equals apply at or below the pooled curve's last knot, and non-held spans end there).
- Joins whose smoothing moved the photo's knots: now held. Own tones stay; pushed tones 1 EV past are darker than before. Intended by the issue.
- No held window works: the photo keeps its fitted curve and loses the pooled extension (31 of 2,420 synthetic photos, steep stress curve only). Disclosed in the body. The bot's medium point; it is a trade-off and not changed here.
- Held joins past the pooled curve's last knot: V1-V4 read knots sampled with the V5 shoulder (c1, disclosed).
- DRO with a pooled curve and the profile's colour: the photo curve is lowered before the join. Its own tones match its lowered curve; the extension differs from main only inside the 1 EV fade (min(pooled, Sony) times the fade instead of min(pooled times the fade, Sony)). Intended (this fix).
- DRO without a pooled curve, or with the photo's own matrix: identical to main.
- Cost: extend_tone runs smoothed_tone up to about 17 times on 32 knots, once per fit on the import or load worker, never per frame.
Outside reader's pass: no UI-thread work, no messages, no background jobs, no waits in tests. Nothing found.

## Checks
Ran:
- cargo fmt --all
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean
- cargo test -p lightcraft-engine --lib with filters camera_preview and look: 364 passed, 1 ignored
- cargo test -p lightcraft-pipeline --lib tone: 44 passed
- cargo xtask layers: OK
- cargo xtask wasm: passes; warnings only in ui-egui
Not run: cargo xtask ci (full), parity, other crates' tests, GPU equivalence, real raw renders, a re-run of the body's 2,420-photo measurement.

## Follow-ups
- Pre-existing (c1): a non-held join with a span under the 1 EV fade ends below the pooled curve at its last knot (proxy.rs extend_tone, faded() with span < EXTEND_FADE_EV).

## Thread replies
- PRRT_kwDOU1ac_M7JQZHu: Done in merge 85cff125d. Main took 42 and 106, so this pull request now writes look version 43 and render cache 107, with history lines. Proxies and renders from before the join change are rebuilt.

REVIEW: needs a review of 3937f89d7 (DRO order) and of the merge 85cff125d.

## PR body draft
Fix dark photos' own shadows where a camera's pooled tone curve takes over

Fixes #6262

A camera profile with a pooled tone curve carries a dark photo's tone curve on past what its camera JPEG showed (`extend_tone`), faded from the photo's level over 1 EV. The render then smooths every look's curve with no pixel pairs to weigh (`smoothed_tone`). When the JPEG was several times darker than the pooled curve where it ended, the fade was steeper than the render allows, and the window smoothing centred on it reached down into the photo's last knots. Those tones moved by up to 34 8-bit codes on synthetic photos of the bundled pooled curves.

What changes
- `extend_tone` now settles the join on the curve the render will smooth. A join that smoothing leaves alone is built as before. A steeper one is smoothed in `extend_tone` instead, by a window that starts at the photo's last knot and rises just under the render's bound (`held_join`). Smoothed, the photo's own knots stay within one code of where smoothing its curve alone puts them.
- When that window's line meets the pooled curve only near or past the pooled curve's last knot, the extension goes on along the pooled curve's shoulder to 1 EV past the meeting point, as processes V5 and later render it past its last knot (`CameraTone::apply_rolloff`). V1 to V4 read those few added knots too (up to 7 codes on the synthetic stress case).
- On a Sony photo whose JPEG shows DRO, the photo's curve and the pooled curve are both lowered to Sony's curve without DRO before they are joined (`with_pooled_tone`). Lowering the joined curve afterwards had moved the photo's own tones, smoothed, by up to 13 codes on synthetic photos.
- When no held window keeps the photo's knots (a photo curve that is itself steeper than the bound), the photo keeps its curve as fitted.
- Look version 43 and render cache 107: existing smart previews and cached renders are rebuilt.

Measured on 2,420 synthetic photos (the three bundled pooled curves, a smooth synthetic one and one steeper than the fit's bound; four photo shapes; ends 0.002-0.4; photo/pooled ratios 0.03-3): 611 change. Their own tones move by up to 0.24 codes from the photo's smoothed curve, against up to 34 before. Pushed tones still reach the pooled curve: 2 EV past the photo's end they are at most 0.6 codes further from it than before, 3 EV past at most 1.7. 1 EV past they are darker than before, where the old join had lifted the photo's own tones to get there. 31 photos whose own curve is steeper than the bound (only on the steep stress curve) keep their curve as fitted. These numbers were measured before the V5-shoulder and DRO changes and were not re-run.

Tests
- smoothing_a_steep_pooled_join_keeps_the_photos_curve_and_still_reaches_the_pooled_one: own knots kept through smoothing; pushed tones close the gap 2 EV past; past the pooled curve's last knot, within 2 codes of it as V5 renders it.
- a_dro_photos_curve_and_the_pooled_one_are_lowered_before_they_are_joined: with DRO, own knots kept against the lowered curve, and the extension never above the lowered pooled curve. Fails with the old order and with either curve left unlowered.

Not done: real raw renders against camera JPEGs; V1-V4 keeping their own shoulder on the added knots (would need a second curve per look).

Versions: look 43 and render cache 107 are taken when this lands; other open pull requests that bump them take the next numbers.

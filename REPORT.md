Reviewed: 3937f89d702e18b40e3893f12dc61da493c2d9b8
Verdict: CLEAN

PR #7013 (issue #6262) as a whole at claude/7013-d1, against its merge base with main b51c8c56f.

Neighbour list (mine, made before reading the author's)
- Callers of the join: fit_preview_with (look_fit.rs:56) is the only caller of with_pooled_tone; extend_tone has no other caller. Import, load, export, convert and smart previews all reach it through starting_colour_at, which smooths the look right after the fit (colour.rs:203 smoothed_look). No step sits between them now.
- with_profile_colour fallbacks (look_fit.rs:113): the pooled curve taken whole, and the default curve with no pooled one.
- DRO paths: the fit gates that judge the lowered curve (tone.rs:127, pairs.rs:694), mono.rs:56 (lowers, never joins), the photo's-own-matrix branch of with_pooled_tone.
- Curve past its end: V1-V4 shoulder (apply) and V5 on (apply_rolloff), both in the held join and in the DRO-lowered curves.
- Caches: LOOK_VERSION 43 (smart previews), RENDER_CACHE_VERSION 107 (thumbnails, renders).
- DNG tone fit, near-black and spectral fallbacks: never see a pooled curve.
- Web: same engine code. CPU/GPU: the curve is data; no shader change.
- Bundled pooled curves are Nikon only, so the DRO order only matters with a locally calibrated Sony profile that has a tone curve.
The author's list covers all of these.

Regression pass (whole diff against main)
- extend_tone, joins smoothing already left alone: same knots as main (apply_rolloff equals apply at or below the pooled curve's last knot, and a non-held span ends there).
- Steep joins: held or, failing that, the photo's curve as fitted (loses the extension; the bot's medium point, disclosed). This changes the render only, nothing is stored or lost.
- Held joins past the pooled curve's last knot: V5 shoulder sampled; V1-V4 read it (disclosed).
- dro=false: with_pooled_tone is identical to main (lowered is the identity).
- dro=true, photo's own matrix, or no pooled curve: dro_off(look) as in main.
- dro=true, pooled curve taken whole by with_profile_colour: extend_tone(dro_off(p), dro_off(p)) returns it, as main's dro_off(extend_tone(p, p)).
- dro=true with a join: the photo's curve now gets dro_off on its own knots (including the knot-30 shoulder guard), exactly what a DRO photo without a pooled curve gets on main; the extension follows dro_off(pooled). Measured below.
- Versions: 43 and 107 take the next free numbers on main. Fine.

How much the DRO order changes photos main rendered right
Probe (not committed): Sony's DRO-off curve as the camera curve, photos brightened by DRO in the shadows by 0, 30, 60, 100 %, pooled curves mixing 0, 50, 100 % of that, pooled ends 0.5 and 0.9, photo ends 0.01-0.3, photo/pooled ratios 0.6-1.5; 1,008 cases, 702 where main kept the photo's own tones within one code. New order against main, both smoothed:
- Own tones: at most 0.76 codes apart.
- Extension, photo at or below the pooled curve: at most about 1 code at 0.25-3 EV past the photo's end.
- Extension, photo brighter than the pooled curve where it ends (ratio 1.2-1.5): up to 12.6 codes at 1-3 EV past (9.2 under V5's shoulder). The new curve lies within about 1 code of min(pooled, Sony's DRO-off) there; main was up to 12 codes below it (e.g. ratio 1.5, end 0.2, pooled end 0.5, 2 EV past: new 242.1, main 232.9, lowered pooled 241.8). So this is main's error going away, not a new one, but it is a change the text doesn't mention (nit 1).
- Steep cases (ratio 0.1-0.3): only 1 EV past is darker than main, by up to 7 codes, inside the fade, which the PR intends. Never further from the lowered pooled curve at 2 or 3 EV.
- Past the pooled curve's end, the V5 shoulder of both orders goes up to 4.7 codes above even the unlowered pooled curve; main does the same (4.70 vs 4.66), pre-existing.

Root cause
#6262: two changes to one curve that didn't know each other: extend_tone joined the photo's curve to the pooled one, then the render smoothed the result with a window centred on the steep fade, which reached into the photo's own knots. The PR removes this where the join is made: extend_tone checks its result through the render's own smoothed_tone (the same function, so the two can't drift apart) and holds a too-steep join at the photo's last knot. The newest commit fixes the last way round that guarantee: on main, DRO lowering ran after the join and before smoothing, so it changed a curve extend_tone had already checked. It now runs inside with_pooled_tone before the join, so the join is structurally the last change before smoothed_look on the only path that joins. I looked for another step between the join and the smoothing: starting_colour_at smooths the fit's look immediately (colour.rs:203); monochrome, DNG, near-black and spectral fallbacks never join. None found. With the commit reverted to the old order, its test fails (2.13 codes, checked here); the author's half-right variants (only one curve lowered) also fail per the author. Root fix, not a symptom fix. The remaining trade-off (no held window: the photo keeps its fitted curve) is a deliberate, disclosed render choice.

Findings
None.

Nits
1. PR text and the author's report: the report says the DRO extension "differs from main only inside the 1 EV fade". False for a DRO photo brighter than the pooled curve where it ends: up to 12.6 codes at 1-3 EV past, toward the lowered pooled curve (above). Suggested body sentence after the DRO bullet: "Past the photo's end such a photo now follows the lowered pooled curve; where the photo was brighter than it, main had left pushed tones up to 12 codes below it."
2. The 2,420-photo measurement. The DRO commit cannot change it (dro=false takes the identical path, and those synthetic photos have no DRO). The V5-shoulder commit 35c17e921 can: it changes the knots of held joins that reach past the pooled curve's last knot, which is where the "2 EV / 3 EV past" and "31 photos" figures come from. The PR body says so ("measured before the V5-shoulder and DRO changes and were not re-run"), but docs/camera-preview-colour.md:450 states the same numbers as current, without that caveat. Either re-run it, or say in both places: "Measured on 2,420 synthetic photos before the extension past the pooled curve's last knot followed its V5 shoulder (the three bundled pooled curves, ...): ...". The own-tone bound itself (within one code) is still true: keeps_own enforces it.
3. tone.rs:86 still names with_dro_off_tone as what lowers the fitted curve; it is now with_pooled_tone (via dro_off). The meaning still holds.

Thread reply check: PRRT_kwDOU1ac_M7JQZHu (versions 43/107, history lines): true at this head.

Out-of-scope follow-ups
- dro_off's knot-30 shoulder guard bounds only CameraTone::apply; under V5 a lowered curve can end above the unlowered one past its end (look_fit.rs:250-263 on main, issue #1632 noted in the comment). Seen here as up to 4.7 codes on both main and this head.

Checks
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib camera_preview, RUST_TEST_THREADS=2 (163 passed, 1 ignored); the new DRO test with the old order restored (fails, 2.13 codes); an ignored probe test for the numbers above (removed afterwards).
Not run: cargo xtask ci, wasm check, other crates' tests, GPU tests, real raw renders, the 2,420-photo measurement.

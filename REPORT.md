# Review of claude/5638-r2 at 20a78890b (#5638)

Verdict: CLEAN

One commit on upstream/main fd02a656a. Earlier review: claude/report-5638-review; PR text: claude/report-5638-r2.

## Earlier findings
- Dark noisy pupils: the magnitude gate is gone; main's red gate is back, multiplied by above_noise(r, floor) = smoothstep(floor/4, floor/2, r) (pipeline redeye.rs:177). The stated trade-off (red left grows by at most ~2 % of itself on the reviewer's dark rows, asserted <= 1.05x) is plausible from the rule: only pixels with r < floor/2 are touched differently. Acceptable as stated.
- Red at noise level: [0.001,-0.004,-0.003] with floor 0.004 is left alone (r below floor/4). Settled.
- Out-of-gamut colours: green/blue are no longer judged by sign or magnitude; [0.2,-0.12,0] scores as on main. Settled.
- Cache version: RENDER_CACHE_VERSION 105 -> 106 with a doc line (engine media/source.rs). Settled.

## Parity and identity
- CPU: lin_cpu passes black.filter(signed_nr) and apply() drops non-finite (lib.rs:953-955, redeye.rs:217). GPU: floor = black.filter(signed_nr && finite).unwrap_or(0) into P[3], eyes shifted to P[4..] in both render.rs:1627 and map.wgsl:236; the shader's select(1, sstep(...), f > 0) mirrors above_noise. Same black_noise value on both (both read the black_key-cached measurement, gpu render.rs:1008-1015, pipeline lib.rs:1096-1102). Only other caller of the kernel: none (ctx.rs registers it).
- V1 to V18 and photos without RAW joint colour NR: signed_nr is false, floor 0, above_noise returns exactly 1.0, so `m * smooth(..) * 1.0` is bit-identical to main. Same on GPU (select returns 1.0).
- Pet eyes: unaffected (pet branch untouched; black_noise not measured for pet-only plans).

## Nits
- Interactive cost, crates/pipeline/src/lib.rs:785: black_key = hash(pre_nr_key, detail_scale), and pre_nr_key includes format!("{eyes:?}") (lib.rs:765), while black_noise's measurement reads none of the eyes or spots (lib.rs:884-910, tiles get eyes: Vec::new()). So on a V19 raw with colour NR every red-eye edit (placing an eye, dragging Darken or Pupil Size) now re-runs the tile pass of black_noise in addition to the colour-noise tile pass main already repeats. Main already does this for spot edits, so it is not new in kind. Root-cause fix (separate change): key the measurement on the inputs it reads (pre-retouch settings) plus a "needs it" bool. The PR text's "cached by black_key afterwards" is true but should say it is re-measured on each eye edit.
- Report's own follow-ups (detect_in without a floor, pet branch on negative luminance) are fair and out of scope.

## Checks
Run: cargo fmt --all --check on the branch (clean). cargo test -p lightcraft-pipeline --lib red at RUST_TEST_THREADS=2: 44 passed, 0 failed (includes both new tests_signed_retouch tests and redeye unit tests).
Not run (time box, no full suites asked): clippy, gpu equivalence on llvmpipe, revert-and-rerun of the new tests, wasm check, engine tests.

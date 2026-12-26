# Review of claude/5638-fix (10d3ff96c) for #5638

Base: c652b3c11 (upstream/main at the branch point; main is now 47d9fef1b, 7 commits on, none in the changed files' logic). One commit. PR text: claude/report-5638.

Verdict: NOT CLEAN

The CPU and GPU halves match (parity holds on a software adapter, both revert claims reproduce) and the issue's pixel is left alone. Two things keep it from merging as is: dark red pupils are now corrected less than on main, which the PR and What's New say does not happen, and cached renders are left stale against the repo's own cache rule, with a precedent cited that is not one.

## Findings

1. Dark, noisy red pupils keep more red than on main, and the PR's "corrected as before" is untrue (medium).
   crates/pipeline/src/redeye.rs:174 (rival) and :191, crates/gpu/src/wgsl/map.wgsl:250.
   The magnitude rule judges every pixel against |g| and |b|. When a pupil's red is only a few noise sigmas above black, the zero-mean noise in green and blue now counts against it on both sides, where main counted it on one side only. That lowers the correction on just the pupils the brief asked to keep.
   Measured with a scratch test (not committed) in tests_signed_retouch.rs: the same scene as a_dark_red_eye_in_signed_noise_is_still_corrected, pupil [r, 0.1r, 0.1r] plus noise sigma, V19, colour NR 100, full linear() with NR and clamp. The numbers are the residual (r - g) inside 6 px as a share of the uncorrected red excess, main -> branch:
   - r 0.012, sigma 0.004: 9.1 % -> 15.1 %
   - r 0.015, sigma 0.006: 18.6 % -> 28.1 %
   - r 0.020, sigma 0.006: 11.3 % -> 14.1 %
   - r 0.030, sigma 0.010: 42.2 % -> 46.5 %
   - r 0.060, sigma 0.003: 0.1 % -> 0.1 % (the branch's own test case)
   So the residual red goes up by 1.25 to 1.65 times. In absolute terms that is 0.0003 to 0.0005 linear. After the +2 to +3 EV a dark photo usually gets, that is a few 8-bit levels of red tint left in the pupil. The branch's guard test cannot see it, because its pupil (0.06, sigma 0.003) stands 20 sigma above the noise.
   Fix: the deeper cause is that the gate divides by red alone, so a red at noise level can score anything. A noise-aware floor does not penalise real pupils: for example, divide by max(r, k * the plan's measured noise at black), using black_noise, which lin_cpu already receives, or require red above that floor. This keeps main's one-sided rival = max(g, b) and settles the issue's pixel (r 0.001, far under the floor). The fix needs the noise measured whenever red eye is present, not only with spots (lib.rs:952 filters it to spots today, per the linear() helper's assertion). If the maintainer accepts the trade-off instead, then the What's New line ("Red pupils, in dark photos too, are corrected as before"), the PR body and the doc comment must say that very dark pupils keep a little more red. Either way, add a guard test with a pupil a few sigma above black that compares main's correction with the change's (a relation, not a value).

2. Cached renders go stale; the cited precedent is wrong (low).
   crates/engine/src/media/source.rs:3 says "Bump when the pipeline's output changes, to invalidate cached thumbnails". This change alters output for every V19-or-later raw that has a red-eye correction and colour NR on. Signed NR turns on with colour NR (lib.rs:753), which raws have by default. Those photos' cached thumbnails and previews keep the old pixels, while a fresh loupe render or an export shows the new ones.
   The PR says no bump, because "the earlier fix to process 19's signed samples (luminance noise reduction's guide) landed the same way". But 667fd2b1a was a commit inside V19's own branch (fix/840-colour-nr, merged by 71f8d0c04) before V19 shipped. V19 is in v0.23.0 and v0.24.0. The comparable in-place bug fix on released processes, #6567 (a moved-in curve end), raised the cache version to 101.
   Landing in place without a new process is fine under docs/process-versions.md "The rule" (a bug fix with near-black output), and the V19 row edit is right. But RENDER_CACHE_VERSION should go to 106 with a doc line, and the PR's precedent sentence should be dropped.

## Nits

- redeye.rs:168-172, the doc comment, process-versions V19 row and PR body: "a channel below zero is noise" is not always so. The source keeps negative channels from the camera matrix since #2278 (cache 85), and with signed NR they reach red eye un-clamped. A saturated red outside the working gamut is a real colour with a negative green. For example, a pupil [0.2, -0.12, 0.0] now scores 0.4 (partial correction) where main corrected it fully. That is rare for real eyes, but the wording should say "below zero (noise, or a colour outside the working gamut)", or the floor in finding 1 makes the point moot.
- The commit message says "On nonnegative pixels, which is every pixel on processes before V19". It is also every pixel on V19+ without colour NR, and on non-raws. That is true but incomplete; the PR body says it better.
- The commute test's comment (tests_signed_retouch.rs:153) now describes a behaviour the test no longer exercises (that test still compares the clamp orders on its scene). Fine, but it reads as if the exception remains.

## Out-of-scope follow-ups

- Pupil search on noisy or signed data: crates/pipeline/src/redeye.rs:127 (detect_in on main). It scores redness per source pixel, so near-black noise can be taken for a pupil, and its share denominator r + g + b + 1e-6 can be near zero or negative on signed sources. The fix report already lists this; it agrees with finding 1 that a noise floor is the missing piece. Scenario: red eye placed over a dark patch of pure noise reports found, radius about 7 px in a 256 px frame (per the fix report; not rerun here).
- Pet eye on signed samples: redeye.rs:186 and map.wgsl:246 blend toward min(lum, 0.04), which is negative for a negative-luminance pixel. It is clamped later and harmless today; worth one line in the V19 row if the floor is added.

## Other checks against the brief and REVIEW.md

- Callers: eye_pixel and redeye_k are the only red gates. redeye::apply is called once (lib.rs:954), and the GPU runs redeye_k in the same pre-NR place. App, CLI, MCP and web all render through these, and no other copy of the gate exists (grep). Process V1 to V18 and non-raws are bit-identical, because white_balance clamps (local.rs:63) before red eye.
- CPU vs GPU: identical formula. SDR/HDR and output spaces: red eye is scene-linear before NR, so it is unaffected by them. Cost: two abs per pixel inside eye discs only.
- Platforms, volumes and web: no platform code. Wasm type-check of pipeline and gpu passes.
- Versions: no process number, so there is no clash. A cache bump would take 106 (main is at 105). That is a note only.
- Tests: assert relations; no shared state or ids, so they are safe at RUST_TEST_THREADS=2. The GPU test skips through gpu() -> testkit skip! without an adapter.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the new text, English only. The What's New entry is a user-visible fix, so it is allowed. AGENTS.md has no process or cache rule of its own, as the fix report says. The repo's rules are docs/process-versions.md and the RENDER_CACHE_VERSION doc line.

## Checks run (RUST_TEST_THREADS=2)

- cargo fmt --all --check: passed.
- cargo clippy -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings: passed. The workspace-wide clippy was not run (it carries the known ui-egui drop_non_drop errors).
- cargo test -p lightcraft-pipeline --lib: 639 passed, 3 ignored.
- With redeye.rs reverted to main: signed_near_black_is_not_red fails (the issue's pixel is changed), which confirms the claim.
- lightcraft-gpu --test it red_eye with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 on llvmpipe (Vulkan): 2 passed, signed ring max 0 LSB. With map.wgsl reverted: red_eye_on_signed_samples_matches fails (max 58 LSB), which confirms the claim. The rest of the gpu suite was not run.
- cargo check --target wasm32-unknown-unknown -p lightcraft-pipeline -p lightcraft-gpu: passed. The full cargo xtask wasm was not run: the wasm target was missing at first, and only these two crates were checked after installing it.
- The finding 1 measurement: a scratch test, run on the branch and with main's redeye.rs, then removed.
- Not run: the lightcraft-ui-egui suite (the diff has no ui-egui code apart from What's New text), a real GPU, the Windows leg, xtask layers, assets, parity and roots.

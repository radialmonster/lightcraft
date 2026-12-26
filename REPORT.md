# PR #5563 round c1 (branch claude/5563-c1)

Head: d033197fb564bb64f872e973d1fdee27131d8bbc
Base: PR head 7435624fa42651130f87a4bf0fc9e2792b522f06, merged with upstream/main 2c204b43b (merge commit 40a832fd2), then one fix commit d033197fb.

## Merge (40a832fd2)
Conflicts in settings.rs, finish.rs, finish.wgsl, params.rs, tests_grain.rs and process-versions.md. Resolved mechanically: V29 placed between main's V28 and V30, the HDR Whites shaping applied on main's new V28 monotone chroma path too (the shaped luminance feeds monotone_chroma on CPU and GPU), both GPU params kept, main's docs kept. This state still has the bug of thread 1 (V30/V31 pick up the shaping); the fix commit settles it.

## Fix (d033197fb)
- Root cause (thread 1): the feature was gated on `process >= V29`, a number below main's shipped V30 and V31, so existing V30/V31 HDR edits with nonzero Whites would change. The feature is now process V40 (the brief's number; 32 to 39 are other open PRs and render as V31). 29 names no process again and renders as V28. Gate `>= Process::V40`; every exhaustive match lists V40 with V31.
- Thread 2: new test for a saturated red whose largest channel tones past SDR white while luminance stays below it, with an imported per-channel profile curve (camera_tone_rgb). Intended response (as the docs already said: each channel's tone takes the same shaping): Whites +/-100 raises/lowers the channel above white, stays at or below the peak, keeps channel order and finite non-negative values; V40 at Whites 0 equals V31; on the luminance tone map the same pixel is unchanged by Whites. GPU equivalence: the same Whites cases added to `profile_tone_curve_per_channel` via check_hdr.
- Docs: process-versions.md rows for V29 (none), V32 to V39 (reserved), V40 (latest, with the per-channel and V28 notes), changelog row; parity-checklist revision note says V40.

## Tests
- `whites_moves_hdr_highlights_on_v40` now also checks V28, V30 and V31 with Whites +100 keep the headroom. Reverted gate to `>= V30` (the merged behaviour): fails with "V30"; passes with the fix.
- `hdr_whites_on_a_per_channel_profile_curve_shapes_the_channel_above_white` (new, pipeline): passes. It documents intended behaviour already in the PR; it is a coverage test, not a regression test, so it does not fail without the fix.
- tests_process `pending_process_numbers...`: now 29 -> V28, 32/35/39 -> V31, 40 -> V40.
- Other existing V29 tests and GPU cases moved to V40 and compared against V31.

## Checks
Ran: cargo fmt; cargo clippy -D warnings --all-targets for lightcraft-develop, -pipeline, -gpu (clean); cargo check --workspace --all-targets (on the merge); lib tests lightcraft-pipeline (644 passed, 3 ignored) and lightcraft-develop (104 passed); gpu `it` filtered tests compiled and ran, but every GPU case SKIPPED here (no GPU adapter), so CPU/GPU parity of the new cases is unverified.
cargo xtask parity ran once and printed no error (exit code not captured; a rerun timed out). cargo xtask wasm did NOT run: the wasm32-unknown-unknown target is not installed here (every crate failed to compile for it).
Not run: full `cargo xtask ci`, ui-egui suite, engine/catalog suites, GPU equivalence on real hardware.

## Thread replies
- PRRT_kwDOU1ac_M7JDhfd: Fixed. Merged current main and moved the feature to a fresh process V40 (32 to 39 are claimed by other open PRs and render as V31); 29 renders as V28 again. V28, V30 and V31 with Whites set now keep their HDR render, checked in whites_moves_hdr_highlights_on_v40 (fails with the old gate).
- PRRT_kwDOU1ac_M7JDhfh: Added. A saturated red whose red channel crosses white while luminance stays below it, with an imported per-channel profile curve: Whites moves that channel's headroom (as the per-channel curve itself acts), keeps channel order and the peak, and the luminance path is unchanged. Same cases added to the GPU parity test (not run here: no GPU adapter).

## PR title and body
Title: Process V40: let Whites shape HDR highlights above SDR white

Body:
Fixes #5507

Whites now shapes HDR highlights between SDR white and the render peak, in a new process V40. For luminance between SDR white and the peak, with `t` the fraction of that interval and `w` Whites / 100, CPU and GPU map `t` to `t + w*t*(1-t)` before highlight desaturation: both ends stay fixed and tones stay ordered. Where the tone applies per channel (the fitted default curve, an imported profile curve) each channel takes the same shaping, so a saturated colour with one channel above white gains or loses saturation there while keeping its channel order. Where V28 bounds camera chroma along a colour ray, the shaped luminance goes into that bound. SDR renders are unchanged and Apple ProRAW keeps its own chain.

Process numbers: V1 to V31 render as before, including V30 and V31 HDR edits with Whites set. 29 names no process and renders as V28; 32 to 39 are claimed by other open pull requests and render as V31.

Tests: synthetic HDR renders in `crates/pipeline/src/tests_hdr.rs` (response, tone order, ProRAW unchanged, older processes unchanged, per-channel profile curve), process-number handling in `crates/develop/src/tests_process.rs`, and CPU/GPU float equivalence in `crates/gpu/tests/it/equivalence.rs`.

## Follow-ups
None found.

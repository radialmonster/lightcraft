Reviewed: f9a5c27ee37884efd4b55d688469c82d82ba23cd
Verdict: CLEAN

Review of pull request #5563 (Whites shapes HDR highlights, process V40) as a whole at claude/5563-d1, against its merge base with upstream main (03aa29a7b; current upstream main 982ae3b5c still has V37 as the latest, so 40 is free).

Neighbour list (mine, made before reading the author's report)
- Process registry: enum, ALL, LATEST, version(), from-number fallback (preceding shipped process), is_known / is_outdated, docs that list unassigned numbers (settings.rs doc comments, process-versions.md, parity-checklist.md, whats-new.md).
- Every exhaustive match on Process (finish.rs grain and base_tone, tests_grain.rs) and every ">= Vn" gate (V40 must inherit V37 and earlier behaviour: local.rs chroma weighting, light_v3, curve_stage, etc.).
- CPU tone paths in finish.rs: luminance_tone (plain luminance scaling, V28 monotone_chroma bound, per-channel rgb_tone for the fitted default curve and imported profile curve), finish_sdr_rows fast path, ProRAW chain (proraw_tone), deep float outputs (F32Hdr, F32Linear, U16), SDR rendition of an HDR edit (settings_for -> sdr_rendition, peak 1).
- GPU: params.rs uniform block layout (new field shifts later offsets), finish.wgsl main luminance path, rgb_tone, monotone_chroma, proraw_tone (tone_apply for the Highlights context, must stay unshaped).
- Consumers of the HDR render: HDR histogram, Visualize HDR overlay, HDR export / gain maps (all take the F32Hdr render, so they see the same shaping).
- Settings input: Light section eye off (effective()), NaN / out-of-range Whites from files, MCP or control channel, local mask Whites.
- Engine: Update to Current Process, Reset, new photos (ProcessVersion::LATEST), copy/paste/sync/presets/XMP carry the number; an older build opening a V40 photo (renders as its newest, keeps the wire value); render and thumbnail cache keys (resolved process in the key).
- Web: wasm uses the same pipeline and shaders; the worker wire carries DevelopSettings only.
Compared with the author's list: same places; nothing with a real scenario is missing from theirs.

Regression pass (every changed condition, lookup, default or message in code main has)
- Process::LATEST V37 -> V40: new photos, Reset and Update to Current Process now write 40; photos on 37 now count as outdated (Update enabled, "already on the current process (version 40)" message). Intended by the issue.
- ProcessVersion(n).process(): 38 and 39 render as V37 on main (newest known) and here (preceding shipped); same. 40 and above render as V37 on main, as V40 here; intended. 1 to 37 unchanged.
- base_tone and grain matches: V40 takes V37's arm; old processes unchanged.
- FinishParams::hdr_whites is 0.0 unless process >= V40, HDR peak > 1 and not ProRAW; shape_headroom returns its input unchanged when whites == 0.0 (CPU and WGSL), so every process up to 39 computes the same values on every path (luminance, chroma bound, per-channel, SDR fast path, ProRAW). Per the author's probe, main and branch builds give identical bytes for 1 to 39; I confirmed the identity by reading and by stored_process_numbers_render_with_a_known_process, but did not rerun a main-vs-branch byte probe.
- GPU uniform block: HDR_WHITES is inserted before MONOTONE_CHROMA, shifting later offsets; the generated constants follow FIELDS, and the equivalence suite for old processes (V18 to V37 cases, SDR and HDR, all output spaces) passes on llvmpipe.
- SDR renders, the SDR rendition of an HDR edit, F32Linear and U16 outputs: peak is 1, hdr_whites 0, unchanged for V40 too (tested).
- ProRAW in V40: unchanged against V37 (tested).
- Docs: V29 changes from "reserved by #5563" to "names no process"; new rows V32-V36 (none -> V31), V38/V39 (none -> V37), V40 latest; V37 no longer "the latest". All true against the code.

Findings
None.

Root cause
- Feature cause (#5507): Whites lives in the V18 curve stage, whose fitted curve covers 0 to 1 and passes values above SDR white with unit slope, and the HDR tone map takes no Whites term, so nothing read Whites between SDR white and the peak. The fix adds the missing operator at the one place every non-ProRAW HDR path passes (the tone output, before highlight desaturation and the chroma bound), CPU and GPU alike, gated by process. It is not a caller-side special case: I checked the paths that could bypass it (finish_sdr_rows, the chroma bound, the per-channel curve, proraw_tone's context tone, LUT bakes) and only ProRAW, deliberately excluded, does.
- Merge cause (newest commits): V40 was based on V31 and the fallback docs/tests named 32 to 39, while main shipped V37. The author's fix rebases V40 on V37 everywhere and keeps the expected fallback derived from Process::ALL rather than a hand list; the remaining hand-written prose is consistent. The recurring renumbering comes from how numbers are allocated, not from this code; that is a process follow-up, not a symptom fix here.
- Half-right probes I ran (all failed as they should, then restored): GPU rgb_tone without shaping -> profile_tone_curve_per_channel fails (mean 24.96 steps); GPU luminance path without shaping -> curve_stage_matches and hdr_float_render_matches fail (mean 27.9 / 15.8 steps); CPU rgb_tone without shaping -> hdr_whites_on_a_per_channel_profile_curve_shapes_the_channel_above_white fails.

Nits
- docs/process-versions.md history dates the V40 line 2026-12-26 while the parity-checklist line says 2026-12-27.
- New prose in the V40 row of docs/process-versions.md:44 and in docs/whats-new.md names another vendor's format brand (ProRAW); main's docs use it throughout, so this follows existing wording.
- The peak > 1.0 term in the hdr_whites gate (crates/pipeline/src/finish.rs:541) is redundant with shape_headroom's own o >= peak exit; harmless.

Out-of-scope follow-ups
- Local mask Whites on an HDR edit still leaves the headroom alone (crates/pipeline/src/local.rs; untouched here): a mask with Whites +100 on a bright sky in HDR changes only up to SDR white. Same on main.
- Visual check of the joint at SDR white: curve-stage Whites below 1 and shape_headroom's slope 1+w above it meet with a possible change of slope (monotone; the maintainer's open visual decision).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --lib --tests -D warnings: clean.
- lightcraft-develop lib tests filtered "process": 9 passed.
- lightcraft-pipeline lib tests filtered "hdr", "process", "grain": 56 passed.
- lightcraft-gpu --test it filtered "equivalence" with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 63 passed on a software adapter, llvmpipe (LLVM 20.1.2, Vulkan); V40 cases max 0.004 HDR steps. No hardware GPU.
- The three revert probes above.
- cargo xtask layers: OK. cargo xtask parity: OK.
RUST_TEST_THREADS=2 throughout.

Checks not run
- cargo xtask wasm (the author reports it OK), full pipeline/engine/ui-egui/mcp suites, cargo xtask ci, a main-vs-branch byte probe of my own, hardware GPU.

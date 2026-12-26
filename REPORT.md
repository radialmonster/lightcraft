Review of claude/6077-fix at 5be3bb94b (one commit on upstream/main 47d9fef1b), issue #6077

Verdict: NOT CLEAN

Findings, by severity

1. High: a table wider than the output now clips out-of-table colours per channel in HDR, so even a do-nothing table changes the render and HDR no longer matches SDR.
   Where: crates/pipeline/src/finish.rs, the `signed` branch ahead of `lut_hdr` (about lines 1133-1177 on the branch). The pre-table gamut map is skipped, so the colour reaches `ClipSpace::hold` (crates/pipeline/src/color_table.rs:451). There it is clamped channel by channel to 0..1 of the table's linear RGB. The GPU has the same path in `lut_hold` (finish.wgsl:895), reached through the new `LUT_SIGNED` branch.
   Before, the output's gamut map desaturated the colour towards its luminance first. In the wide-table case the output lies inside the table's space, so `hold` did nothing. Now any working colour outside the table's own space (Rec. 2020 or ProPhoto) gets a hard per-channel clip, which moves both hue and luminance. Such colours are common after Saturation or Vibrance, or with camera matrices on vivid blues and reds.
   How I measured it: a temporary local test, not pushed. Flat source colour, sRGB F32Hdr render, max_ev 2, an identity Clip table built with the test helper `table(33, |c| c, ...)`. I compared each render with the same render without a table:
   - Rec. 2020 identity table, Saturation +100, linear red 0.6/0.02/0.02:
     - no table: 0.595, 0, 0.083
     - V31 with the table: 0.595, 0, 0.083
     - V38 with the table: 1.228, 0, 0.069. A mid red becomes an HDR highlight above SDR white, 15.7 OkLab dE x100.
   - Same table, blue 0.02/0.01/0.6, Saturation +100: no table and V31 give 0, 0, 0. V38 gives 0.043, 0, 0.953 (55 dE x100).
   - Magenta 0.3/0.02/0.8, Saturation +100: 17.8 dE x100.
   - ProPhoto identity table, same three colours: 14.8, 56.4 and 18.6 dE x100.
   - Saturation 0, raw-like colours with one slightly negative component: 0.4 to 1.3 dE with the Rec. 2020 table, up to 0.85 with ProPhoto.
   - The same edit in SDR (F32Linear), V38, same table: 0.595, 0, 0.083. So the HDR and SDR renditions of one photo now differ by roughly 2x on that red.
   That contradicts docs/xmp-interop.md:487 ("a colour in SDR range comes out the same in an HDR render as in an SDR one"), which the branch edits right beside. The branch's own measurement sampled only colours inside the table's space, so it never saw this.
   Root-cause fix: in signed mode, bring the colour into the table's space with the same luminance-preserving map the output uses, instead of `hold`'s per-channel clamp. That is `gamut_map_to` in the table's linear RGB, with the table's luma and the render's peak. Then look the table up, then apply the output's gamut map. Do the same on the GPU with `gamut_scale`/`gamut_apply` on the `LUT_INTO`/`LUT_BACK` matrices plus the table's luma. An identity table then stays a no-op within mapping error. Add a test for that: an identity wide Clip table on an out-of-table colour, V38 HDR, close to the render without a table, and below SDR white close to the SDR rendition.

2. Minor: docs/xmp-interop.md:480-487 is now inconsistent. The edited sentence still ends "so a colour in SDR range comes out the same in an HDR render as in an SDR one". From V38, a colour outside the output's gamut in SDR range takes table-then-map in HDR but map-then-table in SDR. These differ even for colours inside the table's space: the branch's own measurement puts the difference at 2.8 to 3.0 dE on average. The doc should say so, or the SDR order should be reconsidered. The brief kept SDR as it was, so this is a maintainer decision worth stating in the PR.

Checked and fine
- Every non-V38 path is unchanged. `signed` needs process >= 38, peak > 1, no .cube, a Clip table that is not SDR-only, and a baked LUT that exists (p_lut). Otherwise the code uses `mapped` exactly as before. V31 with the same table gave byte-identical results to the no-table and SDR cases above. The GPU only sets LUT_SIGNED inside the LUT block.
- CPU vs GPU, llvmpipe, LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: hdr_float_render_matches passes, including the V38 and the new V31 clip-table cases. Nit: the largest single-sample gap for "colours outside a clipping table's space" is 0.135 steps on V38 against 0.056 on V31. That is within HDR_MAX_STEPS.
- NaN and infinity, CPU only: inf, -inf, NaN, 1e30 and -1e30/1e30 sources through both tables render finite and match V31 to within 0.002, with no panic. `hold` maps non-finite to 0. GPU NaN behaviour is undefined, as before.
- Soft proof and gamut warnings: HDR renders never carry a proof (crates/pipeline/src/lib.rs:1006 and 1202 set proof: None). The proof branch never combines with `signed`. The warnings are still computed from the pre-table colour, as on main.
- Exports against the screen: the loupe and thumbnails always use the SDR rendition (lib.rs:980), so the screen is unaffected. Only HDR exports, the HDR histogram and the HDR-range overlay change. The gain-map export renders both renditions; their divergence is finding 1.
- Cost: the extra decode, map and encode per pixel happens only in HDR renders (exports, the HDR histogram, the HDR-range overlay), never on a slider drag.
- Open PR #6924 (HDR Extend tables in their own encoding, #6078) touches the same LUT step: FIELDS in params.rs, `FinishParams::lut()`, the `match &p_lut` arm in finish.rs and the LUT block in finish.wgsl. The two are logically exclusive (`lut_signed` needs Clip, `lut_extends` needs Extend), so this is a textual conflict only. I know of no other open PR on these lines.
- Hygiene: no CRLF, no scratch files, no unrelated changes. No other vendor names in new prose apart from the pre-existing parity row text. The commit message and PR text match the diff. The process number is noted as moving; not a finding, per the brief.

Out-of-scope follow-ups
- Saturation +100 renders a deep blue black, SDR and HDR, without any table: source 0.02/0.01/0.6, default settings, gives 0, 0, 0 (crates/pipeline/src/finish.rs, gamut map before the output, about line 1118). I saw this on the branch, where that path matches main; I did not re-run it on main.
- `ClipSpace::hold` (crates/pipeline/src/color_table.rs:451) clips per channel on main too, for tables narrower than the output (an sRGB-primaries table in a Rec. 2020 HDR render): same hue and luminance shift for colours outside the table.
- After #6924 lands, Extend tables in HDR still see colours already folded into the output gamut, unlike Clip tables from V38. #6924 also changes how saved edits render without a new process number.

Checks run
- cargo fmt --check: clean.
- clippy -D warnings --all-targets on lightcraft-develop, -pipeline and -gpu: clean.
- Lib tests at RUST_TEST_THREADS=2: lightcraft-develop 103 ok, lightcraft-pipeline 638 ok and 3 ignored.
- The new CPU test fails with the change disabled (signed_clip_lookup forced false): panics at color_table_tests.rs:740.
- lightcraft-gpu integration test hdr_float_render_matches on llvmpipe: 2 ok.
- Probe renders above: a temporary local test, removed afterwards.

Not run
- wasm check: the wasm32 target is not installed here.
- The full gpu suite, and the engine, mcp and ui-egui suites.
- The shader-only revert of the GPU test.
- Any hardware GPU.

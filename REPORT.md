Review of claude/6077-r2 at 6501a7207 (one commit on upstream/main ed55d2f8d, process 39), issue #6077

Verdict: NOT CLEAN (one medium finding; both earlier findings are settled below SDR white)

Earlier findings
1. Settled for colours below the table's white. An identity Rec. 2020 or ProPhoto Clip table on an out-of-table colour after Saturation +100, sRGB HDR, max_ev 2, V39: 0.5 dE and 0.97 dE x100 from the render without a table (red 0.6/0.02/0.02 gives 0.611/0/0.082 against 0.595/0/0.083). Round 1 measured 15.7 to 56 dE. NaN, inf and 1e30 sources render finite on V39 and match V31.
2. Settled. docs/xmp-interop.md and docs/process-versions.md now say that out-of-output colours may differ a little between HDR and SDR from V39, and why.

Findings
1. Medium: above SDR white, V39 still clamps out-of-table colours per channel, and is often further from the render without a table than V31 was.
   Where: crates/pipeline/src/color_table.rs, ClipSpace::fit (gamut_map_to with top = peak) followed by ClipSpace::hold (clamp 0..1). The GPU has the same pair: lut_fit(e, peak) then lut_hold in finish.wgsl (the clips branch of the LUT block).
   Scenario: fit brings the colour into 0..peak of the table's linear RGB, but hold then clamps each channel to 0..1, the table's white. A bright saturated colour keeps a channel between 1 and the peak after fit, so hold still clips it per channel, which is the hue and luminance shift round 1 removed below white. On V31 the colour had already been desaturated in the output's gamut, so the clamp did less. Measured with a temporary local test (not pushed): flat source, sRGB F32Hdr, max_ev 2, identity Clip table, OkLab dE x100 against the render without a table, V31 then V39:
   - Rec. 2020 table, red 2.5/0.05/0.05, Saturation 0: 20.5, then 24.8. Saturation +100: 11.3, then 17.7 (no table 2.355/0/0.337, V31 1.517/0.063/0.346, V39 1.218/0/0.270).
   - ProPhoto table, the same red at Saturation +100: 8.0, then 18.3. Blue 0.1/0.1/3.0 at Saturation 0: 21.5, then 24.9.
   - Green 0.05/2.0/0.05: about the same on both (20 to 27).
   A Clip table clipping above its white is pre-existing and by design. What is new is that from V39 the clipped colour is the unmapped one.
   Root-cause fix: fit to the top that hold clamps to, the table's white (1), not the render's peak. Then hold is a no-op on every fitted colour. Check what gamut_map_to does when the luminance is above that top before relying on it. Use the same top in lut_fit. Add a test: an identity wide Clip table on a bright out-of-table colour, V39 HDR, no further from the render without a table than V31.

Nits
- crates/pipeline/src/finish.rs, about line 1202: fit_into_table and its doc were inserted between lut_hdr's doc comment and lut_hdr. The lines about lut_hdr ("`knees` are where the bake's grid reaches 0 ...", and the paragraph above them) now document fit_into_table, and lut_hdr has no doc. Move fit_into_table above that doc block.
- crates/pipeline/src/color_table.rs, ClipSpace::fit doc, and finish.wgsl lut_fit comment: lines longer than 120 columns.
- Below white, an identity table still leaves up to 0.5 to 1 dE x100, from the bake's coarser grid below 0. The PR states this.

Checked and fine
- Processes before 39 are unchanged. signed needs process >= 39, peak > 1, no .cube and a non-SDR-only Clip table, and on the CPU p_lut, which exists only at Stop::Output. V31 renders in the probe were identical to the render without a table below white, as on main. The GPU sets LUT_SIGNED only inside the LUT block and tests F_LUT too.
- SDR is unchanged: signed is false at peak 1, and the SDR arms use `mapped` as before.
- ClipSpace::luma: Rec. 2020 luminance as weights on the table's RGB. It matches the output's gamut map anchor; out_luma is Rec. 2020's luma in output RGB. The probe shows no luminance drift below white for ProPhoto (D50) either.
- CPU and GPU: the encodings match (encode_hdr/encode_out), and the post-table gamut map uses out_luma/oy and the peak on both. The GPU test adds V31 cases.
- Process numbering: 32 to 38 render as V31 through ProcessVersion::process (the highest known at or below). This only needs the next number if open PRs take 39 first: a note, not a finding.
- Cost: fit is one extra decode, two 3x3 multiplies, a gamut map and an encode per pixel. It runs only for HDR renders with a Clip table (exports, the HDR histogram and overlay), never on an SDR slider drag.
- Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names in new prose. The commit message and PR text match the diff.

Out-of-scope follow-ups
- Clip tables clip all HDR headroom above the table's white, neutrals included (identity Rec. 2020 table, source -1e30/1e30/0.5: 4,4,4 without a table, 1,1,1 with one, V31 and V39). That is ClipSpace::hold, color_table.rs:458 on main. docs/xmp-interop.md:483 says a colour above SDR white "that its space still holds keeps its headroom". Worth checking that this is intended.

Checks run
- cargo fmt --all --check: clean.
- clippy -D warnings --all-targets on lightcraft-develop, -pipeline and -gpu: clean.
- lightcraft-pipeline lib tests at RUST_TEST_THREADS=2: 640 ok, 3 ignored, including my temporary probe test, which I removed afterwards.
- The new identity-table test fails with the CPU fit call removed: "Rec. 2020 identity table on [0.6, 0.02, 0.02]: [1.2275, 0, 0.0692], without a table [0.5947, 0, 0.0832]".
- lightcraft-gpu `it` test hdr_float_render_matches on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1): 2 ok.

Not run
- lightcraft-develop lib tests, and the wasm check: shared code changed, but only in what clippy compiled. The wasm32 target was not tried.
- The shader-only revert of the GPU test. The PR reports that it fails.
- The full gpu, engine, mcp and ui-egui suites. Any hardware GPU.

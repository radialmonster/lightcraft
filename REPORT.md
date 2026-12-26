Review of claude/5563-c1 at d033197fb (merge 40a832fd2 of main 2c204b43b into PR #5563 head 7435624fa, then fix d033197fb)

Verdict: CLEAN

Findings: none.

What was checked
- Processes before 40 render byte-identical to main (CPU). A throwaway probe (not committed) rendered ProcessVersion 1 to 39 on main 2c204b43b and on d033197fb: 4 sources (generic raw, raw with camera curve on luminance, raw with imported per-channel profile curve, JPEG) x 2 images (demo sunset, saturated ramp crossing white) x Whites -100/-40/0/60/100 x SDR, HDR 2 EV, HDR 4 EV x U8, F32Linear, F32Hdr, with Exposure +1 and Highlights -30. 14040 renders, 0 hash differences (8-bit image and float samples bit for bit). So V28, V30 and V31 HDR edits with Whites set keep their render, and 29 and 32 to 39 fall back as documented.
- Gate: finish.rs:524 enables hdr_whites only for process >= V40, peak > 1 and outside ProRAW; below that shape_headroom returns its input unchanged on CPU (finish.rs:1535) and GPU (finish.wgsl:159), so the extra call on the pre-V40 path is an identity. Every exhaustive Process match lists V40 (grain draft/full, base_tone, tests_grain); no other crate matches on Process variants. The GPU param word HDR_WHITES is added to FIELDS and F_* constants are generated from it (ctx.rs:523), so the offsets stay consistent.
- Nothing of main lost in the merge: git diff 2c204b43b d033197fb touches only the PR's 10 files and removes no main code (only the expected reformat of the base_tone match arm, the V29 doc row and one test line changed to info.clone()). Upstream main has moved 20 commits since 2c204b43b, none in develop, pipeline or gpu.
- CPU vs GPU: on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1, Vulkan) curve_stage_matches, hdr_float_render_matches and profile_tone_curve_per_channel pass, including the new V40 Whites cases; the per-channel V40 cases show max difference 0.000.
- Monotone chroma (V28 path): monotone_chroma takes the shaped luminance o; its bound uses peak - o, and shaped o stays in [1, peak] and ordered, so the bound still holds.
- New photos: Process::LATEST is now V40, so new imports, Reset and Update to Current Process write 40; V31 photos updated to 40 change only in HDR renders with Whites set. The web app has no HDR output (apps/lightcraft-web has no peak/HDR path), so web renders of V40 equal V31.
- Revert test: setting the gate back to >= V30 (the merged state) makes whites_moves_hdr_highlights_on_v40 fail at tests_hdr.rs:371; restored, it passes.
- Hygiene: no CRLF, no whitespace errors, no scratch files, no other vendors' names in new prose; commit messages match the diff.

Nits
- docs/parity-checklist.md:833: the revision note is a free paragraph dated 2026-12-12 above the revision table instead of a dated table row (2026-12-26) like every other entry, and the LR-EDIT-LIGHT-WHITES row (line 199) still says nothing about V40 HDR Whites.
- docs/process-versions.md, V40 row: "shapes HDR highlights above SDR white again": no earlier process did this, so "again" misleads; drop it.
- finish.rs:524: a non-finite Whites gives hdr_whites NaN; CPU f32 min/max then return the input, WGSL min/max with NaN is unspecified, so CPU and GPU could differ. JSON cannot carry NaN, so this is defensive only; a whites.is_finite() check like light_v3.rs:36 for Blacks would close it.
- The per-channel profile curve test in tests_hdr.rs is a coverage test, not a regression test (as the fix report says).

Out-of-scope follow-ups
- Local Whites in HDR (unverified question): hdr_whites reads only the global Light Whites (finish.rs:524), so a mask with Whites likely leaves the headroom above SDR white untouched on V40 while global Whites shapes it. Worth confirming and deciding whether masks should follow.

Checks run
- cargo fmt --all -- --check: clean.
- cargo clippy -D warnings --all-targets for lightcraft-develop, lightcraft-pipeline, lightcraft-gpu: clean.
- cargo test lightcraft-develop --lib: 104 passed. lightcraft-pipeline --lib: 644 passed, 3 ignored.
- lightcraft-gpu `it` filtered to the three equivalence tests above on llvmpipe at RUST_TEST_THREADS=2: 4 passed.
- CPU byte-identity probe vs main, and the gate revert test, as above.

Not run
- Full cargo xtask ci, the wasm check (shared code changed: not run here), the remaining GPU equivalence tests, engine, catalog and ui-egui suites, GPU byte-identity against main (only CPU identity and CPU/GPU parity were checked), and a check of open upstream PRs for the 32 to 39 and 40 claims (upstream PR list not reachable from this session).

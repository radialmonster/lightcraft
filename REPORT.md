# Review of claude/6693-color-range at 54c39f87c (#6693)

Verdict: NOT CLEAN

The grain problem is fixed as claimed: the tests fail without the change, CPU and GPU agree, and zoomed windows match the export. But the "pixel as it is, or blurred" rule also selects fine detail of another colour that lies inside or next to the selected colour, on clean photos and in previews. The docs and the PR text say the opposite.

## Findings (most severe first)

1. Thin detail of another colour inside a selected area is now selected, on clean photos too.
   crates/pipeline/src/masks.rs:300-309 (and mask.wgsl kind 3, `min(range_dist(lab), range_dist(soft))`).
   Scenario (measured: a review-only probe in the pipeline crate, no grain, Refine 50, sample from a 192 px render as mask.sampleColor takes it): a blue sky crossed by dark vertical lines (hair, branches, wires) and pale lines (fibres, threads).
   - 6144 x 4096 photo, full-size export, share of each line selected, V31 -> V36: dark 1 px 0.00 -> 1.00, dark 2 px 0.00 -> 1.00, dark 4 px 0.00 -> 0.78, pale 4 px 0.00 -> 1.00, pale 8 px 0.00 -> 0.25.
   - The same photo in a 2560 preview: dark 2 px (about 0.8 preview px) 0.00 -> 1.00, dark 4 px 0.00 -> 0.96.
   - 1536 px photo, full size: dark 1 px 0.00 -> 0.83, pale 1 px 0.00 -> 1.00.
   So "Color Range on the sky, Exposure -1" or "desaturate the backdrop" now also darkens or desaturates the hair, branches and lettering in front of it. On a clean photo V31 selected none of it. The width that gets swallowed is a fixed share of the long edge (sigma 3/2560), so it grows with megapixels: about 11 px sigma on a 60 MP export.
   Root cause: the blurred plane averages across real colour edges, not only grain, and the min() then accepts any pixel whose neighbourhood mean is near the sample. A fix should remove grain without crossing structure. For example, accept the soft distance only where the pixel's deviation from the soft value is within the local noise. That noise can be estimated from the same blur of lab^2 minus soft^2, or from the photo's noise level. Or use an edge-aware smoother (a guided filter on luminance, as Refine Edges already uses) instead of a plain Gaussian. Add a test that a clean thin line of a different colour inside the selected colour stays out at preview and export sizes. The existing thin-line test only checks lines of the sampled colour.

2. A halo outside the edges of the selection, in previews and exports.
   Same code. Scenario (measured, 6144 px, no grain): blue next to a slightly greyer blue that V31 did not select (0.00 everywhere). Under V36, the first 3 px outside the edge are 0.71 selected and the next 3 px 0.24, at full size. A 2560 preview shows the same about 1.3 px rim at 0.77. Next to an already half-selected neighbour (V31 0.80), the rim rises to 1.00 for about 6 px and stays above V31 for about 15 px. Against a strongly different colour (brown), there was no halo. Root cause and fix: as in 1.

3. The docs and the PR text promise the opposite of findings 1 and 2.
   docs/process-versions.md (V36 row): "A Color Range on a clean photo selects about as before".
   docs/whats-new.md: "can select more than it did, mostly in full-size exports". Clean photos and 2560 previews change too (above).
   The PR text says "the grey around it unchanged", which is true only on the flat synthetic photo it uses.
   Fix: say what the rule does to fine detail and edges, or fix 1 and 2 and keep the claim.

4. Cost on the CPU at 60 MP, multiplied by components.
   masks.rs:302-303 builds a full-size OkLab plane and blurs it for every Color Range component, in every mask. Yet the plane does not depend on the samples: it depends only on the image, the exposure gain and the frame.
   Measured (release build, 4 cores, 9504 x 6336 exact export, one Color Range): 2.82 / 3.24 s -> 3.98 / 4.44 s (about +1.2 s). Peak RSS 2.13 GB -> 3.77 GB (+1.65 GB: lab, the blur's two working copies, soft).
   With several Color Range masks the time adds up per component. Each pixel also takes two nearest-sample searches (up to 64 samples each).
   GPU: select_lab plus gaussian's two ping-pong buffers are three 3n buffers more, so about 160 MB extra at a 2560 preview. At 60 MP the 3n image buffer already exceeds common binding limits, as on main.
   Fix: compute the soft plane once per render (keyed like the alpha cache: image key, ev, geo) and share it across components and masks. Skip the second search where the raw distance already gives full selection.

## Nits
- docs/parity-checklist.md and docs/process-versions.md describe 32 to 35 as "reserved by open pull requests". Open PRs #6917 and #3664 both claim V35, which is not this branch's problem. No open PR claims 36.
- mask.wgsl: the new range_dist and select_lab are placed between finalize's doc comment ("Finish mask plane P[2]...") and finalize. That comment now sits above range_dist.

## Out of scope follow-ups
- Point Color (crates/pipeline/src/colorops.rs, Overlay::PointColorRange) compares each output pixel with a sampled colour. It likely has the same size dependence on grainy photos. Not measured.
- Luminance Range (masks.rs ColorRange's sibling arm, log_l per pixel) has the same per-pixel comparison. Its 12 EV feathers make it mild. Not measured.

## Checks
Ran:
- cargo fmt --all --check: clean.
- git diff --check: no whitespace errors and no CRLF.
- clippy -D warnings --all-targets on lightcraft-develop, -pipeline, -gpu: clean.
- Lib tests of develop (103 passed) and pipeline (639 passed, 3 ignored), RUST_TEST_THREADS=2.
- The new pipeline grain test, with color_range_grain_free forced to false: fails (1:1 0.42), as stated. The thin-line test passes either way, as stated.
- gpu it tests matching color_range and mask on llvmpipe (5 passed, including the new CPU/GPU test).
- wasm32 cargo check of develop, pipeline and gpu: OK.
- Searched open PRs for process number clashes.
- Probes for findings 1, 2 and 4: a temporary test module, removed afterwards.

Not run:
- cargo xtask ci, the full wasm build, engine/ui-egui/mcp suites.
- A hardware GPU, and GPU memory at 60 MP.
- The app and screenshots.
- Windows and macOS.
- Real photos (all scenes were synthetic).

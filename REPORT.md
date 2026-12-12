LaneB review of seven LightCraft PRs

I read and rechecked all 10 unresolved GraphQL threads, including the suggestions. Nine findings are fixed on six new radialmonster/lightcraft scratch branches. One was already fixed. I verified the remote heads. No PR branch was changed and no replies were posted.

Upstream base for all seven is f888da8e13f2d09be1824198a5b5868cb3c1b1a2. Each new head is one commit directly above the listed PR head. The standalone report is on scratch/report-laneB.

PR #5558 — Anchor black subtraction to the active area

PRRT_kwDOU1ac_M7DPnd0 — crates/raw/src/wb_estimate.rs:115
Already fixed at PR head 118dc5ee0eb0a0fcd5cd6f9aa42ffdf0a0aa5135. No new branch.

Both estimators now subtract the active origin for the repeating black pattern. The odd-origin test uses a different crop origin and verifies gains of 2, 1 and 4 on both paths. PASS raw, 265 passed, 0 ignored. Part of #1273.

Reply
Fixed in 118dc5ee0: Both estimators use active-relative black levels and sensor-relative CFA coordinates. The odd-origin regression covers both paths.

PR #5562 — Reject incomplete Find Missing worker stamps

Base 7fc281545b4d2da3951c750ad0bd0306bdead410
scratch/crfix-lightcraft-5562 at ad06f015f025077f584238b765049b1821e35c91

PRRT_kwDOU1ac_M7DQD-b — crates/engine/src/cmd/missing.rs:620
Valid, fixed. Removing snapshotLibrary bypassed the originating-library check. The regression failed on that omission and now checks both missing fields, unchanged catalog revision and legacy input. PASS engine, 2,531 passed, 14 ignored. Part of #5539.

Reply
Fixed in ad06f015f: Worker plans now require both valid snapshot stamps if either is present. Legacy lists without either stamp still work.

PR #5567 — Preserve B&W band hue through desaturation

Base bbd8b104d6dd83a6d7c75c4378030d98113a35d7
scratch/crfix-lightcraft-5567 at c648ab45bfd5ecacfb58f8eb46430cf68b654c8e

PRRT_kwDOU1ac_M7DQpck — crates/pipeline/src/finish.rs:688
Valid, fixed. Recovering hue from neutral RGB changed one patch’s band weights from 0.946/0.054 to 0.185/0.815. The probe now carries OkLCh through the mix boundary and uses a circular mean when the sampled chroma vanishes. Global, local and combined desaturation and all eight renderer bands are covered. PASS pipeline, 374 passed, 3 ignored. Part of #5506.

Reply
Fixed in c648ab45b: The B&W probe retains the pre-mix hue at zero chroma, including local hue rotation. Regression tests compare the sampled bands with the shared renderer.

PR #5568 — Reject oversized export tables early and isolate GPU tests

Base b5bdeb1836a9c4e4e75db873da7836eed7989d10
scratch/crfix-lightcraft-5568 at 68bca65d371f3f5baccacac5fcaa6026f2b44d71

PRRT_kwDOU1ac_M7DQ0mi — crates/gpu/src/render.rs:1125
Valid, fixed. A forced 1 MiB limit triggered one full CPU preparation before rejection. The test now observes zero for oversized grain tables and one when the binding fits.

Reply
Fixed in 68bca65d3: Banded export binds the actual finish tables before CPU preparation and fills in airlight afterward. Oversized tables now fall back before the filters run.

PRRT_kwDOU1ac_M7DQ0ml — crates/gpu/src/render.rs:2016
Valid, fixed. Ending a sibling guard between the baseline and assertion reproduced the count failure.

Reply
Fixed in 68bca65d3: The budget test exercises the same guard with a private counter and verifies exactly two live guards and zero after drop.

PRRT_kwDOU1ac_M7DQ0mr — crates/gpu/tests/it/equivalence.rs:1547
Valid, fixed. Interposing another fallback before the diagnostic read broke the black-result assertion. The standalone test binary preserves both per-call and process-wide checks. PASS software GPU, 104 passed, 10 ignored, including storage-band equivalence. Part of #2881.

Reply
Fixed in 68bca65d3: The fallback diagnostic test now runs in its own process, so parallel equivalence renders cannot overwrite its last-fallback reason.

PR #5569 — Check nested text in the Recently Deleted dialog

Base b5d1b37f2fa7656577fedfc3510e723c03950530
scratch/crfix-lightcraft-5569 at e7224f0963cffa0cc85e8bb58621bdd6e8bb26e8

PRRT_kwDOU1ac_M7DRN9Z — crates/ui-egui/src/tests/panels.rs:3168
Valid, fixed by inspection. The old helper only matched top-level Text. The existing painted_text reader also traverses Vec and PaintChunk. Both assertions remain. PASS UI test-target compilation. UI tests were not run under the lane memory rule. Part of #5525.

Reply
Fixed in e7224f096: Both dialog assertions now use the recursive painted_text reader, including text nested in paint chunks and vectors.

PR #5572 — Preserve empty Auto input

Base fcff35bfb6854f8626f60aca29f3f1a5ccbc8d8e
scratch/crfix-lightcraft-5572 at ab261677df5158ba15b2047bcae236a855e421d4

PRRT_kwDOU1ac_M7DRefq — crates/pipeline/src/auto.rs:15
Valid, fixed. Resampling invented a black pixel and returned −17.46 EV instead of no measurement. Empty inputs now bypass fit. The regression checks 0×0, 0×5 and 5×0 for scene mean, tone and B&W. PASS pipeline, 382 passed, 3 ignored. Part of #5380.

Reply
Fixed in ab261677d: Empty sources bypass proxy resampling, preserving the absent scene mean, zero exposure and unchanged B&W estimate.

PR #5573 — Keep album selection and Auto Sync coherent during Redo

Base 0cfb25d0743179eddf6000220f3de107c4234408
scratch/crfix-lightcraft-5573 at 2905a4fda81581f7ee8d52080d8a2d441e243af7

PRRT_kwDOU1ac_M7DRlyG — crates/engine/src/cmd/library/selection.rs:50
Valid, fixed. Removing the only visible stack top left an empty selection despite a visible survivor. The regression covers removal, Undo and Redo.

Reply
Fixed in 2905a4fda: Selection still prefers the next or previous visible neighbor, then falls back to the first currently visible photo when a stack reveals a new member.

PRRT_kwDOU1ac_M7DRlyN — crates/engine/src/lib.rs:1283
Valid, fixed. Redo switched the active photo before committing the drag, leaving the second photo at 0 EV instead of +0.5 EV. The regression also checks that Undo separates the removal and exposure edit. PASS engine, 2,534 passed, 14 ignored. Part of #5538.

Reply
Fixed in 2905a4fda: Album Redo holds the entry aside while finishing the drag against the original Auto Sync selection and restores the entry if that commit fails.

Checks and limits

PASS 6,190 tests across six crate runs, 44 ignored, 0 failed. Engine runs used CPU. GPU tests enabled software rendering. PASS workspace check, formatting and diff checks on all seven heads. PASS strict all-target Clippy on six heads and strict UI library Clippy on #5569.

FAIL #5569 strict all-target Clippy reported 19 drop_non_drop errors in five test files unchanged from upstream. PASS with only that lint allowed. A separate UI check overlapped a checkout and was discarded. The clean library and test-target checks passed. The dialog behavior remains unverified at runtime.

PASS final upstream fetch, six rebases, atomic push and remote SHA verification. No duplicate fix surfaced in open or closed searches across both repositories. Related merged #5386 and #5481 concern matching priority and worker dispatch. Neither validates paired stamps. I skipped the previously flagged #1284 and craft-libs scratch/asshot-wb-1273. Only synthetic fixtures were used for the new regressions.

The pinned renderer exposes final RGB, so the B&W probe mirrors its pre-mix arithmetic. Keep the band comparison when updating that dependency. GPU results cover the cloud software adapter. Hardware-specific behavior remains unverified.

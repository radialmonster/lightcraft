LaneE review of storytold/lightcraft #2677

Pushed and verified radialmonster/lightcraft scratch/issue-2677.
Head 0c4ab0464ce55fb7c9481b38afa548a812b4a46b
Base f888da8e13f2d09be1824198a5b5868cb3c1b1a2
Reviewed a655c38b6. Report branch scratch/report-laneE contains REPORT.md alone.

Verdict

Keep the branch’s inversion ordering. I fixed two additional bugs and added regression coverage. The only full-suite failure was an unrelated GPU export limit.

The original mask had one final inversion flag. Adding coverage c to an inverted selection a produced 1−max(a,c), so painting could shrink the selection. The reviewed branch records how many components existed at each inversion when another shape is appended. CPU evaluate_one and GPU masks complement the accumulated coverage at those boundaries. For visible coverage v = 1−a, Add computes max(v,c), Subtract computes v×(1−c), and Intersect computes v×c. Refine and Amount still run once. Adding a brush creates a new component through the same path. Painting into an existing brush edits that component in place.

No migration or process-version bump is needed. Old settings default to no internal inversions, keep the original final inversion, and omit the empty field on save. The fractional tests checked the old result exactly before appending. Older clients can ignore the new field and misrender newly grouped masks. XMP coverage is for native lc:settings. Foreign editors were not tested.

Review fixes

• crates/engine/src/cmd/masks.rs, shape_from. An inverted radial passed to mask.addComponent set both the radial and component flags, cancelling inversion. The test failed for Add before the fix. The command now stores inversion once on the component. Standalone radial creation and previously saved flags retain their behavior. All three operations match a separate component-invert command.

• crates/develop/src/settings.rs, lib.rs and presets.rs. A one-shape preset with boundaries [0,1,2] appeared normal until Add activated boundary 1 and flipped the old shape. The regression failed before the fix. External settings and preset import now retain only boundaries strictly inside the component list, before preset deduplication.

Checks

• PASS 8/8 focused tests, including undo, duplicate/delete, nested preset reapplication and exact XMP recovery after deleting the test library.
• PASS 288 fractional combinations over 64 pixels each, varying both operations, three component inversions and two whole-mask inversions.
• PASS 6/6 CPU versus software Vulkan comparisons with brush, luminance and color ranges, refinement and partial amount. Maximum difference was one 8-bit step on llvmpipe.
• FAIL combined crate tests, 3,073 passed, 1 failed, 27 ignored. Develop 70/0/0, engine 2,527/1/14, GPU 103/0/10, pipeline 373/0/3 in passed/failed/ignored order.
• FAIL engine export_falls_back_to_the_cpu_when_gpu_work_is_lost at export.rs:481, also reproduced in isolation before the radial fix. The 4000×6000 export needs 275 MiB buffers on a 128 MiB adapter. Fallback precedes the injected fault. #5568 addresses oversized export separately.
• PASS cargo fmt --check, Clippy all targets with -D warnings for all four crates, cargo check --workspace, git diff --check, upstream rebase and remote head verification. No ui-egui tests. I cancelled a redundant SAM-only test filter after dropping the overlapping worker change. No SAM inference or hardware GPU testing.

Duplicates and overlap

Searched both repositories across open and closed work. No open duplicate of #2677. Closed #2863 reversed later operations under a global inversion, which would reinterpret existing multi-component masks. Its author closed it to reduce the queue during refactoring. No provenance exclusions applied to the reviewed items. #3854 concerns the first component, and #1817, #3862 and #3866 concern imported inversion flags.

Screened 700 open LightCraft PRs and ran git merge-tree against all 168 heads sharing paths. I also simulated both sides on current main, favoring main for pre-existing conflicts. Four pairs still had textual conflicts in that simulation.

• Interacting #955. Explicit brush and range targeting and component moves must preserve inversion grouping. Its picker work covers the separate first-range targeting issue.
• Interacting #1147 and #1390. Include inverted_prefixes in alpha and refinement cache keys and keep the intermediate complement in cached and windowed evaluation. Otherwise different selections can share a cached result.
• Interacting #4531. Its waiting subject component uses a direct push and must go through append_component. #4531 and #3702 already forward the invert flag through deferred prompt results. I left that separate worker fix to them. Current main can still lose explicit component inversion on deferred prompts.
• Interacting #1226. Preserve boundary validation and equality when combining its preset parsing changes. Its control-protocol.md insertion also conflicts.
• Textual only #5174 in presets.rs, keep parse logging followed by validation. #2111 in tests/xmp.rs, retain both curve and nested-mask setup. #2358 in control-protocol.md, retain both People and inversion guidance. Rebase after whichever merges first.
• No behavioral overlap in the related command, model and render changes in #4053, #4455, #3874, #3109, #2950, #5011 or #5580. Other command registry edits in #4866, #4498, #4357, #4103, #4100, #4099, #3872, #3616, #3092, #3091, #2390 and #1916 affect separate commands.

Workspace note

To make build space I removed generated sample intermediates and evicted 109 hash-verified CC0 downloads from prior tasks. Their URLs and hashes are in ~/rev2677/downloads. No sample files were committed.

Draft PR title

Combine new mask components with the visible inverted selection

Draft PR body

Adding a component after Duplicate and Invert could shrink the selection because inversion ran after the new operation. The mask now records where each inversion occurred. CPU and GPU apply it before combining the next component. Existing masks keep final inversion. Radial component inversion is applied once, and imported boundaries outside the saved component list are discarded.

Tests cover fractional Add, Subtract and Intersect, brush and range masks, undo, preset reuse, native XMP recovery and CPU/GPU agreement. The only suite failure was the existing oversized export fault test on a 128 MiB software adapter.

Fixes #2677

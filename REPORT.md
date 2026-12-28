Reviewed: 1d330fa27ba74a604d1c7fc7dd6b624711ccd278
Verdict: CLEAN

Review of PR #5582, one commit 1d330fa27 on f2b92113c (reviewed CLEAN in d9-review), against thread PRRT_kwDOU1ac_M7Jf8-z (2026-12-28, rename lost when a stroke continues).

Root cause
`Mask::take_back_live` (settings.rs:2261-2268) removes a brush whose `from_stroke` flag is set once its strokes are taken back, and `brush_for_stroke_mut` (settings.rs:2193-2197) limits such a brush to strokes of its own intent. The "rename" arm of `mask.component` (cmd/masks.rs) set the name but left `from_stroke` set, while "invert" and "op" cleared it, so a named brush was still treated as provisional. The commit clears the flag in one shared arm for all three user choices, which removes the cause (the flag stays wrong after a user choice) rather than special-casing the take-back; every rename goes through this command (UI masking.rs:591, CLI/control/MCP by id), so there is no second path.

Neighbour list (mine)
- mask.component invert/op: same behaviour, now in the shared arm (old/new identical: flip or set, then clear flag; missing op still errors before the clear, so a refused op doesn't change the flag).
- rename with an empty name: clears the name and now also clears from_stroke (differs from base; intended per the report, an explicit choice).
- rename by UI (masking.rs:587-592): only sent on commit and when the name changed.
- duplicate/delete arms: unchanged.
- Undo: from_stroke is part of the develop snapshot the edit records; undo restores both name and flag.
- Continuation as erase after rename: the brush is the user's, so brush_for_stroke_mut takes it (stored = erase); take_back_live leaves the emptied brush in place; the test checks one brush, op Add, one 3-point stroke.
- Catalog/XMP/presets/copy-paste/sync, CPU/GPU, web: field stored as is, no format or render change. No signature/type change, so no cfg(windows/macos/wasm32) impact (grepped from_stroke).

Regression pass (this commit vs base)
- Only differing input: action "rename" on a component with from_stroke = true (any name, empty included) now leaves from_stroke = false. Intended by the thread. All other actions/inputs give the same result as base.

Reply texts in the author's report
- Thread reply (fixed in 1d330fa, one arm clears from_stroke for all three, continuation keeps the named brush also when it turns into an erase, covered by a_brush_renamed_in_mid_stroke_keeps_its_name): true of the code and test.
- PR text sentence ("Inverting it, choosing its operation or renaming it makes it the user's ..."): true.

Findings
None.

Notes
- UI: in masking.rs:590 committing an empty field on an unnamed brush (Some("") != None) still sends a rename that does nothing to the name; with this commit it now also makes a stroke brush the user's, so a later opposite-intent stroke goes into it instead of starting its own brush. Harmless, rare (Enter on an empty rename field), and the guard could compare against the trimmed-to-None form; not blocking.
- Test only renames to a non-empty name; the empty-name clear is not covered (as the author says).

New issues
None.

Checks
- Ran: cargo test -p lightcraft-engine --lib mask_geometry: 70 passed. Reverted cmd/masks.rs to f2b92113c: a_brush_renamed_in_mid_stroke_keeps_its_name fails (left None, right Some("Edge")); restored.
- Ran: cargo fmt --check (engine, develop): clean. cargo +stable clippy -D warnings --all-targets for lightcraft-engine and lightcraft-develop on rustc 1.101.0: clean (only a cargo manifest note about an unused workspace field).
- Not run: full engine/ui-egui suites, desktop app clippy (no signature changed), wasm check (no shared API change), cargo xtask ci.

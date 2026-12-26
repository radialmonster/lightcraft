Reviewed: e9bf770b7f91d795ba83fc878d2a74a4c93bc7da
Verdict: NOT CLEAN

Regression pass only over the whole diff of #5582 at claude/5582-d2 against its merge base 5d65e78e5 with upstream main (31 commits, 60 files). The earlier review of the newest commits (claude/report-5582-d2-review, CLEAN) is not repeated.

Neighbour list (mine)
Stored forms: settings JSON in the catalog (snapshot and log, deferred upgrade), native XMP sidecar, presets (apply and dedupe), copy/paste, AI paste, crs import, the web worker wire. Edits: mask.add, mask.addComponent (all kinds, radial invert), mask.brushStroke (plain, erase, continue, connect/taper, on brush masks, shape masks, inverted, empty, legacy invert-only empty), mask.invert, mask.duplicate with invert, mask.component invert/op/rename/duplicate/delete, mask.update, mask.move, Subject/Background into a new or existing mask and their failure (drop_waiting), Lens Blur focus mask. Render gates: evaluate/evaluated cap, alpha cache key, CPU rasterize_brush, GPU brush kernel and Auto Mask path, haze, hs_range, finish grain/point colour, bridge planes, overlays, Grain UI gate.

What differs from main, by input
Masks people already have (no inverted_prefixes, no from_stroke/accumulate/joins_previous):
- Render, CPU and GPU: identical. evaluate_one's boundary step and the empty-mask step never fire; LineCoverage and the WGSL line accumulator add 0; brush_aux gives 1 for erase strokes and 0 otherwise, as main's (erase && d.erase). alpha_key gains fields that are empty/false: the hash changes, the cached alpha is just recomputed once.
- Legacy invert-only mask with no components: still renders nothing (selects() false). Differs: its Invert button now shows off (shows_inverted), main showed on. Intended (it renders nothing; the P2 thread's resolution).
- Load: retain_interior_inversions is a no-op (no prefixes). Presets: see finding 2.
Edits, differing from main:
- Add/Subtract/Intersect (any kind, AI included) on a mask with whole-mask Invert on: main put the shape under the inversion, now it combines with the visible selection (boundary). Intended (#2677).
- Shape added to a legacy invert-only empty mask: main gave the shape inverted, now the shape as is. Intended (its visible selection is nothing).
- mask.addComponent radial with invert true: main inverted twice (shape and component) and rendered it uninverted; now inverted once. Intended fix of the same flag.
- Paint/erase stroke on an inverted mask with shapes: main went into the last brush under the inversion (paint unselected, erase selected); now a new brush past a boundary, following the stroke's meaning. Intended and documented.
- Erase on a shape mask with no brush of the user's (radial, Subject...): main added an Add brush holding an erase stroke (no visible effect); now a Subtract brush with accumulating paint that takes the spot out. Paint after an erase starts another Add brush. Documented in control-protocol.md and accepted by the maintainer's review (their P3 builds on it); not limited to inverted masks.
- Paint on a shape mask with no brush: same op and pixels as main, but the brush is stored with from_stroke: true. See finding 1.
- A from_stroke brush followed by a later shape: later strokes start a new brush at the end instead of painting into it (visible with Intersect/Subtract after it). Documented, applies only to brushes this build creates.
- Strokes into a user's brush (brush mask, Add/Subtract/Intersect -> Brush, any brush from main): unchanged, erase stored as sent, no accumulate. Continue and connect: unchanged for those.
- mask.invert / duplicate-with-invert on a mask with shapes: unchanged. On a mask with no shapes: boundary at 0 (whole frame) instead of invert. Intended.
- mask.component duplicate: copy at k+1 as main; boundaries after k shift. delete: as main, and a boundary right after it becomes Invert again; last component still removes the mask. op/invert: also clear from_stroke. Intended.
- Failed Subject/Background (background mode): main removed the mask when it became empty; now only when the mask was made for the request (new_mask, passed on to later requests in it). Differs only for a whole-frame empty mask a person made, which is kept. Intended (P2 thread).
- Lens Blur focus mask, grain, dehaze, highlights range, overlays, mask cap: differ only for a whole-frame empty mask (new form). Intended.
- Catalog: VERSION 35; see finding 1. Error message for a refused append names "inverted mask selections". Undo labels unchanged.
- UI: new "Inverted above" row before a component with a boundary (new data only).

Findings
1. Low. crates/catalog/src/journal.rs:536-541 counts MaskComponent.from_stroke alone as format-35 content, but from_stroke never changes what renders (only where later strokes go), and this build sets it on an ordinary case: any paint stroke on a mask that has shapes, inverted or not (crates/develop/src/settings.rs:2060, `inverted || !empty`; crates/engine/src/cmd/masks.rs:547). Scenario: a format-34 library opened while its upgrade snapshot can't be written (journal.behind set); the person paints a brush on a plain radial mask, nothing inverted. Main appends the edit. Here needs_snapshot_for is true, persist_changes (crates/engine/src/library.rs:1574) takes the full snapshot path, which fails again, and the edit stays queued as NotSaved with the retry backoff, where main saved it. docs/catalog-persistence.md also says the format-35 snapshot is needed only for a brush "a stroke added after" an Invert, which is not what the code gates. An older reader that drops from_stroke renders the same selection. Fix: leave from_stroke out of settings_have_mask_boundaries (inverted_prefixes, accumulate and joins_previous do change the render and stay); adjust the format table row and the tests_format_version case; add a test that a paint stroke on an uninverted shape mask in a deferred library still appends.
2. Low. crates/develop/src/presets.rs:618 now also compares the whole-mask `invert` when skipping a preset mask that the photo already has (same name and components). Main ignored invert there. Scenario: a photo has "Mask 1" with one radial, uninverted; applying a preset whose "Mask 1" is the same radial inverted: main skipped it, this build adds a second mask. Comparing inverted_prefixes is needed for the new form; comparing invert changes a case that exists on main and is not part of #2677. Fix: keep main's rule for invert (compare inverted_prefixes only), or keep the change and say it in the PR body with a test for that case.

Nits
- "Inverted above" is a new UI string; it needs a craft-i18n entry for other languages.
- Older builds reading a native XMP sidecar written by this build drop inverted_prefixes/accumulate silently (sidecars have no format gate). That holds for every new settings field, so it's not specific to this PR.

Out-of-scope follow-ups
- Tapered Shift-click line of real erase strokes in a plain brush still compounds where pieces overlap (crates/pipeline/src/masks.rs erase branch, mask.wgsl `v * (1 - sa)` on main), as the earlier review and the author already list.

Checks
Run at e9bf770b7: cargo fmt --all -- --check (pass); CRLF scan of the PR diff (none); other-vendor names in added lines (none).
Not run: builds and tests (the earlier review ran the pipeline, engine, gpu and ui-egui tests at this same head; findings 1 and 2 are settled by reading: the from_stroke flag value, the gate predicate and the persist path are direct), clippy, the wasm check, revert runs, a native GPU.

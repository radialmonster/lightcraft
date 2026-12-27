Reviewed: 0c094ab588933af1c9e085ec8aaf582fa5f16835
Verdict: CLEAN

Review of #5582 as a whole at claude/5582-d3 against merge base 5d65e78e5, with the newest commit (0c094ab58) read line by line. It answers the d2r review's two Low findings (from_stroke gated the format 35 snapshot; presets compared the whole-mask invert).

Neighbour list (mine, made before reading the author's report)
- Catalog gate: Journal::needs_snapshot_for / append (deferred upgrade, journal.behind), the open-time check of an older snapshot and of replayed log records, the refusal message, every Op that carries settings (AddPhoto incl. versions/history holders, SetDevelop, SetVersions, SetHistory, PushHistory, Batch).
- Engine persist_changes: append vs snapshot path, NotSaved and retry while the upgrade can't be written, crash copy reopen.
- An older (format 34) build reading this build's log records: MaskComponent unknown-field handling, how it renders and where it paints later strokes; this build reading the brush back after the older build saved it without the flag.
- Everything that reads from_stroke: stroke routing (brush_for_stroke_mut, new_stroke_brush, continue/again, connect/taper), mask.component op/invert clearing it, render CPU/GPU/web wire, alpha cache key, selects/shows_inverted.
- Which from_stroke brushes change the render and whether each always carries a still-gated field: erase on a shape mask (accumulate), stroke on an inverted mask (inverted_prefixes), erase on an inverted mask into the Add brush a stroke started, tapered Shift-click pieces (joins_previous only with accumulate).
- Presets: add_masks dedupe (name, components incl. from_stroke, invert, inverted_prefixes), retain_interior_inversions, copy/paste and sync through extract/apply; XMP sidecar, AI paste, crs import.
The author's list covers the same places.

Verification of the two answers
1. from_stroke ungated (crates/catalog/src/journal.rs:537-544). Settled at the root. from_stroke is read only by stroke routing (crates/develop/src/settings.rs:2020-2030, 2062) and cleared by mask.component (crates/engine/src/cmd/masks.rs:1137,1142); no render, cache or wire code reads it. main's MaskComponent has no deny_unknown_fields, so a format 34 reader drops it and renders the same brush. Every from_stroke brush whose strokes render differently from main carries a gated field: an erase stored as paint always gets accumulate (masks.rs:520, means_erase && !erase), including the erase into an Add brush under a whole-mask Invert; a stroke past an inversion makes inverted_prefixes; joins_previous is set only on accumulate lines (masks.rs:327-339), so no ordinary Shift-click line waits. Paint stored as erase in a stroke's own brush only happens on the again path after an Invert mid-stroke, as a plain erase stroke, which an older reader renders the same.
2. Presets (crates/develop/src/presets.rs:615-621): back to main's rule for masks people already have; inverted_prefixes is compared on top and is empty on every existing mask.
The reply lines (REVIEW line, PR body sentence) are true to the code.

Regression pass (whole diff vs main; the d2r list re-checked against this commit)
- Masks people already have: render identical CPU and GPU; alpha key hash changes once (recompute); legacy invert-only empty mask still renders nothing, Invert button now shows off (intended).
- Edits: Add/Subtract/Intersect on an inverted mask combine with the visible selection; shape on a legacy invert-only empty mask; radial addComponent with invert inverted once; strokes on inverted masks go past a boundary; erase on a shape mask with no user brush now takes the spot out (accumulating Subtract brush); later strokes after a shape start a new brush; mask.invert on an empty mask stores a boundary at 0; component duplicate/delete shift boundaries; failed Subject removes the mask only when made for the request. All intended by #2677 or the earlier review threads.
- Catalog: VERSION 35. Since this commit, a paint stroke on a plain shape mask in a deferred library saves as on main (removed difference). Still differing from main: an erase on a shape mask in a deferred library is NotSaved (main stored a no-op erase) and any edit with a boundary; intended, they render differently in an older build.
- Presets: dedupe as main for existing masks (removed difference); masks with inverted_prefixes compared on them too.
- Unchanged: strokes into a user's brush, continue/connect into them, whole-mask Invert on a mask with shapes, sidecar/XMP for existing masks.

Findings
None.

Nits
- crates/catalog/src/journal.rs:213-215: the MASK_BOUNDARY_FORMAT_VERSION doc still says the format preserves "the brushes strokes started"; after this commit from_stroke is not among what it waits for. Reword as the table row at line 112 does.
- crates/develop/src/presets.rs:619 compares components including from_stroke, which this commit says changes nothing that renders. A mask saved by an older build (flag dropped) and a preset made of the same mask by this build are then not equal, so applying the preset adds a visually identical second mask. Rare; comparing components with from_stroke ignored would close it.
- crates/develop/src/settings.rs:1603-1607: the accumulate doc says it is set only in the Subtract brush a stroke started; it is also set on an erase that goes into the Add brush a stroke started under a whole-mask Invert (masks.rs:520). Render is right and gated; only the doc is narrow.
- docs/catalog-persistence.md:125 is longer than the paragraph's wrap width.

Out-of-scope follow-ups (as already listed by the author)
- craft-i18n entry for "Inverted above" (crates/ui-egui/src/panels/masking.rs:555).
- Tapered Shift-click line of real erase strokes in a plain brush still compounds where pieces overlap (pipeline masks.rs erase branch, mask.wgsl), as on main.

Checks run (RUST_TEST_THREADS=2, at 0c094ab58)
- cargo fmt --all -- --check: pass. CRLF in the PR diff: none. Other vendors' names in the commit's added lines: none.
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib -- mask preset: 7 + 49 passed.
- Revert runs: journal.rs from the parent commit: mask_boundaries_wait_for_a_durable_upgrade and older_catalogs_already_carrying_mask_boundaries_require_an_upgrade fail. Invert comparison put back in presets.rs: a_preset_mask_differing_only_in_its_whole_mask_invert_is_skipped fails. Half-right: predicate without joins_previous: both catalog tests fail; presets comparing neither invert nor inverted_prefixes: the new test and preset_masks_with_different_inversion_order_are_distinct fail.
- cargo clippy -p lightcraft-catalog -p lightcraft-develop --lib --tests -- -D warnings: pass.
Not run: the engine persist test and engine/pipeline/gpu/ui-egui suites (engine build is long; the engine test was read, and the author reports it fails reverted), clippy of lightcraft-engine, cargo xtask wasm, cargo xtask ci, a native GPU.

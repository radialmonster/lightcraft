Reviewed: e9bf770b7f91d795ba83fc878d2a74a4c93bc7da
Verdict: CLEAN

Review of PR #5582 as a whole at claude/5582-d2, merge base 5d65e78e5 with upstream main. Most care went to the three commits since the last review: 512469b2e (format 35; a tapered erase line counts once), d720ca2fd (format table test) and e9bf770b7 (Grain Size/Roughness follow Mask::selects; a one-piece line needs no plane of its own).

Neighbour list (mine, made before reading the author's report)
- Readers of BrushStroke.accumulate / joins_previous: CPU rasterize_brush (plain and Auto Mask), GPU brush kernel (mask.wgsl kind 4), GPU Auto Mask stroke-by-stroke path, alpha cache key (hash_shape), lens blur strokes (develop.rs, never accumulate).
- Writers: mask.brushStroke plain, continue (a live drag replaces its own last stroke and never sends connect), connect (connected_strokes, taper and non-taper), the new-brush-past-inversion branch; mask.update and MCP raw shapes (hostile joins_previous without accumulate).
- Stroke consumers: mask_space crop/rotate remap, component move/duplicate, copy/paste, presets, native XMP sidecar (settings JSON), web wire (serde).
- Catalog: needs_snapshot_for and the open-time upgrade for every settings holder (SetDevelop, PushHistory, Batch, SetHistory, SetVersions, AddPhoto), refused snapshot write, reopen.
- Gates on whether a mask applies: finish.rs grain, haze, hs_range, lens blur focus/awaiting_ai, overlays, the UI Grain gate, outline drawing.
- Orderings: accumulate stroke, line pieces, plain/erase stroke between lines, a piece clipped off frame, dab budget break, two lines back to back (buffer and plane reuse).
The author's list covers all of these.

Findings
None. Points checked:
- Maintainer P2 (format): MASK_BOUNDARY_FORMAT_VERSION 35 is guarded exactly like format 33 (journal.rs:536-546 predicate over inverted_prefixes, from_stroke, accumulate, joins_previous; needs_snapshot_for; requires_upgrade on snapshot and replayed records). Tests cover a refused upgrade with the log untouched, v33/v34 libraries in snapshot and in log, and reopen after the upgrade. Settled at the root.
- Maintainer P3 (taper): pieces are marked joins_previous (crates/engine/src/cmd/masks.rs:322-339). CPU LineCoverage, the WGSL `line` (closed before the bbox skip, as the CPU closes before its empty-bounds skip) and the GPU Auto Mask path agree on every ordering above. A hostile joins_previous without accumulate is ignored on both sides (crates/pipeline/src/masks.rs:1131). The engine test checks every pixel against before*(1 - max of pieces), so it fails if pieces compound or the trailing stroke is left unmarked; the GPU parity cases (plain and Auto Mask, now with a second line) fail a GPU-only half fix and a buffer or plane not cleared between lines.
- e9bf770b7 CPU: keeping the first piece as its own plane gives the same arithmetic (max with 0, then o + a - o*a); the brush-sized plane holds data only between merge and add_to, which zeroes what it used, and `first` is only set while bounds are empty. GPU: an accumulating piece that no next piece joins is added directly (op 4); a longer line overwrites the reused buffer with its first piece (op 0 is a copy, mask.wgsl:193). Ordinary strokes are unchanged.
- e9bf770b7 UI: crates/ui-egui/src/panels/edit.rs:571 now uses Mask::selects like finish.rs:496. The test also asserts the off case, so an always-enabled gate fails it; the author ran it reverted (I did not repeat that). No other render gate uses components.is_empty() (detail/masks.rs:1098 outlines components, and an empty mask has none).
- The thread and REVIEW reply lines are true against the code.

Nits
- crates/catalog/src/tests_format_version.rs mask_boundary_settings has no case with joins_previous on its own. Harmless: joins_previous is only written and read together with accumulate, which is covered.
- The new headless test's doc says "inverted, as a failed Subject leaves it" while it builds invert: false with a boundary at 0. That is how such a mask is stored, but the wording could say so.

Out-of-scope follow-ups
- A tapered Shift-click line of real erase strokes (erase: true) in a plain brush still erases more where its pieces overlap: crates/pipeline/src/masks.rs:1486 on main (`*o * (1.0 - a)` per stroke), mask.wgsl `v * (1 - sa)`, connected_strokes at crates/engine/src/cmd/masks.rs:295 on main. Scenario: brush mask, soft erase, change size, Shift-click erase. Marking those pieces needs another format number (a format-35 reader would ignore the mark). The author already lists it.

Checks
Run at the head (RUST_TEST_THREADS=2): cargo fmt --all -- --check (pass); CRLF and other-vendor name scan of the PR diff and commit messages (none); cargo clippy -D warnings -p lightcraft-pipeline -p lightcraft-gpu --lib --tests (pass); lightcraft-pipeline lib tests (650 passed); lightcraft-engine lib, filters tapered and soft_erase (3 passed); LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 lightcraft-gpu --test it gpu_matches_cpu (3 passed on a software adapter; both tapered-erase cases mean 0.0000, max 1); lightcraft-ui-egui lib grain_size (2 passed).
Not run: catalog and develop tests (unchanged since the round where the author ran them), clippy on catalog/engine/ui-egui, the wasm check, the full engine/gpu/ui-egui suites, revert runs, a native GPU. The first combined test build was killed for lack of memory; its parts were rebuilt one at a time.

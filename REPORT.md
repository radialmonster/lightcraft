Reviewed: f2b92113c5b17e31fc6f56dfc4028fe388126233
Verdict: CLEAN

Review of PR #5582, commits since the last review (8a0093560 -> 9b7cc1da3, f2b92113c), against d8 review findings 1, 2 and the first nit.

Neighbour list (own, before the author's): Inversions readers (CPU evaluate_one_with, GPU render.rs masks, alpha_key, selects, visible_group_start, grows_visible, first_as_is routing, masking panel "Inverted above"); writers (toggle_invert, append_component, remove_component, duplicate_component, settle via from_untrusted_json/presets/merge, serde list form for catalog, XMP, presets, paste/sync, web wire); comparisons (Mask ==, preset dedupe, catalog format guard, shared values); live claim: mask.brushStroke continue, apply_through (commands, AI results via set_develop, paste/sync, Undo/Redo), library open/close, photo switch, two strokes on one photo, a failed send. The author's list covers all of these.

Findings: none blocking.
1. d8 finding 1 (order of deletes): fixed at the cause. Inverts are kept as a per-position count reduced to odd (1) / even (2), which is closed under the merge a delete does, so any deletes in any order give the list without those shapes. first_by_op is gone; first_as_is = an Invert came at 0. CPU and GPU read the same two predicates (first_as_is, complements). The property test checks render == written model after every build/delete/duplicate/invert/paste step (1024 cases) and passes.
2. d8 finding 2 (made mask deleted with another sender's change): fixed at the cause. The claim moved out of the settings into the session (LiveMade) and is ended in apply_through, which every SetDevelop passes; the library is locked per session, so no other process edits it. The stroke's own send is exempt via live_send, set and cleared around masks_edit with no early return between. Revert check: ending claims disabled -> a_made_mask_someone_else_changed_stays_when_the_stroke_moves fails; restored.
3. Nit (one form per meaning): Mask::selection_inversions is the single comparison by meaning, used by preset dedupe and the format 37 guard.

Root cause
Both findings came from where information lived: a set of Invert positions could not hold a cancelled pair, and a "made by stroke n" mark inside the mask value was copied by every later change. The fix changes the representation (counts per position) and moves the claim to the session where the one apply path ends it. I tried other orders and paths (delete in both orders, delete after duplicate, paste between deletes, AI result, Undo/Redo, another stroke into the made mask) and found no way back to either fault.

Regression pass (what differs from d8 for ordinary input): masks without Inverts render, save and compare as before; a list without repeats reads as d8's set; an interior even count now keys a separate alpha cache entry (same pixels, a needless recompute once); a made mask touched by anything else now stays (intended); preset dedupe and the format guard now ignore Inverts that select nothing (intended, the nit).

New issues (not blocking):
- Masking panel shows nothing for two Inverts before a first Subtract/Intersect. Do: radial A, Invert, radial B, Invert, radial C Subtract; delete A and B. Happens: the list shows just "- C" and the mask selects nothing, while a fresh mask showing "- C" selects C. Should: the panel marks Inverts that change the selection (selection_inversions, not complements). crates/ui-egui/src/panels/masking.rs:552. PR-only (main has no between-shape Invert).
- Session::live_made keeps every claim until the mask changes or the library closes; a finished gesture never drops its claim. Small, bounded by strokes made per session; could be dropped at develop.endInteraction. crates/engine/src/lib.rs:913.

Notes
- Two commits instead of the one asked for (the second is test-only); squash on landing if wanted.
- Inverts that select nothing now (e.g. [1,1]) do not raise the format to 37, so a main build drops them on save; they matter again only after the shapes before them are deleted. Consistent with how from_stroke is treated.

Checks run (rustc 1.101.0 stable, RUST_TEST_THREADS=2): cargo fmt --check pass; lib tests develop 110 passed, pipeline "masks" 59 passed, catalog "format" 91 passed 1 ignored, engine "mask brush stroke live" 201 passed; revert check above; clippy -D warnings --all-targets for develop, pipeline, catalog, engine: pass (only cargo manifest warnings). No CRLF in the diff.
Not run: gpu crate clippy/tests (no adapter), ui-egui tests and clippy, presets tests by name beyond the develop lib suite (they are in it), wasm check, xtask ci, Windows/macOS builds.

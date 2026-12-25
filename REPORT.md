# Independent review: storytold/lightcraft#5582, radialmonster/lightcraft claude/5582-r14 @ f4a27c256

Range weighed most: f05b451d8..f4a27c256 (merge of main c35cc5edb, c52086554 from_stroke literals, 8886fd10d boundary at 0, f728359dd Subject via append_component, f4a27c256 r14 SubjectFill::new_mask). Whole PR diff (46 files vs main) read for context.

## Verdict: CLEAN

I found nothing in the range that breaks behaviour. Notes on the r14 change (crates/engine/src/segment.rs:869-916, cmd/masks.rs:155):
- new_mask comes from into.is_none() in add_sam_subject. mask.add (Subject or Background) is the only caller that makes a mask. Lens Blur's Find Subject passes true, but drop_waiting returns early for invert None, so its flag is never read.
- Inverted empty mask, two Subjects added, both fail: the boundary {0} survives the first removal, and the second removal turns it back into invert=true. The mask comes back exactly as it was.
- Pre-existing inverted empty mask, Subject added, then mask.invert while it waits, then failure: the mask comes back uninverted and empty. That is the selection the user saw before the failure (nothing), so it is consistent.
- New mask inverted while it waits, then failure: the mask is still removed, as the test shows.
- Handing new_mask on to later waiting Subjects: if that block is removed, subject_and_background_wait_for_find_subject_and_background_is_inverted fails ("never settled", 3 of 3 runs), so it is covered.
- Tests: a_failed_subject_on_an_inverted_empty_mask_keeps_the_mask fails with the fix reverted (`gone = components.is_empty()`), at segment.rs:1562. a_failed_new_subject_mask_is_removed_even_when_inverted_while_waiting passes either way; it guards the other branch, which is fine. Both use a temp dir unique to the process and test, with no shared globals, so they are safe at RUST_TEST_THREADS=2.
- No CRLF, no vendor names, no workflow or asset changes, no new user-facing strings, and no panics in non-test code.
- Docs: nothing in docs/ describes the failure path, so nothing goes stale.
- CPU/GPU, SDR/HDR and web: r14 is engine state only. The renderer change (8886fd10d, boundary at 0) is in both crates/pipeline/src/masks.rs and crates/gpu/src/render.rs, with an equivalence test (not run here: no GPU).

Minor (no change required): after a failed Subject, the "Edit Mask" / "Add Mask" step stays on the undo stack and undoing it changes nothing. This predates r14.

## Out-of-scope follow-up candidates
1. Delete Component on the only shape of a mask that was inverted and empty deletes the mask and its adjustments. On main: crates/engine/src/cmd/masks.rs:979 (branch :941). Scenario: an imported inverted empty mask with exposure 0.75, then mask.addComponent linear, then mask.component {component: 0, action: delete}. The result is no mask at all; confirmed with a scratch test. This is documented ("deleting the last one deletes the mask"), but it now conflicts with r14's rule that a mask is given back as it was.
2. Waiting Subject records are keyed by component index, and mask.component delete/duplicate does not re-key them. On main: crates/engine/src/segment.rs:839 (forget_stale_subject_requests), cmd/masks.rs:979. Scenario: a mask [brush, Subject waiting at 1]; the user deletes the brush. Key (m,1) is now out of range and gets dropped, so the Subject stays an empty Object forever. With two waiting components, the record of a deleted one is reused for the component that moved into its index.
3. Undoing a step made after a failed Subject brings back the waiting component, and no request will ever fill it. On main: crates/engine/src/segment.rs:864 (drop_waiting edits current state only). Scenario: mask.add subject, then set the mask's exposure while it waits, then the request fails (mask removed), then edit.undo. That restores the pre-exposure state with the waiting mask and no request.
4. tests::paste_feedback (5 tests) fail under `cargo test -p lightcraft-ui-egui`. Without the engine's sam feature, Segmenter::AVAILABLE is false and the paste is applied, not refused. They are declared at crates/ui-egui/src/tests.rs:116 on main with no cfg. They fail identically at the merge base 6c467509e, so they predate this PR. Fix: cfg-gate them on sam, or enable engine/sam in ui-egui dev-dependencies.

## Checks run (worktree at f4a27c256, rustc 1.98.1)
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings: pass.
- cargo clippy -p lightcraft-engine --features sam --all-targets -D warnings: pass.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: FAIL, 19 drop_non_drop errors. All are in 5 test files this PR does not touch (icon_button_tests.rs, tests_text_button.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs, date_picker/interaction_tests.rs): a lint in this toolchain, not from this PR. The PR-touched ui-egui files compiled.
- engine --lib, RUST_TEST_THREADS=2: 3440 passed, 0 failed. With --features sam: 3497 passed, 0 failed.
- develop + pipeline --lib: 102 and 548 passed.
- ui-egui --lib tests::masking tests::paste_feedback: 150 passed, 5 failed (the paste_feedback ones in follow-up 4; reproduced at the merge base).
- Reverted the r14 fix and re-ran the new tests (keep test fails as expected). Removed the new_mask hand-off block and re-ran the related test (fails 3 of 3).
- Not run: cargo xtask ci (full or --quick), layers/assets/parity/wasm, gpu equivalence tests (no GPU), the ui-egui full suite (out of memory here), and the Windows leg. The PR body was not read: storytold/lightcraft is outside this session's GitHub scope.

Review of claude/6954-fix at e1beb9119 (one commit on storytold main 47d9fef1b), issue #6954

Verdict: CLEAN

The fix addresses the root cause. Undo steps used to be judged by their label, which develop.merge and develop.beginInteraction let any caller choose. Each step now records what made it. The only way to set the mark is Session::set_develop_of_masks: masks_edit covers every mask.* component and mask edit, and segment.rs covers the Object Mask fill. A drag counts only when every preview it showed was such an edit. undo, redo and partial steps carry the mark. merge_undo keeps it only when all folded steps have it. The flag is saved and restored around both commit sites, including the error paths, so it cannot leak into a later edit. I checked the other routes that change a dragged photo: committed edits (superseded), undo or redo during a drag (follow_edit_in_interaction) and the old-mask attach in begin_interaction. Each makes its own step or is no step, so the mark cannot be wrong through them. A deeper fix would need the panel to tell components apart by identity rather than by equality, which is outside this issue.

Findings: none.

Nits
1. crates/engine/src/segment.rs:1114, 1126 and 1147 (lines on main): the Find Subject and AI Mask Detail background fills still go through plain set_develop. The commit message says "a mask's background fill", but only the Object Mask fill was routed. Scenario: a Subject request or detail pass finishes while the user drags a Color Range's Refine slider on the same photo. The fill becomes a preview in that drag and clears masks_in_place (crates/engine/src/lib.rs:2687). Undo of the drag then puts the eyedropper down, where main kept it because the drag was labelled "Refine". This is narrow and errs on the safe side. Fix: use set_develop_of_masks for those fills, and for 6866's settle_subject commit too.
2. The REPORT on claude/report-6954 says there is no 6866 branch yet. claude/6866-fix 2cba846ee exists now (see below). The draft PR body itself is fine.
3. Mask-level steps now count as in place on Undo: Add, Delete, Reorder, Rename and Invert Mask, Brush, Mask Adjustment. The PR text says so. These steps change no component, and any id reuse drops the target first, so I found no wrong outcome.

How it merges with claude/6866-fix (2cba846ee)
- Textual: both add a field at the end of UndoEntry and at every literal. That gives conflicts in crates/engine/src/lib.rs (the struct and 5 literals), tests/filesystem_history.rs (5), tests/persist.rs (2) and the expected Debug string in ui-egui panels/right/red_eye_controls_flow_tests.rs:802. Resolve each by keeping both fields: masks_in_place, then subjects. The Debug string must list them in that declaration order ("..., leave_sidecars: false, masks_in_place: false, subjects: [] }"). segment.rs merges cleanly, and the Object Mask fill keeps set_develop_of_masks.
- Semantic: the two are independent and neither breaks the other. 6866's settle_subject rewrites the ops of undo and redo steps in place and leaves masks_in_place alone, which is right: a fill never swaps a Color Range. It also pops its own commit, so outside a drag no step is left whose mark matters. Inside a drag, its fill uses plain set_develop and clears the drag's mark (nit 1). merge_undo takes subjects from the first folded step and masks_in_place from all of them; the two do not interact.
- I resolved the merge as above (not pushed) and ran: cargo fmt --check passed, lightcraft-engine lib tests 4130 passed, lightcraft-ui-egui lib filtered to tests::masking, red_eye, undo, history and subject: 342 passed. The engine tests ran without the sam feature, so settle_subject itself was not exercised.

Out-of-scope follow-ups
- Undo/redo still keys on labels for relink. crates/engine/src/lib.rs:2265-2266 (redo_is_relink) and :2321 (redo_checked_step) on main. Scenario: a develop.merge labelled "Relink Photo" makes the next Redo clear the library's recipe cache, and its op goes through cmd::missing::redo_relink. Whether that rewrites a SetDevelop op is unchecked. Same fix pattern: record the kind on UndoEntry.
- Open PRs that add UndoEntry fields (for example #2751, #3093, #5065) will each need one more line per literal. That is a note, not a clash.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check on the branch: passed.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: engine clean. ui-egui lib test fails only on the 20 existing drop_non_drop errors in files this change does not touch (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests).
- cargo test -p lightcraft-engine --lib: 4130 passed, 0 failed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to tests::masking, red_eye, undo and history: 341 passed, 0 failed, 2 ignored. The new test is among them.
- Revert check: with crates/engine and crates/ui-egui/src/panels back at main, the new test fails at masking.rs:3726 (the merge case). The drag-named-"Drag" part also fails on main, judging by the code, but I did not run it on its own.
- Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names. The commit message matches the diff.
Not run: cargo xtask wasm (the wasm32 target is not installed here; the change adds no target-specific code), cargo xtask ci, the full ui-egui suite, engine integration tests, MCP e2e, sam-feature tests.

Reviewed: f205da4f20f0bbbbd150bd8be0da9fbaec79678f
Verdict: NOT CLEAN

Review of PR #7005 as a whole at claude/7005-d5 against merge base 2c204b43, newest commit f205da4f2 read most closely.

Neighbour list (made first): undo entry producers (commit through editing_masks, merge_undo fold, undo_step and redo_step through replayed_masks_in_place, the partly applied leftover entry, test constructors); the drag: begin, each preview in set_develop_with (masks_in_place, masks_replaced), end commit, cancel, and a committed edit or Redo during the drag that moves the base (follow_edit_in_interaction, remember_committed_develop; edit.undo ends the drag first); mark producers: masks_edit (every mask.* edit), mask.applyEffect single and multi-photo, background fills in segment.rs, Auto Sync recipients; the panel (color_range_target_after, moved_to, edits_masks_in_place, cancelInteraction); CLI, control channel, MCP and web use the same dispatch and engine; the undo stack is in memory only. The author's list misses the base moving during a drag, which is where the finding is.

Findings

1. Low. masks_replaced outlives the base it describes. crates/engine/src/lib.rs:2781 sets it; crates/engine/src/lib.rs:2472 reads it; it is never cleared when a committed edit replaces the drag's base (crates/engine/src/lib.rs:1566 and :1638 set superseded but leave the flag). Scenario (verified with a throwaway test, not committed): three sample changes on a Color Range, Undo twice; begin a drag, mask.update the range into a Linear and back to its exact shape; Redo (mark lost, correct); Redo again: the masks shown are what that Redo committed, no preview since, yet the mark is lost (edits_masks_in_place false), and it stays lost on the step after the drag ends: an Undo of it later puts Pick down for a plain sample change. Fix: clear masks_replaced where superseded is set (both places); with that, the second Redo and the later Undo keep the mark, and the 42 engine tests under mask_effects, masks_in_place and in_place still pass. Add a test of a second Redo in the same drag.

Nits
- The tail strip in changed_components (lib.rs:593) is not needed by the new test: a subsequence check without it passes too. Harmless; the test proves the subsequence rule, not the strip.
- The engine now marks "delete the shape before a range, then edit the range" in place (test case 2), but the panel's moved_to cannot follow the range there (no common head or tail) and puts Pick down anyway. Safe direction; the test proves only the mark.

Reply lines: PRRT_kwDOU1ac_M7JLJ0D is true as written. PRRT_kwDOU1ac_M7JLJ0H is true for the reported route but the flag also hits a later Redo in the same drag (finding 1).

Out-of-scope follow-up: develop.cancelInteraction always counts as in place in the panel (crates/ui-egui/src/panels/masking.rs:2394, same on main). If Pick is armed (control channel) on a range a drag made anew, cancelling brings back the start's range at that index and Pick stays armed on it; Interaction::masks_replaced could answer this.

Checks run: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib filters mask_effects, masks_in_place, in_place (41 passed); the two newest tests with lib.rs reverted to 04080c05e (both fail); RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib color_range (21 passed); CRLF and vendor-name scan of the diff and commit messages (none).
Not run: full engine and ui-egui suites, clippy of lightcraft-ui-egui, the wasm check, cargo xtask ci.

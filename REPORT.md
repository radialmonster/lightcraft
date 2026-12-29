Reviewed: 35dcce4b1bffa73aeef8697a1c69fee78c9c31c8
Verdict: CLEAN

Review of pull request #6988, commit 35dcce4b1 only (on 6240c0c41), against thread PRRT_kwDOU1ac_M7JrnhK (convert.rs).

Root cause
Edit In's stack_on_top (convert.rs:718) runs stack.group with ids [copy, original], but Session::dispatch (lib.rs:1308) applied stack.group's has_selection gate because the spec did not opt into explicit_targets, so a call that names both photos was judged by a selection it never uses; a reused or restored copy is not selected by the duplicate-only import, so it stayed unstacked. The commit removes that gate for calls that name photos (explicit_targets: true), which is the repository's existing rule for commands that validate their own targets, rather than a special case in stack_on_top. I probed the same fault from other paths (control/MCP stack.group with ids and nothing selected, `id` instead of `ids`): all now group, so this is a cause fix, not a symptom fix.

Neighbour list (mine, made before the author's report)
- stack.group callers: Cmd+G / menu / grid context menu (call with no ids: still gated by has_selection, menus still grey by `enabled`); control channel and MCP engine.execute; merge dialog (ui-egui dialogs/merge.rs:1170, passes ids); replayed journal (calls recorded only when they succeeded; replay can only be more permissive now); stack_on_top for a new copy and for a reused/restored copy.
- Other commands Edit In runs: library.import (not gated by selection); export is a direct call.
- Generated docs: no docs/ or MCP text quotes the params string (grep); parity-checklist cites only the id.
- cfg(windows/macos/wasm32): no signature, type or field changed.

Regression pass (inputs whose result differs from 6240c0c41)
- ids naming >=2 existing photos, nothing selected: before Disabled, now grouped and the top becomes the selection (as every stack.group did before). Intended.
- `id: X` alone, nothing selected: before Disabled; now X's existing stack is regrouped with X on top, or "select at least two photos" if X is unstacked. Same as before with a selection. Intended.
- ids with unknown ids mixed in, nothing selected: unknown ids dropped by Catalog::group_ops (stacks.rs:75), fewer than two refused; same as with a selection before.
- `top` not among ids: group_ops puts top first (or refuses an unknown top, stacks.rs:96); same as before with a selection.
- Deleted (trashed) photos named: treated as before with a selection; no change in what group_ops accepts.
- `ids: []`: refused by has_selection inside the command when nothing is selected (Disabled, as before); with a selection, the old "no photos" error path. Same.
- `ids` malformed (e.g. "x") with nothing selected: before Disabled, now BadParams. Still refused; error kind only (note).
- No ids / null ids: gated in dispatch as before.
- Undo: one "Group into Stack" step per call, unchanged. Selection after Edit In: `select: false` restores the person's selection (convert.rs:631, `kept`), with select omitted the copy is selected; covered by the new test.

Findings
None.

Notes
- Malformed `ids` with nothing selected now reports a parameter error instead of "no photos selected"; arguably better.
- The author's reply and the proposed pull request sentence are accurate.

New issues
None.

Checks run (rustc 1.101.0 stable)
- cargo fmt --check -p lightcraft-engine: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- cargo test -p lightcraft-engine -p lightcraft-mcp --lib (RUST_TEST_THREADS=2): engine 4414 passed, 0 failed, 12 ignored (the full engine lib suite); mcp 116 passed, 1 ignored (includes the command-listing tests).
- New tests with organize.rs reverted to 6240c0c41: grouping_named_photos_needs_no_selection and external_edit_again_of_a_named_photo_stacks_the_copy_with_nothing_selected both FAIL; with the commit both pass.
- CRLF: none in the commit.
Not run: ui-egui tests (crate not changed; its stack.group callers all pass ids or rely on a selection), mcp e2e integration tests, wasm check (no shared platform code changed), desktop app build.

Review of claude/4182-r3 (f27f32806 on main 1d6054452), Fixes #4182. Reviewed the difference from claude/4182-r2 (1c79ffb27 on a77279f99) and the whole for consistency.

Verdict: CLEAN

What changed since r2: take_source_names takes a NameRule (File / Empty / Shared(&[&Meta])) instead of two flags; reload_ops_held measures an unchosen family member against the stored names of the original when it shares the file, else of every chosen member, else of the photo read. Relink maps same_content to Empty and otherwise File, same as r2. Help text, test wording and the new test follow.

Weighed:
- Original shares the file: unchosen members follow only where they had the original's name; the original's own name always follows. Same as r2.
- Original relinked elsewhere or gone from the catalog: root is None, so unchosen copies follow where they had any chosen member's name (r2 left them all unchanged when the original was relinked, which is what the new test covers). Empty names match nothing, so an empty chosen name never pulls a sibling, and an unchosen empty field stays empty.
- Order: shared is built from the catalog before any op of this read, and reload builds one Item per family file with all chosen ids as metadata_targets, so the order photos are read in, and the order of targets, does not change the result. The ph fallback (no root, no chosen) only applies when every metadata target was dropped as superseded; it then depends on source_targets order, not read order.
- Other callers (convert.rs 1548, 1611, 1724, 2024; import/commit.rs 699) always choose the photo read, so chosen is never empty there.

Nits:
- convert.rs reload_ops_held: when the original shares the file, chosen copies' names are not in the set. If the original's name was edited in the app (e.g. "My Body") while copies A and B still had the file's old name, reloading A moves A and the original but leaves B on the old name, so the Camera filter lists two bodies for one file; with the original relinked away the same B would follow. Documented in the draft ("the original's, or, when the original was relinked elsewhere, a selected copy's"), so not a defect; using root plus chosen would make the two cases agree.

Draft PR: title and body match the diff (NameRule behaviour, relink change, the one changed test, whats-new). Commit message keeps the co-author line. No vendor names in new prose, no CRLF, no scratch files.

Checks run: cargo fmt --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (ok); lightcraft-engine lib tests at RUST_TEST_THREADS=2 filtered reload (64 ok), relink (49 ok), convert (69 ok), import (528 ok, 1 ignored as on main). Revert check: with the shared set put back to the original only (r2 rule), reloading_one_copy_of_a_relinked_original_moves_the_other_copy fails at import.rs:6865 ("both copies of a.png list one body"); restored, it passes.
Not run: full cargo xtask ci, wasm check, integration/e2e suites, ui-egui tests.

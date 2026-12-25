Review of claude/5593-virtual-copy at 9888e9592 (PR #5593), weighted on 8cee03cbe..9888e9592 (one commit: "#4252: Edit In reuses the edit copy's master, never its virtual copy"). Base: upstream main 7648a6761.

Verdict: NOT CLEAN (two behaviour findings in the new commit; no crash, lint or test failures).

Findings, most severe first

1. Master trashed, virtual copy live: Edit In now restores the trashed master and, when the file is gone, relinks it, leaving the live virtual copy missing.
   crates/engine/src/cmd/convert.rs:633-636, 655-656, 659-660.
   photo.delete trashes only the ids it is given (crates/engine/src/cmd/library/selection.rs:145, specs.rs:919), so a master can sit in Recently Deleted while its virtual copy stays in the library. Import names the live virtual copy. The owner is then the trashed master, and prove_match returns Copy(master). (a) If the file is present, reused_copy restores the master from Recently Deleted even though the person trashed it on purpose and a live photo of that file exists. Before this commit, the live virtual copy was reused and nothing was restored. The test pins the new behaviour: xmp.rs case (1, false, &[], Master::Trashed). (b) If the TIFF is gone, the `Err(None) if !owner...deleted` guard no longer returns Gone for the live virtual copy. It falls through to Copy(master), and reused_copy restores the master and relinks it to the new render. The virtual copy, a library photo, keeps pointing at the missing old path, so master and copy no longer share a file. This contradicts Proof::Gone's own contract ("a photo in the library whose file is gone ... is never reused, relinked or changed").
   Root-cause fix: decide by the photo import matched, as well as by its owner. A live match whose owner is trashed should be treated like a library photo: reuse without restoring when the file holds the render, and return Gone when the file is missing. Restoring or relinking should happen only when every photo sharing the file is trashed. Add the file-gone variant to the test.

2. Master deleted permanently: Edit In on the unchanged original fails while a virtual copy of the edit TIFF exists, and the message misleads.
   crates/engine/src/cmd/convert.rs:633-636, 659-661, plus not_added_reason ~line 712.
   delete_permanently_ops (crates/catalog/src/lib.rs:1443) removes only the master, so its virtual copies keep a dangling copy_of. The owner is None, so the result is NotReusable, and Edit In returns "the library already has a photo with the same content (<path>), which is not an edit copy of this photo or has no file there". That path is exactly the edit copy's path and name. The command keeps failing until the person changes the original's settings or deletes the virtual copy. Before this commit, the virtual copy (the only record of that file) was reused. The test pins the failure as intended (Master::Removed), but the commit's own reasoning (never restack or restore a virtual copy) does not apply once no master exists.
   Fix: when copy_of names a photo that no longer exists, treat the surviving virtual copy as the file's owner. The deeper fix is in the catalog: permanent delete of a master should promote one virtual copy, or clear the dangling copy_of (see follow-up). At minimum the error should say the match is a virtual copy whose master was removed.

Nits
- Commit subject cites #4252 (the issue) while the branch's other commits cite #5593. This is harmless, but it is inconsistent.
- Outside the pushed range, already in the PR (51a56d8f8): crates/ui-egui/locales/*-formats.json add translations in a feature PR (AGENTS.md rule 16: English only, translations go to craft-i18n). Only one of the two new toast strings is translated; "{name} changed on disk and is in Recently Deleted; it was left as it was" has none.
- The test loops over six cases in one test fn. A failing case is labelled, but later cases don't run after the first panic.

Out-of-scope follow-ups
- Permanent delete of a master leaves virtual copies with a dangling copy_of. crates/catalog/src/lib.rs:1443 (delete_permanently_ops) and :1459. Scenario: deletePermanently on a master that has a virtual copy; every copy_of consumer (convert.rs:565 warning id, convert.rs:1006 family root, catalog local.rs:305) then resolves to a missing photo.
- Import's duplicate report names the newest photo holding a hash, never the master. crates/engine/src/import (duplicate selection). Every consumer of duplicates[0].existing has to re-resolve virtual copies itself; preferring the file's master there would be the deeper fix for this commit's bug.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 3306 passed, 11 ignored, 0 failed.
- New test external_edit_again_reuses_the_master_never_its_virtual_copy with convert.rs reverted to 8cee03cbe: fails (xmp.rs:4045). With the fix: passes.
- Edit In / external-edit tests at RUST_TEST_THREADS=2: 31 passed.
- Hygiene of the pushed range: no CRLF, no scratch files, no vendor names, only the two files the fix needs.
Checks not run
- wasm check (the change is native-only fs code inside an existing function, but the check was not run).
- ui-egui tests (the pushed range does not touch ui-egui).
- mcp/cli e2e sweeps.
- cargo xtask ci (full).
- Windows/macOS.
- Process, look and cache version numbers: not affected by the pushed range, not checked against open PRs.

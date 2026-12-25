# PR #5593 round 2: settle the review's two findings (virtual copy of an edit copy)

Code branch: claude/5593-r2b, head 44a1513db2c92f9d37993f636a61d648d2c9a1d7, base 9888e9592 (fast-forward, one commit, no
main merge).
NOT pushed as claude/5593-r2: that name already exists on origin (e6a4de696, 2026-12-12, "Reuse an Edit In copy only
while its file still holds the render", an older round on an older base that does not descend from 9888e9592). A
fast-forward was impossible and force-pushing is forbidden, so the same commit went to the new name claude/5593-r2b.
Nothing was overwritten. To use the requested name, point the PR at claude/5593-r2b, or delete or replace the old
claude/5593-r2 yourself.

## Rule (crates/engine/src/cmd/convert.rs)
The owner of the matched file is resolved once, by file_owner (convert.rs:677):
- no copy_of: the photo itself.
- copy_of names a photo: that master, only while it still holds the same file (unchanged from 9888e9592).
- copy_of names a removed photo (master deleted for good): the oldest virtual copy (lowest id) still in the library
  that shares the file and the same dangling copy_of, with its settings left as they are. This is the same family
  file_family uses (convert.rs ~1019: copies of the same root that share the file). A virtual copy in Recently Deleted
  is never the owner, so it is never restored.
Then, in prove_match:
- File present and same bytes: the owner is reused (Proof::Copy). If no owner exists (every surviving virtual copy is
  trashed), Edit In refuses, and the message now says "Recently Deleted has a virtual copy with the same content
  (path), which Edit In does not restore: it was left there" instead of "not an edit copy of this photo".
- File gone (finding 1b, convert.rs:659): relink and restore happen only when the owner is in Recently Deleted and is
  the one record of that path. If any other record points at it (a live master or virtual copy, or a trashed one), the
  family stays as it is (Proof::Gone) and the render is added as its own photo. So master and virtual copy never end
  up on different files. When everything is trashed, the trashed records are kept as they are, so a deleted virtual
  copy stays deleted.
- Finding 1a (file present, master trashed, virtual copy live): the master is restored and reused. Why: main restores
  a trashed edit copy without virtual copies on Edit In (reused_copy), and the maintainer asked to resolve the match to
  the master. The master is the edit copy, so one rule applies with or without virtual copies. Reusing it while it
  stays trashed would hand the editor a photo the library doesn't show. Reusing the virtual copy contradicts the
  maintainer. A restore is never silent now: each reused copy brought back from Recently Deleted carries
  `restored: true` in the result (copies[i]), documented in the command help. The app's toast adds "<name> was in
  Recently Deleted and is back in the library" (crates/ui-egui/src/menus/files.rs:349-354). This also covers main's
  existing restore of a trashed edit copy without virtual copies, which used to be silent. The string is English only;
  translations go to craft-i18n.
Permanent delete itself is unchanged.

## Tests
- engine tests::xmp::external_edit_again_reuses_the_master_never_its_virtual_copy (xmp.rs:3987), rewritten. It has 17
  cases, each run under catch_unwind, so every case runs and all failing cases are listed at the end. Each case checks
  the returned id and path, `restored`, stacking, that every other family record is byte-identical, at most one undo
  step, and that undo restores every record. Cases:
  - Master live, file present: plain; trashed virtual copy; copy of a copy (one trashed); three copies, two trashed.
  - Master trashed, file present: with no copies (main's case), one live copy (1a) and one trashed copy.
  - Master removed, file present: two live copies (oldest reused); oldest trashed (the next is reused, the trashed one
    stays); both trashed (refused, the message names a virtual copy).
  - File gone: master live (0 and 1 copies); trashed master with 0 copies (restored and relinked); trashed master with
    a live copy (1b) and with a trashed copy; removed master with live copies and with a trashed copy (render added as
    its own photo).
  With convert.rs reverted to 9888e9592: 10 of 17 cases fail. These are every "restored" case, the three removed-master
  file-present cases, 1b (the master was restored and relinked to -Edit-2.tif while the virtual copy stayed live), the
  trashed-family gone case, and the removed+trashed gone case. With the fix, all 17 pass.
- ui-egui tests::masking::edit_in_tells_the_user_a_trashed_edit_copy_is_back_in_the_library (masking.rs:1737), new.
  With files.rs reverted it fails (the toast said only "...-Edit.tif opened for editing; it is stacked with the
  original"). It passes with the change.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: FAILS, with "drop of a value that does not implement
  Drop" in test files this change doesn't touch (icon_button_tests.rs, tests_text_button.rs,
  point_color_controls_tests.rs, history_sdk_action_tests.rs, date_picker/interaction_tests.rs). None are in
  files.rs or masking.rs. This is the local toolchain (rustc 1.98.1); it was not compared with main's CI.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 3306 passed, 0 failed, 11 ignored.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib edit_in: 8 passed.
- cargo xtask wasm: passes (its warnings are in files this change doesn't touch).
Not run: cargo xtask ci (quick or full), the full ui-egui suite (out of memory here), mcp/cli e2e, Windows/macOS.

## Follow-ups (not changed)
- Permanent delete of a master leaves a dangling copy_of (crates/catalog/src/lib.rs:1443 delete_permanently_ops). It
  should promote a surviving virtual copy or clear copy_of. Scenario: deletePermanently on a master that has a virtual
  copy, then any copy_of consumer resolves to a missing photo. Edit In now copes with it; the catalog fix is separate.
- Import's newest-wins hash look-up (import/job.rs ~426) still names a virtual copy for duplicates and for
  onDeleted restore. This is unchanged from round 1's follow-up.
- The review's nits: commit 9888e9592's subject cites #4252, and locale files in 51a56d8f8 add translations in a
  feature PR. Neither was touched (no history rewrite).

## Draft PR title and body addition
Title (unchanged): Edit In: reuse a proved edit copy, never a virtual copy of it
Body addition:
Edit In resolves the photo import matched to the owner of its file. That is the master while it holds the file; if
the master was deleted for good, it is the oldest virtual copy still in the library, with its settings untouched. A
virtual copy in Recently Deleted is never restored. When the edit copy's file is gone, Edit In relinks and restores
the trashed copy only if it is the file's one record. Otherwise the whole family stays as it is and the render is
added as its own photo. A trashed edit copy that comes back is reported (`restored` in the result, and a toast
note). Part of #4252.

## Reply for the reviewer's thread
Thanks, both settled in 44a1513db.
1b: with the file gone, Edit In now relinks or restores only a trashed edit copy that is the file's one record. If
any other photo still points at that path, the family is left as it is and the render becomes its own photo, so
master and virtual copy can't end up on different files.
1a: I kept restoring the trashed master. That is what main does for a trashed edit copy without virtual copies, and
the master is the edit copy, so one rule covers both. It is no longer silent: the result carries `restored: true` and
the toast says "<name> was in Recently Deleted and is back in the library".
2: with the master deleted for good, the oldest virtual copy still in the library owns the file (the same family
file_family uses) and is reused with its settings untouched. A trashed one is never restored, and when all are
trashed the error now says it's a virtual copy in Recently Deleted.
The test now runs 17 cases independently, including file-gone variants and undo. 10 fail on the previous commit.
Making permanent delete promote or clear copy_of is left as a follow-up.

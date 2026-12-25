PR #5593, round 3: review findings of claude/report-5593-r2-review

Branch: claude/5593-r3b (claude/5593-r3 already exists on the remote, so this round uses claude/5593-r3b)
Head: 3e50ae981
Base: 44a1513db (claude/5593-r2b), a fast-forward of it. No main merge. Merge base with upstream main stays 3d41fca51.

What changed
1. Translations taken out (rule 16). The 17 lines the PR added under crates/ui-egui/locales/*-formats.json (the key
   "{name} changed on disk and could not be read again; it was left as it was") are removed. Every locale file now
   matches the merge base 3d41fca51 exactly (git diff 3d41fca51 -- crates/ui-egui/locales is empty). The English keys
   stay; translations can go to storytold/craft-i18n.
2. Finding 2, the refusal message (crates/engine/src/cmd/convert.rs, not_added_reason). Import names the newest photo
   holding the content, which can be a trashed virtual copy of a library photo. The message is now built from that
   photo's file owner (file_owner): owner in the library -> "the library already has a photo with the same content";
   owner in Recently Deleted -> "Recently Deleted has a photo ..."; no owner and the matched copy is trashed -> the
   virtual-copy text. Before, the renamed-original case with a trashed virtual copy said "Recently Deleted has a
   virtual copy ... which Edit In does not restore", while the real reason is a library photo that is not this
   photo's edit copy.
3. Nits.
   - crates/ui-egui/src/menus/files.rs: notes for restored copies show the whole path when two restored copies in one
     batch share a file name, as the warned-file notes above them do.
   - crates/engine/src/tests/xmp.rs: the Refused case no longer checks for the words "virtual copy"; it checks that the
     message names the file holding the content, plus the existing "nothing changed" relations.
   - convert.rs warnings `id`: named by the file's live owner (file_owner), falling back to the photo import matched,
     so it never names a master removed for good.

Tests
- external_edit_again_after_renaming_the_original_never_reuses_the_old_copy (crates/engine/src/tests/xmp.rs) gains a
  step: a trashed virtual copy of the old copy, which import then matches, must give the same refusal text as before it
  existed (a relation, not chosen wording), with nothing to undo and no stray render.
  Revert check: with convert.rs set back to 44a1513db it fails at xmp.rs:2510 ("the reason is the file's owner, not
  the trashed virtual copy import matched"). With the change it passes.
- external_edit_again_reuses_the_master_never_its_virtual_copy passes with the new relation check (all 17 cases).
- No new test for the same-name restored-copy note: it is a few lines that mirror the warned-note code above them
  and can be checked by reading (rule 29); a test needs two restored edit copies of one name in two folders in one batch.

Checks
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 3306 passed, 0 failed, 11 ignored.
- cargo test -p lightcraft-ui-egui --lib -- edit_in i18n:: (RUST_TEST_THREADS=2): 59 passed, 0 failed (catalogs_load,
  catalogs_agree_on_placeholders and the Edit In toast tests included).

Not run: the full lightcraft-ui-egui suite (runs out of memory here), MCP/CLI e2e, the wasm check (no lower-layer
code changed), cargo xtask ci, Windows/macOS legs.

Follow-ups
- None new.

Reply for the maintainer's thread
Done, and a bit more since 8cee03cbe. Edit In now resolves the photo import matched to the photo whose file it is: the
master while the master still holds the file, or, if the master was removed for good, the oldest of its virtual
copies still in the library. Only that photo is reused, and only while it still holds exactly the rendered file. A
virtual copy is never handed to the editor, restacked or restored: a deleted virtual copy stays in Recently Deleted.
A trashed master comes back like any trashed edit copy, and the result and the toast say it was restored. If the edit
file is gone, it is relinked to the new render only when the trashed master is the file's only record; otherwise
nothing in the family is touched and the render is added as its own photo. When nothing can be reused, Edit In
refuses, changes nothing, and the message now names the real reason (the file's owner), not whichever copy import
picked. I also took out the translations this PR had added; they belong in craft-i18n.

PR body text to add
Edit In again resolves the photo it matched to the photo whose file it is: the edit copy itself while it holds the
file, or, when it was removed for good, the oldest of its virtual copies still in the library. Only that photo is
reused, and only while its file holds exactly the new render. A virtual copy is never reused, restacked or restored,
so a deleted virtual copy stays in Recently Deleted. A trashed edit copy is restored, and the result (`restored`) and
the notice say so. A missing edit file is relinked to the render only when the trashed edit copy is its only record;
otherwise the render is added as a photo of its own. When no photo can be reused, Edit In changes nothing and its
message names the photo that holds the file. This PR adds English text only; translations go to craft-i18n.

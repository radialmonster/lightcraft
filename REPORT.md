Independent review: claude/5593-r2b (head 44a1513db) for PR #5593 (PR head 8cee03cbe)
Weighted range: 8cee03cbe..44a1513db (9888e9592, 44a1513db). Merge base with upstream main: 3d41fca51.

Verdict: NOT CLEAN (one rule-level finding that covers the whole PR. The pushed range itself has no blocking defect.)

Findings, most severe first

1. (rule 16, whole PR, not the pushed range) The PR adds translations. All 17 crates/ui-egui/locales/*-formats.json gain the key
   "{name} changed on disk and could not be read again; it was left as it was". Feature PRs add English only, and translations
   go to storytold/craft-i18n. The PR also covers only one of its two new keys, which is uneven: its sibling
   "{name} changed on disk and is in Recently Deleted; it was left as it was" and the new
   "{name} was in Recently Deleted and is back in the library" have no translations.
   Fix: drop the 17 lines and send them to craft-i18n. See "Translations" below: dropping them breaks nothing.

2. (low) crates/engine/src/cmd/convert.rs:733-744, not_added_reason. The message names import's newest duplicate, the same
   "newest wins" match that 9888e9592 works around in prove_match, not the file's owner. Scenario: the original was renamed,
   so the old copy beach-Edit.tif no longer counts as an edit copy by name (#6138). Its master is in the library and its
   newest virtual copy is in Recently Deleted. Edit In refuses, which is correct, but the error says "Recently Deleted has a
   virtual copy with the same content ... which Edit In does not restore". The real reason is that a library photo that is
   not this photo's edit copy holds the content. Fix: build the message from file_owner(existing) (owner in the library ->
   the "library already has a photo" text; no owner -> the virtual-copy text).

Nits
- crates/ui-egui/src/menus/files.rs:351-354: notes for restored copies use only the file name, while the warned notes just
  above add the folder when two files share a name. Two restored copies of one name in a batch read the same.
- crates/engine/src/tests/xmp.rs (new test, Refused case): asserts that the error text contains "virtual copy", which ties the
  test to chosen wording. Rule 28 prefers a relation, e.g. that nothing changed, which the test also checks.
- convert.rs:565 (warnings `id`) still names p.copy_of for a virtual copy whose master was removed for good, i.e. an id
  naming no photo. This is from an earlier commit, not this range. file_owner would give the live owner.

Checked and fine
- file_owner/prove_match: a virtual copy is never restacked or restored. A trashed master is restored and reported
  (`restored` in copies[], spec text updated, toast). A gone file is relinked only for a trashed sole record. With every
  record trashed after the master was removed for good, Edit In refuses and changes nothing.
- Undo is one step, and every other family record is left unchanged. Cost: two O(n) scans over the catalog per match, on
  a command path only, not an interactive one.
- No GPU, HDR, output-space or platform-specific code is touched. No version numbers changed. No CRLF, scratch files or
  vendor names in the diff or the commit messages. Commit 9888e9592 is labelled #4252, the PR branch's issue; the others
  are labelled #5593.
- Toast: goes through toast_for, like the existing warning notes. English key through tr_format!.

Translations the whole PR adds or changes under crates/ui-egui/locales (against merge base 3d41fca51)
One added key, "{name} changed on disk and could not be read again; it was left as it was", in each of: cs-formats.json,
de-formats.json, es-formats.json, fi-formats.json, fr-formats.json, id-formats.json, it-formats.json, ja-formats.json,
ka-formats.json, pl-formats.json, pt-br-formats.json, ru-formats.json, sv-formats.json, uk-formats.json, vi-formats.json,
zh-hans-formats.json, zh-hant-formats.json. No existing key is changed or removed.
Removing all 17 lines breaks neither the build nor a test. With them removed, the lightcraft-ui-egui lib (build.rs compiles
the catalogs) builds, and cargo test -- edit_in i18n:: passes 59 of 59, including catalogs_load, catalogs_agree_on_placeholders
and the Edit In toast test, which checks English text. The locale files then match the merge base exactly. Not run without
them: the rest of the ui-egui suite (no other test names this key).

Out-of-scope follow-ups
- None new beyond nit 3.

Checks run
- cargo fmt --all --check: clean.
- git diff --check and a CRLF scan of the whole PR diff: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: only the known drop_non_drop errors in
  lightcraft-ui-egui test files (19). Nothing in changed or non-test code.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 3306 passed, 0 failed, 11 ignored.
- cargo test -p lightcraft-ui-egui --lib -- edit_in i18n:: (RUST_TEST_THREADS=2): 59 passed, 0 failed.
- Revert check: with convert.rs and menus/files.rs set back to 8cee03cbe, external_edit_again_reuses_the_master_never_its_virtual_copy
  fails (12 of 17 cases) and edit_in_tells_the_user_a_trashed_edit_copy_is_back_in_the_library fails (masking.rs:1757).
Not run
- The full lightcraft-ui-egui suite (runs out of memory here), MCP/CLI e2e, the wasm check (no shared lower-layer code
  changed), cargo xtask ci, and Windows/macOS legs.

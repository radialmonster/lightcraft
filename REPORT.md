# 6977-r1 report

Branch claude/6977-r1, head ad280bd57dc555fd7da1da113091c8cfb083009f, one commit on top of PR #6977 head abbe8f200b60728df2a53d7f60d48b9e135a3715 (no rebase).

## Root cause
1. The import commands kept the list of replaced profile copies (Added::replaced) in a local variable, and the deletion came after "s.save_prefs()?". A failed save returned early and dropped the list, so nothing removed those copies afterwards, and later saves didn't know about them.
2. Removal, after an import's save and in remove_luts (profile.deleteImported / profile.deleteGroup), deleted a file without checking whether another profile still named it. The prefs file can name one copy for two profiles, and lut_profiles::trusted accepts that.
3. docs/whats-new.md said the import "reads and reports" every file when the prefs can't be saved, but the command returns the save error and no rows.

## What changed
- library.rs: Library has a new list, replaced_copies. Session::remove_copies_after_prefs_save adds to it. Session::save_prefs empties it after a write that succeeds and removes those copies (lut_profiles::remove_unnamed_copies). This is the only place they are removed, whichever command makes the save. The list belongs to the open library: a library closed before any save succeeds keeps the copies, which its prefs still name.
- profile.import and preset.import add Added::replaced to that list before they save. look_profiles::remove_replaced is gone.
- lut_profiles::named_by_a_profile checks the session's LUT and camera profiles. remove_unnamed_copies and remove_luts skip any copy a profile still names.
- docs/whats-new.md: says that the batch is added and the import ends with the save's error and no list of files. Also says that the old copy goes with the next save that succeeds, unless another profile still uses it.

## Tests (crates/engine/src/tests/look_profiles.rs)
- a_replaced_copy_goes_with_the_next_save_after_a_failed_one: a reimport while prefs.json is blocked fails. With the prefs writable again, profile.renameImported saves them, and the replaced copy must then be gone. Without the change it fails (line 376: the copy stays).
- a_copy_two_profiles_name_stays_while_one_still_names_it: profiles b and c name a's copy, and the library is reopened. Reimporting a changed a keeps that copy, deleting b keeps it, and deleting c removes it. Without the whole change it fails at line 415 (the reimport's save removed the shared copy). With only the remove_luts filter reverted, it fails at line 417 (deleting b removed it).

## Checks
Ran: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (ok); cargo test -p lightcraft-engine --lib tests::look_profiles at RUST_TEST_THREADS=2 (89 passed); the two revert runs above.
Not run: the wasm check (cargo xtask wasm couldn't build here: the wasm32 target isn't installed, and it failed in dependencies, send_wrapper/fetch/wincolor, before reaching this code); the full engine lib suite; cargo xtask ci --quick; the ui-egui, mcp and CLI suites.

## Follow-ups
- None found beyond the brief. Note: a copy that a library still lists after it is closed without a successful save is kept on purpose, because those prefs name it.

## PR body sentences to change
I couldn't read the PR body: GitHub API access to storytold/lightcraft isn't enabled for this session. These are the sentences in the PR commit (abbe8f200) that the body most likely repeats:
- "The old copy is removed only once the preferences naming the new one are saved; a failed save leaves the saved Look and its copy as they were." Add: the next save that succeeds, whichever command makes it, removes it, and never a copy another profile still names.
- Any sentence that says the import "reads and reports" every file when the prefs can't be saved: it adds the batch and returns the save's error, with no rows.
- Any sentence that says the import command removes the replaced copies after its own save: the library's next successful save of the preferences removes them.

## Draft PR title and body (for the combined branch)
Title: Profile import: save once after the batch, keep a Look's old copy until a save names the new one

Body:
A profile import saved the preferences inside its profile step and stopped when that save failed. The presets, effects and camera profiles of the same batch were never added. It also overwrote a reimported Look's library copy before the save: if the save failed and the app was closed, the Look reopened with its old settings and the new file's colour table.

Each import command now saves the preferences once, after its whole batch. When the save fails, the batch is still added and the command returns the save's error. A Look whose file changed gets its copy in a new file. The old copy stays with the open library until a save of the preferences succeeds, whichever command makes it, and is then removed unless a profile still names it (the preferences may name one copy for two profiles). Deleting a profile no longer removes a copy another profile still uses.

Tests: a failed save keeps the batch going and the saved copy with its settings; a replaced copy goes with the next save that succeeds; a copy two profiles name stays until neither does. Each fails without the change.

Checks run: fmt, clippy -D warnings --all-targets for lightcraft-engine, and its look_profiles lib tests. Not run: the wasm check and the full suites.

Fixes #5769

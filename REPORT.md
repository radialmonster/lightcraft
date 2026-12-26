# Report 6977-d1

Branch claude/6977-d1, head cda46cd9097b442510adedf6dc121215ddf09ca7, one commit on PR #6977 head 83c3d6ba8dc0c42a17d21a265d00595b85711131 (merge base with upstream/main 47d9fef1b).

Note: this session could not read the PR's review threads (the GitHub API for storytold/lightcraft is not reachable from here); the work follows the brief's wording, and each point below says how it was read.

## Root causes and changes
1. A copy named under another spelling. `named_by_a_profile` (crates/engine/src/cmd/lut_profiles.rs) compared paths only by their text, so a profile naming its copy as `Profiles/../Profiles/x.xmp` (or another letter case, a link) did not protect it: a reimport of another profile sharing that file, or the deletion of one naming it the plain way, removed the file under it. Now the same path matches first, then file identity on disk (`safe_file::same_file_strict`); when the identity can't be told (unreadable metadata, no file ids, wasm) the file counts as named and is kept. Both callers (removal after a landed save, and Delete Profile) go through it.
2. prefs.json unreadable at open. A copy written in a session whose prefs.json couldn't be read at open (unreadable: never written this session; damaged: set aside) was still listed as "never named by a save", so a newer version replacing it removed it at once, though the prefs on disk (or the kept copy) may name it. `Library::prefs_unread` is now set at open when prefs.json existed but couldn't be read, and while it holds `remove_copies_after_prefs_save` sends every replaced copy to the wait-for-a-landed-save list and records nothing as unsaved. A save that lands (only possible for the damaged, set-aside case) clears it.
3. Batch runners and notSaved. The import keeps answering with its rows and `notSaved` (no error for the UI, the CLI or a single command call), as Edit In and erased files do, and the runners (MCP `command_batch`, `lightcraft-cli run` and `snapshot`) read it through `lightcraft_mcp::result_failed` like those. The PR head already had that reading, but only a unit test on hand-made JSON covered it; a new test drives `command_batch` through a real headless session whose prefs can't be written, for both commands, and checks the step keeps `ok: true` with its rows, counts as failed and stops the batch, while `command_run` of the same import is not an error. No runner code changed: none was found that misses it (MCP, CLI run, CLI snapshot are the only ones). If the thread meant another runner, that is open.
4. `notSaved?` is listed in the result shapes of both `profile.import` and `preset.import` descriptions, with what it means.

## Tests
New, engine (crates/engine/src/tests/look_profiles.rs):
- a_copy_another_profile_names_under_another_spelling_stays: fails without the change (the shared copy is removed when the other profile is reimported, line 573).
- a_copy_is_kept_when_the_prefs_could_not_be_read_at_open: fails without the change (the copy is removed at once, line 606).
Both were run with library.rs and lut_profiles.rs put back to the PR head: both fail; with the change both pass.
New, MCP (crates/mcp/src/tests.rs): a_batch_counts_an_import_whose_preferences_were_not_saved_as_failed. It passes on the PR head too (it guards the end-to-end reading; no MCP code changed).
The identity-unknown branch has no test: as root on Linux a folder can't be made unreadable, and there's no hook to fake metadata errors.

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib look_profiles lut_profiles preset_files (101 passed); cargo test -p lightcraft-mcp --lib import batch (10 passed).
Not run: cargo xtask ci (full or --quick), the wasm check, ui-egui tests (ui-egui unchanged), Windows (the identity check uses the existing Windows file-id code; not exercised here).

## Follow-ups
- crates/engine/src/look_profiles.rs write_copy: when the profile has no copy of its own in the folder (`own` is None), the new copy goes to `<stem>.xmp` even when a file of that name is there. With prefs.json unreadable at open (no profiles loaded), importing a profile whose copy the unreadable prefs name overwrites that copy. Pre-existing (before this PR too); scenario: make prefs.json unreadable, reopen, import the same profile file with new settings.
- Damaged prefs.json set aside as prefs.json.corrupt-N: after the first landed save the copies that kept file names become removable again, though a person restoring the kept file would want them. Out of scope of the brief ("unsaved" only).

## Draft PR addition (commit message)
Profile import: match a copy by file identity, and keep copies while prefs.json couldn't be read at open

Body addition for PR #6977:
- A copy a profile names under another spelling (a `..` path, another letter case, a link) is never removed with another profile's replaced copy or deleted with another profile: the files are compared by identity after the path, and a copy whose identity can't be read is kept.
- In a library whose prefs.json couldn't be read when it opened, no copy counts as never saved: replaced copies wait for a save that lands.
- `profile.import` and `preset.import` list `notSaved?` in their descriptions. Batch runners count such a step as failed while the import stays applied; a test now covers this through a real session.

Reviewed: f497c527d7d43778369eb9d16385d2d69ed23832
Verdict: NOT CLEAN

Review of pull request #6885 (issue #3434) as a whole: claude/6885-d11 against merge base 5c895eda8 (upstream main). Read-only.

Neighbour list (made before reading the author's report)
- Writers of the word or of History on a new record: start_from_file (file import, Local browse, Synchronize Folder, the catalogue's file step), the matching-bytes original (lightroom_catalog.rs:1901, copies embedded_lens), offline rows, catalogue virtual copies, Duplicate, Virtual Copy made here, the Remove+Add repair.
- Writers of a person's change: develop commands (set_develop, lib.rs:3256), drag end, history.restore, Paste/Sync, Clear History, and lens choice (lens_choice.rs:66-84) for the photo and the virtual copies that share its file.
- Writers of embedded_lens that aren't a person: lens_ops (Reload, lens refresh), relink (missing.rs:379), Convert to DNG (convert.rs:541, commit.rs:691), import probes. None writes Chosen; Paste and Sync don't copy it.
- Readers: settings_by / edited_here; stored_edited (lightroom_catalog.rs:1860), packet_on_import_look (2226), Duplicate (convert.rs:1397), Clear History (develop.rs:2212), sidecar writer (sidecar.rs:1363).
- Orders: import then lens choice then catalogue import; catalogue import then re-import (with and without updateExisting); undo of each; an older library and an older release.

Findings

1. Medium. A lens profile chosen here, on a photo whose lens correction is already on, leaves no History step, and since this head the record's word outranks the choice, so it reads as nobody's edit. crates/engine/src/cmd/lens_choice.rs:72 (steps are pushed only inside `if !f.develop.optics.lens_profile`) with crates/catalog/src/model.rs:861-865 (word before the Chosen lens).
   Scenario: a raw whose file carries lens data is imported. Photo::camera_defaults (model.rs:759) turns lens correction on, and start_from_file sets settings_by_no_one. Or the lens refresh / Reload turns it on (convert.rs:1085). The person then picks a lens in the Optics panel. ops_for writes SetEmbeddedLens Chosen and SetMeta, with no SetDevelop and no History step. settings_by is now NoOne (on d10 it was Person). The person then imports a catalogue that lists the photo (default, no updateExisting). stored_edited is false (1860), so the catalogue's develop settings replace the photo's. If the catalogue has profile corrections off, the chosen lens no longer applies. preservedExistingEdits doesn't count it, and nothing says so. The sidecar writer then writes lc:edited False for it. One undo brings it back, but nothing tells the person to undo.
   Probe: a test in tests/lens_choice.rs (raw with lens_profile on and the word, then ops_for, then commit) fails with "a person chose the lens: [] NoOne". I removed the probe afterwards.
   It also makes three statements on this head false: the doc of settings_by (model.rs:850-851, "Only records an earlier version wrote ... have the choice without one"), the author's Root cause line "A lens choice made here adds a History step, which outranks the word", and What's New / docs/lightroom-catalog-import.md ("or with a lens profile you chose ... still keeps your edits"). The test choosing_gives_the_photo_and_its_copies_the_profile_in_one_undo_step only covers a photo whose correction was off, so it proves less than its comment says.
   Fix at the cause: the rule is "a person's change = a History step". Lens choice is a person's change even when it flips no develop field, so ops_for always adds the step for the photo and for each copy it changes: the Import step when History is empty, then a "Lens Profile" step holding the settings. The SetDevelop stays conditional. Then the Chosen clause in settings_by really is for older records only, and the reorder stays right. Test: correction already on, word set, choose a lens, then a catalogue import keeps the settings and counts the photo, and undo takes the step and the lens back. Do the same for a virtual copy that shares the file.

Root cause
- My own trace of d11's fix (before reading the author's): finding 1 of the d10 review was a lens fact copied with the bytes (lightroom_catalog.rs:1915) and read as provenance ahead of the record's own word. Putting the word first does remove that cause for every copied fact: a new record this build makes carries the word, and nothing copies History. I agree that this part is fixed at the root. Copied-lens orders I went through: matching-bytes original on first import and re-import (now NoOne, tested), catalogue virtual copy (History cleared, word set), Duplicate (copies word and lens together, a step for a Person record), Virtual Copy made here (its own step), Paste/Sync (don't copy embedded_lens; a lens_profile change adds a step), undo of a lens choice (takes the lens and any steps back), updateExisting on an Unknown record (gets the word through the repair).
- What the reorder exposes is not a symptom fix but an incomplete root. It relies on "every person's change has a History step", and lens choice breaks that rule whenever the correction is already on (finding 1). On d10 the Chosen clause hid this gap; on d11 it is a person's choice read as nobody's. The cause is in the writer (lens_choice.rs:72), not in the reader. A special case in settings_by would bring back the copied-lens fault, so the fix belongs in the writer.
- I found no other person's change without a step: set_develop's no-op return (lib.rs:3256) changes nothing, mask attaching and drag-return writes are bookkeeping, and history.restore keeps History.

Regression pass (whole diff against main; inputs whose result differs)
- stored_edited (1860): edited.is_some() becomes settings_by != NoOne. Differs for: an edit time plus the word (file, browse or catalogue settings), now replaced (intended); History without an edit time, now kept; a Chosen lens without the word, now kept; a Chosen lens with the word, now replaced. That includes the matching-bytes copy (intended) and a lens chosen here with the correction on (finding 1).
- preserved (1980): the just-imported exclusion is gone. A just-imported original whose sidecar is ours with lc:edited True, or with no mark, is now counted (documented).
- packet_on_import_look (2002): a usable packet over settings nobody made, or Unknown under updateExisting, goes on the import look. A packet with nothing usable doesn't (maintainer thread _C, tested).
- library_row_start: packet_edit moved, same logic.
- Repair (2108): also fires when the word changes. The new test checks albums, manual order, stack, versions, keywords and selection after the repair and after undo.
- Catalogue copy (1883): the master's History is no longer copied (intended).
- Duplicate (convert.rs:1393), Clear History (develop.rs:2210), lens_choice (79), start_from_file (commit.rs:370), the sidecar writer and reader: as in the d10 review, unchanged since.
- settings_by order (new in d11): a record with the word and a Chosen lens and no step went from Person to NoOne. That is intended for copied lenses and wrong for a lens chosen here (finding 1).

Brief points
- Format number: main's newest is still 36 (upstream 22b0853ab). 37 is free, and none of open pull requests 6980, 7015, 7030 or 6941 uses 37. The head merges cleanly with today's main.
- Maintainer review 12-27 16:18: (1) format: settled, see above. (2) a packet with nothing usable doesn't reset: packet_edit filters sentinels, non-numeric values and skipped metadata, and the tests pass on this head. (3) interrupted import on an older library: the file step's record now says NoOne by itself, so a retry replaces it. The cut-short test runs on the upgraded-at-open and deferred libraries and passes. Settled at the root.
- How it meets #6980 (open, 963e14358) in apply_prepared: #6885 puts the record back on its file import look (packet_on_import_look, 2002) after the row's look and before the packet is read. #6980 then reads the packet's metadata, fits the look to the camera, and applies the develop settings. That order composes: the reset uses p.import_defaults(), which #6980's offline_row_look has already set. One point to check at that merge: #6980 records `from_look` = the settings' profile before the reset. A reset that changes the profile, for a record whose import look's profile differs from its settings', makes `still_on` drop the fit for that row. Not a finding here, a merge note.

Nits
1. docs/lightroom-catalog-import.md and settings_by's doc say a record read from an older sidecar (no lc:edited) is kept and counted. That holds for the file step's records. A matching-bytes original read from such a sidecar inside apply_prepared (existing_id None, keep_develop false) is replaced, as on main. The docs could say "a photo already in the library".
2. tests/lens_choice.rs a_lens_chosen_by_an_earlier_version...: fine, but once finding 1 is fixed, add the correction-already-on case next to it.

Out-of-scope follow-ups
- updateExisting on a Person record replaces develop but keeps History, whose last step holds the old settings (lightroom_catalog.rs:2128; main writes no History op either).

Checks run
- rustup update stable, then rustc 1.101.0. cargo +stable clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings: ok.
- cargo fmt --all --check: ok. git diff --check over the whole diff: ok. No CRLF.
- cargo test -p lightcraft-catalog --lib, RUST_TEST_THREADS=2: 627 passed, 0 failed, 5 ignored.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lightroom_catalog convert lens_choice lens_refresh history duplicate synchronize_lists: 403 passed, 0 failed.
- Probe for finding 1: fails as described.
Not run: the full engine suite, the ui-egui suite (no change there), clippy for the desktop app (Photo is built only through Photo::new; no cfg code touched; whole-repository search for settings_by, SettingsBy and settings_by_no_one found no cfg(windows), macos or wasm32 use), the wasm check (only a serde field and plain code changed since the author ran it), the mcp e2e tests, Windows and macOS builds.

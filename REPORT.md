Reviewed: 5d5aefe742488e62d72ff86f82f758c567aebadb
Verdict: NOT CLEAN

Review of pull request #6885 (issue #3434) as a whole, claude/6885-d10 against merge base 5c895eda8 (upstream main). Read-only.

Neighbour list (made before reading the author's report)
- Writers of new records: file import, Local browse, Synchronize Folder, merge output (all start_from_file), the catalogue's file step and its retry, catalogue rows (new, offline, virtual copy, matching-bytes original, repeated rows), Duplicate, Virtual Copy made here.
- Writers that change develop on an existing record: a person's edits (develop_op, interaction drag, version.restore, Paste/Sync), lens choice, lens refresh / Reload / relink (lens_ops), Clear History, undo of the first edit, history.restore, the catalogue import's Remove+Add repair.
- Readers: catalogue stored_edited, keep_develop, preserved count, packet_on_import_look; Duplicate; Clear History; the sidecar writer (also embedded in DNGs); the sidecar reader.
- Storage and other versions: AddPhoto in the log and the snapshot, format 37 row, fixture, a library left at an older format, an older release saving our sidecar (lc:* is owned, so lc:edited goes), wasm (serde field only).

Findings

1. Medium. A matching-bytes original inherits a hand-chosen lens from the other photo, so it reads as a person's edit, and the #3434 symptom comes back. crates/catalog/src/model.rs:858-860 (settings_by checks embedded_lens.source == Chosen before the record's own word) together with crates/engine/src/lightroom_catalog.rs:1915 (the new record copies duplicate.embedded_lens, the Chosen source included).
   Scenario: the library has Other/copy.ARW, and a person chose a lens profile for it in the Optics panel. Import a catalogue whose row names Photos/test.ARW, which has the same bytes, an XMP sidecar setting Exposure +1 and Contrast +30, and a cached packet setting only Exposure -0.5. The new record is made from its file (start_from_file sets settings_by_no_one), but it carries the other photo's Chosen lens. So edited_here() is true, packet_on_import_look (2225) skips it, and the packet merges onto the sidecar: Contrast stays 30. On a later re-import of the same catalogue, stored_edited is true, so the photo keeps the old settings and preservedExistingEdits counts it, though nobody here touched it.
   Probe: I added the case "same bytes, lens chosen" to a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders (SetEmbeddedLens with source Chosen on the other photo after its import). It fails at tests.rs:780 with "not the file's Contrast: left 30, right 0". The 8 existing cases pass. I removed the probe afterwards.
   Fix at the cause: the Chosen clause exists only for records written before choosing a lens added a History step, and those records never carry the word. Check settings_by_no_one before the Chosen clause in settings_by (History, then the word, then Chosen, then the edit time). That gives every record this build makes its own word, whatever lens fact was copied onto it. Add the probe case to the test.

Root cause
- Issue #3434: a catalogue import decided "a person edited this" from Photo.edited, which a person's edit and a file or sidecar read both set. The cause is that the library did not record who made a record's settings. This round fixes that where records are written: one stored bool (format 37) is set by import, browse and catalogue writers. Settings_by ranks History over it, so it never needs clearing, and lc:edited carries it through sidecars. Records that don't say read as Unknown and are kept, as on main. This removes the guess rather than adding another check in a reader. It also closes the interrupted-import thread: the file step's record says NoOne by itself, so a retry replaces it.
- The remaining gap (finding 1) is one rule left from the guess: a lens fact on the record is still read as provenance, ahead of the record's own word. Embedded_lens is copied between records as a fact of the file, so it can say "a person" for a record nobody touched. This is a symptom-level rule that outranks the root-level word, which is why the verdict is NOT CLEAN.
- Paths I tried that end at the same fault, besides finding 1: Duplicate (copies the word; a person's record gets a "Duplicate" step), Virtual Copy made here ("Virtual Copy" step), catalogue copy (History cleared, gets the word), undo of the first edit (History empty again, settings back: NoOne is right), Clear History (keeps a step for Person and Unknown, stays empty for NoOne), version.restore / Paste / Sync / lens choice (all add a step), the interaction drag (the step is added when it ends), lens refresh / Reload / relink (bookkeeping, no step, word kept; the first edit's Import step is then taken from the current settings: brief point 5 is settled, the test going_back_to_import_after_a_lens_refresh_keeps_the_correction covers it), and an older release (it cannot open a v37 library; one left at an older format drops the word, so the record reads Unknown and is kept). I found no path where a person's History is emptied while their settings stay.

Brief questions
(1) The Remove+Add repair (lightroom_catalog.rs:2108-2116) copies the whole stored record (or the earlier row's staging) and changes only kind and the word. Catalog RemovePhoto (catalog lib.rs:1172) does not touch albums, their manual order or stacks, and everything else is on the record: keywords, flags, versions, regions/people, master link, Local state. Selection survives because the photo exists after the batch. The inverse AddPhoto(old) restores it all on undo; the author's test undoes and checks the word. The cost: media.forget (engine lib.rs:1877) drops each such photo's cached decode, the log holds the whole record once per photo, and AddPhoto marks every tally changed. No data is lost. An op of its own (a SetSettingsBy carrying one bool, in format 37) would be leaner and would not depend on which fields the staged record carries. I'd prefer it, but the current form is correct (nit 1).
(2) The word stays true after a person's edit by design, and History outranks it. Finding 1 is the one case I found where the record reads as Person without one. I found none the other way round: a person's edit read as NoOne.
(3) A new photo's History is empty until the first edit, as on main: the Import step at the first edit, "No edits yet.", query lists. The exception is a sidecar of ours with lc:edited True: History gets Import plus "Settings from XMP" (intended and documented).
(4) An older release refuses a v37 snapshot, as whats-new says. In a library left at an older format, the word is appended under that format and dropped by an older build's compaction, which gives Unknown and keeps the settings, as main does. The journal doc, the FORMATS row, docs/catalog-persistence.md, the v37 fixture and the tests_stored fixture ops are all present and consistent.
(5) Settled for lens refresh, Reload and relink, which all go through lens_ops: History stays empty, so the first edit's Import step holds the current settings, lens on.

Regression pass (changed conditions against main; inputs whose result differs)
- stored_edited (1858): edited.is_some() becomes settings_by != NoOne. It differs for: an edit time plus the word (file, browse or catalogue settings), now replaced (intended); History without an edit time, now kept (conservative); a Chosen lens without an edit time, now kept (intended); a matching-bytes record that inherited Chosen, now kept (finding 1).
- preserved (1980): the just-imported exclusion is gone. A just-imported original whose sidecar is ours with lc:edited True, or with no mark, is now counted (documented).
- packet_on_import_look (new, 2002): a usable packet over settings nobody here made goes on the import look. This differs for NoOne records, and for Unknown records under updateExisting (intended).
- library_row_start: packet_edit moved out, same logic.
- Repair condition (2108): also fires when the word changes. This is now an ordinary case for library photos, see (1).
- Catalogue copy (1885): the master's History is no longer copied (intended).
- Duplicate (convert.rs:1393): History was empty on main. Now a Person record gets a "Duplicate" step and the cursor is reset.
- Clear History (develop.rs:2210): a NoOne record keeps an empty History instead of getting "Cleared History".
- lens_choice (79): Import (when History is empty) and Lens Corrections steps, in the same undo step.
- start_from_file (commit.rs:370): the word goes on new records without a sidecar or with another app's settings; ours with lc:edited True get two steps.
- Sidecar writer: lc:edited True, False or absent. Reader: anything other than true or false counts as unsaid.
I found no other difference from main.

Nits
1. No test checks that the Remove+Add repair keeps album membership, manual order, stacks, versions and keywords. A dedicated op would remove the question (see (1)).
2. settings_by's doc (model.rs:842-853) lists the Chosen lens rule first. It should say the rule is for older records only, once finding 1 is fixed.

Out-of-scope follow-ups
- update_existing on a record a person edited replaces develop but keeps History, whose last step then holds the person's old settings (lightroom_catalog.rs:2128; main writes no History op either).

Checks run
- rustup update stable, then rustc 1.101.0. cargo +stable clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: ok.
- cargo fmt --all --check: ok. git diff --check over the whole diff: ok. No CRLF.
- cargo test -p lightcraft-catalog --lib, RUST_TEST_THREADS=2: 627 passed, 0 failed.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lightroom_catalog::tests convert::tests duplicate lens_choice synchronize_lists history: 299 passed, 0 failed.
- Revert probe: with the word dropped from the repair condition, an_older_unedited_record_says_who_made_a_catalogs_settings fails, so the test covers that half.
- Probe for finding 1: fails as described.
Not run: the full engine suite, the ui-egui suite (no change there), clippy for the desktop app (no change there; Photo is built only through Photo::new, model.rs:629), the wasm check (only a serde field and plain code), mcp e2e, Windows and macOS builds (no cfg code touched; I searched for struct literals and other uses of Photo, SettingsBy and settings_by across crates and apps).

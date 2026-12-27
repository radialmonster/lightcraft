Reviewed: ee5b4ed3df7cb74ee589e728b7dc91afd95364dd
Verdict: CLEAN

Pull request #6885 at claude/6885-d6, whole diff against merge base aed1672fc (upstream main), newest commits 5b4244431, 9409cfa4f, ee5b4ed3d read with care.

Neighbour list (mine, made before the author's report was compared)
- Catalogue import rows: new record via start_from_file, matching-bytes record staged in `planned` (AddedRecords::staged + StartState restore), library photo made by the file step, promoted Local record (touched / untouched), Local record with original offline, older library photo, virtual copies and copy masters, repeated paths, untouched vs edited rows, packet-only vs develop-text-only vs both, a packet that fails to parse, update_existing reset.
- file_import_look: default preset, camera detail, denoise pins (all in import_look), orientation and flips kept.
- preservedExistingEdits / keep_develop count (report, CLI, MCP).
- Log: one_log_record vs save during the file step, save during the catalogue step, edits queued before, no library, error path take_back (committed_step.pending), Op::Batch in replay / needs_snapshot_for / omit_deferred_*.
- Format 34: omit_deferred_file_facts in persist, snapshot_with_unlogged, upgrade in flight, serde default for old records, web (wasm) build.
- SetAsShotWb / SetSourceWb file_fact: decode (media/session.rs:942), Reload (convert.rs:997), undo/redo inverse, a Local record changed by the person, Local eviction plan (an untouched record now stays evictable after a decode).
Compared with the author's: theirs covers the same set; nothing missing with a real scenario.

Regression pass (inputs whose result differs from main)
- lightroom_catalog.rs:1824 stored_edited / 1941 preserved: a record this import made (new, or promoted from an untouched Local record) and an untouched Local record left in place no longer keep their file's settings over the catalogue's or count as preserved. Intended (#3434). Promoted touched Local records and older library photos: unchanged.
- lightroom_catalog.rs:1662 merge_catalog_xmp: for those file-only photos a packet that brings develop settings starts from file_import_look (with an earlier untouched row's catalogue crop). Packets with metadata only, untouched rows, older library photos, virtual copies: unchanged. Intended.
- lightroom_catalog.rs:2010 untouched_crop now also marks catalog_crop; only read with file_only on a repeated path. Single rows: unchanged.
- lightroom_job.rs:445 the import's file and catalogue records become one Op::Batch when nothing was saved between them; error path unchanged (not batched, take_back still truncates). Intended.
- lib.rs:1459-1476 a file_fact read moves a Local baseline only when the record is at it; non-Local and changed records: unchanged; old records replay as before. Intended.
- journal.rs:1457 needs_snapshot_for true only for file_fact ops on a library behind 34, and persist clears file_fact first while the upgrade is deferred. Intended.
No unintended difference found.

Newest commits
- 5b4244431 (thread PRRT_kwDOU1ac_M7JLEmI, both halves): settled at the root. The crop the catalogue gave is tracked apart from the file-only mark; a same-valued crop now counts; a crop-only row no longer clears file-only. The restored-record and update_existing reset (catalog_crop &= !reset) cases drop it. Ordinary single rows are unchanged.
- 9409cfa4f / ee5b4ed3d (tests only): I reverted the restored-record guard (lightroom_catalog.rs:1813) and the crop test fails at tests.rs:812, so the REVIEW reply line is true. The "same crop", "new crop" and "file crop only" cases together reject the two half-right fixes (crop counted only when changed; crop always kept).

Findings: none.

Nits
- lightroom_catalog.rs:1828, 1951, 1970, 2062 (!keep_develop), 2141: guards that can't change the result (the author lists them). Could become debug assertions in a later change.
- The staged path (matching-bytes record) drops an earlier untouched row's crop when a later untouched row restores the start state, but a library photo keeps it (no restore on that path). This follows the existing per-path compose rule and is tested on purpose. It is not new.

Out-of-scope follow-ups: none.

Checks run (head ee5b4ed3d, RUST_TEST_THREADS=2)
- cargo fmt -p lightcraft-engine -p lightcraft-catalog --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: ok.
- cargo test -p lightcraft-catalog --lib: 600 passed, 3 ignored.
- cargo test -p lightcraft-engine --lib with filters lightroom / white_balance / as_shot: 296 passed; tests::persist / tests::import:: / media::tests: 340 passed.
- Reverted the restored-record guard: crop test fails; restored.
- cargo check -p lightcraft-catalog -p lightcraft-engine --target wasm32-unknown-unknown: ok.
- Hygiene: no CRLF, no scratch files, no other vendors' names in new prose or commit messages.
Not run: full engine lib suite, clippy --all-targets (benches/examples), cargo xtask ci, other crates, real external catalogues.

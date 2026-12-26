Review of claude/5354-fix at 1460851790b2 (one commit on c652b3c11), for #5354

Verdict: CLEAN

What it does: ImportDialog::candidates becomes Arc<Vec<ImportCandidate>> and ImportCandidate derives Eq, so the dialog host's two per-frame clones (dialogs.rs:514-515), the measuring pass clone (body.rs:165) and the change check (dialogs.rs:842) share one list and compare it by pointer (std's Arc equality short-cuts on the same allocation when T: Eq). selected_count() replaces selected_paths().len() in the per-frame count and OK label; file_type returns Cow and borrows for already upper-case ASCII names.

Checked:
- Every writer of candidates: no non-test code mutates the list after ImportDialog::new (scan.rs:382 is the only production constructor); unit tests use Arc::make_mut. A frame that did change the list would still be seen (make_mut copies while at_start holds a reference). The other per-frame readers (dup_counts, type_checked, the grid, candidate_cell, task.rs:342 queue) only read.
- Equivalence: selected_count filters the same set as selected_paths (checked longer than candidates is cut by the bounds test, as zip did). file_type: path is a String, so to_str() equals the old to_string_lossy(); the ASCII-no-lowercase borrow equals to_uppercase; trim/empty/JPEG/TIFF order kept. Serialize is unchanged on the wire (workspace serde has the rc feature).
- Deepest cause: the host cloning and comparing whole dialogs every frame is the general pattern; sharing the one unbounded field is the proportionate fix. checked/trashed (Vec<bool>) are still copied, which is cheap.
- No GPU, HDR, platform, file-system, cache-key, catalog, sidecar, MCP, CLI or web path changes. No version numbers. No CRLF, scratch files or other vendors' names; whats-new entry matches the diff; PR draft matches the diff.

Findings: none.

Nits:
1. crates/ui-egui/src/tests/import_review_frame.rs:13,27 compares raw buffer addresses across frames. Without the fix it relies on the allocator not handing the freed buffer back at the same address on the third frame; it failed on revert here (glibc), but it is a weak guard. Holding an Arc::clone of opts.candidates before the frames and asserting Arc::ptr_eq afterwards (or strong_count) checks the same thing without depending on allocator behaviour.
2. crates/ui-egui/src/dialogs/import.rs:628 file_type_plainly is a copy of the old implementation kept in the test as an oracle. Fine as an equivalence property, but it will silently drift if the grouping rule changes on purpose (both must be edited together).

Overlap with open PRs (not findings): #6892, #2873, #1425, #4034 and #6113 touch the import dialog. Any of them that writes d.candidates[i].field in non-test code will stop compiling after this lands and needs Arc::make_mut; a compile error, not a silent break.

Out-of-scope follow-ups:
- Dialog host copies every open dialog twice a frame: crates/ui-egui/src/dialogs.rs:514-515 on main. Scenario: any other dialog with a large field (long lists, previews) pays a full clone and walk per frame. Same idea as here, or compare a generation counter instead of the value.
- candidate_cell clones each visible candidate per frame: crates/ui-egui/src/dialogs/import/body.rs:739 (tens of cells, minor; already listed in the author's report).

Checks run:
- cargo fmt --check -p lightcraft-engine -p lightcraft-ui-egui: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: only the 20 drop_non_drop errors in untouched files (widgets/tests_text_button.rs, widgets/icon_button_tests.rs); none in changed files.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib import (dev profile): 271 passed, 0 failed, 1 ignored. Includes both new tests.
- Revert check: ui-egui sources (dialogs.rs, dialogs/import.rs, dialogs/import/body.rs) set back to c652b3c11, new frame test kept: FAILED at import_review_frame.rs:27. The random-edits test needs selected_count, so it does not compile without the change.
- CRLF scan of the diff: none.
Not run: engine lib tests (change there is one derive, which compiled under clippy --all-targets), cargo xtask wasm, cargo xtask ci --quick, the full ui-egui suite (out of memory here), the app by hand, any timing measurement.

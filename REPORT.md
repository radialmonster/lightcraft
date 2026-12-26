Report for claude/6933-c2 (PR #6933, round c2)

Branch: claude/6933-c2, head 2cfa818a12d53ba0b1167a6e0a3049a7ea5796df, base 983c8d601f7c7c2fbc9de31fa39fe29e99dbbd00 (PR head). One commit.

Root cause
- take_leftovers (apps/lightcraft/src/startup_stages.rs) capped raw directory entries (take(MAX_LEFTOVERS * 4)) before skipping files that are not the journal's, so 64 other files listed first hid a leftover marker from every launch.
- It read markers with read_to_string and ignored the error. Non-UTF-8 bytes or a failed read left the text empty, which counts as a finished start, so a file with a journal name but someone else's content was emptied and deleted.

What changed
- Only journal-named files (.marker and .new) count toward the limit of MAX_LEFTOVERS * 4 looked at. Other files are skipped without counting. The folder is LightCraft's own startup folder, so listing it in full is cheap.
- Markers are read as bytes with read_to_end. A read error skips the file and leaves it alone. The size and magic-word checks run on the bytes, and the text is decoded lossily only after they pass. This also covers nit 1 of the c1 review.

Tests
- New: foreign_files_neither_hide_a_marker_nor_get_cleared. It puts 4096 other files and a journal-named file holding non-UTF-8 bytes beside a dead start's marker.
- Fails without the change, run both ways. With the old scan the leftover count assertion fails (startup_stages.rs:730). With only the old read path restored, the non-UTF-8 file is deleted and reading it back fails (startup_stages.rs:725).
- Caveat: the scan half depends on directory listing order. With 4096 other files, the old code has about a 1.5 % chance of finding the marker anyway.

Checks
- Ran: cargo fmt -p lightcraft (clean). cargo test -p lightcraft --bins startup_stages, RUST_TEST_THREADS=2: 15 passed. Both revert runs above. Clippy -D warnings --all-targets on the changed crate: clean.
- Not run: wasm check (desktop app only, no shared code changed), cargo xtask ci, full suites.

Replies
PRRT_kwDOU1ac_M7JFwsE: Fixed. Only files with the journal's own names now count toward the scan limit, so other files listed first can no longer hide a leftover marker. Test: foreign_files_neither_hide_a_marker_nor_get_cleared.
PRRT_kwDOU1ac_M7JFwsG: Fixed. The marker is read as bytes and a read error skips the file. The magic-word check runs on the bytes, so a journal-named file that isn't UTF-8 text is left alone instead of being taken for an empty marker. The same test covers it.

Follow-ups
- None found.

Draft PR note (for the existing PR #6933, no new PR)
Startup stages: only the journal's own files count toward the leftover-scan limit, so other files can't hide a marker. A journal-named file that can't be read, or whose bytes aren't a marker, is left alone.

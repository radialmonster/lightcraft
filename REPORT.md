Review of claude/5352-fix at 7c703ff74 (one commit, Fixes #5352), against upstream/main c652b3c11.

Verdict: NOT CLEAN

The change fixes the cause the issue names (no lasting record of which watched files were taken), and several
libraries are handled (record per library prefs.json, cleared on switch at library.rs:1223, late copy batches dropped
by watch.rs:37). But it records add-mode files before they are imported, so a real arrival can now be skipped for good,
and the record is pruned and invalidated on signals that are not stable on network shares and FAT.

Findings, by severity

1. High: add-mode arrivals are recorded as done before the import runs, so an interrupted import loses them forever.
   crates/engine/src/cmd/library/specs.rs:1843-1851 puts every add-mode arrival in `tried` and saves it to prefs.json
   inside the scan. The app scans with start:false and imports on a worker afterwards (ui-egui app/frame.rs, the
   `done` closure). If the person quits, the app crashes, the import is cancelled from the activity stack, the library
   is switched, or the share drops mid-import, the uncommitted files are already in autoImported with their current
   size and time; after restart they are passed over without a word, until the file itself changes. On main a restart
   retried them (the in-session mark was the only one). The same holds for copy-mode PreparedItem::Failed (watch.rs:74:
   a probe failure, e.g. a read error on a flaky share, is recorded at watch.rs:108-117).
   Shown with a throwaway test (not pushed): add mode, scan twice with start:false, close and reopen the library,
   scan: 0 photos on the branch, 1 photo with the engine source reverted to main.
   Fix: record add-mode files where copies are recorded, at commit (carry the stamps with the import as the
   watchBatch does, and record Ready/Duplicate/already-held items when their batch commits); record only unsupported
   files at scan time. Record probe failures only in the session, not in prefs. Add the test above.

2. Medium: a partial listing forgets the records of every file it misses, so a share that blinks brings deleted photos
   back. list_auto_import_folder (cmd/library/import.rs:14-17) silently drops entries whose read_dir item or
   metadata() fails; auto_import_arrivals then prunes every record not in a non-empty listing (import.rs:44-48). On
   SMB/NFS a connection drop in the middle of a listing, or a short permission/stat error, gives a listing of a few
   files; all other records go. When the share is back, copy mode reads and hashes the whole folder again and every
   photo deleted for good is imported again (the bug this PR fixes). A control/MCP caller passing a partial `listing`
   does the same. The empty-listing guard covers only a fully unmounted folder.
   Fix: have the listing say whether it was complete (fail, or flag, on any entry/stat error other than NotFound) and
   prune only after a complete listing; or forget a record only when a stat of that path says NotFound.

3. Medium: the modification time is used as identity, and on FAT it is not stable. import.rs:52-63 treats any
   stamp mismatch as "another file now has this name": it drops the record and the in-session done mark. FAT32
   stores local time; Windows and macOS convert it with the current offset, so a DST change (or travelling with the
   laptop to another time zone) shifts every mtime on a FAT card or stick by an hour. Then every record mismatches at
   once: copy mode re-reads the whole folder and the photos deleted for good come back, twice a year. A tool that only
   touches a file (metadata writers, sync clients re-stamping) does the same for that file. Coarse 2 s FAT times do
   not cause skips here (the size must also match).
   Fix: when the size is equal and only the time differs, confirm a replacement by content (keep the content hash in
   the record for copies, it is already computed at import; the catalog has it for adds) before treating it as a new
   arrival; update the stamp when the content matches.

4. Medium: prefs.json size and write rate. Measured with a throwaway test (engine test build, local disk):
   10,000 records = 1.2 MB, save_prefs 5.8 ms; 50,000 records = 6.1 MB (base prefs 3.5 KB), save_prefs 36 ms per call.
   Copy mode saves after every committed batch (watch.rs:117 via remember_auto_imported; the UI commits in batches of
   8, ui-egui dialogs/import/task.rs:7), on the UI thread: importing 50,000 arrivals into a growing record is about
   6,250 atomic rewrites, roughly 19 GB written and on the order of two minutes of UI-thread stalls in total. Every
   other preference save (63 save_prefs call sites) also rewrites the 6 MB file afterwards.
   Fix: keep the record in its own file in the library (not prefs.json) and write it once per scan / at
   finish_auto_import (or append-only with periodic compaction), not per batch.

Nits / low
- Watching folder A, then B, then A again: B's first non-empty listing prunes all of A's records (import.rs:47 keeps
  only listed paths, whatever folder they are in), so A is re-read and its deleted copies return. Prune only paths
  under the current watched folder.
- watch.rs:95 finish_auto_import keeps the stamps of reservations that did not finish; they linger until the next
  reserve of that path or a library change. Remove them with the pending entry.
- Undo of an auto import leaves the file recorded, so it is never auto-imported again, also after restart (main:
  it came back at restart). Reasonable as "the person didn't want it", but say it in docs/whats-new.md.
- An emptied folder keeps all records (empty-listing guard). A camera that reuses names is still imported unless
  size and mtime both match (identical-size uncompressed raw plus a reset camera clock); the author lists the
  same-file case already.
- A two-element `listing` from a CLI/MCP caller records (size, null); the app's next listing has a time, mismatches,
  and the file is treated as replaced (copy mode re-reads it). Compare only the fields both stamps have.
- An older version that saves prefs.json drops autoImported (unknown field, serde default), so after going back and
  forth, deleted copies can return once. Worth one sentence in the docs.

Out of scope follow-ups
- Recursive watched folders: not affected (listing is one level), no follow-up.
- None found on main beyond the above.

Tests and hygiene
- The new test fails with the engine source reverted to main (fails at the add-mode assertion,
  tests/import.rs:9358); the copy-mode half was not isolated. It uses its own temp folder names, no shared globals;
  passes at RUST_TEST_THREADS=2. It asserts relations (counts, "the replacement is imported").
- No test for finding 1, partial listings, or the stamp-mismatch path.
- No CRLF, no scratch files, no unrelated changes, no other vendors' names in new prose. Commit message and PR text
  match the diff, but "a file put back ... is imported" and "so it also stops reading every file" overstate what
  happens after findings 2-3.
- Version numbers: prefs.json has none; no cache or process version involved. Open upstream PRs not checked (this
  session's GitHub access does not cover storytold/lightcraft).

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2: 4131 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib auto_import, RUST_TEST_THREADS=2: 15 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (4 warnings, all in files the branch does not touch).
- Revert check of the new test, and the two throwaway tests (add-mode quit, prefs size/time) described above.
Not run: cargo xtask ci (full or --quick), clippy --all-targets for lightcraft-ui-egui, the full ui-egui suite
(memory), the web app build, xtask layers/assets/parity, Windows/macOS/FAT/network-share runs (findings 2-3 are from
reading the code and the platforms' documented FAT time handling, not reproduced).

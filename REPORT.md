PR storytold/lightcraft#5558, round 6 (the simple version)

Branch claude/5558-r6, head 6ea1d0d72, base 816676003 (the PR head, fast-forward, no main merge). The r4 and r5 rounds are dropped. One commit, crates/engine/src/cmd/previews.rs plus two tests in crates/engine/src/tests/import.rs. No new stored state.

Root cause
- Sniff::container opened the original with std::fs::File::open. On Unix that blocks on a FIFO with no writer, and Build Smart Previews holds SMART_WRITE while it checks, so one such original stalls the whole build (and the opening scan thread).
- Sniff::of gave a raw with no recorded maker the 16-byte read. That tells a CRW, but the decoder tells an ERF or MEF by its TIFF Make tag and length, so an ERF or MEF under another extension with no maker recorded kept its old proxy.

What changed
1. Sniff::container opens through crate::read_file::open_regular (non-blocking open, regular files only). It is the single open used by both the 16-byte read and the structure read. The separate metadata/is_file check went with it.
2. Sniff::of: an empty maker now takes Sniff::Structure, not Sniff::Start. The structure read also tells a CRW (its prefix is probed), so nothing is lost. A raw recorded with another maker's camera stays Sniff::No, as at 816676003, with a short comment: the maker comes from the file itself, so a wrong one is not worth reading every raw for.
3. Not reading an original whose proxy is rebuilt or kept anyway: already the case at 816676003. Ages::checked returns before any read for a proxy from a newer build, one stale for its look, or one already stale for its extension; smart_run never calls checked for a missing or damaged proxy. No change needed.

Tests (crates/engine/src/tests/import.rs)
- an_erf_or_mef_without_a_recorded_maker_is_rebuilt_and_another_makers_raw_is_not_read: ERF and MEF with no maker are rebuilt (each read once, under 1 MiB); a Nikon-recorded raw keeps its proxy and its original is never opened (0 reads).
- the_smart_preview_container_read_refuses_a_fifo_without_blocking (Linux/macOS, taken from claude/5558-r4, adapted to the two-mode read): both the 16-byte and the structure read return None on a writerless FIFO, on a thread with a 20 s timeout.
- With previews.rs reverted to 816676003 and the tests kept: both fail (the first gets refreshed 0 instead of 2; the second times out at 20 s, the open waiting for a writer).

Cost for an ordinary library
- A raw with a recorded maker other than Canon, Epson or Mamiya (Nikon, Sony, Fujifilm, Pentax, Olympus and so on): no change, never opened.
- Canon: unchanged, 16 bytes.
- Only raws with no maker recorded cost more: from 16 bytes to the structure read (64 KiB first, at most 4 MiB over 8 rounds, in a zero buffer of the file's length, files over 1 GiB skipped). That happens only while the proxy is stamped below SOURCE_VERSION, once per Build Smart Previews pass and once per opening scan after a version bump. Raws with no maker are rare, so for a typical library this is nothing to a few files.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: pass.
- cargo test -p lightcraft-engine --lib filtered to smart|source|sniff|relink, RUST_TEST_THREADS=2: 191 passed.
- Reverted-code run of the two new tests: both fail, as above.

Checks not run
- Full engine lib suite, cargo xtask ci, wasm check (the changed code is native-only, cfg(not(wasm32))).
- mcp and cli e2e, Windows and macOS (the FIFO test is Unix-only; Windows has no FIFOs at a file path).

Replies for the review threads (drafts, not posted)

Named pipe (previews.rs near line 988):
Fixed in 6ea1d0d72. The container check now opens the original through read_file::open_regular, the same non-blocking, regular-files-only open the rest of the repo uses, for both the 16-byte read and the structure read. A FIFO without a writer is refused at once instead of holding the smart-preview lock. the_smart_preview_container_read_refuses_a_fifo_without_blocking covers both reads and times out without the change.

Empty maker (previews.rs near line 965):
Fixed in 6ea1d0d72. A raw with no maker recorded now takes the bounded structure read instead of the 16-byte read, so an ERF or MEF without a maker is recognised and rebuilt (the structure read still tells a CRW). A wrong recorded maker is not covered: a raw recorded as another maker's camera stays unread, as before. The maker is read from the file itself at import, so a wrong one would take a damaged or edited file, and covering it would mean reading the structure of every raw in the library. an_erf_or_mef_without_a_recorded_maker_is_rebuilt_and_another_makers_raw_is_not_read covers both sides.

For the later merge with main
- main already uses SOURCE_VERSION 2 for #4078 (downsized lossless ARWs, every raw stale) and has no source_version_for. This PR's CRW/ERF/MEF change needs the next number: SOURCE_VERSION 3, source_version_for returning 3 for CRW, ERF and MEF and 2 for the rest (main's change applies to every raw), and Sniff::of's "source < SOURCE_VERSION" gate then means "stamped below 3". The test helper that stamps proxies at 1 (smart_container_library, rearm_opening_scan) should stamp at 2 so the tests check the new bump, not main's.

Follow-ups (not in this change)
- A wrong recorded maker (see above) would need a per-photo catalog record of the container, cleared with the lens stamps so undo and redo carry it. Left out on purpose.
- Out of scope, on main: a relink that can't probe the new file keeps the old content hash, so the photo keeps a proxy of the old file's pixels (crates/engine/src/cmd/missing.rs relink, about line 122).

Draft PR title and body: unchanged from the PR's own (#1273); add to the body:
"A raw with no camera maker recorded is told by its bounded structure read, so an ERF or MEF without a maker is rebuilt too. The original is opened non-blocking and only as a regular file, so a named pipe can't stall the build."

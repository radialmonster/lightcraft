# #5558 round 5: record the container check with the smart preview

Branch claude/5558-r5, head f63cf11e0, base 6a0e3c97c (claude/5558-r4; fast-forward, no main merge).
Changed: crates/engine/src/smart.rs (+ smart/tests.rs), crates/engine/src/cmd/previews.rs, crates/engine/src/cmd/missing.rs,
crates/engine/src/tests/import.rs.

## Finding (review of r4): an ordinary raw's original is read on every pass
Verified. A NEF/ARW/DNG/PEF... proxy stamped source_version 1 stays stamped 1 after the container read shows it
needs only decode 1, so source_stale() stays true and every Build Smart Previews, and every opening scan that a
lens-database, look or encode change re-arms, opens the original again (16 bytes, or ~64 KiB for TIFF-based raws),
and released memory once per file, partly under SMART_WRITE.

## What changed
1. Record. When the read shows the original needs a decode no newer than the proxy's stamp, the stamp is raised
   to SOURCE_VERSION in place (smart::record_source_current), under SMART_WRITE. Only the stamp's digit is
   written, on the same handle that read and checked the header; the new header line must parse to the old one with
   only the stamp changed. No decode, no re-encode, no pixel bytes read or moved. Offline, unreadable or untold
   originals (Sniff::Read(None)) record nothing.
2. Reads outside the lock. Manual build: each job's container read (Ages::read_ahead) now happens before
   SMART_WRITE is taken; the decision is still made under the lock (checked again, Sniff::Read carried). Opening
   scan: already on its own thread, outside the lock; it now takes the lock briefly per proxy to record. Safe because
   no smart-preview writer writes originals, and the restamp checks the header it writes on its own handle.
3. memory::release() runs once per pass (end of smart_run and of the opening scan's reads), not once per file.
4. Relink. When photo.relink can't confirm the new file has the same bytes (as the lens stamps already handle), the
   photo's proxy stamp goes back one below SOURCE_VERSION (smart::forget_source_record), so the next pass checks the
   new file. Needed because a file the probe can't read keeps the old content hash, so the old proxy name.

## Why raise the stamp, not a separate field
- Older builds: a build with SOURCE_VERSION 1 sees the raised stamp as from a newer build and keeps the proxy as
  is, which it already does with any proxy this build writes; the pixels are what this build would write.
- Next bump: stamp 2 is below 3, so a bump checks again (one read per raw) and records again. A separate field would
  need its own version for the same effect.
- Original changed or relinked: proxies are named by content hash (path and size without one), so another file has
  another proxy and the record is about content, valid for every library sharing a custom folder. The one gap, a
  relink keeping the old hash, is closed by point 4.
- Header write vs rewrite: existing headers are compact JSON with no room for a new field, so a field means a
  whole-file atomic rewrite (about 1 MB per proxy, a new temp file, new mtime). The stamp's digit fits in place.
- Crash: a one-byte write in the first 4 KiB leaves the old digit or the new one; both are valid headers.
- Read-only file or volume, full copy-on-write volume: the write fails, it is logged, the proxy keeps its stamp and
  is read again next pass. No temp file.
- Another process replacing the proxy meanwhile: our write lands in the file it unlinked.
- Modified time: kept (File::set_modified). Nothing in the app reads a proxy's mtime (grep); backup or sync tools
  that compare size and mtime skip it, so a restored copy has the old stamp and costs one more check.
- If the new stamp needs more digits (9 to 10), nothing is recorded (see follow-ups).

## Cost per ordinary raw
- First pass after the upgrade (manual build or opening scan): one open of the original and 16 bytes (CR3, RAF,
  RW2, ORF, CR2, MRW, X3F), or about 64 KiB of TIFF structure (NEF, ARW, DNG, PEF...; capped at 4 MiB, 8 rounds,
  skipped over 1 GiB), outside the lock; then under the lock: the header checks as before plus one read-write open
  of the proxy, at most 4 KiB read, one byte written. One memory release for the whole pass.
- Every later manual build: no read of the original (source_stale is false); the proxy header checks as before.
- Opening a library after a lens-database change: the scan runs, but no ordinary raw's original is read for this;
  only proxies stale for their look are rebuilt, as before. After a LOOK_VERSION or ENCODE_VERSION bump: proxies
  stale for those are rebuilt by decoding (as before, writing stamp 2); the rest are not read for the container.
- After a later SOURCE_VERSION bump: one more read per raw whose extension needs less than the new version, then
  recorded again. After an unconfirmed relink: one more read for that photo. Offline originals: read again next pass
  until online, as before.

## Tests
- New: an_ordinary_raws_original_is_read_at_most_once_over_builds_and_openings (tests/import.rs). Three rounds of
  Build Smart Previews plus a re-armed opening scan: a NEF-shaped raw and an Epson DNG are read at most once in
  total, stamped current, pixel and tail bytes unchanged; a CRW, ERF and MEF under .raw are rebuilt (3 decodes in
  all); a photo relinked to an unprobeable ERF has the new file read and decoded. Without the change it fails
  (ran: "n.raw read 6 times"); with only the relink part reverted it fails ("the new file is checked", 0).
- New: recording_the_source_decode_rewrites_only_the_stamp_and_a_later_bump_checks_again (smart/tests.rs): one
  byte changes, mtime kept, nothing recorded when the container needs more than the stamp, taking it back makes it
  stale again, a later version (SOURCE_VERSION + 1) records again, a newer build's stamp is never lowered. Calls
  the new functions, so it can't run on the old code.
- Updated: an_epson_raw_of_another_container_keeps_its_smart_preview_after_a_bounded_read pinned "read again on
  every opening scan", the behaviour removed; it now asserts kept pixels, no read on the next scan, and one bounded
  read again once the stamp is lowered. Fails on the old code ("recorded: not read again", 1).
  an_erf_or_mef_is_told_by_its_bytes...: the DNG's proxy is compared by pixels and tail, since its stamp is now
  recorded.

## Checks
Ran: cargo fmt --all --check (pass); cargo clippy -p lightcraft-engine --all-targets -D warnings (pass);
cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 3401 passed, 0 failed, 11 ignored; the revert runs above.
Not run: wasm check (no wasm32 target installed here; new code is cfg(not(wasm32))); cargo xtask ci --quick (r4
found it stops at unrelated ui-egui clippy errors); other crates' tests; Windows and macOS (set_modified and the
in-place write are untested there); a real network drive.

## Follow-ups
- crates/engine/src/smart.rs restamp_source: a stamp that grows a digit (9 to 10) is not recorded; it would need a
  whole-file atomic rewrite. Far off.
- An original replaced in place at the same path without the catalog noticing (no relink, rescan or reload) keeps
  a proxy of the old picture (pre-existing); its recorded stamp also skips the container check.
- crates/ui-egui *_tests.rs: clippy::drop_non_drop under the current toolchain (from r4).

## Replies for the review threads
Thread 1 (named pipe, line ~988): Right: File::open blocked on a writer-less FIFO before is_file() ran, under
SMART_WRITE. The original is opened once through read_file::open_regular (non-blocking, regular files only), and
the container reads now happen before SMART_WRITE is taken, so a slow original no longer holds other writers.
Test reads a FIFO original on a thread with a timeout; it fails without the change and can't hang the suite.

Thread 2 (empty maker, line ~965): Right: the recorded maker can't rule out an ERF or MEF, so any raw whose
extension's decode version is older is told from its own bytes (16 bytes for magic containers, else the bounded
TIFF structure). Once told, the result is recorded with the proxy (its source stamp raised in place, one byte, no
re-encode), so each original is read once in total, not once per pass; a later version bump or an unconfirmed
relink checks again. New tests: an ERF with no maker and a MEF under another maker are rebuilt; an ordinary raw is
read at most once over several builds and openings.

## Draft PR title and body (round 5 addition)
Title: Tell a raw's container by its own bytes once, and rebuild a renamed CRW, ERF or MEF's smart preview

Body addition:
An ordinary raw's original was read again on every Build Smart Previews and every opening scan, because its smart
preview kept the old decode version. Once the original's bytes show its smart preview is current, that is now
recorded in the preview's header (one digit, in place; the picture is not decoded or rewritten), so the original
is read once. A later decode version change, or relinking to a file that can't be shown to be the same, checks
again. Container reads happen outside the smart-preview lock, and memory is released once per pass.
Part of #1273

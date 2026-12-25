Review of claude/5558-r5 at f63cf11e0 (PR storytold/lightcraft#5558), weighing 816676003..f63cf11e0 (6a0e3c97c, f63cf11e0).

Verdict: NOT CLEAN

Findings (most severe first)

1. Medium: Relink Photo now takes the smart-preview lock and touches the preview folder on the UI thread.
   crates/engine/src/cmd/missing.rs:189-193 calls previews::forget_source_record (crates/engine/src/cmd/previews.rs:1110-1122). That function locks SMART_WRITE and calls smart::file_path -> existing_file_path, then is_file, then opens the file read-write. existing_file_path's own doc (crates/engine/src/smart.rs:44) says to call it only off the UI thread. smart_run holds SMART_WRITE for the whole of each job: loading the original, decoding it, encoding, and the synced atomic write (previews.rs:1210-1262). Scenario: Build Smart Previews is running over raws on a USB or network drive, and the user relinks one photo (menus/run.rs:2799 runs photo.relink on the UI thread). The UI freezes until the current decode finishes. It can also stall if the smart-preview folder is on a sleeping or unplugged drive. Before this range, relink never took this lock.
   Root-cause fix: keep the record off the proxy file (see 2). If it stays on the file, put the invalidation on a queue that the worker reads, instead of writing from the command.

2. Medium: the relink invalidation misses cases, so a new original can go unchecked.
   The stamp lives in a proxy file that is named by content and shared, outside the catalog. Four cases slip past it:
   (a) Undo and redo. Relink to X (unconfirmed, so the stamp is lowered), then undo, then Build Smart Previews: it reads the old file and records 2. Then redo: the photo is on X with stamp 2, and X is never read. If X is an ERF, MEF or CRW under another extension, its proxy keeps the old decode.
   (b) Find Missing Photos with matches by name and size (missing.rs:947) and folder relocate (relocate.rs:556) clear the lens stamps for exactly this reason, but they don't call forget_source_record.
   (c) A race. refresh_stale and smart_run read the old original without the lock (previews.rs:1204-1209, 1422). A relink lands in that window: its forget sees stamp 1 and does nothing. The worker then takes the lock, checks again (still stale) and records 2 from the old file's bytes (previews.rs:1425-1430, 1226-1233).
   (d) "The next pass reads the new one" only happens at the next manual Build. The opening scan is gated by the source-version marker (previews.rs:1393), and a relink doesn't clear that marker.
   Root-cause fix: keep the checked container per photo in the catalog, cleared in the same ops as clear_lens_stamps so that undo and redo carry it. Or drop the record (see "Simpler" below).

3. Medium (cost): 6a0e3c97c widens container reads to every raw whose proxy predates v2, and f63cf11e0 only offsets that where the folder can be written.
   Sniff::of (previews.rs:958) now asks for a read for every raw extension except CRW, ERF and MEF. Before, only Canon, empty-maker, Epson and Mamiya raws were read. For each TIFF raw (NEF, ARW, DNG, PEF and others), Sniff::container allocates a zero buffer the length of the file (up to 1 GiB), reads at least 64 KiB, and reads up to 4 MiB over 8 rounds. Memory release now happens once per pass instead of once per file. Each job then opens the proxy about 5 times (from_newer_build, is_stale_for, source_stale_below, source_stale, each through is_valid), plus one read-write open and a write.
   First opening after upgrading a 50k-raw Nikon or Sony library on a slow drive: about 50k opens with several seeks each. That is tens of minutes of background I/O competing with thumbnails, where 816676003 read nothing for these files.
   Later passes stay expensive whenever the restamp can't be written: a read-only or permission-denied preview folder, a Windows read-only attribute, a proxy from a newer build with an older stamp, or a change in digit count (see 4). In a read-only folder, mark_source_checked also fails (previews.rs:1455), so refresh_stale runs at every opening (previews.rs:1393) and reads every original again each time.
   Fix: skip or postpone the opening scan when the folder can't be written (smart::check_writable). Keep a cheap gate on what is read: an empty or Epson/Mamiya/Canon maker, or an extension that doesn't match the catalog's recorded container. For a TIFF, read only IFD0's Make instead of the full header_plan structure into a buffer the size of the file.

4. Low: the in-place stamp only works while the digit count stays the same.
   restamp_source refuses when old.len() != new.len() (smart.rs:689). Once SOURCE_VERSION reaches 10:
   - No record can be written, so every Build reads every ordinary raw on every pass.
   - forget_source_record (10 -> 9) silently returns Ok(false), so relink no longer invalidates anything.
   No test covers this. Fix: write the stamp at a fixed width at encode time (pad with spaces after the number), or keep the record outside the file.

5. Low: read_ahead (previews.rs:1080-1088) only checks source_stale before reading.
   It reads originals whose proxies will be rebuilt anyway (stale look, or stale for their extension). It also reads, on every Build, a proxy from a newer build that has a newer look and an older source stamp: checked() returns early for it (from_newer_build) and record is never reached. Fix: apply checked()'s from_newer_build, is_stale_for and source_stale_below checks before the unlocked read.

Simpler for the same result
- Restamp, forget, read_ahead and release_after_reads add about 150 lines plus in-place writes to a shared, backed-up and synced folder. All of it exists to pay for the widening in 6a0e3c97c.
- The miss that commit reports is a no-maker or wrong-maker record. Treating an empty maker as a structure read (instead of a 16-byte read) covers the no-maker case with no new state, and the opening scan is already once per bump because of the marker.
- If a wrong recorded maker must be covered too, a per-photo catalog record of the container (undoable, cleared with the lens stamps) avoids every on-disk concern: crash, other processes, Windows share modes, read-only folders, backups that keep the old bytes, and the digit width.

The in-place write itself
- One byte, the same length, verified by parsing the line again, written on the handle that read the header: a crash leaves either the old digit or the new one. A concurrent reader (smart::load via fs::read) sees either.
- A proxy replaced by another process lands in the unlinked inode on Unix. Not verified on Windows: Rust's read-write open shares read, write and delete, but whether another process's rename over the open proxy then succeeds depends on POSIX rename semantics on that volume.
- Through a symlink or hard link, the write reaches every name. That is harmless because the record is about the content.
- Keeping the mtime means rsync-style backups and sync tools that compare size and mtime skip the change. As the doc says, that only costs one more read.

Notes
- Version clash: upstream main already has SOURCE_VERSION = 2 for #4078 (downsized lossless ARWs, every raw stale) and has no source_version_for. The merge needs 3, with ARW kept at 2 in source_version_for.
- Restamping to SOURCE_VERSION is only correct while source_version_for is cumulative (it names the last change for each container). Say so in the SOURCE_VERSION doc.

Nits
- refresh_stale sets `read` for jobs without a file source, which never read anything, so it calls release for nothing (previews.rs:1423).
- restamp_source checks is_file twice: once on the path, once on the handle. Only the handle check is needed.

Out of scope (on main)
- Proxy named by a content hash that survives an unconfirmed relink: crates/engine/src/cmd/missing.rs relink (about line 122 on main). A relink that can't probe the new file keeps the old hash, so the photo keeps a proxy of the old file's pixels, whatever its stamp says.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo test -p lightcraft-engine --lib, filtered to smart|sniff|relink|source, at RUST_TEST_THREADS=2: 192 passed.
- Revert, record disabled: an_ordinary_raws_original_is_read_at_most_once_over_builds_and_openings and an_epson_raw_of_another_container_keeps_its_smart_preview_after_a_bounded_read fail.
- Revert, relink forget removed: the first of those fails at "the new file is checked".

Checks not run
- Full engine lib suite, wasm check, xtask ci.
- mcp and cli e2e sweeps.
- Windows and macOS.
- Network, FAT and exFAT volumes.
- No timing measurements of the first-pass cost: the figures in 3 are estimates.

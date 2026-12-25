Review of claude/5558-r4 at 6a0e3c97c (PR #5558). Main weight on 816676003..6a0e3c97c.

Verdict: NOT CLEAN

Findings

1. (high) Ordinary raws are now read every time a refresh runs, and every manual build reads them again.
   crates/engine/src/cmd/previews.rs:957 (Sniff::of) and :1076 (Ages::checked), together with :1163 in smart_run,
   which checks while it holds SMART_WRITE.
   What changed: at 816676003 a raw recorded under another maker (Nikon, Sony, Pentax, ...) got Sniff::No and its
   original was never opened. Now every raw whose extension version is 1 gets Sniff::Container. That covers NEF, ARW,
   DNG, PEF and the rest, meaning nearly every raw in an ordinary library, because SOURCE_VERSION went from 1 to 2 and
   every existing proxy is stamped 1.
   For each TIFF-based raw, the read opens the original, reads 16 bytes, then reads the 64 KiB structure prefix and
   any further rounds (up to 4 MiB). It also allocates a zeroed buffer as long as the file (up to 1 GiB) and calls
   memory::release(), which on macOS is the allocator pressure-relief call.
   The original's container never needs version 2, so its proxy is never rewritten and stays stamped 1, and
   source_stale() stays true forever.
   Measured with a local probe test (not pushed) on one synthetic Nikon-style TIFF raw, over three Build Smart
   Previews in a row:
   - at the base commit: reads=0, 0 bytes each time;
   - at the head commit: reads=1, 65536 bytes on every pass, header still source_version 1.
   What this means for a large library of ordinary raws on a slow or network drive:
   (a) Manual build: every Build Smart Previews opens every raw original and reads 64 KiB or more from it, with one
       pressure-relief call per file. This happens under SMART_WRITE, so the opening refresh and other proxy writes
       wait behind it. At 100k raws and about 30-50 ms each over SMB, that is roughly an hour on every build, where it
       used to be zero.
   (b) Opening a library: the scan runs whenever either marker is unmet, not only the source marker. A lens-database
       change, a LOOK_VERSION or ENCODE_VERSION bump, or a failed run that left no mark all redo the full read of
       every raw's original, because the proxies are still stamped 1.
   Root-cause fix: record the answer once it is known. When the container read shows that an original needs no
   newer decode than its proxy holds, stamp the proxy's source_version up to SOURCE_VERSION under the same lock (or
   record a "container checked at version N" field). Every later pass then stops at source_stale() without opening
   the original. A cheaper partial fix is to read only originals whose extension the dispatch could plausibly
   override. Add a test that two manual builds read an ordinary raw's original at most once in total.

Nits
- previews.rs:1023-1027: memory::release() now runs once per ordinary TIFF raw. If the read is kept, release once
  per pass instead of once per file.
- The new FIFO test is fine: it fails on the base (blocked open, timed out at 20 s) and passes on the head. The
  ERF/MEF maker-hint test also fails on the base (refreshed 0) and passes on the head.

Out-of-scope follow-ups
- None beyond the above.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo test -p lightcraft-engine --lib with filter "smart" at RUST_TEST_THREADS=2: 68 passed.
- The new tests plus the_smart_preview_container_* and an_epson_raw_* at the head commit: pass.
- Revert check: with previews.rs at 816676003, both new tests fail.
- CRLF scan of the range: none.
Not run
- The full engine suite, the wasm check (the change is under cfg(not(wasm32))), Windows/macOS, a real network
  drive, and lightcraft-ui-egui (the range does not touch it).

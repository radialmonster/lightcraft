# #5558 round 4: two review points on the smart-preview container check

Branch claude/5558-r4, head 6a0e3c97c, base 816676003 (fast-forward; no main merge).
Changed: crates/engine/src/cmd/previews.rs (Sniff), crates/engine/src/tests/import.rs (tests).

## 1. FIFO original blocks the open while SMART_WRITE is held (near line 988)
Verified. Sniff::container used std::fs::File::open, which on a FIFO with no writer waits in open(2) before
metadata().is_file() can reject it. smart_run calls Ages::checked (and so the container read) inside the
SMART_WRITE guard, so a manual Build Smart Previews stalls, and so does every other smart-preview writer.
Fix: the single open now goes through crate::read_file::open_regular (O_NONBLOCK open from the #5521 work, then
refuses non-regular files). The check makes exactly one open of the original; the 16-byte prefix read and the
structure reads all use that handle. (The proxy-file reads in Ages::checked open files in the app's own smart
folder, not the original; unchanged.)
Test: the_smart_preview_container_read_refuses_a_fifo_without_blocking reads a mkfifo original on a thread with a
20 s recv_timeout and, on timeout, unblocks the reader with a non-blocking writer open, so it cannot hang the suite
(the sidecar FIFO tests' pattern). Without the change it fails after 20 s (ran it).

## 2. ERF/MEF with an empty or different recorded maker keeps its old proxy (near line 965)
Verified. An empty maker took Sniff::Start: probe() on 16 bytes cannot parse a TIFF, so an ERF or MEF there was
never told and its version-1 proxy was kept. A recorded maker other than Epson/Mamiya/Canon was not read at all.
Root cause: the catalog's maker chose how much to read. The decoder tells ERF/MEF by the Make inside the file's
TIFF structure, so the record can never rule them out; only the extension can (already: Sniff::No when the
extension's version is current, or the photo is no raw).
Fix: Sniff is now No / Container / Read. Every raw whose extension asks for an older version than this build is
read from its own bytes, in one open: the first 16 bytes; if probe() names a container it tells by magic
(CR3, RAF, ORF, RW2, MRW, X3F, CRW, CR2) that is final; a file not starting with a TIFF byte order (II/MM) is no
container this read can tell; otherwise the existing bounded structure read (header_plan ranges in a zero buffer
of the file's length, then probe()). The read result is still carried in Sniff::Read, so one read per photo per pass.
Cost per ordinary file now: CR3, RAF, RW2, ORF and CR2 originals: one open and 16 bytes. TIFF-based raws (NEF, ARW,
DNG, PEF, SRW and the like): one open and their structure, measured at 64 KiB (65,536 to 65,700 bytes on the
synthetic NEF-, DNG-, ERF- and MEF-shaped files), capped at 4 MiB and 8 rounds; files over 1 GiB are not read
(proxy kept). Previously a Nikon/Sony/etc. record cost nothing; this is the price of not trusting the record.
It applies only to proxies stamped below SOURCE_VERSION, i.e. once in the opening scan after the upgrade and on
each manual Build Smart Previews while such proxies remain.
Test: an_erf_or_mef_is_told_by_its_bytes_whatever_maker_the_catalog_recorded (ERF recorded with no maker, MEF
recorded as Nikon: rebuilt; an Epson-shaped DNG with no maker and a Nikon-shaped TIFF raw: kept; each read once,
under 1 MiB). Without the change it fails (ran it: refreshed count wrong). The pin test against the decoder's own
probe was updated to the one-argument sniffed_container.

## Checks
Ran: cargo fmt --check (pass); cargo clippy -p lightcraft-engine --all-targets -D warnings (pass);
cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2 (3399 passed, 0 failed, 11 ignored); both new tests
run against the old Sniff (fail) and the new one (pass).
cargo xtask ci --quick: failed at workspace clippy with 19 drop_non_drop errors in ui-egui test files
(e.g. crates/ui-egui/src/widgets/icon_button_tests.rs:191, point_color_controls_tests.rs:271) under rustc 1.98.1;
this PR touches no ui-egui file, so not ours. Its later steps (tests, layers, assets, parity, roots, wasm) did not run.
Not run: wasm check (the changed code is cfg(not(target_arch = "wasm32")) or test-only), other crates' tests.

## Follow-ups
- crates/ui-egui (several *_tests.rs): clippy::drop_non_drop under the current toolchain breaks
  `cargo clippy --workspace --all-targets -D warnings` on this branch's merged main; upstream main has since changed
  at least icon_button_tests.rs, may already be fixed there.
- A kept, still-stale proxy of a non-ERF/MEF/CRW raw is re-read on every manual Build Smart Previews (one read per
  photo per pass). Restamping such a proxy as current after a read that rules the container out would remove the
  repeat; left out to keep this change to the two points.

## Replies for the review threads
Thread 1 (named pipe, line ~988): Right: File::open blocked on a writer-less FIFO before is_file() ran, under
SMART_WRITE. The check now opens the original once through read_file::open_regular (non-blocking open, regular
files only), and the 16-byte prefix and the structure reads both use that handle. New test reads a FIFO original
on a thread with a timeout; it fails without the change and cannot hang the suite.

Thread 2 (empty maker, line ~965): Right: an empty maker took the 16-byte path, which can't see a TIFF's Make, and
other recorded makers weren't read at all. The record no longer decides: any raw whose extension's decode version
is older is told from its own bytes, 16 bytes for containers known by magic (CR3, RAF, ORF, RW2, CR2, CRW...),
otherwise the bounded TIFF structure read. Still one read per photo per pass. Cost per ordinary file: 16 bytes for
magic containers, about 64 KiB for TIFF-based raws (capped at 4 MiB), nothing for files over 1 GiB. New test covers
an ERF with no maker and a MEF recorded under another maker (rebuilt) and an ordinary TIFF raw (kept, read once).

Independent review: claude/5558-r6 at 6ea1d0d72, for open PR storytold/lightcraft#5558 (branch at 816676003).
Scope: 816676003..6ea1d0d72 only (one commit: "#1273: read a raw with no recorded maker by its structure, never wait on a FIFO").

Verdict: CLEAN

The commit makes two changes:
- Sniff::container (crates/engine/src/cmd/previews.rs:990-992) now opens the original through
  read_file::open_regular, which opens with O_NONBLOCK on Unix and refuses anything but a regular file. An
  original that has become a FIFO with no writer no longer stalls Build Smart Previews while it holds the lock.
  This is the root cause, and the proxy-side opens already go through open_regular on upstream main
  (smart.rs complete_header), so nothing else in this path still blocks. On Windows the change does nothing,
  which is right.
- Sniff::of (previews.rs:961-970): a raw with no recorded maker now gets the bounded structure read instead of the
  16-byte head. The structure read tells a CRW as well as an ERF or MEF; the existing
  the_smart_preview_container_read_agrees_with_the_decoder_on_synthetic_raws test shows this for CRW. A raw
  recorded with another maker's camera is still left unread.

Findings: none.

Nits
- Cost: every raw with an empty make whose proxy is stamped below SOURCE_VERSION now gets a structure read: at
  least 64 KiB, at most 4 MiB in 8 rounds, plus a zeroed buffer the size of the file (up to 1 GiB, mostly
  untouched pages). That happens on each opening scan and each Build pass until the proxy is rebuilt, where before
  it was 16 bytes. Before, only Epson and Mamiya raws paid this. It is bounded and only for stale proxies, but on a
  network volume with many such raws (a format whose metadata gives no make) it adds up. Worth saying in the PR.
- The FIFO test (crates/engine/src/tests/import.rs:6900-6929) leaves a thread blocked if it regresses. It
  releases the thread by opening the write end with O_NONBLOCK, which is right. On regression the test takes
  20 s per case, which is acceptable.

Could the same result be had more simply: no. Both changes are a line or two each and reuse existing helpers
(open_regular, Sniff::Structure).

Out-of-scope follow-ups: none found. The other blocking opens in smart.rs on this branch's base are already
open_regular on upstream main.

Hygiene: no CRLF, no scratch files, and no new vendor names (the doc line only rewraps the existing maker list).
The commit message matches the diff. Neither test races at RUST_TEST_THREADS=2: they use their own temp dirs,
and the SNIFF_READS registry is keyed by unique paths.

Checks run (worktree of 6ea1d0d72, RUST_TEST_THREADS=2; repeated after forcing a rebuild of every workspace crate from
this tree, since the first run shared a build folder with another worktree: same results)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- cargo test -p lightcraft-engine --lib -- smart: 68 passed. A second filter (container erf mef epson
  opening_scan crw sniff raw) gave 107 passed.
- Revert check: with previews.rs reset to 816676003 and the new tests kept, both new tests fail.
  an_erf_or_mef_without_a_recorded_maker... fails because the ERF and MEF are not rebuilt (import.rs:6885).
  the_smart_preview_container_read_refuses_a_fifo... fails because the open waited for a writer until the 20 s
  guard released it (import.rs:6926).
Not run: lib tests of other crates; ui-egui, mcp and cli tests; wasm (only non-wasm code changed); Windows and
macOS legs; the full CI.

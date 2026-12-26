# 5558-d1

Branch: claude/5558-d1
Head: 1ed0b6abee877eacd9ac8dc31974e291d3ebcb8e
Base (PR head reviewed): ef00220c672954dde3cbe4b1d51332564fdb2e61 (one commit on top, no merge or rebase)

## Finding 1 (P2): monochrome share overflows on 32-bit targets - fixed
crates/raw/src/wb_estimate.rs: the 99 % share test in `monochrome` moved to a new `mostly(shared, all)` that compares
in u128 (wider than the u64 the review asks for, so it is exact for every usize, including 64-bit hosts where the test
runs). The old `saturating_mul` on usize saturated both sides for a 12 MP preview on wasm32/32-bit and passed 58 %.
Test: `wb_estimate::tests::the_monochrome_share_is_exact_for_large_counts` checks 58 %, just under and at the share,
for 12 M pixels and for counts near the top of usize (whose products overflow usize on this host, as a 12 MP
preview's do on 32-bit). Fails with the old usize comparison restored (ran it reverted: panicked at the 58 % assert).
Looked for the same mistake nearby: no other share/product comparison in wb_estimate.rs.

## Finding 2 (P2): an unavailable header read counted as checked - fixed
Root cause: `Sniff::container` returned `None` both when the original could not be opened/read and when it was read
but its container was no raw it can tell, and `Ages::checked` stored both as `Sniff::Read(None)`, so `refresh_stale`
marked the folder source-checked after a scan that never saw an offline CRW-under-.raw original.
crates/engine/src/cmd/previews.rs:
- `container` now returns `Result<Option<RawFormat>, Unread>`: Err for open, metadata, seek/read failures and a
  failed buffer reservation; Ok(None) for a file read whose container is not told (budget, untrusted structure).
- New `Sniff::Unread` state, carried through the pass like `Read`, so an unreadable original is tried once per pass
  (not again for its second proxy path or in `smart_run`). `Sniff::version` became `Sniff::read`.
- `refresh_stale` still marks the look checked, but leaves the source marker unwritten when any job ended `Unread`,
  and records the folder in a new `MediaCache::smart_unread_scans` (crates/engine/src/media.rs, cache.rs).
  `refresh_stale_smart_previews` skips a folder in that list, so the same run never rescans an offline folder; the
  next run (a new app start) reads the original again and rebuilds the proxy if it is now readable.
Test: `tests::import::an_opening_scan_that_cannot_read_an_original_checks_it_again_at_the_next_opening` - a Canon CRW
saved as c.raw with a version-2 proxy; opening scan with the original moved away keeps the proxy, leaves the source
marker unwritten, and a second scan in the same run is skipped; with the original back and a fresh run, the scan
decodes it, stamps the current source version and marks the folder. Fails with the marker change reverted (ran it
reverted: panicked at the `!source_checked` assert).

## Checks
Run, all passing:
- cargo fmt --check for lightcraft-raw and lightcraft-engine
- cargo clippy -p lightcraft-raw -p lightcraft-engine --lib --tests -- -D warnings
- cargo test -p lightcraft-raw --lib wb_estimate (8 passed)
- cargo test -p lightcraft-engine --lib with filters smart, sniff, container, opening, crw, erf, epson (167 passed),
  RUST_TEST_THREADS=2
- cargo check --target wasm32-unknown-unknown -p lightcraft-raw -p lightcraft-engine: builds; one warning, an unused import in crates/engine/src/face_download.rs:16, which this change does not touch
Not run: the full engine lib suite, other crates' suites, cargo xtask ci.

## Threads
PRRT_kwDOU1ac_M7JDhdF: Done in an earlier round: this change uses source version 3 on top of main's 2, keeps main's floor of 2, and the tests stamp proxies and folders at 2 (commit 1c26beb9b).
PRRT_kwDOU1ac_M7JDhdH: Done in an earlier round: the render cache version is 106, above main's 105 at integration (crates/engine/src/media/source.rs:28).
PRRT_kwDOU1ac_M7JDhdJ: Done in an earlier round: an RGB preview that is effectively one chroma is treated as grey and uses grey world; this round also makes that share test exact on 32-bit targets.
PRRT_kwDOU1ac_M7JDhdM: Done in an earlier round: the structure read is limited to originals up to 64 MiB with the buffer reserved fallibly in full, and a larger original has only its first 16 bytes read.
REVIEW: Both P2s are fixed. The monochrome share is now compared exactly in 128-bit arithmetic, with a test on counts whose products overflow usize. The opening scan now tells an original it could not read from one whose container is unaffected: an unread original leaves the folder's raw-decode check unwritten so a later run reads it (that run does not rescan the folder), with a test of an offline open followed by an online one.

## Follow-ups
- crates/engine/src/cmd/previews.rs refresh_stale: a proxy known stale by its extension (say a .crw stamped 2) whose
  original is offline is kept (`stale_kept`) and the folder is still marked checked, so after the original returns
  the next opening skips it and the old proxy stays until Build Smart Previews. Same class as finding 2, but existing
  tests (smart_interpretation.rs the_opening_scan_runs_again_for_folders_checked_at_the_previous_layout) pin the
  current behaviour, so it was left out of this round.
- While any one candidate original stays offline, the readable unaffected originals among the candidates are read
  again at each app start (bounded reads: 16 bytes, or at most 4 MiB of structure). Restamping an unaffected proxy
  after a successful read would remove that cost.

## PR text
Title and body unchanged by this round, unless the body describes the opening scan; if so add: "An original that
cannot be read during the opening scan (offline, unreadable) leaves the folder unchecked for the raw decode, so a
later start reads it; the same run does not scan the folder again."

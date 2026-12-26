# Report 7002-c3

Branch claude/7002-c3, head 80d42e68844dfa57e735637fa1b19c322122fd1b, on PR #7002 head 2eb7bcfb8d03fa8f955fe982fc10b64c1112f255 (merge base with upstream/main 2c204b43b).

## Threads
PRRT_kwDOU1ac_M7JFu0W: Real. The told-caps record was the set of capped rows in the current draw, so a draw without a closed row forgot it and reopening the same request toasted again. It is now a per-row (place, path) record of the last told request, kept while the row is out of the tree; a new request stamp still tells again.
PRRT_kwDOU1ac_M7JFu0X: Real. `tell` changed a toast that `toast_once_saved` tracks without updating it, so a save that landed replaced the whole toast with "Library saved". `tell` now updates the bookkeeping when it joins such a toast: the joined text is what recovery expects, and the notice is appended to the remaining text, so only the save error goes. No queueing needed.

## What changed
crates/ui-egui/src/panels/left/local.rs: `publish` keeps a `BTreeMap<(place, path), request>` of told caps; `tell` uses a new `join_notice` helper for both the toast and the `toast_once_saved` remainder.

## Tests
a_capped_expansion_closed_and_reopened_is_not_told_again, a_cap_joining_a_toast_a_save_will_trim_stays_after_the_save (new). All 34 panels::left::local tests pass. With the production change in local.rs reverted (tests kept), both new tests fail and the other 32 pass.

## Checks
Ran: cargo fmt; cargo test -p lightcraft-ui-egui --lib panels::left::local (RUST_TEST_THREADS=2). cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. --all-targets fails on rustc 1.98.1 with a pre-existing drop-of-non-Drop lint in untouched test files, none in local.rs. Not run: full ui-egui suite (OOM here), cargo xtask ci, wasm check (UI-only change).

## Follow-ups
The listing-error `noticed` map in the same `publish` has the same shape (a folder whose error leaves the draw when closed toasts again on reopen); left as is, as the PR's tests assert an error returning after it cleared is reported again.

## Draft PR addition (commit message)
Local: a closed capped expansion stays told, and a joined notice survives save recovery

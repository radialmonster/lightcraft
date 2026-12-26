Review: claude/6961-r1, head c978e9a695fe257773ff25615266babd6adeb745 (one commit on 8f7a3b2b0, head of PR #6961)

Verdict: CLEAN

The change (crates/engine/src/cmd/query.rs:47-49): offline becomes a closure, and sample is
raw_sample_wanted(why, false) && !offline(). raw_sample_wanted (files/probe.rs:415) is
"cause == Variant && !offline". So before: Variant && !offline; after: Variant(why) && !offline(),
with offline asked only for a Variant reason. Same answer for every reason:
- no preview_only: null before and after; the original is no longer looked up.
- Licensed, Damaged, Unreadable: null before and after; no lookup.
- Variant, original present or unknown (is_offline = exists == Some(false), unknown counts as present): sample before and after.
- Variant, original offline: null before and after.
What it saves: Availability::exists either stats the file (synchronous mode, CLI and headless MCP) or
queues a background check and may start a thread (app); before, catalog.query did that for every
photo it returned, preview-only or not.

Findings: none.

Nits:
- The new comment line (query.rs:47) says "on a sleeping network volume that can wait"; accurate but
  terse. Optional.
- No test drives catalog.query with an offline Variant original (files/tests.rs:2182 and 2460 cover
  present originals; the offline rule is only unit-tested on raw_sample_wanted). The change is three
  lines a reader can check, so rule 29 does not require one.

Out-of-scope follow-ups: none needed. (ui-egui panels/detail/info.rs:393 also asks is_offline eagerly,
but only on a render failure, once per frame for one photo.)

Checks run (Linux, branch head, RUST_TEST_THREADS=2):
- cargo fmt --all --check: OK
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: OK
- cargo test -p lightcraft-engine --lib query: 8 passed; sample: 27 passed; preview_only: 9 passed
- Equivalence checked by reading against raw_sample_wanted and Availability::is_offline/exists.
- Hygiene: one file changed, no CRLF, no other vendors' names.
Not run: other crates' tests, wasm check, full xtask ci, anything on macOS/Windows.

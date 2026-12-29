Reviewed: 4be0785f85755159b9134e280f9ff91819d7ef78
Verdict: CLEAN

Review of PR #6941, step 4be0785f8 only (on f9b6cafa1, judged otherwise right by claude/report-6941-w5-review).
It answers that review's finding 1: the browser's render worker decoded a stored infrared photo without the stored
choice, so under an imported profile (never applied on the web) it took a typical camera's colour.

## Root cause
The wire job is a hand-kept copy of the engine's decode inputs; f9b6caf added the stored choice (infrared_photo) to
RawDecode, SourceRef and DecodedSource but not to WireJob, so the worker's decode defaulted it to false. The step adds
the field to WireJob, fills it from every source kind that has it (File, Loaded, Fit; false for Smart/Demo, which have
none) and builds the worker's DecodedSource flags from the same RawDecode it decoded with, removing the second hand copy
inside the worker; that is the cause, not a symptom. I found no other path into the worker's decode that skips the field.

## Neighbour list (mine)
- WireJob::from_job (wire.rs:179-184): all five SourceRef arms covered.
- WorkerCore::render (wire.rs:365-386): decode and decoded source both take `with`; Fit re-wrap (wire.rs:391) keeps it.
- needs_original / source_key (wire.rs:273): key has no infrared_photo part, but source_identity (engine
  media/quick.rs:224, "infrared-kept-tone") differs exactly when the stored choice matters with the look off, and every
  render job carries source_identity (media/session.rs:273/316/411/487). No stale-cache mix.
- Old page / new worker JSON: #[serde(default)] -> false = previous behaviour (tested).
- Other WireJob builders: only from_job (workers.rs) and the test helper (updated). No cfg(windows/macos/wasm32) users
  elsewhere (grep apps/ crates/).
- In-page loader (store.rs `..with`) and engine sources: already carried it (w5 review).

## Regression pass (this step)
Photos not stored as infrared: infrared_photo false on both sides, decode identical to before. Look on: infrared true
as before, key unchanged. Stored infrared with look off (imported profile, web): now neutral fallback in the worker,
as inline and in DNG export; intended. Error text for infrared without raw data unchanged (now reads with.infrared).

## Findings
None.

## Reply text
"In the browser the render workers now receive that stored choice with each job and decode with it, as the in-page
loader does" is true of the code (wire.rs:182, 370). The rest of the reply restates f9b6caf, judged right in w5.

## Notes
- The worker part of the test decodes a PNG, so it checks the flag reaches the decoded source, not the colour; the
  colour rule is pinned in the engine test. Acceptable.

## New issues
None.

## Checks
Ran (rustc 1.98.1, RUST_TEST_THREADS=2): cargo test -p lightcraft-web --lib wire:: (18 passed); revert probe:
worker RawDecode with infrared_photo: false -> a_job_sends_the_infrared_look_and_the_stored_choice fails at
wire.rs:749, restored; cargo fmt -p lightcraft-web --check (clean); cargo clippy -p lightcraft-web --all-targets -D warnings (no output, clean).
Not run: rustup update / newest-stable clippy, wasm check, engine tests (engine unchanged in this step), full suites.

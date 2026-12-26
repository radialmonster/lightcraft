# PR #6972 round c1

Branch claude/6972-c1, head c4003c999 (one commit on the PR head 3577ca71cd3412b14509da76cef9277425e823ba; not rebased). Upstream main at the time: fetched today, not merged.

## Decisions
Both threads are real and fixed.

1. PRRT_kwDOU1ac_M7JDhc- (xtask/src/ci.rs, shared skip log). Root cause: each backend run used target/ci/skips-gpu-<backend>.jsonl, a name shared by every CI run on the checkout. A second run's File::create truncated it, and its prepare() removed it, while the first run's tests still wrote there; the first run could then read an empty log and report ok. Fix: ci_report::run_skip_log makes a new log per invocation under target/ci/runs (create_new, name with pid, time and a counter, so it is never shared; prepare() does not touch that directory). After the run, finish_run_skip_log reads it, removes it, and appends its lines to the step's skips-gpu-<backend>.jsonl so the report's skip list is unchanged. If the log can't be created, LIGHTCRAFT_SKIP_LOG is removed from the child's environment and the entry is skipped with that note, as before.
2. PRRT_kwDOU1ac_M7JDhdB (crates/gpu/src/ctx.rs, skip before exit status). Root cause: run_child returned on a skip marker (and on "CHILD: no GPU", already so on main) before checking the exit status. Fix: the decision moved into child_outcome, which fails a child that did not exit successfully before looking at any marker.

Looked over the whole PR diff for the same mistakes: no other shared per-step file written by hardware runs, and no other marker read before a status.

## Tests (each fails without its fix: checked by reverting the fix and running it)
- xtask ci_report::tests::another_runs_start_neither_truncates_nor_removes_a_backend_runs_skip_log: run A logs a "no GPU adapter" skip, run B runs prepare() and makes its own log for the same backend; A's entry stays not-ok with the reason, B's differs, A's skips still reach the report list, both run logs are removed. With the old shared path it fails (A and B get the same file, A's skip is lost).
- lightcraft-gpu ctx::tests::a_child_that_crashes_after_a_skip_fails: a skip marker or "CHILD: no GPU" followed by an unsuccessful exit fails; the same output with a clean exit is a skip. With the old order it fails.

## Checks
Ran: cargo fmt --check (xtask, lightcraft-gpu); cargo clippy -p xtask -p lightcraft-gpu --all-targets -D warnings; cargo test -p xtask (all, 118 + 9 pass); cargo test -p lightcraft-gpu --lib at RUST_TEST_THREADS=2 (77 pass, 8 ignored; no GPU here, so the child tests skip).
Not run: cargo xtask ci --hardware (no GPU in this container), cargo xtask ci --quick, wasm check (no shared product code changed).

## Follow-ups
- A CI run that is killed between run_skip_log and finish_run_skip_log leaves one small file in target/ci/runs; nothing removes it later (harmless, not read by anything).
- Pre-existing on main: report.json, summary.md and the non-hardware skips-<step>.jsonl logs are still shared by concurrent CI runs on one checkout (xtask/src/ci_report.rs prepare()/skip_log); with two slots, one run's prepare() can delete another's test-step skip log, so that run's report under-lists its skips. Same scenario as thread 1, but for the informational list, not a status.

## Thread replies
- PRRT_kwDOU1ac_M7JDhc-: Fixed. Each backend run now gets a new skip log of its own under target/ci/runs (create_new, unique name), which prepare() never touches; it is read, removed and appended to the step log afterwards. A test runs a second run's prepare and log for the same backend while the first holds a skip.
- PRRT_kwDOU1ac_M7JDhdB: Fixed. run_child's decision moved to child_outcome, which fails a child that didn't exit successfully before reading any skip or no-GPU marker. A test feeds a skip and a no-GPU marker followed by an abort (fails) and by a clean exit (skip).

## PR body
Add one sentence (no other change needed): "Each backend run's tests write to a skip log of their own under target/ci/runs, so a concurrent CI run can't truncate or remove it, and a child test that prints a skip and then crashes fails."

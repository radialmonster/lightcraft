Reviewed: a4dab8e3c3f3bcafff1d0c783733942e0891fd9d
Verdict: CLEAN

Review of pull request #6942 at claude/6942-d13, FINISH NOW scope: the one commit since the d12 review (564f6a850..a4dab8e3c, "decode_within: say which damaged files are reported as over the cap"). It changes only doc comments in crates/raw/src/lib.rs (decode_within, WithinError::OverCap, within_error). No code changed. The author's report branch claude/report-6942-d13 does not exist on the remote, so I reviewed against the d12 review alone.

## Neighbour list
Unchanged from the d12 review: decode_within and probe_info_within callers (files/load.rs:174, files/probe.rs:239), within_error, header_reads_samples. No code, signature or type changed, so there are no callers to re-check (no cfg(windows)/macos/wasm32 impact).

## Is the comment true?
Checked against within_error (lib.rs:172-179). With max_samples < MAX_SAMPLES, any RawError::Limit becomes OverCap when the header probe at the cap also fails a Limit and header_reads_samples is true. No sample count is compared. The new sentence says that: a damaged file whose header probe reads samples (NEF, PEF, ...) and fails a structural limit is reported as over a cap below MAX_SAMPLES, even when its samples fit. The within_error comment's "also when a limit on its structure refused it" says the same. probe_info_within says "Errors as decode_within's", so the caveat covers it too. All intra-doc links in the changed lines resolve (MAX_SAMPLES, WithinError::OverCap, decode_within).

## Findings
None blocking. The d12 P3 (a false memory error for a damaged NEF/PEF/ARW6-type raw on a process with under about 2 GB) is now documented. Under FINISH NOW the orchestrator judged it no real harm, and it is filed in craft-raw (the cause is one Limit kind for two meanings). The d12 nit (header_reads_samples walks the IFD on every import probe) and the two follow-ups (frame.rs:72 and sidecar.rs:1015, both main's code) do not block.

## Root cause
The underlying cause is still craft-raw's single RawError::Limit, used for both the sample cap and structural limits. LightCraft can only guess which one fired, and for formats whose header probe reads samples it guesses "cap". This commit fixes nothing in code: it states that limit truthfully in the API docs, the step the orchestrator chose until craft-raw has a distinct OverSamples-type error (filed there).

## Notes
- The PR text must also say this (per the brief). I can't see the PR text from here, so it is not checked.
- cargo doc with -D warnings fails on lightcraft-raw at both d12 and d13. The cause is old doc errors at lib.rs:8 (`demosaic` ambiguous), kelvin_presets.rs:244 and spectral.rs:8, none in the changed lines. Plain cargo doc warns only at lib.rs:8.

## Checks
Run (Rust stable 1.101.0 after rustup update stable, RUST_TEST_THREADS=2):
- cargo fmt --all --check: passes.
- cargo clippy -p lightcraft-raw --all-targets -- -D warnings: passes.
- cargo test -p lightcraft-raw --lib within: 1 passed.
- cargo doc -p lightcraft-raw --no-deps: builds, with no warnings in the changed lines.
- Hygiene: no CRLF or trailing spaces in the diff, no other vendors' names, one commit for one purpose.
Not run: other crates (untouched since d12), engine tests, wasm, desktop clippy, macOS/Windows.

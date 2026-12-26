Report for issue #5184: no test for the TLS truncation path

Branch: claude/5184-fix
Head: 752d574aa5c5656954b40588886f69cce03d2274
Base: fd02a656a80fd7e03be8d2de6c4d7e5f21130bc6 (upstream/main)

Recheck: main still had no test for this. crates/fetch/src/http.rs maps both endings without a close_notify (read_tls returns 0 with no plaintext buffered, and rustls reporting UnexpectedEof) to a Protocol error. lib.rs http_fail maps Protocol to Retry on the same mirror, so the "first finding" from #3719 is already fixed. No open PR covers this.

Root cause: the security fix from #3719 had no test because the crate had no TLS peer to test against.

What changed (one commit, tests only):
- crates/fetch/src/http/tests_tls.rs (new module, separate from the crate's other test files so it merges cleanly with other test changes): a local rustls server (RustCrypto provider, already in the crate graph, no new dependency) with a throwaway P-256 test CA and a server certificate for 127.0.0.1. Both are embedded as PEM and marked as test data only.
- crates/fetch/src/http.rs: a cfg(test), per-thread root store override read by tls_config, so a test's client trusts the test CA without affecting tests running in parallel. Also the mod line for the new module. No change to production code.

Tests:
- a_tcp_close_without_close_notify_is_an_error_not_the_end: the read_tls Ok(0) path. A cut is an error. With a close_notify it is a clean end.
- an_unexpected_eof_from_rustls_is_an_error_not_the_end: rustls already saw EOF when the plaintext runs out (UnexpectedEof). A cut is an error. With a close_notify it is a clean end.
- a_truncated_https_body_is_fetched_again_from_the_same_mirror: an unpinned read-to-close HTTPS body cut halfway is not kept. download() tries the same (only) mirror again and keeps the whole file.
Reverted and run:
- With read_tls Ok(0) returning Ok(0), test 1 and test 3 fail.
- With UnexpectedEof returning Ok(0), test 2 fails.
- With Protocol mapped to NextMirror, test 3 fails.

Checks run:
- cargo fmt --check (fetch): passed.
- cargo clippy -p lightcraft-fetch --all-targets -D warnings: passed.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-fetch: 45 passed.
- cargo xtask assets: passed.
- cargo xtask layers: passed.
- cargo xtask ci --quick --base upstream/main: fmt passed. Clippy failed with drop_non_drop errors, all in ui-egui test files this branch does not touch (point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524, icon_button_tests.rs:191 and :212, tests_text_button.rs). That failure is already on main with this toolchain. The steps after clippy did not run.

Checks not run: the full workspace tests and the wasm check. The fetch crate is native-only and no shared code changed.

Follow-ups:
- ui-egui test files fail clippy drop_non_drop on the current toolchain (files listed above).
- The test certificate expires in 2126.

Draft PR title:
Fetch: test that a TLS stream cut without close_notify is never a clean end

Draft PR body:
Fixes #5184

The fix from #3719 treats a TLS connection that ends without a close_notify as a possible truncation. Until now it had no test. This PR adds tests in their own module against a local TLS server, with a throwaway test CA embedded as test data. It adds no new dependency and does not change production code.

- The socket ending with no plaintext buffered is an error after a cut, and a clean end after a close_notify.
- rustls reporting UnexpectedEof is an error after a cut, and a clean end after a close_notify.
- A read-to-close HTTPS body cut halfway is not kept as the file. The download retries the same mirror and keeps the whole file.

The client trusts the test CA through a test-only, per-thread root override in tls_config, so parallel tests can't see it.

Each test fails when the code it covers is reverted (read_tls Ok(0), UnexpectedEof, and mapping Protocol to a retry on the same mirror).

Checks:
- cargo fmt, cargo clippy --all-targets -D warnings and the lib tests for lightcraft-fetch passed.
- cargo xtask assets and cargo xtask layers passed.
- cargo xtask ci --quick stopped at clippy on drop_non_drop errors in ui-egui test files this PR does not touch. The same errors are on main.
- The full workspace tests and the wasm check did not run.

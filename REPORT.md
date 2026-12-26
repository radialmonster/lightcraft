Review of claude/5184-fix at 752d574aa (issue #5184), against upstream/main fd02a656a.

Verdict: CLEAN

The commit adds tests only: crates/fetch/src/http/tests_tls.rs (new) and, in crates/fetch/src/http.rs, a cfg(test) thread-local root store read by tls_config plus the mod line. Production behaviour is unchanged. The tests cover both TLS endings without a close_notify (read_tls Ok(0), and rustls UnexpectedEof) and the Protocol -> Retry on the same mirror mapping in lib.rs. The root cause (#3719 shipped with no TLS peer to test against) is what this fixes; there is no deeper cause.

Findings: none.

Questions from the brief:
- Hangs: every client read is bounded by the 5 s stall and connect limits, and download() is capped at 3 attempts. The server threads are detached, so a stuck server can't block the test, and a server that panics drops its socket, which ends the client's read. The one unbounded loop is noted under nits.
- Flakes under load or in parallel: nothing is shared between tests. Each test binds 127.0.0.1:0, the roots are per thread, and the temp dir is per process. 160 runs of the tls filter (4 processes at a time, 8 test threads each, all 4 cores pinned by busy loops) had 0 failures. The full crate passed with RUST_TEST_THREADS=2 and with RUST_TEST_THREADS=1.
- Windows and macOS: the tests use only std sockets on loopback and std::env::temp_dir. The server reads everything the client sends: the handshake is finished before the first write, and test 3 reads the request up to its blank line. So the Windows closesocket-with-unread-data reset can't turn the Cut case into an Io error. shutdown errors are ignored. I found no platform-specific code. Not run on either OS.
- Release build: both the TEST_ROOTS static and the line that reads it are #[cfg(test)]. cfg(test) is set only when this crate compiles its own test harness, never for a dependent crate or a release build of the library. The override can't be reached outside the crate's own unit tests.
- Embedded keys: a throwaway P-256 CA and server certificate plus the server's PKCS#8 key. They are marked as test data, their origin is recorded inline, and the CA is trusted only by the test thread. This doesn't break the repo's rules: rule 20 is about real secrets, and xtask assets doesn't cover .rs files. The scanners are a risk: SonarCloud runs on PRs here, and its secrets rule for a disclosed private key matches "-----BEGIN PRIVATE KEY-----" in any file, test files included. The PR could get a blocker vulnerability and a red quality gate. I couldn't verify this offline. If it fires, mark it as a false positive in Sonar, or store the key as DER bytes without the PEM armour. GitHub's default push protection did not block it, because the branch was pushed.

Nits:
- tests_tls.rs:156-165 (an_unexpected_eof_from_rustls...): the manual read_tls loop retries timeouts forever. If the server ever kept the socket open, the test would hang rather than fail. Bound it with an Instant and the stall limit.
- http.rs:127-131: the override is never cleared. libtest gives each test a fresh thread today, but a runner that reused threads would let it leak into a later test. A small guard that resets it on drop would remove the dependency.
- The certificates' notBefore is the minute they were made (2026-12-26 06:17:45 UTC). A machine whose clock is behind that would fail with NotValidYet. Backdating by a day would avoid this; it matters only if the certificates are regenerated.
- tests_tls.rs:17 names the external tool used to make the certificates. That's harmless, but the lane rules ask for no other products' names in new prose.

Out of scope follow-ups: none new. The report on claude/report-5184 already lists the ui-egui clippy drop_non_drop failures on main.

Checks run:
- cargo fmt -p lightcraft-fetch --check: passed.
- cargo clippy -p lightcraft-fetch --all-targets -- -D warnings: passed.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-fetch: 45 passed. RUST_TEST_THREADS=1: 45 passed.
- Stress: 160 runs of the tls filter in parallel under full CPU load, 0 failures.
- Reverted and run: read_tls Ok(0) -> Ok(0) fails 2 tests (test 1 and test 3). UnexpectedEof -> Ok(0) fails test 2. Protocol -> NextMirror in lib.rs fails test 3. This matches the PR text.
- Hygiene: no CRLF, no scratch files, no changes outside crates/fetch. The commit message and PR text match the diff.
Checks not run: Windows and macOS runs, SonarCloud and other secret scanners, the wasm check (the fetch crate is native-only and no shared code changed), and the full workspace tests.

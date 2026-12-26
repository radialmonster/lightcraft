Report for #5184, round 2 (review nits settled)

Branch claude/5184-r2, head 3a78a69bfccfdcdebbf6b269986efcb587b41530, one commit on upstream/main e50f7bf733b6033e0cfe6b11422ca62c047e3d80. It replaces claude/5184-fix (752d574aa), which was CLEAN with nits (claude/report-5184-review).

Root cause (unchanged): the #3719 fix for TLS streams ending without close_notify shipped without a TLS peer to test against. Production code is unchanged; the commit adds tests only, plus a cfg(test) per-thread root override in tls_config.

Nits settled:
- The manual read_tls loop in an_unexpected_eof_from_rustls... is bounded: a timeout after the stall limit (5 s) fails the test instead of looping forever.
- The root override resets itself: trust_test_ca returns a #[must_use] guard that clears TEST_ROOTS on drop; each test holds it as _roots.
- The certificates were regenerated with notBefore 2026-01-01 00:00 UTC (notAfter 2126-12-01), so a clock running behind doesn't hit NotValidYet. New throwaway P-256 CA and server certificate (SAN IP 127.0.0.1), and a new key.
- No tool is named in the comments.
- No PEM armour in the source: the CA, the server certificate and the server's PKCS#8 key are base64 DER strings named *_DER under a "TEST DATA ONLY, not a secret" comment, decoded by a 15-line test-only base64 helper (no new dependency). The PEM parsing import is gone.

Tests and which fail without the code they cover (rerun on this branch):
- read_tls Ok(0) -> Ok(0) in http.rs: fails a_tcp_close_without_close_notify... and a_truncated_https_body...
- UnexpectedEof -> Ok(0): fails an_unexpected_eof_from_rustls...
- Protocol -> NextMirror in lib.rs http_fail: fails a_truncated_https_body...

Checks run:
- cargo fmt -p lightcraft-fetch --check: passed.
- cargo clippy -p lightcraft-fetch --all-targets -- -D warnings: passed.
- cargo test -p lightcraft-fetch with RUST_TEST_THREADS=2 and =1: 45 passed each.
- Stress: 120 runs of the tls filter, 4 processes at a time, 8 test threads each, nice 19, every core pinned by busy loops: 0 failures.
- cargo xtask assets and cargo xtask layers: passed.
Checks not run: cargo xtask ci --quick (it stopped on unrelated ui-egui clippy errors on main last round; not retried), the full workspace tests, the wasm check (fetch is native-only, no shared code changed), Windows and macOS, SonarCloud and other secret scanners.

Follow-ups: none new.

Draft PR title:
Fetch: test that a TLS stream cut without close_notify is never a clean end

Draft PR body:
Fixes #5184

The fix from #3719 treats a TLS connection that ends without a close_notify as a possible truncation. Until now it had no test. This PR adds tests in their own module against a local TLS server. It adds no new dependency and does not change production code.

- The socket ending with no plaintext buffered is an error after a cut, and a clean end after a close_notify.
- rustls reporting UnexpectedEof is an error after a cut, and a clean end after a close_notify.
- A read-to-close HTTPS body cut halfway is not kept as the file. The download retries the same mirror and keeps the whole file.

The test CA, server certificate and server key are throwaway test data, stored as base64 DER in the test module and valid from 2026-01-01 to 2126. The client trusts the test CA through a test-only, per-thread root override in tls_config. A guard clears it when each test ends, so parallel tests can't see it and it can't leak into a later test. Every wait in the tests is bounded.

Each test fails when the code it covers is reverted (read_tls Ok(0), UnexpectedEof, and mapping Protocol to a retry on the same mirror).

Checks:
- cargo fmt, cargo clippy --all-targets -D warnings and the lib tests for lightcraft-fetch passed, with 2 test threads and with 1.
- 120 runs of the TLS tests in parallel under full CPU load had no failures.
- cargo xtask assets and cargo xtask layers passed.
- The full workspace tests and the wasm check did not run.

Diff against 752d574aa (crates/fetch only; the rest of that range is upstream/main moving on):

diff --git a/crates/fetch/src/http.rs b/crates/fetch/src/http.rs
index b7cc595b2..880beb550 100644
--- a/crates/fetch/src/http.rs
+++ b/crates/fetch/src/http.rs
@@ -126,7 +126,8 @@ fn is_timeout(e: &std::io::Error) -> bool {
 #[cfg(test)]
 thread_local! {
     /// Roots a test trusts on its own thread in place of the public ones (its test CA), so it can talk TLS to a local
-    /// server; per thread, so tests running side by side never see each other's.
+    /// server; per thread, so tests running side by side never see each other's, and cleared again by the guard
+    /// `tests_tls::trust_test_ca` returns.
     static TEST_ROOTS: std::cell::RefCell<Option<rustls::RootCertStore>> = const { std::cell::RefCell::new(None) };
 }
 
diff --git a/crates/fetch/src/http/tests_tls.rs b/crates/fetch/src/http/tests_tls.rs
index edb4f15bc..87ca377c3 100644
--- a/crates/fetch/src/http/tests_tls.rs
+++ b/crates/fetch/src/http/tests_tls.rs
@@ -6,61 +6,78 @@ use std::io::{BufRead, BufReader, Write};
 use std::net::{Shutdown, TcpListener, TcpStream};
 use std::sync::Arc;
 use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
-use std::time::Duration;
+use std::time::{Duration, Instant};
 
-use rustls::pki_types::pem::PemObject;
-use rustls::pki_types::{CertificateDer, PrivateKeyDer};
+use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
 
 use super::*;
 
-// TEST DATA ONLY, not a secret: a throwaway CA and a server certificate for IP 127.0.0.1 it signed (P-256, valid until
-// 2126), made with `openssl req` for these tests. Nothing outside this module trusts the CA.
-const TEST_CA: &str = "\
------BEGIN CERTIFICATE-----
-MIIBuzCCAWGgAwIBAgIUBC/9mBuCld+bL1sGzCq17WUrMc4wCgYIKoZIzj0EAwIw
-KjEoMCYGA1UEAwwfTGlnaHRDcmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTAgFw0y
-NjEyMjYwNjE3NDVaGA8yMTI2MTIwMjA2MTc0NVowKjEoMCYGA1UEAwwfTGlnaHRD
-cmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTBZMBMGByqGSM49AgEGCCqGSM49AwEH
-A0IABMHNgcqw5kc8klOO4uNILzq00CNMVvTtUsOLsWLrl8RBfXU1IdZuFYDLnYpI
-8VOKIIiqUDXOKXQHkZf9NzAofjijYzBhMB0GA1UdDgQWBBQXt2IRgZJVh0ed1mqd
-yveKeZMWkTAfBgNVHSMEGDAWgBQXt2IRgZJVh0ed1mqdyveKeZMWkTAPBgNVHRMB
-Af8EBTADAQH/MA4GA1UdDwEB/wQEAwICBDAKBggqhkjOPQQDAgNIADBFAiAMCjhB
-CAfOzi4XcRfOgYLc7l5SU6i5ZMaqSX0VAVsbHAIhAMVra20zWiCMvFR+PLK37V/C
-Df4eyNheuRFZZ8+iw55x
------END CERTIFICATE-----
+// TEST DATA ONLY, not a secret: a throwaway CA and a server certificate for IP 127.0.0.1 it signed (P-256, valid from
+// 2026-01-01 so a clock that runs a little behind still accepts them, until 2126-12-01), and that server
+// certificate's PKCS#8 key, each as base64 DER. They were made once for these tests; nothing outside this module
+// trusts the CA.
+const TEST_CA_DER: &str = "\
+MIIBhjCCAS2gAwIBAgIBATAKBggqhkjOPQQDAjAqMSgwJgYDVQQDDB9MaWdodENyYWZ0IHRlc3QgQ0EgKHRlc3RzIG9ubHkpMCAXDTI2MDEw
+MTAwMDAwMFoYDzIxMjYxMjAxMDAwMDAwWjAqMSgwJgYDVQQDDB9MaWdodENyYWZ0IHRlc3QgQ0EgKHRlc3RzIG9ubHkpMFkwEwYHKoZIzj0C
+AQYIKoZIzj0DAQcDQgAE4K5KWuR4dhyh9RNGFw14XICy3Wpk2/biNFl15Okk94M3xwDzbUzf18GneBDOV1GGD8bRAKioN8qVpFLbM2S7hqNC
+MEAwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAgQwHQYDVR0OBBYEFPlonWf7Sfg3SZ7FBg7grrhAPE5IMAoGCCqGSM49BAMCA0cA
+MEQCID4AMqO9WrQsOu/ctpFhFp1CEKuaZRmv0ls/1x57DxR9AiBLxEXDKyXxQlxmBWkV9HtDg3EGz/Z3+EoamSErCZzoZg==
 ";
-const TEST_SERVER_CERT: &str = "\
------BEGIN CERTIFICATE-----
-MIIByjCCAXCgAwIBAgIUdcULf72+defpBaUWUbWi238i4a0wCgYIKoZIzj0EAwIw
-KjEoMCYGA1UEAwwfTGlnaHRDcmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTAgFw0y
-NjEyMjYwNjE3NDVaGA8yMTI2MTIwMjA2MTc0NVowFDESMBAGA1UEAwwJMTI3LjAu
-MC4xMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEeY72ULI9UglMGtOvuPhzQe89
-POXpq41MIgeLySFU+KVjb6uYxkO92b5IWydgsPHmywQQwWIQSwN4Jp/teQItkaOB
-hzCBhDAMBgNVHRMBAf8EAjAAMA4GA1UdDwEB/wQEAwIHgDATBgNVHSUEDDAKBggr
-BgEFBQcDATAPBgNVHREECDAGhwR/AAABMB0GA1UdDgQWBBTqjKCQa3M4XkpW0sRk
-RxzP52/iODAfBgNVHSMEGDAWgBQXt2IRgZJVh0ed1mqdyveKeZMWkTAKBggqhkjO
-PQQDAgNIADBFAiEA4XICmYhJ9riDJsxZ3t8xjrx0XvT8fW0Np/OQaOcW7MYCIC8T
-cOkGr7KmWi/OvqiiP2cmysHcMGnqaKnHTWhKqiiJ
------END CERTIFICATE-----
+const TEST_SERVER_CERT_DER: &str = "\
+MIIBuDCCAV2gAwIBAgIBAjAKBggqhkjOPQQDAjAqMSgwJgYDVQQDDB9MaWdodENyYWZ0IHRlc3QgQ0EgKHRlc3RzIG9ubHkpMCAXDTI2MDEw
+MTAwMDAwMFoYDzIxMjYxMjAxMDAwMDAwWjAUMRIwEAYDVQQDDAkxMjcuMC4wLjEwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATAvMHv5SJo
+lB0qZun4dZZkXi6xzkCeRWLvz73Tq6YnVv0Chob6xFLc4Eb1fSCQY3/77NQUoWv/uLqM+jZUGZyeo4GHMIGEMAwGA1UdEwEB/wQCMAAwDgYD
+VR0PAQH/BAQDAgeAMBMGA1UdJQQMMAoGCCsGAQUFBwMBMA8GA1UdEQQIMAaHBH8AAAEwHQYDVR0OBBYEFFtRLW5Uq/pJl2+M1lzLwcIGbzlt
+MB8GA1UdIwQYMBaAFPlonWf7Sfg3SZ7FBg7grrhAPE5IMAoGCCqGSM49BAMCA0kAMEYCIQC6TCl8wtowJ4SN2zlspCi7lg0mVi8koqiw6hVg
+xIQMoQIhAN7cwrTCXoljurI9+D6aS7ynQKrwZaMrJ8G0XTkAfY5K
 ";
-const TEST_SERVER_KEY: &str = "\
------BEGIN PRIVATE KEY-----
-MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgQvyyU4B90w+EoXcJ
-/w/DeW+fYAWe9mmO+nRCi5ZkjuqhRANCAAR5jvZQsj1SCUwa06+4+HNB7z085emr
-jUwiB4vJIVT4pWNvq5jGQ73ZvkhbJ2Cw8ebLBBDBYhBLA3gmn+15Ai2R
------END PRIVATE KEY-----
+const TEST_SERVER_KEY_DER: &str = "\
+MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgUtdPuyD+Hp1Su/MvbJB5Y0X/mKrsN5fef5cklssuBeChRANCAATAvMHv5SJo
+lB0qZun4dZZkXi6xzkCeRWLvz73Tq6YnVv0Chob6xFLc4Eb1fSCQY3/77NQUoWv/uLqM+jZUGZye
 ";
 
-/// Trust the test CA on this thread (the client side of every test here runs on the test's own thread).
-fn trust_test_ca() {
+/// The bytes of base64 text (standard alphabet, `=` padding, line breaks ignored): the test data above.
+fn base64(text: &str) -> Vec<u8> {
+    let sextet = |c: u8| match c {
+        b'A'..=b'Z' => c - b'A',
+        b'a'..=b'z' => c - b'a' + 26,
+        b'0'..=b'9' => c - b'0' + 52,
+        b'+' => 62,
+        b'/' => 63,
+        _ => panic!("not base64: {c}"),
+    };
+    let digits: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').map(sextet).collect();
+    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
+    for chunk in digits.chunks(4) {
+        let n = chunk.iter().enumerate().fold(0u32, |n, (i, d)| n | (u32::from(*d) << (18 - 6 * i)));
+        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
+    }
+    out
+}
+
+/// While alive, the client on this thread trusts the test CA in place of the public roots; dropping it puts them back,
+/// so the override never outlives the test, even on a runner that reuses threads.
+#[must_use]
+struct TrustTestCa;
+
+impl Drop for TrustTestCa {
+    fn drop(&mut self) {
+        TEST_ROOTS.with(|r| *r.borrow_mut() = None);
+    }
+}
+
+/// Trust the test CA on this thread (the client side of every test here runs on the test's own thread) until the
+/// returned guard is dropped.
+fn trust_test_ca() -> TrustTestCa {
     let mut roots = rustls::RootCertStore::empty();
-    roots.add(CertificateDer::from_pem_slice(TEST_CA.as_bytes()).unwrap()).unwrap();
+    roots.add(CertificateDer::from(base64(TEST_CA_DER))).unwrap();
     TEST_ROOTS.with(|r| *r.borrow_mut() = Some(roots));
+    TrustTestCa
 }
 
 fn server_config() -> Arc<rustls::ServerConfig> {
-    let cert = CertificateDer::from_pem_slice(TEST_SERVER_CERT.as_bytes()).unwrap();
-    let key = PrivateKeyDer::from_pem_slice(TEST_SERVER_KEY.as_bytes()).unwrap();
+    let cert = CertificateDer::from(base64(TEST_SERVER_CERT_DER));
+    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(base64(TEST_SERVER_KEY_DER)));
     let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
         .with_safe_default_protocol_versions()
         .unwrap()
@@ -124,7 +141,7 @@ const HELLO: &[u8] = b"hello over tls";
 /// close_notify, and a clean end with one.
 #[test]
 fn a_tcp_close_without_close_notify_is_an_error_not_the_end() {
-    trust_test_ca();
+    let _roots = trust_test_ca();
     let cancel = AtomicBool::new(false);
     let limits = limits(&cancel);
     for (end, clean) in [(End::CloseNotify, true), (End::Cut, false)] {
@@ -144,21 +161,23 @@ fn a_tcp_close_without_close_notify_is_an_error_not_the_end() {
 /// truncation too.
 #[test]
 fn an_unexpected_eof_from_rustls_is_an_error_not_the_end() {
-    trust_test_ca();
+    let _roots = trust_test_ca();
     let cancel = AtomicBool::new(false);
     let limits = limits(&cancel);
     for (end, clean) in [(End::CloseNotify, true), (End::Cut, false)] {
         let url = Url::parse(&serve_once(HELLO, end)).unwrap();
         let mut stream = Stream::connect(&url, &limits).unwrap();
         // take in every TLS record up to the socket's end before any plaintext is read
+        // (bounded, so a server that never closes fails the test instead of hanging it)
         let Stream::Tls(conn, sock) = &mut stream else { panic!("an https URL makes a TLS stream") };
+        let give_up = Instant::now() + limits.stall;
         loop {
             match conn.read_tls(sock) {
                 Ok(0) => break,
                 Ok(_) => {
                     conn.process_new_packets().unwrap();
                 }
-                Err(e) if is_timeout(&e) => {}
+                Err(e) if is_timeout(&e) => assert!(Instant::now() < give_up, "the server never closed the socket"),
                 Err(e) => panic!("{e}"),
             }
         }
@@ -176,7 +195,7 @@ fn an_unexpected_eof_from_rustls_is_an_error_not_the_end() {
 /// the file: the download tries the same mirror again and gets it whole.
 #[test]
 fn a_truncated_https_body_is_fetched_again_from_the_same_mirror() {
-    trust_test_ca();
+    let _roots = trust_test_ca();
     let body: Vec<u8> = (0..100_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
     let served = Arc::new(body.clone());
     let hits = Arc::new(AtomicUsize::new(0));

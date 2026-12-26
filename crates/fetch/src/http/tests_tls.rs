//! The TLS read path against a local rustls server (never the internet): a stream that ends without a TLS
//! close_notify is an error, never a clean end, however the end shows up; a truncated HTTPS body is fetched again
//! from the same mirror (issue #5184, follow-up to #3719).

use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use super::*;

// TEST DATA ONLY, not a secret: a throwaway CA and a server certificate for IP 127.0.0.1 it signed (P-256, valid until
// 2126), made with `openssl req` for these tests. Nothing outside this module trusts the CA.
const TEST_CA: &str = "\
-----BEGIN CERTIFICATE-----
MIIBuzCCAWGgAwIBAgIUBC/9mBuCld+bL1sGzCq17WUrMc4wCgYIKoZIzj0EAwIw
KjEoMCYGA1UEAwwfTGlnaHRDcmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTAgFw0y
NjEyMjYwNjE3NDVaGA8yMTI2MTIwMjA2MTc0NVowKjEoMCYGA1UEAwwfTGlnaHRD
cmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTBZMBMGByqGSM49AgEGCCqGSM49AwEH
A0IABMHNgcqw5kc8klOO4uNILzq00CNMVvTtUsOLsWLrl8RBfXU1IdZuFYDLnYpI
8VOKIIiqUDXOKXQHkZf9NzAofjijYzBhMB0GA1UdDgQWBBQXt2IRgZJVh0ed1mqd
yveKeZMWkTAfBgNVHSMEGDAWgBQXt2IRgZJVh0ed1mqdyveKeZMWkTAPBgNVHRMB
Af8EBTADAQH/MA4GA1UdDwEB/wQEAwICBDAKBggqhkjOPQQDAgNIADBFAiAMCjhB
CAfOzi4XcRfOgYLc7l5SU6i5ZMaqSX0VAVsbHAIhAMVra20zWiCMvFR+PLK37V/C
Df4eyNheuRFZZ8+iw55x
-----END CERTIFICATE-----
";
const TEST_SERVER_CERT: &str = "\
-----BEGIN CERTIFICATE-----
MIIByjCCAXCgAwIBAgIUdcULf72+defpBaUWUbWi238i4a0wCgYIKoZIzj0EAwIw
KjEoMCYGA1UEAwwfTGlnaHRDcmFmdCB0ZXN0IENBICh0ZXN0cyBvbmx5KTAgFw0y
NjEyMjYwNjE3NDVaGA8yMTI2MTIwMjA2MTc0NVowFDESMBAGA1UEAwwJMTI3LjAu
MC4xMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEeY72ULI9UglMGtOvuPhzQe89
POXpq41MIgeLySFU+KVjb6uYxkO92b5IWydgsPHmywQQwWIQSwN4Jp/teQItkaOB
hzCBhDAMBgNVHRMBAf8EAjAAMA4GA1UdDwEB/wQEAwIHgDATBgNVHSUEDDAKBggr
BgEFBQcDATAPBgNVHREECDAGhwR/AAABMB0GA1UdDgQWBBTqjKCQa3M4XkpW0sRk
RxzP52/iODAfBgNVHSMEGDAWgBQXt2IRgZJVh0ed1mqdyveKeZMWkTAKBggqhkjO
PQQDAgNIADBFAiEA4XICmYhJ9riDJsxZ3t8xjrx0XvT8fW0Np/OQaOcW7MYCIC8T
cOkGr7KmWi/OvqiiP2cmysHcMGnqaKnHTWhKqiiJ
-----END CERTIFICATE-----
";
const TEST_SERVER_KEY: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgQvyyU4B90w+EoXcJ
/w/DeW+fYAWe9mmO+nRCi5ZkjuqhRANCAAR5jvZQsj1SCUwa06+4+HNB7z085emr
jUwiB4vJIVT4pWNvq5jGQ73ZvkhbJ2Cw8ebLBBDBYhBLA3gmn+15Ai2R
-----END PRIVATE KEY-----
";

/// Trust the test CA on this thread (the client side of every test here runs on the test's own thread).
fn trust_test_ca() {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from_pem_slice(TEST_CA.as_bytes()).unwrap()).unwrap();
    TEST_ROOTS.with(|r| *r.borrow_mut() = Some(roots));
}

fn server_config() -> Arc<rustls::ServerConfig> {
    let cert = CertificateDer::from_pem_slice(TEST_SERVER_CERT.as_bytes()).unwrap();
    let key = PrivateKeyDer::from_pem_slice(TEST_SERVER_KEY.as_bytes()).unwrap();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
    Arc::new(config)
}

/// How the server ends its side of the connection.
#[derive(Clone, Copy)]
enum End {
    /// close_notify, then the TCP close: the client knows it has everything.
    CloseNotify,
    /// Only the TCP close, as an attacker on the path who cuts the stream would leave it.
    Cut,
}

fn finish(mut tls: rustls::StreamOwned<rustls::ServerConnection, TcpStream>, end: End) {
    if let End::CloseNotify = end {
        tls.conn.send_close_notify();
    }
    let _ = tls.flush();
    let _ = tls.sock.shutdown(Shutdown::Both);
}

/// Accept one TLS connection on 127.0.0.1, send `data` (the handshake first) and end it with `end`.
fn serve_once(data: &'static [u8], end: End) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/x", l.local_addr().unwrap());
    let config = server_config();
    std::thread::spawn(move || {
        let (sock, _) = l.accept().unwrap();
        let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config).unwrap(), sock);
        tls.write_all(data).unwrap();
        finish(tls, end);
    });
    url
}

fn limits(cancel: &AtomicBool) -> Limits<'_> {
    Limits { connect: Duration::from_secs(5), stall: Duration::from_secs(5), cancel, deadline: None }
}

/// Everything the stream yields up to its end: the bytes, and how it ended (`Ok` for a clean end).
fn read_to_end(stream: &mut Stream, limits: &Limits) -> (Vec<u8>, Result<(), HttpError>) {
    let mut got = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        match stream.read(&mut buf, limits) {
            Ok(0) => return (got, Ok(())),
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) => return (got, Err(e)),
        }
    }
}

const HELLO: &[u8] = b"hello over tls";

/// The socket reaching its end while no plaintext is buffered (`read_tls` returns 0) is a truncation without a
/// close_notify, and a clean end with one.
#[test]
fn a_tcp_close_without_close_notify_is_an_error_not_the_end() {
    trust_test_ca();
    let cancel = AtomicBool::new(false);
    let limits = limits(&cancel);
    for (end, clean) in [(End::CloseNotify, true), (End::Cut, false)] {
        let url = Url::parse(&serve_once(HELLO, end)).unwrap();
        let mut stream = Stream::connect(&url, &limits).unwrap();
        let (got, ended) = read_to_end(&mut stream, &limits);
        assert_eq!(got, HELLO, "the data before the end arrives either way");
        if clean {
            assert_eq!(ended, Ok(()), "a close_notify is a clean end");
        } else {
            assert!(matches!(ended, Err(HttpError::Protocol(_))), "a cut is not a clean end: {ended:?}");
        }
    }
}

/// rustls having already seen the socket's end when the plaintext runs out (it reports `UnexpectedEof`) is a
/// truncation too.
#[test]
fn an_unexpected_eof_from_rustls_is_an_error_not_the_end() {
    trust_test_ca();
    let cancel = AtomicBool::new(false);
    let limits = limits(&cancel);
    for (end, clean) in [(End::CloseNotify, true), (End::Cut, false)] {
        let url = Url::parse(&serve_once(HELLO, end)).unwrap();
        let mut stream = Stream::connect(&url, &limits).unwrap();
        // take in every TLS record up to the socket's end before any plaintext is read
        let Stream::Tls(conn, sock) = &mut stream else { panic!("an https URL makes a TLS stream") };
        loop {
            match conn.read_tls(sock) {
                Ok(0) => break,
                Ok(_) => {
                    conn.process_new_packets().unwrap();
                }
                Err(e) if is_timeout(&e) => {}
                Err(e) => panic!("{e}"),
            }
        }
        let (got, ended) = read_to_end(&mut stream, &limits);
        assert_eq!(got, HELLO, "the buffered data comes first either way");
        if clean {
            assert_eq!(ended, Ok(()), "a close_notify is a clean end");
        } else {
            assert!(matches!(ended, Err(HttpError::Protocol(_))), "a cut is not a clean end: {ended:?}");
        }
    }
}

/// A read-to-close HTTPS body cut short (no Content-Length, so only the missing close_notify shows it) is not kept as
/// the file: the download tries the same mirror again and gets it whole.
#[test]
fn a_truncated_https_body_is_fetched_again_from_the_same_mirror() {
    trust_test_ca();
    let body: Vec<u8> = (0..100_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let served = Arc::new(body.clone());
    let hits = Arc::new(AtomicUsize::new(0));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let mirror = format!("https://{}/m", l.local_addr().unwrap());
    let (config, h) = (server_config(), hits.clone());
    std::thread::spawn(move || {
        for sock in l.incoming().flatten() {
            let n = h.fetch_add(1, Ordering::SeqCst);
            let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).unwrap(), sock);
            // the request, up to its empty line
            let mut r = BufReader::new(&mut tls);
            let mut line = String::new();
            while r.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                line.clear();
            }
            // the first answer stops halfway, the next is whole
            let (part, end) = if n == 0 { (&served[..served.len() / 2], End::Cut) } else { (&served[..], End::CloseNotify) };
            tls.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").unwrap();
            tls.write_all(part).unwrap();
            finish(tls, end);
        }
    });
    let dir = std::env::temp_dir().join(format!("lc-fetch-tls-truncated-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // unpinned: neither a size nor a hash would catch the short file afterwards
    let file = crate::FileSpec { name: "model.bin", size: None, sha256: None, max: body.len() as u64 };
    let opts = crate::Options { connect_timeout: Duration::from_secs(5), stall_timeout: Duration::from_secs(5), attempts: 3, token_env: None };
    let r = crate::download(&[file], &[mirror], &dir, &opts, &AtomicBool::new(false), &mut |_| {});
    let kept = std::fs::read(dir.join("model.bin"));
    let _ = std::fs::remove_dir_all(&dir);
    r.unwrap();
    assert_eq!(kept.unwrap(), body, "the whole file is kept, not the truncated one");
    assert!(hits.load(Ordering::SeqCst) > 1, "the truncated answer was tried again on the same mirror");
}

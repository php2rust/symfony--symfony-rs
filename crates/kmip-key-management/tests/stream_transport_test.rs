//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\StreamTransportTest.php.
//!
//! Upstream replaces `stream_socket_client()`; these tests give the
//! transport another connector. A Rust error holds no arguments of the
//! calls, so there is no trace to redact. The tests of a real TLS
//! connection are more than upstream has.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/StreamTransportTest.php Tests/Fixtures/mock-tls-connection.php

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::stream::{
    CustomStream, Resource, fclose, fopen, fwrite, rewind,
};
use php2rs_compatibility_tools::value::url::hex2bin;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, clock};
use php2rs_rustfony_kmip_key_management::kmip::StreamTransport;
use php2rs_rustfony_kmip_key_management::kmip::stream_transport::{Files, read_frame, write_all};
use rstest::rstest;
use symfony_key_management::exception::RUNTIME;

use crate::support::{assert_throws, assert_throws_message};
use crate::tls_server::{Client, TlsServer};

const VALID_RESPONSE_FRAME: &str = "42007b010000000842007a0100000000";
/// A file that is there: `__FILE__`.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

fn valid_response() -> Vec<u8> {
    hex2bin(VALID_RESPONSE_FRAME.as_bytes()).unwrap()
}

/// What a stream did.
#[derive(Debug, Default)]
struct Log {
    written: Vec<u8>,
    is_closed: bool,
}

/// `ChunkedResponseStream`, `ChunkedRequestStream` and `DuplexKmipStream`.
struct FakeStream {
    data: Vec<u8>,
    offset: usize,
    chunk_length: usize,
    body_delay: Duration,
    write_delay: Duration,
    allows_timeout: bool,
    log: Arc<Mutex<Log>>,
}

impl FakeStream {
    /// A stream that gives and takes two bytes at a time.
    fn chunked(data: Vec<u8>) -> Self {
        Self {
            data,
            offset: 0,
            chunk_length: 2,
            body_delay: Duration::ZERO,
            write_delay: Duration::ZERO,
            allows_timeout: true,
            log: Arc::default(),
        }
    }
}

type Answer<T> = Result<T, Thrown>;

impl CustomStream for FakeStream {
    fn read(&mut self, length: usize) -> Answer<Option<Vec<u8>>> {
        if self.offset >= 8 {
            thread::sleep(self.body_delay);
        }
        let rest = &self.data[self.offset..];
        let chunk = rest[..length.min(self.chunk_length).min(rest.len())].to_vec();
        self.offset += chunk.len();
        Ok(Some(chunk))
    }

    fn write(&mut self, data: &[u8]) -> Answer<Option<i64>> {
        thread::sleep(self.write_delay);
        let chunk = &data[..data.len().min(self.chunk_length)];
        self.log.lock().unwrap().written.extend(chunk);
        Ok(Some(i64::try_from(chunk.len()).unwrap()))
    }

    fn eof(&mut self) -> Answer<bool> {
        Ok(self.offset >= self.data.len())
    }

    fn tell(&mut self) -> Option<i64> {
        None
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> Answer<i64> {
        Ok(-1)
    }

    fn contents(&mut self, _length: Option<usize>) -> Answer<Option<Vec<u8>>> {
        Ok(None)
    }

    fn meta_data(&mut self) -> PhpArray {
        PhpArray::from_iter([("timed_out", Value::Bool(false))])
    }

    fn set_timeout(&mut self, _timeout: Option<Duration>) -> Answer<bool> {
        Ok(self.allows_timeout)
    }

    fn close(&mut self) {
        self.log.lock().unwrap().is_closed = true;
    }
}

/// `fopen('php://temp', 'w+')` with a content that is given in hexadecimal.
fn temporary(content: &str) -> Resource {
    let stream = fopen(b"php://temp", b"w+").unwrap().unwrap();
    let content = hex2bin(content.as_bytes()).unwrap();
    fwrite(&stream, &content).unwrap();
    rewind(&stream).unwrap();
    stream
}

#[test]
fn testFrameIsReadAcrossShortReads() {
    let stream = Resource::custom(FakeStream::chunked(valid_response()));
    assert_eq!(valid_response(), read_frame(&stream, None).unwrap());
}

#[test]
fn testOversizedFrameIsRejectedBeforeReadingBody() {
    assert_throws_message(
        RUNTIME,
        "length",
        read_frame(&temporary("42007b017fffffff"), None),
    );
}

#[rstest]
#[case::request_message_tag("4200780100000008")]
#[case::wrong_type("42007b0800000008")]
#[case::empty_structure("42007b0100000000")]
#[case::unaligned_structure("42007b0100000001")]
#[case::length_with_sign_bit_set("42007b0180000000")]
fn testInvalidResponseFrameHeaderIsRejected(#[case] header: &str) {
    assert_throws(RUNTIME, read_frame(&temporary(header), None));
}

#[test]
fn testTruncatedFrameIsRejected() {
    assert_throws_message(
        RUNTIME,
        "early",
        read_frame(&temporary("42007b0100000008"), None),
    );
}

#[test]
fn testReadTimeoutIsReported() {
    // A server that accepts the connection and gives no answer
    let server = TlsServer::silent();
    let e = server
        .transport(Client::Known, "localhost", 0.2)
        .exchange(b"request")
        .unwrap_err();
    assert_eq!(RUNTIME, e.class);
    assert_eq!("KMIP response timed out.", e.message.to_string_lossy());
}

#[test]
fn testReadFrameRejectsAnExpiredExchangeDeadline() {
    let stream = temporary(VALID_RESPONSE_FRAME);
    assert_throws_message(
        RUNTIME,
        "timed out",
        read_frame(&stream, Some(clock::microtime() - 1.0)),
    );
}

#[test]
fn testReadFrameRejectsAStreamThatCannotSetATimeout() {
    let stream = Resource::custom(FakeStream {
        allows_timeout: false,
        ..FakeStream::chunked(valid_response())
    });
    assert_throws_message(
        RUNTIME,
        "Could not set the KMIP transport timeout.",
        read_frame(&stream, Some(clock::microtime() + 1.0)),
    );
}

#[test]
fn testReadFrameRejectsAResponseCompletedAfterTheExchangeDeadline() {
    let stream = Resource::custom(FakeStream {
        chunk_length: 8,
        body_delay: Duration::from_millis(20),
        ..FakeStream::chunked(valid_response())
    });
    assert_throws_message(
        RUNTIME,
        "timed out",
        read_frame(&stream, Some(clock::microtime() + 0.01)),
    );
}

fn transport(host: &str, port: i64, passphrase: Option<&str>) -> StreamTransport {
    let files = Files {
        client_certificate: FILE.into(),
        client_private_key: FILE.into(),
        certificate_authority: Some(FILE.into()),
    };
    let passphrase = passphrase.map(PhpString::from);
    StreamTransport::new(host, port, files, "kmip.example", passphrase.as_ref(), 1.0)
}

#[test]
fn testConnectionFailureIdentifiesTheEndpointWithoutExposingSecrets() {
    let e = transport("127.0.0.1", 0, Some("private-secret"))
        .exchange(b"request")
        .unwrap_err();
    assert_eq!(RUNTIME, e.class);
    let message = e.message.to_string_lossy();
    assert!(message.contains("127.0.0.1:0"), "{message}");
    assert!(!message.contains("private-secret"));
}

#[test]
fn testExchangeWritesRequestAndReadsResponseThroughVerifiedTlsContext() {
    let log = Arc::new(Mutex::new(Log::default()));
    let endpoint = Arc::new(Mutex::new(None));
    let (stream_log, seen) = (Arc::clone(&log), Arc::clone(&endpoint));
    let transport = transport("localhost", 5696, Some("private-secret")).with_connector(Arc::new(
        move |endpoint| {
            *seen.lock().unwrap() = Some((
                endpoint.host.to_vec(),
                endpoint.port,
                endpoint.timeout,
                endpoint.tls_options.clone(),
            ));
            Ok(Resource::custom(FakeStream {
                chunk_length: usize::MAX,
                log: Arc::clone(&stream_log),
                ..FakeStream::chunked(valid_response())
            }))
        },
    ));
    assert_eq!(valid_response(), transport.exchange(b"request").unwrap());
    let log = log.lock().unwrap();
    assert_eq!(b"request", &*log.written);
    assert!(log.is_closed);

    let (host, port, timeout, options) = endpoint.lock().unwrap().take().unwrap();
    assert_eq!((b"localhost".to_vec(), 5696), (host, port));
    assert!((timeout - 1.0).abs() < f64::EPSILON);
    for (option, expected) in [
        ("local_cert", FILE.into()),
        ("local_pk", FILE.into()),
        ("cafile", FILE.into()),
        ("peer_name", "kmip.example".into()),
        ("passphrase", "private-secret".into()),
        ("verify_peer", Value::Bool(true)),
        ("verify_peer_name", Value::Bool(true)),
        ("allow_self_signed", Value::Bool(false)),
        ("crypto_method", Value::Int(97)),
    ] {
        assert_eq!(Some(&expected), options.get(&Key::from(option)), "{option}");
    }
}

#[test]
fn testTlsVerificationFailureReportsTheWarningInsteadOfSocketErrorZero() {
    let transport = transport("localhost", 5696, None).with_connector(Arc::new(|_| {
        Err("SSL operation failed: certificate verify failed".into())
    }));
    assert_throws_message(
        RUNTIME,
        "certificate verify failed",
        transport.exchange(b"request"),
    );
}

#[test]
fn testRequestIsWrittenAcrossShortWrites() {
    let stream = FakeStream::chunked(Vec::new());
    let log = Arc::clone(&stream.log);
    write_all(&Resource::custom(stream), b"abcdefghijk", None).unwrap();
    assert_eq!(b"abcdefghijk", &*log.lock().unwrap().written);
}

#[test]
fn testWriteCompletedAfterTheExchangeDeadlineHasUnknownOutcome() {
    let stream = Resource::custom(FakeStream {
        write_delay: Duration::from_millis(20),
        ..FakeStream::chunked(Vec::new())
    });
    assert_throws_message(
        RUNTIME,
        "Its outcome is unknown.",
        write_all(&stream, b"request", Some(clock::microtime() + 0.01)),
    );
}

#[test]
fn testFailedWriteReportsThatTheRequestOutcomeIsUnknown() {
    let stream = fopen(b"php://temp", b"r").unwrap().unwrap();
    assert_throws_message(
        RUNTIME,
        "Could not write the KMIP request. Its outcome is unknown.",
        write_all(&stream, b"request", None),
    );
    fclose(&stream).unwrap();
}

#[test]
fn a_real_server_gets_the_request_from_a_client_that_it_knows() {
    let server = TlsServer::answering(valid_response());
    let transport = server.transport(Client::Known, "localhost", 5.0);
    assert_eq!(valid_response(), transport.exchange(b"request").unwrap());
    assert_eq!(b"request", &*server.request());
}

#[rstest]
#[case::another_name(Client::Known, "wrong.example")]
#[case::another_authority(Client::OtherAuthority, "localhost")]
fn a_real_server_that_is_not_the_expected_one_gets_no_request(
    #[case] client: Client,
    #[case] peer_name: &str,
) {
    let server = TlsServer::answering(valid_response());
    assert_throws_message(
        RUNTIME,
        "Could not establish a verified KMIP TLS connection to \"127.0.0.1\"",
        server
            .transport(client, peer_name, 5.0)
            .exchange(b"request"),
    );
    assert_eq!(b"", &*server.request());
}

#[test]
fn a_real_server_refuses_a_client_that_it_does_not_know() {
    let server = TlsServer::answering(valid_response());
    assert_throws(
        RUNTIME,
        server
            .transport(Client::Unknown, "localhost", 5.0)
            .exchange(b"request"),
    );
    assert_eq!(b"", &*server.request());
}

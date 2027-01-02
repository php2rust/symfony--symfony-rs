//! Upstream: symfony/mailer Tests/Transport/Smtp/Stream/AbstractStreamTest.php

use std::any::Any;
use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use php2rs_rustfony_mailer::Result;
use php2rs_rustfony_mailer::transport::smtp::stream::{AbstractStream, Stream, StreamIo, replace};
use rstest::rstest;

#[rstest]
#[case::split_match("ca", "ab", "c", &["a", "b", "a"])]
#[case::match_in_chunk("ac", "ab", "c", &["a", "ab"])]
#[case::overlapping("cbc", "aba", "c", &["ababa", "ba"])]
fn testReplace(
    #[case] expected: &str,
    #[case] from: &str,
    #[case] to: &str,
    #[case] chunks: &[&str],
) {
    let result: Vec<u8> = replace(
        from.as_bytes(),
        to.as_bytes(),
        chunks.iter().map(|c| c.as_bytes().to_vec()),
    )
    .concat();

    assert_eq!(expected.as_bytes(), result.as_slice());
}

/// The anonymous `AbstractStream` over one end of a socket pair.
struct PairStream {
    base: AbstractStream,
}

impl Stream for PairStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    fn read_connection_description(&self) -> String {
        "pair".to_owned()
    }
}

#[test]
fn testHasPendingData() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut server, _) = listener.accept().unwrap();
    let mut stream = PairStream {
        base: AbstractStream::with_io(Box::new(client)),
    };

    assert!(!stream.has_pending_data());

    server
        .write_all(b"250 2.0.0 OK\r\n421 4.4.1 Connection timed out\r\n")
        .unwrap();
    std::thread::sleep(Duration::from_micros(10_000));

    assert!(stream.has_pending_data());
    assert_eq!(b"250 2.0.0 OK\r\n".to_vec(), stream.read_line().unwrap());
    assert!(
        stream.has_pending_data(),
        "The unsolicited reply is still pending."
    );
    assert_eq!(
        b"421 4.4.1 Connection timed out\r\n".to_vec(),
        stream.read_line().unwrap()
    );
}

/// A stream that cannot be read (upstream opens a file with the mode `w`).
struct UnreadableIo;

impl StreamIo for UnreadableIo {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("Bad file descriptor"))
    }

    fn poll_readable(&mut self) -> bool {
        true
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

#[test]
fn testReadLineFailureKeepsTheReasonApartFromTheHost() {
    let mut stream = PairStream {
        base: AbstractStream::with_io(Box::new(UnreadableIo)),
    };

    let error = stream.read_line().expect_err("the read fails");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .starts_with("Unable to read from connection to \"pair\": fgets(): "),
        "{error}"
    );
}

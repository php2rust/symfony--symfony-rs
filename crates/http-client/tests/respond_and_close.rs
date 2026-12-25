//! Port of Fixtures/respond-and-close.php: a server that reads one
//! request, writes a fixed reply and closes the connection.
//!
//! PHP starts the script in a process (and `CurlHttpClientTest` does the
//! same work in its `respondAndClose()`); here it runs on a thread.
//!
//! Upstream: symfony/http-client Tests/Fixtures/respond-and-close.php

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::thread;
use std::time::Duration;

/// Starts the server, which waits for `delay` before it closes the
/// connection, and gives its address.
pub fn respond_and_close(reply: &'static str, delay: Duration) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || -> io::Result<()> {
        let (mut connection, _) = listener.accept()?;
        drop(listener);

        // read the whole request first, so that closing does not reset the connection
        let mut reader = BufReader::new(&mut connection);
        let mut length = 0;
        loop {
            let mut line = String::new();
            if 0 == reader.read_line(&mut line)? || "\r\n" == line {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("Content-Length")
            {
                length = value.trim().parse().unwrap();
            }
        }
        io::copy(&mut reader.take(length), &mut io::sink())?;

        connection.write_all(reply.as_bytes())?;
        thread::sleep(delay);
        Ok(())
    });
    address
}

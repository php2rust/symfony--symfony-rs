//! The server of Fixtures/keep-alive-server.php, in this process.
//!
//! Upstream: symfony/http-client Tests/Fixtures/keep-alive-server.php

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::thread;

/// Listens on all the IPv4 addresses and keeps the connections open; gives
/// the port. Replies with the IP that the client connected to, the number
/// of the connection and the request line. Redirects requests for
/// `/?location=<url>`.
pub fn keep_alive_server() -> u16 {
    let listener = TcpListener::bind("0.0.0.0:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for (connection, number) in listener.incoming().zip(1..) {
            let Ok(connection) = connection else { return };
            thread::spawn(move || serve(connection, number));
        }
    });
    port
}

/// The requests of one connection.
fn serve(mut connection: TcpStream, number: usize) -> io::Result<()> {
    let ip = connection.local_addr()?.ip();
    let mut reader = BufReader::new(connection.try_clone()?);
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line)? == 0 {
            return Ok(());
        }
        let mut line = String::new();
        while reader.read_line(&mut line)? != 0 && line != "\r\n" {
            line.clear();
        }

        let request_line = request_line.trim();
        let target = request_line.split(' ').nth(1).unwrap_or_default();
        if let Some((_, location)) = target.split_once("/?location=") {
            write!(
                connection,
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n"
            )?;
            continue;
        }

        let body = format!("[\"{ip}\",{number},\"{request_line}\"]");
        write!(
            connection,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
    }
}

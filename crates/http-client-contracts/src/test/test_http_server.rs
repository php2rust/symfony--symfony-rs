//! Port of Symfony\Contracts\HttpClient\Test\TestHttpServer.php: starts
//! and stops the test server on a port.
//!
//! PHP starts `php -S 127.0.0.1:<port>` in the router's directory (`[::1]`
//! for a negative port) and waits until it answers. Here the server runs
//! on a thread of the test process, with a [`Router`] in place of the
//! directory: [`TestHttpServer::start`] uses the contracts' `index.php`
//! ([`super::web::index`]). As in PHP, starting a port that is already
//! started stops the running server first.
//!
//! Upstream: symfony/http-client-contracts Test/TestHttpServer.php

use std::collections::HashMap;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;
use std::{io, thread};

use super::server::{Router, Server};

/// `TestHttpServer`.
pub struct TestHttpServer;

fn processes() -> &'static Mutex<HashMap<u16, Server>> {
    static PROCESSES: OnceLock<Mutex<HashMap<u16, Server>>> = OnceLock::new();
    PROCESSES.get_or_init(|| Mutex::new(HashMap::new()))
}

impl TestHttpServer {
    /// `TestHttpServer::start($port)`: the contracts' `index.php`.
    ///
    /// # Errors
    ///
    /// When the port cannot be bound or the server does not answer.
    pub fn start(port: i32) -> io::Result<Process> {
        Self::start_with(port, super::web::index)
    }

    /// `TestHttpServer::start($port, $workingDirectory)`: another router.
    ///
    /// # Errors
    ///
    /// When the port cannot be bound or the server does not answer.
    pub fn start_with(port: i32, router: Router) -> io::Result<Process> {
        let (ip, port) = if port < 0 {
            ("[::1]", port.unsigned_abs())
        } else {
            ("127.0.0.1", port.unsigned_abs())
        };
        let port = u16::try_from(port).map_err(|_| io::Error::other("port out of range"))?;
        Self::stop(i32::from(port));

        let address: SocketAddr = format!("{ip}:{port}")
            .parse()
            .map_err(|_| io::Error::other("bad address"))?;
        let server = Server::start(address, ip, router)?;
        processes()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(port, server);

        // do { usleep(50000); } while (!@fopen('http://'.$ip.':'.$port, 'r'));
        let mut tries = 0;
        while TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_err() {
            tries += 1;
            if tries > 100 {
                return Err(io::Error::other("the test server does not answer"));
            }
            thread::sleep(Duration::from_millis(50));
        }

        Ok(Process { port })
    }

    /// `TestHttpServer::stop($port)`.
    pub fn stop(port: i32) {
        let Ok(port) = u16::try_from(port.unsigned_abs()) else {
            return;
        };
        let server = processes()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&port);
        if let Some(server) = server {
            server.stop();
        }
    }
}

/// The `Process` that `start()` returns: only `stop()` is used.
#[derive(Debug, Clone, Copy)]
pub struct Process {
    port: u16,
}

impl Process {
    /// `$process->stop()`.
    pub fn stop(self) {
        TestHttpServer::stop(i32::from(self.port));
    }
}

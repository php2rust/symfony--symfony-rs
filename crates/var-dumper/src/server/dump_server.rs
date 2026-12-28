//! Port of Symfony\Component\VarDumper\Server\DumpServer.php.
//!
//! It reads PHP's payloads (`Connection`): `unserialize()` may make
//! `Data`, `Stub` and `ClassDumpStub` objects. The clients are read in turn without threads.
//! `listen()` returns when the callback asks it to (upstream's callback
//! ends the process with `exit()`). Only `tcp://` hosts are written.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Server/DumpServer.php

use std::io::{ErrorKind, Read as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer};
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use psr_log::{LoggerInterface, context};

use super::connection::with_scheme;
use crate::cloner::data::{self, Data};
use crate::cloner::stub::allow_unserialize;

/// A client and the bytes of its unfinished line.
struct Client {
    id: i64,
    stream: TcpStream,
    pending: Vec<u8>,
}

/// A server collecting `Data` clones sent by a `ServerDumper`.
pub struct DumpServer {
    host: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    socket: Option<TcpListener>,
}

impl std::fmt::Debug for DumpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DumpServer")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// The classes `unserialize()` may make: `Data` and `Stub`.
fn classes() -> Classes {
    let mut classes = Classes::new();
    classes.allow_with(
        data::CLASS,
        Arc::new(|properties: PhpArray| {
            let object: Object = Arc::new(
                Data::from_properties(&properties).unwrap_or_else(|| Data::new(Vec::new())),
            );
            object
        }),
    );
    allow_unserialize(&mut classes);
    classes
}

impl DumpServer {
    /// `new DumpServer($host, $logger)`.
    pub fn new(host: &str, logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        Self {
            host: with_scheme(host),
            logger,
            socket: None,
        }
    }

    /// `start()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when the server cannot listen on the host.
    pub fn start(&mut self) -> Result<(), Thrown> {
        let failed = |reason: &str| {
            Thrown::new(
                "RuntimeException",
                format!("Server start failed on \"{}\": {reason}", self.host),
                0,
            )
        };
        let address = self
            .host
            .strip_prefix("tcp://")
            .ok_or_else(|| failed("only tcp:// hosts are supported 0"))?;
        let listener = TcpListener::bind(address)
            .map_err(|e| failed(&format!("{e} {}", e.raw_os_error().unwrap_or(0))))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| failed(&format!("{e} {}", e.raw_os_error().unwrap_or(0))))?;
        self.socket = Some(listener);
        Ok(())
    }

    /// The address the server listens on (Rust only: for a host with
    /// port 0).
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.socket.as_ref().and_then(|s| s.local_addr().ok())
    }

    /// `getHost()`.
    pub fn get_host(&self) -> &str {
        &self.host
    }

    /// `listen($callback)`: each payload's data, context and client id,
    /// until the callback breaks.
    ///
    /// # Errors
    ///
    /// What `start()` threw.
    pub fn listen(
        &mut self,
        mut callback: impl FnMut(Data, PhpArray, i64) -> ControlFlow<()>,
    ) -> Result<(), Thrown> {
        if self.socket.is_none() {
            self.start()?;
        }
        let classes = classes();
        let registry = Registry::default();
        let mut clients: Vec<Client> = Vec::new();
        let mut next_id = 1;
        loop {
            let mut idle = true;
            if let Some(listener) = &self.socket {
                while let Ok((stream, _)) = listener.accept() {
                    if stream.set_nonblocking(true).is_ok() {
                        clients.push(Client {
                            id: next_id,
                            stream,
                            pending: Vec::new(),
                        });
                        next_id += 1;
                    }
                }
            }
            let mut messages = Vec::new();
            clients.retain_mut(|client| {
                let mut buffer = [0_u8; 8192];
                loop {
                    match client.stream.read(&mut buffer) {
                        // `feof()`: the client is gone.
                        Ok(0) => return false,
                        Ok(n) => {
                            idle = false;
                            client
                                .pending
                                .extend_from_slice(buffer.get(..n).unwrap_or_default());
                            while let Some(end) = client.pending.iter().position(|b| *b == b'\n') {
                                let line: Vec<u8> = client.pending.drain(..=end).collect();
                                messages.push((client.id, line));
                            }
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(_) => return false,
                    }
                }
            });
            for (client_id, message) in messages {
                if self
                    .handle(&classes, &registry, client_id, &message, &mut callback)
                    .is_break()
                {
                    return Ok(());
                }
            }
            if idle {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// One message: decoded, checked, given to the callback.
    fn handle(
        &self,
        classes: &Classes,
        registry: &Registry,
        client_id: i64,
        message: &[u8],
        callback: &mut impl FnMut(Data, PhpArray, i64) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let client = || context([("clientId", Value::Int(client_id))]);
        if let Some(logger) = &self.logger {
            logger.info("Received a payload from client {clientId}", client());
        }
        let decoded = php2rs_compatibility_tools::value::base64::decode(message);
        let payload = Unserializer::new(classes, registry)
            .unserialize(&decoded)
            .ok()
            .flatten();
        let Some(payload) = payload else {
            if let Some(logger) = &self.logger {
                logger.warning(
                    "Unable to decode a message from {clientId} client.",
                    client(),
                );
            }
            return ControlFlow::Continue(());
        };
        let parts = payload.as_array().and_then(|a| {
            if a.len() < 2 {
                return None;
            }
            let data =
                Data::from_value(a.get(&php2rs_compatibility_tools::value::Key::Int(0))?)?.clone();
            let context = a
                .get(&php2rs_compatibility_tools::value::Key::Int(1))?
                .as_array()?
                .clone();
            Some((data, context))
        });
        let Some((data, context)) = parts else {
            if let Some(logger) = &self.logger {
                logger.warning(
                    "Invalid payload from {clientId} client. Expected an array of two elements (Data $data, array $context)",
                    client(),
                );
            }
            return ControlFlow::Continue(());
        };
        callback(data, context, client_id)
    }
}

//! Port of Symfony\Component\VarDumper\Server\Connection.php.
//!
//! The payload is PHP's: `base64_encode(serialize([$data, $context]))`
//! and a newline, so a PHP `DumpServer` reads it. Only `tcp://` hosts are
//! written; another scheme never connects (`write()` is `false`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Server/Connection.php

use std::io::Write as _;
use std::net::{Shutdown, TcpStream, ToSocketAddrs as _};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::cloner::data::Data;
use crate::dumper::context_provider::ContextProviderInterface;

/// Connects to a dump server and sends it data clones.
pub struct Connection {
    host: String,
    context_providers: Vec<(String, Box<dyn ContextProviderInterface>)>,
    socket: Mutex<Option<TcpStream>>,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// `$host` with `tcp://` in front when it names no scheme.
pub(crate) fn with_scheme(host: &str) -> String {
    if host.contains("://") {
        host.to_owned()
    } else {
        format!("tcp://{host}")
    }
}

/// `stream_socket_client($host, $errno, $errstr, 3)`: `None` when it
/// fails.
fn create_socket(host: &str) -> Option<TcpStream> {
    let address = host.strip_prefix("tcp://")?;
    address
        .to_socket_addrs()
        .ok()?
        .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok())
}

/// `stream_socket_sendto($socket, $payload)` is not `-1`.
fn send(socket: &mut TcpStream, payload: &[u8]) -> bool {
    socket
        .write_all(payload)
        .and_then(|()| socket.flush())
        .is_ok()
}

impl Connection {
    /// `new Connection($host, $contextProviders)`: providers by context
    /// name.
    pub fn new(
        host: &str,
        context_providers: Vec<(String, Box<dyn ContextProviderInterface>)>,
    ) -> Self {
        Self {
            host: with_scheme(host),
            context_providers,
            socket: Mutex::new(None),
        }
    }

    /// `getContextProviders()`.
    pub fn get_context_providers(&self) -> &[(String, Box<dyn ContextProviderInterface>)] {
        &self.context_providers
    }

    /// The payload of `write()`: `base64_encode(serialize([$data,
    /// $context]))` and a newline, the context's empty entries left out
    /// (`array_filter()`).
    pub fn payload(data: &Data, context: &PhpArray) -> Vec<u8> {
        let context: PhpArray = context
            .iter()
            .filter(|(_, v)| v.is_truthy())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let payload = Value::Array(PhpArray::list([data.to_value(), Value::Array(context)]));
        let serialized = php2rs_compatibility_tools::value::serialize::serialize(&payload);
        let mut encoded =
            php2rs_compatibility_tools::value::base64::encode(serialized.as_bytes()).into_bytes();
        encoded.push(b'\n');
        encoded
    }

    /// `write($data)`: whether the server got it. The context is the
    /// time (`microtime(true)`) and each provider's.
    pub fn write(&self, data: &Data) -> bool {
        let mut socket = self.socket.lock().unwrap_or_else(PoisonError::into_inner);
        let socket_is_fresh = socket.is_none();
        if socket.is_none() {
            *socket = create_socket(&self.host);
        }
        let Some(stream) = socket.as_mut() else {
            return false;
        };

        let mut context = PhpArray::new();
        context.insert(
            "timestamp",
            Value::Float(php2rs_compatibility_tools::value::clock::microtime()),
        );
        for (name, provider) in &self.context_providers {
            context.insert(
                name.as_str(),
                provider.get_context().map_or(Value::Null, Value::Array),
            );
        }
        let payload = Self::payload(data, &context);

        if send(stream, &payload) {
            return true;
        }
        if !socket_is_fresh {
            let _ = stream.shutdown(Shutdown::Both);
            *socket = create_socket(&self.host);
        }
        socket.as_mut().is_some_and(|stream| send(stream, &payload))
    }
}

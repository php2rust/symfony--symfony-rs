//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\StreamTransport.php.
//!
//! Each exchange has a connection of its own, with TLS 1.2 or 1.3: the
//! client shows its certificate, and the certificate of the server is
//! checked against the given authorities (or those of the system) and
//! against the expected name. A request that was not written completely is
//! not sent again, because the server can have done it.
//!
//! PHP opens the connection with `stream_socket_client()`. Here
//! [`connect`] does so; a test can put another [`Connector`] in its place.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/StreamTransport.php

use std::fmt;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::http_stream::{TlsStream, enable_crypto};
use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::stream::{
    CustomStream, Resource, StreamError, fclose, fread, fwrite, stream_context_create,
    stream_get_meta_data, stream_set_timeout,
};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, clock, error_handler,
};
use symfony_key_management::exception::{Result, invalid_argument, runtime, text};
use symfony_key_management::key_material::KeyMaterial;

use crate::kmip::ttlv::MAX_FRAME;

const ITEM_HEADER_LENGTH: usize = 8;
const ITEM_ALIGNMENT: usize = 8;
const MAX_CONNECTION_ERROR_LENGTH: usize = 160;
/// The tag of a Response Message and the type of a structure.
const RESPONSE_FRAME_PREFIX: [u8; 4] = [0x42, 0x00, 0x7b, 0x01];
/// `STREAM_CRYPTO_METHOD_TLSv1_2_CLIENT | STREAM_CRYPTO_METHOD_TLSv1_3_CLIENT`.
const TLS_1_2_AND_1_3: i64 = 0b110_0001;

const TIMED_OUT: &str = "KMIP response timed out.";
const UNKNOWN_OUTCOME: &str = "Could not write the KMIP request. Its outcome is unknown.";

/// What a connection is opened with: the arguments of
/// `stream_socket_client()`.
#[derive(Debug, Clone, Copy)]
pub struct Endpoint<'a> {
    /// The host, an IPv6 address in brackets.
    pub host: &'a [u8],
    pub port: i64,
    /// The seconds that the connection and the handshake may take.
    pub timeout: f64,
    /// The options `ssl` of the stream context.
    pub tls_options: &'a PhpArray,
}

/// Opens a connection. The error is the first warning of PHP.
pub type Connector =
    dyn Fn(&Endpoint<'_>) -> std::result::Result<Resource, PhpString> + Send + Sync;

/// `final class StreamTransport`.
pub struct StreamTransport {
    host: PhpString,
    port: i64,
    client_certificate_file: PhpString,
    client_private_key_file: PhpString,
    certificate_authority_file: Option<PhpString>,
    peer_name: PhpString,
    passphrase: Option<KeyMaterial>,
    timeout: f64,
    connector: Arc<Connector>,
}

/// The files that a connection reads.
#[derive(Debug, Clone)]
pub struct Files {
    pub client_certificate: PhpString,
    pub client_private_key: PhpString,
    /// `None` is the trust store of the system.
    pub certificate_authority: Option<PhpString>,
}

impl fmt::Debug for StreamTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamTransport")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("peer_name", &self.peer_name)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// `is_file($path) && is_readable($path)`.
fn is_readable_file(path: &PhpString) -> bool {
    to_path(path.as_bytes())
        .filter(|path| path.is_file())
        .is_some_and(|path| File::open(path).is_ok())
}

impl StreamTransport {
    /// `new StreamTransport($host, $port, $clientCertificateFile,
    /// $clientPrivateKeyFile, $certificateAuthorityFile, $peerName,
    /// $passphrase, $timeout)`.
    pub fn new(
        host: impl Into<PhpString>,
        port: i64,
        files: Files,
        peer_name: impl Into<PhpString>,
        passphrase: Option<&PhpString>,
        timeout: f64,
    ) -> Self {
        Self {
            host: host.into(),
            port,
            client_certificate_file: files.client_certificate,
            client_private_key_file: files.client_private_key,
            certificate_authority_file: files.certificate_authority,
            peer_name: peer_name.into(),
            passphrase: passphrase
                .map(|passphrase| KeyMaterial::new(passphrase.as_bytes().to_vec())),
            timeout,
            connector: Arc::new(connect),
        }
    }

    /// Replaces the function that opens the connections, for a test.
    #[must_use]
    pub fn with_connector(mut self, connector: Arc<Connector>) -> Self {
        self.connector = connector;
        self
    }

    /// The options `ssl` of the stream context.
    fn tls_options(&self) -> PhpArray {
        let mut options = PhpArray::new();
        options.insert("verify_peer", Value::Bool(true));
        options.insert("verify_peer_name", Value::Bool(true));
        options.insert("allow_self_signed", Value::Bool(false));
        options.insert("peer_name", Value::String(self.peer_name.clone()));
        options.insert(
            "local_cert",
            Value::String(self.client_certificate_file.clone()),
        );
        options.insert(
            "local_pk",
            Value::String(self.client_private_key_file.clone()),
        );
        options.insert("crypto_method", Value::Int(TLS_1_2_AND_1_3));
        if let Some(file) = &self.certificate_authority_file {
            options.insert("cafile", Value::String(file.clone()));
        }
        if let Some(passphrase) = self.passphrase.as_ref().and_then(KeyMaterial::get) {
            options.insert("passphrase", Value::string(&***passphrase));
        }
        options
    }

    /// `exchange($request)`: the frame that answers `request`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a file that cannot be read,
    /// `RuntimeException` when the connection, its check or the exchange
    /// fails.
    pub fn exchange(&self, request: &[u8]) -> Result<Vec<u8>> {
        for (option, path) in [
            ("cert", Some(&self.client_certificate_file)),
            ("key", Some(&self.client_private_key_file)),
            ("ca", self.certificate_authority_file.as_ref()),
        ] {
            if path.is_some_and(|path| !is_readable_file(path)) {
                return Err(invalid_argument(format!(
                    "The KMIP \"{option}\" file is not readable."
                )));
            }
        }

        let mut host = self.host.as_bytes().to_vec();
        if host.contains(&b':') {
            host = [b"[", &*host, b"]"].concat();
        }
        let deadline = clock::microtime() + self.timeout;
        let stream = (self.connector)(&Endpoint {
            host: &host,
            port: self.port,
            timeout: self.timeout,
            tls_options: &self.tls_options(),
        });
        let stream = stream.map_err(|warning| {
            let mut detail: Vec<u8> = warning
                .as_bytes()
                .iter()
                .map(|&byte| if byte.is_ascii_control() { b' ' } else { byte })
                .collect();
            detail.truncate(MAX_CONNECTION_ERROR_LENGTH);
            runtime(text(&[
                b"Could not establish a verified KMIP TLS connection to \"",
                &host,
                b"\" on port ",
                self.port.to_string().as_bytes(),
                b" (",
                &detail,
                b").",
            ]))
        })?;

        let answer = write_all(&stream, request, Some(deadline))
            .and_then(|()| read_frame(&stream, Some(deadline)));
        fclose(&stream)?;
        answer
    }
}

/// `StreamTransport::readFrame($stream, $deadline)`: a Response Message.
///
/// # Errors
///
/// `RuntimeException` for another frame, for one that is not complete, and
/// when the time is over.
pub fn read_frame(stream: &Resource, deadline: Option<f64>) -> Result<Vec<u8>> {
    let mut frame = Vec::new();
    read_exactly(stream, &mut frame, ITEM_HEADER_LENGTH, deadline)?;
    let length = frame
        .strip_prefix(&RESPONSE_FRAME_PREFIX)
        .and_then(|length| Some(u32::from_be_bytes(length.try_into().ok()?)))
        .ok_or_else(|| runtime("Invalid KMIP response frame."))?;
    let length = usize::try_from(length)
        .ok()
        .filter(|&length| length > 0 && length <= MAX_FRAME - ITEM_HEADER_LENGTH)
        .filter(|length| length.is_multiple_of(ITEM_ALIGNMENT))
        .ok_or_else(|| runtime("Invalid KMIP response frame length."))?;
    read_exactly(stream, &mut frame, ITEM_HEADER_LENGTH + length, deadline)?;
    Ok(frame)
}

/// `StreamTransport::writeAll($stream, $request, $deadline)`.
///
/// # Errors
///
/// `RuntimeException` when the request is not written completely in time.
pub fn write_all(stream: &Resource, mut request: &[u8], deadline: Option<f64>) -> Result<()> {
    while !request.is_empty() {
        set_remaining_timeout(stream, deadline, true)?;
        let (written, _) = error_handler::collect(|| fwrite(stream, request));
        let written = usize::try_from(written?.unwrap_or(0)).unwrap_or(0);
        if written == 0 || is_timed_out(stream)? {
            return Err(runtime(UNKNOWN_OUTCOME));
        }
        check_deadline(deadline, true)?;
        request = request.get(written..).unwrap_or_default();
    }
    Ok(())
}

/// `readExactly($stream, $length, $deadline)`: reads until `data` has
/// `length` bytes.
fn read_exactly(
    stream: &Resource,
    data: &mut Vec<u8>,
    length: usize,
    deadline: Option<f64>,
) -> Result<()> {
    while data.len() < length {
        set_remaining_timeout(stream, deadline, false)?;
        let missing = i64::try_from(length - data.len()).unwrap_or(i64::MAX);
        let (part, _) = error_handler::collect(|| fread(stream, missing));
        let part = part?.unwrap_or_default();
        if part.as_bytes().is_empty() {
            return Err(runtime(if is_timed_out(stream)? {
                TIMED_OUT
            } else {
                "KMIP response ended early."
            }));
        }
        check_deadline(deadline, false)?;
        data.extend_from_slice(part.as_bytes());
    }
    Ok(())
}

/// `setRemainingTimeout($stream, $deadline, $writing)`.
fn set_remaining_timeout(stream: &Resource, deadline: Option<f64>, writing: bool) -> Result<()> {
    let Some(deadline) = deadline else {
        return Ok(());
    };
    check_deadline(Some(deadline), writing)?;
    let remaining = Duration::try_from_secs_f64(deadline - clock::microtime()).unwrap_or_default();
    let seconds = i64::try_from(remaining.as_secs()).unwrap_or(i64::MAX);
    let microseconds = i64::from(remaining.subsec_micros()).max(1);
    if stream_set_timeout(stream, seconds, microseconds)? {
        Ok(())
    } else {
        Err(runtime("Could not set the KMIP transport timeout."))
    }
}

/// `assertDeadline($deadline, $writing)`.
fn check_deadline(deadline: Option<f64>, writing: bool) -> Result<()> {
    if deadline.is_some_and(|deadline| clock::microtime() >= deadline) {
        return Err(runtime(if writing { UNKNOWN_OUTCOME } else { TIMED_OUT }));
    }
    Ok(())
}

/// `timedOut($stream)`.
fn is_timed_out(stream: &Resource) -> Result<bool> {
    let meta_data = stream_get_meta_data(stream)?;
    Ok(meta_data
        .get(&Key::from("timed_out"))
        .is_some_and(Value::is_truthy))
}

/// `stream_socket_client('tls://...')` with the options `ssl`.
fn connect(endpoint: &Endpoint<'_>) -> std::result::Result<Resource, PhpString> {
    let host = String::from_utf8_lossy(endpoint.host);
    let name = host.trim_matches(['[', ']']);
    let timeout = Duration::try_from_secs_f64(endpoint.timeout).ok();
    let socket = open_socket(name, endpoint.port, timeout).map_err(|reason| {
        PhpString::from(if reason.starts_with("php_network_getaddresses") {
            format!("stream_socket_client(): {reason}")
        } else {
            format!(
                "stream_socket_client(): Unable to connect to tls://{host}:{} ({reason})",
                endpoint.port
            )
        })
    })?;

    let mut options = PhpArray::new();
    options.insert("ssl", Value::Array(endpoint.tls_options.clone()));
    let (tls, warnings) = error_handler::collect(|| {
        let context = stream_context_create(&options)?;
        enable_crypto(
            socket,
            name.as_bytes(),
            &context,
            timeout,
            "stream_socket_client",
        )
    });
    if let Some(warning) = warnings.into_iter().next() {
        return Err(warning.message);
    }
    match tls {
        Ok(Some(tls)) => Ok(Resource::custom(TlsConnection {
            tls,
            is_timed_out: false,
            is_at_end: false,
        })),
        Ok(None) => Err("TLS handshake or certificate verification failed".into()),
        Err(StreamError::Thrown(thrown)) => Err(thrown.message),
        Err(StreamError::Unsupported(what)) => {
            Err(format!("{} is not supported by this port.", what.0).into())
        }
    }
}

/// The text of an error, without its number.
fn error_text(error: &io::Error) -> String {
    let text = error.to_string();
    match text.rsplit_once(" (os error ") {
        Some((message, _)) => message.to_owned(),
        None => text,
    }
}

/// The TCP connection to the first address that accepts one.
fn open_socket(
    host: &str,
    port: i64,
    timeout: Option<Duration>,
) -> std::result::Result<TcpStream, String> {
    let port = u16::try_from(port).unwrap_or_default();
    let addresses = (host, port).to_socket_addrs().map_err(|error| {
        let text = error_text(&error);
        let text = text
            .strip_prefix("failed to lookup address information: ")
            .unwrap_or(&text);
        format!("php_network_getaddresses: getaddrinfo for {host} failed: {text}")
    })?;
    let open = |address: SocketAddr| match timeout {
        Some(timeout) => TcpStream::connect_timeout(&address, timeout),
        None => TcpStream::connect(address),
    };
    let mut reason = "Connection refused".to_owned();
    for address in addresses {
        match open(address) {
            Ok(socket) => return Ok(socket),
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                "Connection timed out".clone_into(&mut reason);
            }
            Err(error) => reason = error_text(&error),
        }
    }
    Err(reason)
}

/// The connection as a PHP stream.
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are the entries of the stream's meta data"
)]
struct TlsConnection {
    tls: TlsStream<TcpStream>,
    is_timed_out: bool,
    is_at_end: bool,
}

impl TlsConnection {
    /// The answer of an operation: `None` is PHP's `false`.
    fn answer(&mut self, result: io::Result<usize>) -> Option<usize> {
        self.is_timed_out = false;
        match result {
            Ok(count) => Some(count),
            Err(error) => {
                self.is_timed_out = matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                );
                self.is_at_end = !self.is_timed_out;
                None
            }
        }
    }
}

impl CustomStream for TlsConnection {
    fn read(&mut self, length: usize) -> std::result::Result<Option<Vec<u8>>, Thrown> {
        let mut buffer = vec![0; length];
        let result = self.tls.read(&mut buffer);
        let Some(count) = self.answer(result) else {
            return Ok(Some(Vec::new()));
        };
        self.is_at_end = count == 0;
        buffer.truncate(count);
        Ok(Some(buffer))
    }

    fn write(&mut self, data: &[u8]) -> std::result::Result<Option<i64>, Thrown> {
        let result = self.tls.write(data).and_then(|count| {
            self.tls.flush()?;
            Ok(count)
        });
        Ok(self
            .answer(result)
            .and_then(|count| i64::try_from(count).ok()))
    }

    fn eof(&mut self) -> std::result::Result<bool, Thrown> {
        Ok(self.is_at_end)
    }

    fn tell(&mut self) -> Option<i64> {
        None
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> std::result::Result<i64, Thrown> {
        Ok(-1)
    }

    fn contents(&mut self, _length: Option<usize>) -> std::result::Result<Option<Vec<u8>>, Thrown> {
        Ok(None)
    }

    fn meta_data(&mut self) -> PhpArray {
        let mut meta_data = PhpArray::new();
        meta_data.insert("timed_out", Value::Bool(self.is_timed_out));
        meta_data.insert("blocked", Value::Bool(true));
        meta_data.insert("eof", Value::Bool(self.is_at_end));
        meta_data
    }

    fn set_timeout(&mut self, timeout: Option<Duration>) -> std::result::Result<bool, Thrown> {
        let socket = self.tls.socket();
        Ok(socket.set_read_timeout(timeout).is_ok() && socket.set_write_timeout(timeout).is_ok())
    }

    fn close(&mut self) {
        self.tls.shutdown();
    }
}

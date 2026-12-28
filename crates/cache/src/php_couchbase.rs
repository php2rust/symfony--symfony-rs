//! ext-couchbase 3.2's `\Couchbase\Collection`, as
//! `CouchbaseCollectionAdapter` uses it: a cluster of Couchbase Server
//! nodes reached over the key-value protocol (memcached's binary protocol
//! with Couchbase's extensions), `get()`, `exists()`, `upsert()` and
//! `remove()`, the bytes and flags the extension's default transcoder
//! stores for strings, mutation tokens, and the exceptions the extension
//! throws (`LCB_ERR_* (code)` messages, its class tree). It follows
//! php-couchbase 3.2.2 on libcouchbase 3.3.18, run in the oracle
//! (`tests/data/couchbase.json`).
//!
//! The cluster map comes from the node the connection string names
//! (CCCP: `GET_CLUSTER_CONFIG`); a key goes to the node that owns its
//! vBucket (CRC32 of the key, as libcouchbase hashes it). Credentials go
//! as SASL `PLAIN`, as a libcouchbase built without OpenSSL sends them.
//! Values go Snappy-compressed when the server takes it and they shrink
//! enough, as libcouchbase sends them (a compressed value too large
//! for the server is refused with `LCB_ERR_VALUE_TOO_LARGE`; one sent
//! as it is makes the server close the connection).
//! A scope and collection other than `_default` need a server that
//! negotiates collections; without them an operation throws
//! `LCB_ERR_SDK_FEATURE_UNAVAILABLE`, as the extension does on Couchbase
//! Server 6.5.
//!
//! Not ported: TLS (`couchbases://`), DNS SRV, HTTP bootstrap, the
//! connection string's options (they are kept and ignored), durability,
//! the transcoder's JSON, PHP-serialized and compressed formats (stored
//! values the adapter did not write give their bytes when their common
//! flags say string or binary, else throw), replicas.
//!
//! Upstream: none

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, Value};
use psr_cache::Throwable;

use crate::marshaller::PhpException;

/// `phpversion('couchbase')` of the php-couchbase 3.2.2 sources.
pub const VERSION: &str = "3.2.1";

/// The key-value port.
const KV_PORT: u16 = 11210;
/// libcouchbase's default operation timeout (2.5 s).
const TIMEOUT: Duration = Duration::from_millis(2500);

/// Common flags: the value is a string (`COUCHBASE_CFFMT_STRING`).
pub const FLAGS_STRING: u32 = 0x0400_0000;
/// Common flags: the value is binary (`COUCHBASE_CFFMT_RAW`).
pub const FLAGS_RAW: u32 = 0x0300_0000;

const OP_GET: u8 = 0x00;
const OP_SET: u8 = 0x01;
const OP_DELETE: u8 = 0x04;
const OP_HELLO: u8 = 0x1f;
const OP_SASL_AUTH: u8 = 0x21;
const OP_SELECT_BUCKET: u8 = 0x89;
const OP_GET_META: u8 = 0xa0;
const OP_GET_CLUSTER_CONFIG: u8 = 0xb5;
const OP_GET_COLLECTION_ID: u8 = 0xbb;

const STATUS_SUCCESS: u16 = 0x00;
const STATUS_NOT_FOUND: u16 = 0x01;
const STATUS_EXISTS: u16 = 0x02;
const STATUS_TOO_BIG: u16 = 0x03;
const STATUS_INVALID: u16 = 0x04;
const STATUS_NOT_MY_VBUCKET: u16 = 0x07;
const STATUS_AUTH_ERROR: u16 = 0x20;
const STATUS_ACCESS: u16 = 0x24;
const STATUS_UNKNOWN_COLLECTION: u16 = 0x88;
const STATUS_TEMPORARY_FAILURE: u16 = 0x86;

const FEATURE_MUTATION_SEQNO: u16 = 0x04;
const FEATURE_XERROR: u16 = 0x07;
const FEATURE_SELECT_BUCKET: u16 = 0x08;
const FEATURE_SNAPPY: u16 = 0x0a;
const FEATURE_COLLECTIONS: u16 = 0x12;

/// Datatype bit: the value is Snappy-compressed.
const DATATYPE_SNAPPY: u8 = 0x02;
/// libcouchbase compresses values from this size (`compression_min_size`)...
const COMPRESS_MIN_SIZE: usize = 32;
/// ...when they shrink to this ratio or less (`compression_min_ratio`).
const COMPRESS_MIN_RATIO: f32 = 0.83;

/// An error of libcouchbase, as the extension throws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LcbError {
    /// `LCB_ERR_TIMEOUT`.
    Timeout,
    /// `LCB_ERR_AUTHENTICATION_FAILURE`.
    AuthenticationFailure,
    /// `LCB_ERR_TEMPORARY_FAILURE`.
    TemporaryFailure,
    /// `LCB_ERR_BUCKET_NOT_FOUND`.
    BucketNotFound,
    /// `LCB_ERR_DOCUMENT_NOT_FOUND`.
    DocumentNotFound,
    /// `LCB_ERR_VALUE_TOO_LARGE`.
    ValueTooLarge,
    /// `LCB_ERR_DOCUMENT_EXISTS`.
    DocumentExists,
    /// `LCB_ERR_COLLECTION_NOT_FOUND`.
    CollectionNotFound,
    /// `LCB_ERR_NO_MATCHING_SERVER`.
    NoMatchingServer,
    /// `LCB_ERR_CONNECTION_REFUSED`.
    ConnectionRefused,
    /// `LCB_ERR_SOCKET_SHUTDOWN`.
    SocketShutdown,
    /// `LCB_ERR_SDK_FEATURE_UNAVAILABLE`.
    SdkFeatureUnavailable,
    /// `LCB_ERR_KVENGINE_INVALID_PACKET`.
    KvengineInvalidPacket,
    /// `LCB_ERR_KVENGINE_UNKNOWN_ERROR`.
    KvengineUnknownError,
    /// `LCB_ERR_NETWORK`.
    Network,
    /// `LCB_ERR_UNKNOWN_HOST`.
    UnknownHost,
}

impl LcbError {
    /// The name, the code and the extension's exception class.
    #[must_use]
    pub const fn describe(self) -> (&'static str, i64, &'static str) {
        match self {
            Self::Timeout => ("LCB_ERR_TIMEOUT", 201, "Couchbase\\TimeoutException"),
            Self::AuthenticationFailure => (
                "LCB_ERR_AUTHENTICATION_FAILURE",
                206,
                "Couchbase\\AuthenticationException",
            ),
            Self::TemporaryFailure => (
                "LCB_ERR_TEMPORARY_FAILURE",
                207,
                "Couchbase\\TempFailException",
            ),
            Self::BucketNotFound => (
                "LCB_ERR_BUCKET_NOT_FOUND",
                210,
                "Couchbase\\BucketMissingException",
            ),
            Self::DocumentNotFound => (
                "LCB_ERR_DOCUMENT_NOT_FOUND",
                301,
                "Couchbase\\DocumentNotFoundException",
            ),
            Self::ValueTooLarge => (
                "LCB_ERR_VALUE_TOO_LARGE",
                304,
                "Couchbase\\ValueTooBigException",
            ),
            Self::DocumentExists => (
                "LCB_ERR_DOCUMENT_EXISTS",
                305,
                "Couchbase\\KeyExistsException",
            ),
            Self::CollectionNotFound => (
                "LCB_ERR_COLLECTION_NOT_FOUND",
                211,
                "Couchbase\\CollectionMissingException",
            ),
            Self::NoMatchingServer => (
                "LCB_ERR_NO_MATCHING_SERVER",
                1010,
                "Couchbase\\BindingsException",
            ),
            Self::ConnectionRefused => (
                "LCB_ERR_CONNECTION_REFUSED",
                1024,
                "Couchbase\\NetworkException",
            ),
            Self::SocketShutdown => (
                "LCB_ERR_SOCKET_SHUTDOWN",
                1025,
                "Couchbase\\NetworkException",
            ),
            Self::SdkFeatureUnavailable => (
                "LCB_ERR_SDK_FEATURE_UNAVAILABLE",
                1029,
                "Couchbase\\InvalidConfigurationException",
            ),
            Self::KvengineInvalidPacket => (
                "LCB_ERR_KVENGINE_INVALID_PACKET",
                1031,
                "Couchbase\\BindingsException",
            ),
            Self::KvengineUnknownError => (
                "LCB_ERR_KVENGINE_UNKNOWN_ERROR",
                1040,
                "Couchbase\\BindingsException",
            ),
            Self::Network => ("LCB_ERR_NETWORK", 1048, "Couchbase\\NetworkException"),
            Self::UnknownHost => ("LCB_ERR_UNKNOWN_HOST", 1049, "Couchbase\\NetworkException"),
        }
    }

    /// The exception the extension throws: `getMessage()` is
    /// `NAME (code)`.
    #[must_use]
    pub fn thrown(self) -> Throwable {
        let (name, code, class) = self.describe();
        PhpException::thrown(class, format!("{name} ({code})"))
    }

    /// The error of a thrown exception, if it is one of these.
    #[must_use]
    pub fn of(error: &Throwable) -> Option<Self> {
        let exception = PhpException::of(&**error)?;
        ALL.iter().copied().find(|e| {
            let (name, code, class) = e.describe();
            exception.class == class && exception.message == format!("{name} ({code})")
        })
    }

    /// The parents of the exception's class, nearest first.
    #[must_use]
    pub const fn parents(self) -> &'static [&'static str] {
        match self {
            Self::DocumentNotFound
            | Self::ValueTooLarge
            | Self::DocumentExists
            | Self::TemporaryFailure => &[
                "Couchbase\\KeyValueException",
                "Couchbase\\BaseException",
                "Exception",
            ],
            _ => &["Couchbase\\BaseException", "Exception"],
        }
    }

    const fn of_status(status: u16) -> Self {
        match status {
            STATUS_NOT_FOUND => Self::DocumentNotFound,
            STATUS_EXISTS => Self::DocumentExists,
            STATUS_TOO_BIG => Self::ValueTooLarge,
            STATUS_INVALID => Self::KvengineInvalidPacket,
            STATUS_AUTH_ERROR => Self::AuthenticationFailure,
            STATUS_TEMPORARY_FAILURE => Self::TemporaryFailure,
            STATUS_UNKNOWN_COLLECTION => Self::CollectionNotFound,
            _ => Self::KvengineUnknownError,
        }
    }

    fn of_io(error: &std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::ConnectionRefused => Self::ConnectionRefused,
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => Self::Timeout,
            std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::BrokenPipe => Self::SocketShutdown,
            _ => Self::Network,
        }
    }
}

const ALL: [LcbError; 16] = [
    LcbError::Timeout,
    LcbError::AuthenticationFailure,
    LcbError::TemporaryFailure,
    LcbError::BucketNotFound,
    LcbError::DocumentNotFound,
    LcbError::ValueTooLarge,
    LcbError::DocumentExists,
    LcbError::CollectionNotFound,
    LcbError::NoMatchingServer,
    LcbError::ConnectionRefused,
    LcbError::SocketShutdown,
    LcbError::SdkFeatureUnavailable,
    LcbError::KvengineInvalidPacket,
    LcbError::KvengineUnknownError,
    LcbError::Network,
    LcbError::UnknownHost,
];

/// Below this, an expiry is a duration (30 days).
const RELATIVE_EXPIRY_CUTOFF_SECONDS: i64 = 30 * 24 * 60 * 60;
/// Above this, an expiry is taken as a Unix time (50 years).
const WORKAROUND_EXPIRY_CUTOFF_SECONDS: i64 = 50 * 365 * 24 * 60 * 60;

/// The expiry the extension sends for `UpsertOptions::expiry($seconds)`:
/// a duration below 30 days as it is, a duration up to 50 years from now
/// as the Unix time it ends at, a larger number as a Unix time.
#[must_use]
pub fn expiry_time(seconds: i64) -> i64 {
    if (RELATIVE_EXPIRY_CUTOFF_SECONDS..=WORKAROUND_EXPIRY_CUTOFF_SECONDS).contains(&seconds) {
        php2rs_compatibility_tools::value::clock::time() + seconds
    } else {
        seconds
    }
}

/// `libcouchbase`'s vBucket hash: bits 16 to 30 of the key's CRC32.
#[must_use]
pub fn key_hash(key: &[u8]) -> u32 {
    (crc32fast::hash(key) >> 16) & 0x7fff
}

/// A response of the key-value protocol.
#[derive(Debug)]
struct Response {
    status: u16,
    extras: Vec<u8>,
    value: Vec<u8>,
}

/// One node's connection, after `HELLO`, authentication and
/// `SELECT_BUCKET`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per HELLO feature the server acknowledged"
)]
struct Node {
    stream: TcpStream,
    collections: bool,
    mutation_seqno: bool,
    snappy: bool,
    opaque: u32,
}

impl Node {
    fn connect(host: &str, port: u16, credentials: &Credentials) -> Result<Self, LcbError> {
        let addresses: Vec<_> = std::net::ToSocketAddrs::to_socket_addrs(&(host, port))
            .map_err(|_| LcbError::UnknownHost)?
            .collect();
        let mut last = LcbError::UnknownHost;
        for address in addresses {
            match TcpStream::connect_timeout(&address, TIMEOUT) {
                Ok(stream) => return Self::negotiate(stream, credentials),
                Err(e) => last = LcbError::of_io(&e),
            }
        }
        Err(last)
    }

    fn negotiate(stream: TcpStream, credentials: &Credentials) -> Result<Self, LcbError> {
        stream
            .set_read_timeout(Some(TIMEOUT))
            .and_then(|()| stream.set_write_timeout(Some(TIMEOUT)))
            .and_then(|()| stream.set_nodelay(true))
            .map_err(|e| LcbError::of_io(&e))?;
        let mut node = Self {
            stream,
            collections: false,
            mutation_seqno: false,
            snappy: false,
            opaque: 0,
        };
        let features: Vec<u8> = [
            FEATURE_MUTATION_SEQNO,
            FEATURE_XERROR,
            FEATURE_SELECT_BUCKET,
            FEATURE_SNAPPY,
            FEATURE_COLLECTIONS,
        ]
        .iter()
        .flat_map(|f| f.to_be_bytes())
        .collect();
        let hello = node.call(OP_HELLO, 0, &[], b"php2rust/couchbase", &features)?;
        let (acknowledged, _) = hello.value.as_chunks::<2>();
        for feature in acknowledged {
            match u16::from_be_bytes(*feature) {
                FEATURE_COLLECTIONS => node.collections = true,
                FEATURE_MUTATION_SEQNO => node.mutation_seqno = true,
                FEATURE_SNAPPY => node.snappy = true,
                _ => {}
            }
        }
        let mut plain =
            Vec::with_capacity(credentials.username.len() + credentials.password.len() + 2);
        plain.push(0);
        plain.extend_from_slice(credentials.username.as_bytes());
        plain.push(0);
        plain.extend_from_slice(credentials.password.as_bytes());
        let auth = node.call(OP_SASL_AUTH, 0, &[], b"PLAIN", &plain)?;
        if auth.status != STATUS_SUCCESS {
            return Err(LcbError::AuthenticationFailure);
        }
        let select = node.call(OP_SELECT_BUCKET, 0, &[], credentials.bucket.as_bytes(), &[])?;
        match select.status {
            STATUS_SUCCESS => Ok(node),
            STATUS_NOT_FOUND | STATUS_ACCESS => Err(LcbError::BucketNotFound),
            status => Err(LcbError::of_status(status)),
        }
    }

    /// Sends one request and reads its response.
    fn call(
        &mut self,
        opcode: u8,
        vbucket: u16,
        extras: &[u8],
        key: &[u8],
        value: &[u8],
    ) -> Result<Response, LcbError> {
        self.opaque = self.opaque.wrapping_add(1);
        let compressed = if opcode == OP_SET {
            self.compress(value)
        } else {
            None
        };
        let (datatype, value) = match &compressed {
            Some(compressed) => (DATATYPE_SNAPPY, compressed.as_slice()),
            None => (0, value),
        };
        let key_length = u16::try_from(key.len()).map_err(|_| LcbError::KvengineInvalidPacket)?;
        let extras_length =
            u8::try_from(extras.len()).map_err(|_| LcbError::KvengineInvalidPacket)?;
        let body = u32::try_from(extras.len() + key.len() + value.len())
            .map_err(|_| LcbError::ValueTooLarge)?;
        let mut packet = Vec::with_capacity(24 + body as usize);
        packet.push(0x80);
        packet.push(opcode);
        packet.extend_from_slice(&key_length.to_be_bytes());
        packet.push(extras_length);
        packet.push(datatype);
        packet.extend_from_slice(&vbucket.to_be_bytes());
        packet.extend_from_slice(&body.to_be_bytes());
        packet.extend_from_slice(&self.opaque.to_be_bytes());
        packet.extend_from_slice(&[0; 8]);
        packet.extend_from_slice(extras);
        packet.extend_from_slice(key);
        packet.extend_from_slice(value);
        // A server that refuses a packet (a value too large) may answer
        // and close before it is all sent: its answer wins.
        let written = self
            .stream
            .write_all(&packet)
            .map_err(|e| LcbError::of_io(&e));
        let answer = self.read_response();
        match (written, answer) {
            (_, Ok(response)) => Ok(response),
            (Err(e), Err(_)) | (Ok(()), Err(e)) => Err(e),
        }
    }

    /// The value as libcouchbase sends it to a server that takes Snappy:
    /// compressed from 32 bytes when that saves at least 17%.
    fn compress(&self, value: &[u8]) -> Option<Vec<u8>> {
        if !self.snappy || value.len() < COMPRESS_MIN_SIZE {
            return None;
        }
        let compressed = snap::raw::Encoder::new().compress_vec(value).ok()?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "libcouchbase compares the sizes as floats"
        )]
        let ratio = compressed.len() as f32 / value.len() as f32;
        (!compressed.is_empty() && ratio <= COMPRESS_MIN_RATIO).then_some(compressed)
    }

    fn read_response(&mut self) -> Result<Response, LcbError> {
        loop {
            let mut header = [0u8; 24];
            self.stream
                .read_exact(&mut header)
                .map_err(|e| LcbError::of_io(&e))?;
            // Magic 0x18 (flexible framing) carries the framing extras'
            // length in byte 2 and a one-byte key length.
            let (framing, key_length) = match header[0] {
                0x81 => (0, usize::from(u16::from_be_bytes([header[2], header[3]]))),
                0x18 => (usize::from(header[2]), usize::from(header[3])),
                _ => return Err(LcbError::KvengineInvalidPacket),
            };
            let extras_length = usize::from(header[4]);
            let datatype = header[5];
            let status = u16::from_be_bytes([header[6], header[7]]);
            let body_length =
                u32::from_be_bytes([header[8], header[9], header[10], header[11]]) as usize;
            let opaque = u32::from_be_bytes([header[12], header[13], header[14], header[15]]);
            let mut body = vec![0u8; body_length];
            self.stream
                .read_exact(&mut body)
                .map_err(|e| LcbError::of_io(&e))?;
            if opaque != self.opaque {
                continue;
            }
            let start = framing + extras_length + key_length;
            if start > body.len() {
                return Err(LcbError::KvengineInvalidPacket);
            }
            let value = if datatype & DATATYPE_SNAPPY == 0 {
                body[start..].to_vec()
            } else {
                snap::raw::Decoder::new()
                    .decompress_vec(&body[start..])
                    .map_err(|_| LcbError::KvengineInvalidPacket)?
            };
            return Ok(Response {
                status,
                extras: body[framing..framing + extras_length].to_vec(),
                value,
            });
        }
    }
}

/// The user, password and bucket of a connection.
#[derive(Debug, Clone)]
struct Credentials {
    username: String,
    password: String,
    bucket: String,
}

/// A cluster map (`vBucketServerMap`).
#[derive(Debug, Clone, Default)]
struct ClusterMap {
    servers: Vec<(String, u16)>,
    vbuckets: Vec<Option<usize>>,
}

impl ClusterMap {
    /// The map of a `GET_CLUSTER_CONFIG` answer; `$HOST` is the node
    /// that answered.
    fn parse(json: &[u8], this_host: &str) -> Option<Self> {
        let text = String::from_utf8_lossy(json).replace("$HOST", this_host);
        let config =
            php2rs_compatibility_tools::value::json::decode_assoc(text.as_bytes(), 512, false)
                .ok()?;
        let Value::Array(config) = config else {
            return None;
        };
        let Some(Value::Array(map)) = config.get(&Key::from("vBucketServerMap")) else {
            return None;
        };
        let Some(Value::Array(server_list)) = map.get(&Key::from("serverList")) else {
            return None;
        };
        let mut servers = Vec::new();
        for server in server_list.values() {
            let server = server.to_php_string()?.to_string_lossy().into_owned();
            let (host, port) = server.rsplit_once(':')?;
            servers.push((host.trim_matches(['[', ']']).to_owned(), port.parse().ok()?));
        }
        let Some(Value::Array(vbucket_map)) = map.get(&Key::from("vBucketMap")) else {
            return None;
        };
        let vbuckets = vbucket_map
            .values()
            .map(|entry| match entry {
                Value::Array(entry) => match entry.get(&Key::Int(0)) {
                    Some(Value::Int(i)) => usize::try_from(*i).ok(),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        Some(Self { servers, vbuckets })
    }
}

/// A connection to a cluster and bucket, shared by its collections.
#[derive(Debug)]
struct Connection {
    credentials: Credentials,
    map: ClusterMap,
    nodes: Vec<Option<Node>>,
}

impl Connection {
    fn open(hosts: &[String], credentials: Credentials) -> Result<Self, LcbError> {
        let mut last = LcbError::NoMatchingServer;
        for host in hosts {
            match Node::connect(host, KV_PORT, &credentials) {
                Ok(mut node) => {
                    let config = node.call(OP_GET_CLUSTER_CONFIG, 0, &[], &[], &[])?;
                    let map = if config.status == STATUS_SUCCESS {
                        ClusterMap::parse(&config.value, host)
                    } else {
                        None
                    }
                    .ok_or(LcbError::KvengineInvalidPacket)?;
                    let mut nodes: Vec<Option<Node>> = map.servers.iter().map(|_| None).collect();
                    if let Some(index) = map
                        .servers
                        .iter()
                        .position(|(h, p)| h == host && *p == KV_PORT)
                    {
                        nodes[index] = Some(node);
                    }
                    return Ok(Self {
                        credentials,
                        map,
                        nodes,
                    });
                }
                // Wrong credentials or bucket: no other node knows better.
                Err(e @ (LcbError::AuthenticationFailure | LcbError::BucketNotFound)) => {
                    return Err(e);
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// The node that owns a vBucket, connected.
    fn node(&mut self, vbucket: u16) -> Result<&mut Node, LcbError> {
        let index = self
            .map
            .vbuckets
            .get(usize::from(vbucket))
            .copied()
            .flatten()
            .ok_or(LcbError::NoMatchingServer)?;
        let (host, port) = self
            .map
            .servers
            .get(index)
            .cloned()
            .ok_or(LcbError::NoMatchingServer)?;
        let slot = self
            .nodes
            .get_mut(index)
            .ok_or(LcbError::NoMatchingServer)?;
        if slot.is_none() {
            *slot = Some(Node::connect(&host, port, &self.credentials)?);
        }
        slot.as_mut().ok_or(LcbError::NoMatchingServer)
    }

    /// Forgets the connection of a vBucket's node: the next request
    /// connects again.
    fn drop_node(&mut self, vbucket: u16) {
        if let Some(index) = self
            .map
            .vbuckets
            .get(usize::from(vbucket))
            .copied()
            .flatten()
            && let Some(slot) = self.nodes.get_mut(index)
        {
            *slot = None;
        }
    }

    fn vbucket(&self, key: &[u8]) -> Result<u16, LcbError> {
        let count =
            u32::try_from(self.map.vbuckets.len()).map_err(|_| LcbError::NoMatchingServer)?;
        if count == 0 {
            return Err(LcbError::NoMatchingServer);
        }
        u16::try_from(key_hash(key) % count).map_err(|_| LcbError::NoMatchingServer)
    }

    /// Sends a key's request to its node; a `NOT_MY_VBUCKET` answer brings
    /// a new map, and the request goes once more.
    fn request(
        &mut self,
        opcode: u8,
        key: &[u8],
        collection: &CollectionId,
        extras: &[u8],
        value: &[u8],
    ) -> Result<(Response, bool), LcbError> {
        let vbucket = self.vbucket(key)?;
        for _ in 0..2 {
            let host = self
                .map
                .servers
                .first()
                .map_or_else(String::new, |(h, _)| h.clone());
            let node = self.node(vbucket)?;
            let encoded = collection.encode(node.collections, key)?;
            let response = match node.call(opcode, vbucket, extras, &encoded, value) {
                Ok(response) => response,
                Err(e) => {
                    self.drop_node(vbucket);
                    return Err(e);
                }
            };
            let seqno = node.mutation_seqno;
            if matches!(response.status, STATUS_TOO_BIG | STATUS_INVALID) {
                // The server closes the connection after refusing a packet.
                self.drop_node(vbucket);
            }
            if response.status == STATUS_NOT_MY_VBUCKET
                && let Some(map) = ClusterMap::parse(&response.value, &host)
            {
                self.nodes = map.servers.iter().map(|_| None).collect();
                self.map = map;
                continue;
            }
            return Ok((response, seqno));
        }
        Err(LcbError::NoMatchingServer)
    }

    fn collection_id(&mut self, scope: &str, collection: &str) -> Result<u32, LcbError> {
        let node = self.node(0)?;
        if !node.collections {
            return Err(LcbError::SdkFeatureUnavailable);
        }
        let path = format!("{scope}.{collection}");
        let response = node.call(OP_GET_COLLECTION_ID, 0, &[], &[], path.as_bytes())?;
        if response.status != STATUS_SUCCESS {
            return Err(LcbError::of_status(response.status));
        }
        response
            .extras
            .get(8..12)
            .map(|id| u32::from_be_bytes([id[0], id[1], id[2], id[3]]))
            .ok_or(LcbError::KvengineInvalidPacket)
    }
}

/// The collection's id, found at its first use.
#[derive(Debug, Clone)]
enum CollectionId {
    Default,
    Named {
        scope: String,
        collection: String,
        id: Option<u32>,
    },
}

impl CollectionId {
    /// The key on the wire: with collections, prefixed by the
    /// collection id as unsigned LEB128.
    fn encode(&self, collections: bool, key: &[u8]) -> Result<Vec<u8>, LcbError> {
        let id = match self {
            Self::Default => 0,
            Self::Named { id: Some(id), .. } => *id,
            Self::Named { id: None, .. } => return Err(LcbError::SdkFeatureUnavailable),
        };
        if !collections {
            return Ok(key.to_vec());
        }
        let mut out = Vec::with_capacity(key.len() + 5);
        let mut rest = id;
        loop {
            let low = u8::try_from(rest & 0x7f).unwrap_or(0);
            rest >>= 7;
            if rest == 0 {
                out.push(low);
                break;
            }
            out.push(low | 0x80);
        }
        out.extend_from_slice(key);
        Ok(out)
    }
}

/// `\Couchbase\MutationToken`: where a mutation landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutationToken {
    /// `partitionId()`: the vBucket.
    pub partition_id: u16,
    /// `partitionUuid()`.
    pub partition_uuid: u64,
    /// `sequenceNumber()`.
    pub sequence_number: u64,
    /// `bucketName()`.
    pub bucket_name: String,
}

/// `\Couchbase\GetResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetResult {
    /// The stored bytes.
    pub bytes: Vec<u8>,
    /// The stored flags.
    pub flags: u32,
}

impl GetResult {
    /// `content()` with the default decoder, for what the default
    /// encoder stores for strings (common flags string or binary) and
    /// legacy flags 0 (a JSON string, else the bytes).
    ///
    /// # Errors
    ///
    /// An `InvalidConfigurationException` (`LCB_ERR_SDK_FEATURE_UNAVAILABLE`)
    /// for the formats not ported (JSON documents, PHP-serialized and
    /// compressed values).
    pub fn content(&self) -> Result<Vec<u8>, Throwable> {
        match self.flags {
            FLAGS_STRING | FLAGS_RAW => Ok(self.bytes.clone()),
            0 => {
                match php2rs_compatibility_tools::value::json::decode_assoc(&self.bytes, 512, false)
                {
                    Ok(Value::String(s)) => Ok(s.as_bytes().to_vec()),
                    Err(_) => Ok(self.bytes.clone()),
                    Ok(_) => Err(LcbError::SdkFeatureUnavailable.thrown()),
                }
            }
            _ => Err(LcbError::SdkFeatureUnavailable.thrown()),
        }
    }
}

/// `\Couchbase\Collection` of a bucket.
#[derive(Debug, Clone)]
pub struct Collection {
    connection: Arc<Mutex<Connection>>,
    id: Arc<Mutex<CollectionId>>,
    bucket: String,
}

impl Collection {
    /// `new Cluster($connectionString, $options)->bucket($bucket)`
    /// `->scope($scope)->collection($collection)` (`_default` when `None`).
    ///
    /// # Errors
    ///
    /// The extension's exception when no node answers, the credentials
    /// are wrong or the bucket is missing.
    pub fn connect(
        hosts: &[String],
        username: &str,
        password: &str,
        bucket: &str,
        scope_collection: Option<(&str, &str)>,
    ) -> Result<Self, Throwable> {
        let credentials = Credentials {
            username: username.to_owned(),
            password: password.to_owned(),
            bucket: bucket.to_owned(),
        };
        let connection = Connection::open(hosts, credentials).map_err(LcbError::thrown)?;
        let collection = match scope_collection {
            None | Some(("_default", "_default")) => CollectionId::Default,
            Some((scope, collection)) => CollectionId::Named {
                scope: scope.to_owned(),
                collection: collection.to_owned(),
                id: None,
            },
        };
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            id: Arc::new(Mutex::new(collection)),
            bucket: bucket.to_owned(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The collection id, resolved on the first operation.
    fn collection(&self, connection: &mut Connection) -> Result<CollectionId, LcbError> {
        let mut collection = self
            .id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let CollectionId::Named {
            scope,
            collection: name,
            id: id @ None,
        } = &mut *collection
        {
            *id = Some(connection.collection_id(scope, name)?);
        }
        Ok(collection.clone())
    }

    fn request(
        &self,
        opcode: u8,
        key: &[u8],
        extras: &[u8],
        value: &[u8],
    ) -> Result<(Response, bool), Throwable> {
        let mut connection = self.lock();
        let collection = self.collection(&mut connection).map_err(LcbError::thrown)?;
        connection
            .request(opcode, key, &collection, extras, value)
            .map_err(LcbError::thrown)
    }

    fn token(&self, key: &[u8], response: &Response, seqno: bool) -> Option<MutationToken> {
        if !seqno || response.extras.len() != 16 {
            return None;
        }
        let vbucket = self.lock().vbucket(key).ok()?;
        let (uuid, sequence) = response.extras.split_at(8);
        Some(MutationToken {
            partition_id: vbucket,
            partition_uuid: u64::from_be_bytes(uuid.try_into().ok()?),
            sequence_number: u64::from_be_bytes(sequence.try_into().ok()?),
            bucket_name: self.bucket.clone(),
        })
    }

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// `DocumentNotFoundException` for a missing document, and the
    /// extension's other exceptions.
    pub fn get(&self, id: &[u8]) -> Result<GetResult, Throwable> {
        let (response, _) = self.request(OP_GET, id, &[], &[])?;
        if response.status != STATUS_SUCCESS {
            return Err(LcbError::of_status(response.status).thrown());
        }
        let flags = response
            .extras
            .get(..4)
            .map_or(0, |f| u32::from_be_bytes([f[0], f[1], f[2], f[3]]));
        Ok(GetResult {
            bytes: response.value,
            flags,
        })
    }

    /// `exists($id)->exists()`: `false` for a missing or deleted document.
    ///
    /// # Errors
    ///
    /// The extension's exceptions, a missing document aside.
    pub fn exists(&self, id: &[u8]) -> Result<bool, Throwable> {
        let (response, _) = self.request(OP_GET_META, id, &[], &[])?;
        match response.status {
            STATUS_SUCCESS => Ok(response.extras.get(..4).is_none_or(|d| d == [0, 0, 0, 0])),
            STATUS_NOT_FOUND => Ok(false),
            status => Err(LcbError::of_status(status).thrown()),
        }
    }

    /// `upsert($id, $value, (new UpsertOptions())->expiry($expiry))` of a
    /// string: stored with the string flags; the expiry goes as given
    /// (seconds up to 30 days, else a Unix time).
    ///
    /// # Errors
    ///
    /// `ValueTooBigException` and the extension's other exceptions.
    pub fn upsert(
        &self,
        id: &[u8],
        value: &[u8],
        expiry: i64,
    ) -> Result<Option<MutationToken>, Throwable> {
        self.upsert_with_flags(id, value, FLAGS_STRING, expiry)
    }

    /// `upsert()` with an encoder that gives these flags.
    ///
    /// # Errors
    ///
    /// As [`Collection::upsert`].
    pub fn upsert_with_flags(
        &self,
        id: &[u8],
        value: &[u8],
        flags: u32,
        expiry: i64,
    ) -> Result<Option<MutationToken>, Throwable> {
        let mut extras = Vec::with_capacity(8);
        extras.extend_from_slice(&flags.to_be_bytes());
        // `lcb_cmdstore_expiry()` takes a uint32_t: the low 32 bits.
        let expiry = u32::try_from(expiry_time(expiry) & 0xffff_ffff).unwrap_or(0);
        extras.extend_from_slice(&expiry.to_be_bytes());
        let (response, seqno) = self.request(OP_SET, id, &extras, value)?;
        if response.status != STATUS_SUCCESS {
            return Err(LcbError::of_status(response.status).thrown());
        }
        Ok(self.token(id, &response, seqno))
    }

    /// `remove($id)`: the mutation token.
    ///
    /// # Errors
    ///
    /// `DocumentNotFoundException` for a missing document, and the
    /// extension's other exceptions.
    pub fn remove(&self, id: &[u8]) -> Result<Option<MutationToken>, Throwable> {
        let (response, seqno) = self.request(OP_DELETE, id, &[], &[])?;
        if response.status != STATUS_SUCCESS {
            return Err(LcbError::of_status(response.status).thrown());
        }
        Ok(self.token(id, &response, seqno))
    }
}

//! ext-memcached's `\Memcached` client, as `MemcachedAdapter` uses it:
//! options (libmemcached's behaviours and the extension's own), the server
//! list and persistent instances, and `get()`, `getMulti()`, `setMulti()`,
//! `deleteMulti()` and `flush()` over memcached's text or binary protocol
//! (and, for symfony/lock's `MemcachedStore`, `add()`, `cas()`, `delete()`
//! and `get()` with `GET_EXTENDED`)
//! (`OPT_BINARY_PROTOCOL`), with the result codes and messages the
//! extension gives. It follows php-memcached 3.4.0 over libmemcached
//! 1.1.4, run in the oracle (`tests/data/memcached.json`).
//!
//! Values are stored as the extension stores them: the type in the low
//! bits of the flags (string, int, float, bool, `serialize()`d), and
//! values of 2,000 bytes or more compressed (`FastLZ` by default, zlib with
//! `OPT_COMPRESSION_TYPE` 1) behind their length when that saves enough.
//! Keys go to servers by libketama's weighted MD5 continuum (the
//! distribution `createConnection()` sets) or by the default hash modulo
//! the server count.
//!
//! Not ported: SASL (the oracle's extension has none), UDP, the hashes
//! other than the default and MD5 for picking a server (they fall back to
//! the default), the random and virtual bucket distributions (modulo is
//! used), igbinary, msgpack and zstd (not in the oracle's extension), and
//! the socket buffer sizes libmemcached reads from a live connection
//! (`OPT_SOCKET_SEND_SIZE`/`OPT_SOCKET_RECV_SIZE` give what was set, else
//! 0).
//!
//! Upstream: none

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::fastlz;
use crate::marshaller::{DefaultMarshaller, MarshallerInterface};

/// The integer constants of `\Memcached` (php-memcached 3.4.0 over
/// libmemcached 1.1.4, without igbinary, msgpack, zstd and SASL).
pub const CONSTANTS: &[(&str, i64)] = &[
    ("LIBMEMCACHED_VERSION_HEX", 16_781_316),
    ("OPT_COMPRESSION", -1001),
    ("OPT_COMPRESSION_TYPE", -1004),
    ("OPT_COMPRESSION_LEVEL", -1007),
    ("OPT_PREFIX_KEY", -1002),
    ("OPT_SERIALIZER", -1003),
    ("OPT_USER_FLAGS", -1006),
    ("OPT_STORE_RETRY_COUNT", -1005),
    ("OPT_ITEM_SIZE_LIMIT", -1008),
    ("OPT_HASH", 2),
    ("HASH_DEFAULT", 0),
    ("HASH_MD5", 1),
    ("HASH_CRC", 2),
    ("HASH_FNV1_64", 3),
    ("HASH_FNV1A_64", 4),
    ("HASH_FNV1_32", 5),
    ("HASH_FNV1A_32", 6),
    ("HASH_HSIEH", 7),
    ("HASH_MURMUR", 8),
    ("OPT_DISTRIBUTION", 9),
    ("DISTRIBUTION_MODULA", 0),
    ("DISTRIBUTION_CONSISTENT", 1),
    ("DISTRIBUTION_VIRTUAL_BUCKET", 6),
    ("OPT_LIBKETAMA_COMPATIBLE", 16),
    ("OPT_LIBKETAMA_HASH", 17),
    ("OPT_TCP_KEEPALIVE", 32),
    ("OPT_BUFFER_WRITES", 10),
    ("OPT_BINARY_PROTOCOL", 18),
    ("OPT_NO_BLOCK", 0),
    ("OPT_TCP_NODELAY", 1),
    ("OPT_SOCKET_SEND_SIZE", 4),
    ("OPT_SOCKET_RECV_SIZE", 5),
    ("OPT_CONNECT_TIMEOUT", 14),
    ("OPT_RETRY_TIMEOUT", 15),
    ("OPT_DEAD_TIMEOUT", 36),
    ("OPT_SEND_TIMEOUT", 19),
    ("OPT_RECV_TIMEOUT", 20),
    ("OPT_POLL_TIMEOUT", 8),
    ("OPT_CACHE_LOOKUPS", 6),
    ("OPT_SERVER_FAILURE_LIMIT", 21),
    ("OPT_AUTO_EJECT_HOSTS", 28),
    ("OPT_HASH_WITH_PREFIX_KEY", 25),
    ("OPT_NOREPLY", 26),
    ("OPT_SORT_HOSTS", 12),
    ("OPT_VERIFY_KEY", 13),
    ("OPT_USE_UDP", 27),
    ("OPT_NUMBER_OF_REPLICAS", 29),
    ("OPT_RANDOMIZE_REPLICA_READ", 30),
    ("OPT_REMOVE_FAILED_SERVERS", 35),
    ("OPT_SERVER_TIMEOUT_LIMIT", 37),
    ("RES_SUCCESS", 0),
    ("RES_FAILURE", 1),
    ("RES_HOST_LOOKUP_FAILURE", 2),
    ("RES_CONNECTION_FAILURE", 3),
    ("RES_CONNECTION_BIND_FAILURE", 4),
    ("RES_WRITE_FAILURE", 5),
    ("RES_READ_FAILURE", 6),
    ("RES_UNKNOWN_READ_FAILURE", 7),
    ("RES_PROTOCOL_ERROR", 8),
    ("RES_CLIENT_ERROR", 9),
    ("RES_SERVER_ERROR", 10),
    ("RES_DATA_EXISTS", 12),
    ("RES_DATA_DOES_NOT_EXIST", 13),
    ("RES_NOTSTORED", 14),
    ("RES_STORED", 15),
    ("RES_NOTFOUND", 16),
    ("RES_PARTIAL_READ", 18),
    ("RES_SOME_ERRORS", 19),
    ("RES_NO_SERVERS", 20),
    ("RES_END", 21),
    ("RES_DELETED", 22),
    ("RES_VALUE", 23),
    ("RES_STAT", 24),
    ("RES_ITEM", 25),
    ("RES_ERRNO", 26),
    ("RES_FAIL_UNIX_SOCKET", 27),
    ("RES_NOT_SUPPORTED", 28),
    ("RES_NO_KEY_PROVIDED", 29),
    ("RES_FETCH_NOTFINISHED", 30),
    ("RES_TIMEOUT", 31),
    ("RES_BUFFERED", 32),
    ("RES_BAD_KEY_PROVIDED", 33),
    ("RES_INVALID_HOST_PROTOCOL", 34),
    ("RES_SERVER_MARKED_DEAD", 35),
    ("RES_UNKNOWN_STAT_KEY", 36),
    ("RES_INVALID_ARGUMENTS", 38),
    ("RES_PARSE_ERROR", 43),
    ("RES_PARSE_USER_ERROR", 44),
    ("RES_DEPRECATED", 45),
    ("RES_IN_PROGRESS", 46),
    ("RES_MAXIMUM_RETURN", 49),
    ("RES_MEMORY_ALLOCATION_FAILURE", 17),
    ("RES_CONNECTION_SOCKET_CREATE_FAILURE", 11),
    ("RES_E2BIG", 37),
    ("RES_KEY_TOO_BIG", 39),
    ("RES_SERVER_TEMPORARILY_DISABLED", 47),
    ("RES_SERVER_MEMORY_ALLOCATION_FAILURE", 48),
    ("RES_PAYLOAD_FAILURE", -1001),
    ("SERIALIZER_PHP", 1),
    ("SERIALIZER_IGBINARY", 2),
    ("SERIALIZER_JSON", 3),
    ("SERIALIZER_JSON_ARRAY", 4),
    ("SERIALIZER_MSGPACK", 5),
    ("COMPRESSION_FASTLZ", 2),
    ("COMPRESSION_ZLIB", 1),
    ("COMPRESSION_ZSTD", 3),
    ("GET_PRESERVE_ORDER", 1),
    ("GET_EXTENDED", 2),
];

/// The boolean constants of `\Memcached`.
pub const FLAGS: &[(&str, bool)] = &[
    ("HAVE_IGBINARY", false),
    ("HAVE_ZSTD", false),
    ("HAVE_JSON", true),
    ("HAVE_MSGPACK", false),
    ("HAVE_ENCODING", true),
    ("HAVE_SESSION", true),
    ("HAVE_SASL", false),
    ("GET_ERROR_RETURN_VALUE", false),
];

/// `\constant('Memcached::'.$name)` for an integer constant.
pub fn constant(name: &str) -> Option<i64> {
    CONSTANTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, value)| value)
}

/// `phpversion('memcached')`.
pub const VERSION: &str = "3.4.0";

pub const OPT_COMPRESSION: i64 = -1001;
pub const OPT_COMPRESSION_TYPE: i64 = -1004;
pub const OPT_COMPRESSION_LEVEL: i64 = -1007;
pub const OPT_PREFIX_KEY: i64 = -1002;
pub const OPT_SERIALIZER: i64 = -1003;
pub const OPT_USER_FLAGS: i64 = -1006;
pub const OPT_STORE_RETRY_COUNT: i64 = -1005;
pub const OPT_ITEM_SIZE_LIMIT: i64 = -1008;
pub const OPT_HASH: i64 = 2;
pub const OPT_DISTRIBUTION: i64 = 9;
pub const OPT_LIBKETAMA_COMPATIBLE: i64 = 16;
pub const OPT_LIBKETAMA_HASH: i64 = 17;
pub const OPT_BINARY_PROTOCOL: i64 = 18;
pub const OPT_NO_BLOCK: i64 = 0;
pub const OPT_TCP_NODELAY: i64 = 1;
pub const OPT_SOCKET_SEND_SIZE: i64 = 4;
pub const OPT_SOCKET_RECV_SIZE: i64 = 5;
pub const OPT_CONNECT_TIMEOUT: i64 = 14;
pub const OPT_RETRY_TIMEOUT: i64 = 15;
pub const OPT_POLL_TIMEOUT: i64 = 8;

pub const HASH_DEFAULT: i64 = 0;
pub const HASH_MD5: i64 = 1;
pub const HASH_HSIEH: i64 = 7;
pub const DISTRIBUTION_MODULA: i64 = 0;
pub const DISTRIBUTION_CONSISTENT: i64 = 1;
/// libmemcached's `MEMCACHED_DISTRIBUTION_CONSISTENT_WEIGHTED`, which
/// `OPT_LIBKETAMA_COMPATIBLE` sets.
pub const DISTRIBUTION_CONSISTENT_WEIGHTED: i64 = 5;
pub const SERIALIZER_PHP: i64 = 1;
pub const SERIALIZER_IGBINARY: i64 = 2;
pub const SERIALIZER_JSON: i64 = 3;
pub const SERIALIZER_JSON_ARRAY: i64 = 4;
pub const SERIALIZER_MSGPACK: i64 = 5;
pub const COMPRESSION_ZLIB: i64 = 1;

pub const RES_SUCCESS: i64 = 0;
pub const RES_FAILURE: i64 = 1;
pub const RES_CONNECTION_FAILURE: i64 = 3;
pub const RES_DATA_EXISTS: i64 = 12;
pub const RES_NOTSTORED: i64 = 14;
pub const RES_NOTFOUND: i64 = 16;
pub const RES_NO_SERVERS: i64 = 20;
pub const RES_BAD_KEY_PROVIDED: i64 = 33;
pub const RES_SERVER_MARKED_DEAD: i64 = 35;
pub const RES_E2BIG: i64 = 37;
pub const RES_SERVER_TEMPORARILY_DISABLED: i64 = 47;

/// `getResultMessage()` of the codes this client sets.
fn result_message(code: i64) -> &'static str {
    match code {
        RES_SUCCESS => "SUCCESS",
        RES_CONNECTION_FAILURE => "CONNECTION FAILURE",
        RES_NOTFOUND => "NOT FOUND",
        RES_NO_SERVERS => "NO SERVERS DEFINED",
        RES_BAD_KEY_PROVIDED => "A BAD KEY WAS PROVIDED/CHARACTERS OUT OF RANGE",
        RES_SERVER_MARKED_DEAD => "SERVER IS MARKED DEAD",
        RES_E2BIG => "ITEM TOO BIG",
        RES_SERVER_TEMPORARILY_DISABLED => "SERVER HAS FAILED AND IS DISABLED UNTIL TIMED RETRY",
        _ => "FAILURE",
    }
}

/// libmemcached's behaviours and their values on a new client.
const BEHAVIORS: &[(i64, i64)] = &[
    (OPT_HASH, 0),
    (OPT_DISTRIBUTION, 0),
    (OPT_LIBKETAMA_HASH, 0),
    (32, 0),
    (10, 0),
    (OPT_BINARY_PROTOCOL, 0),
    (OPT_NO_BLOCK, 0),
    (OPT_TCP_NODELAY, 0),
    (OPT_SOCKET_SEND_SIZE, 0),
    (OPT_SOCKET_RECV_SIZE, 0),
    (OPT_CONNECT_TIMEOUT, 4000),
    (OPT_RETRY_TIMEOUT, 2),
    (36, 0),
    (19, 0),
    (20, 0),
    (OPT_POLL_TIMEOUT, 5000),
    (6, 1),
    (21, 5),
    (28, 0),
    (25, 0),
    (26, 0),
    (12, 0),
    (13, 0),
    (27, 0),
    (29, 0),
    (30, 0),
    (35, 0),
    (37, 0),
];

/// A failed `setOption()`: the warning the extension gives (after
/// `Memcached::setOption(): `).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionError(pub String);

/// A server of the list: `getServerList()`'s `host`, `port` and the
/// weight it was added with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub host: Vec<u8>,
    pub port: i64,
    pub weight: i64,
}

impl Server {
    /// A Unix socket: a host that is a path.
    fn is_socket(&self) -> bool {
        self.host.first() == Some(&b'/')
    }

    /// `getServerList()`'s `type`.
    pub fn kind(&self) -> &'static str {
        if self.is_socket() { "SOCKET" } else { "TCP" }
    }
}

/// What `deleteMulti()` gives for a key: `true`, or the result code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deleted {
    Yes,
    Code(i64),
}

/// The open connection to a server.
enum Stream {
    Tcp(BufReader<TcpStream>),
    #[cfg(unix)]
    Unix(BufReader<std::os::unix::net::UnixStream>),
}

impl Stream {
    fn reader(&mut self) -> &mut dyn BufRead {
        match self {
            Self::Tcp(s) => s,
            #[cfg(unix)]
            Self::Unix(s) => s,
        }
    }

    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        match self {
            Self::Tcp(s) => s.get_mut().write_all(data),
            #[cfg(unix)]
            Self::Unix(s) => s.get_mut().write_all(data),
        }
    }

    fn read_line(&mut self) -> std::io::Result<Vec<u8>> {
        let mut line = Vec::new();
        self.reader().read_until(b'\n', &mut line)?;
        if !line.ends_with(b"\r\n") {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        line.truncate(line.len() - 2);
        Ok(line)
    }

    fn read_exact(&mut self, len: usize) -> std::io::Result<Vec<u8>> {
        let mut data = vec![0; len];
        self.reader().read_exact(&mut data)?;
        Ok(data)
    }
}

/// A server's connection state.
#[derive(Default)]
struct Link {
    stream: Option<Stream>,
    /// When the last connection failed: the server is skipped for
    /// `OPT_RETRY_TIMEOUT` seconds.
    failed_at: Option<Instant>,
}

/// A failed call: the result code.
type Failure = i64;

/// The state of a client, shared by the instances of a persistent id.
struct State {
    options: IndexMap<i64, Value>,
    /// Socket buffer sizes set by hand (else 0).
    socket_sizes: HashMap<i64, i64>,
    servers: Vec<Server>,
    links: Vec<Link>,
    code: i64,
}

impl State {
    fn new() -> Self {
        let mut options = IndexMap::new();
        options.insert(OPT_COMPRESSION, Value::Bool(true));
        options.insert(OPT_COMPRESSION_TYPE, Value::Int(2));
        options.insert(OPT_COMPRESSION_LEVEL, Value::Int(3));
        options.insert(OPT_PREFIX_KEY, Value::from(""));
        options.insert(OPT_SERIALIZER, Value::Int(SERIALIZER_PHP));
        options.insert(OPT_USER_FLAGS, Value::Int(-1));
        options.insert(OPT_STORE_RETRY_COUNT, Value::Int(0));
        options.insert(OPT_ITEM_SIZE_LIMIT, Value::Int(0));
        for &(option, value) in BEHAVIORS {
            options.insert(option, Value::Int(value));
        }
        Self {
            options,
            socket_sizes: HashMap::new(),
            servers: Vec::new(),
            links: Vec::new(),
            code: RES_SUCCESS,
        }
    }

    fn int(&self, option: i64) -> i64 {
        self.options
            .get(&option)
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
    }
}

/// `new \Memcached($persistentId)`: the instances of one persistent id
/// share their options, servers and connections.
#[expect(clippy::struct_excessive_bools, reason = "PHP's two questions")]
pub struct Memcached {
    state: Arc<Mutex<State>>,
    pristine: bool,
    persistent: bool,
}

impl std::fmt::Debug for Memcached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memcached").finish_non_exhaustive()
    }
}

/// A client's state, shared by the instances of a persistent id.
type SharedState = Arc<Mutex<State>>;

/// The persistent instances of this process, by id.
static PERSISTENT: LazyLock<Mutex<HashMap<Vec<u8>, SharedState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Memcached {
    /// `\Memcached::class`.
    pub const CLASS: &'static str = "Memcached";

    /// `new \Memcached($persistentId)`.
    pub fn new(persistent_id: Option<&[u8]>) -> Self {
        let Some(id) = persistent_id else {
            return Self {
                state: Arc::new(Mutex::new(State::new())),
                pristine: true,
                persistent: false,
            };
        };
        let mut persistent = lock(&PERSISTENT);
        if let Some(state) = persistent.get(id) {
            return Self {
                state: Arc::clone(state),
                pristine: false,
                persistent: true,
            };
        }
        let state = Arc::new(Mutex::new(State::new()));
        persistent.insert(id.to_vec(), Arc::clone(&state));
        Self {
            state,
            pristine: true,
            persistent: true,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// `isPristine()`: a new instance, not one of a persistent id seen
    /// before.
    pub const fn is_pristine(&self) -> bool {
        self.pristine
    }

    /// `isPersistent()`: an instance of a persistent id.
    pub const fn is_persistent(&self) -> bool {
        self.persistent
    }

    /// Whether a connection to a server is open.
    pub fn is_connected(&self) -> bool {
        self.state().links.iter().any(|link| link.stream.is_some())
    }

    /// `getOption($option)`; `false` for an unknown option.
    pub fn get_option(&self, option: i64) -> Value {
        let state = self.state();
        match option {
            OPT_LIBKETAMA_COMPATIBLE => Value::Int(i64::from(
                state.int(OPT_DISTRIBUTION) == DISTRIBUTION_CONSISTENT_WEIGHTED,
            )),
            OPT_SOCKET_SEND_SIZE | OPT_SOCKET_RECV_SIZE => {
                if state.servers.is_empty() {
                    Value::Null
                } else {
                    Value::Int(state.socket_sizes.get(&option).copied().unwrap_or(0))
                }
            }
            _ => state
                .options
                .get(&option)
                .cloned()
                .unwrap_or(Value::Bool(false)),
        }
    }

    /// `setOption($option, $value)`.
    ///
    /// # Errors
    ///
    /// The extension's warning when the option or its value is refused.
    pub fn set_option(&self, option: i64, value: &Value) -> Result<(), OptionError> {
        let mut state = self.state();
        let int = php2rs_compatibility_tools::value::ops::to_int(value);
        match option {
            OPT_COMPRESSION => {
                state.options.insert(option, Value::Bool(value.is_truthy()));
            }
            OPT_PREFIX_KEY => {
                let prefix = value.to_php_string().unwrap_or_default();
                state.options.insert(option, Value::String(prefix));
            }
            OPT_SERIALIZER => {
                if !matches!(
                    int,
                    SERIALIZER_PHP | SERIALIZER_JSON | SERIALIZER_JSON_ARRAY
                ) {
                    return Err(OptionError("invalid serializer provided".to_owned()));
                }
                state.options.insert(option, Value::Int(int));
            }
            OPT_COMPRESSION_TYPE
            | OPT_COMPRESSION_LEVEL
            | OPT_USER_FLAGS
            | OPT_STORE_RETRY_COUNT
            | OPT_ITEM_SIZE_LIMIT => {
                state.options.insert(option, Value::Int(int));
            }
            OPT_LIBKETAMA_COMPATIBLE => {
                let on = int != 0;
                let (distribution, hash) = if on {
                    (DISTRIBUTION_CONSISTENT_WEIGHTED, HASH_MD5)
                } else {
                    (DISTRIBUTION_MODULA, HASH_DEFAULT)
                };
                state
                    .options
                    .insert(OPT_DISTRIBUTION, Value::Int(distribution));
                state.options.insert(OPT_HASH, Value::Int(hash));
                state.options.insert(OPT_LIBKETAMA_HASH, Value::Int(hash));
            }
            OPT_HASH if !(0..=8).contains(&int) || int == HASH_HSIEH => {
                return Err(OptionError(
                    "error setting memcached option: INVALID ARGUMENTS".to_owned(),
                ));
            }
            OPT_SOCKET_SEND_SIZE | OPT_SOCKET_RECV_SIZE => {
                state.socket_sizes.insert(option, int);
            }
            _ if state.options.contains_key(&option) => {
                state.options.insert(option, Value::Int(int));
            }
            _ => {
                return Err(OptionError(
                    "error setting memcached option: INVALID ARGUMENTS".to_owned(),
                ));
            }
        }
        Ok(())
    }

    /// `setOptions($options)`: each option in turn; the first refusal is
    /// the warning (`Memcached::setOptions(): ...`), after the others are
    /// set.
    ///
    /// # Errors
    ///
    /// The first warning.
    pub fn set_options(&self, options: &[(i64, Value)]) -> Result<(), OptionError> {
        let mut first = None;
        for (option, value) in options {
            if let Err(error) = self.set_option(*option, value) {
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// `addServers($servers)`: `[$host, $port, $weight]` each.
    pub fn add_servers(&self, servers: &[Server]) -> bool {
        let mut state = self.state();
        for server in servers {
            state.servers.push(server.clone());
            state.links.push(Link::default());
        }
        true
    }

    /// `resetServerList()`.
    pub fn reset_server_list(&self) -> bool {
        let mut state = self.state();
        state.servers.clear();
        state.links.clear();
        true
    }

    /// `getServerList()`.
    pub fn get_server_list(&self) -> Vec<Server> {
        self.state()
            .servers
            .iter()
            .map(|server| Server {
                port: if server.is_socket() { 0 } else { server.port },
                ..server.clone()
            })
            .collect()
    }

    /// `getServerByKey($key)`: the server the key goes to, `None`
    /// (`false`) with no servers.
    pub fn get_server_by_key(&self, key: &[u8]) -> Option<Server> {
        let state = self.state();
        if key.is_empty() {
            return None;
        }
        let index = route(&state, key)?;
        let server = &state.servers[index];
        Some(Server {
            port: if server.is_socket() { 0 } else { server.port },
            ..server.clone()
        })
    }

    /// `getResultCode()`.
    pub fn get_result_code(&self) -> i64 {
        self.state().code
    }

    /// `getResultMessage()`.
    pub fn get_result_message(&self) -> &'static str {
        result_message(self.state().code)
    }

    /// `get($key)`: the value, `None` (`false`) on a miss or an error.
    pub fn get(&self, key: &[u8]) -> Option<Value> {
        let mut found = self.get_multi(&[key])?;
        let value = found.pop().map(|(_, value)| value);
        let mut state = self.state();
        if value.is_none() && state.code == RES_SUCCESS {
            state.code = RES_NOTFOUND;
        }
        value
    }

    /// `getMulti($keys)`: the values found, in the servers' order; `None`
    /// (`false`) on an error. The result code is `RES_NOTFOUND` when
    /// nothing was found.
    pub fn get_multi(&self, keys: &[&[u8]]) -> Option<Vec<(Vec<u8>, Value)>> {
        let mut state = self.state();
        let result = (|| {
            let groups = group(&state, keys)?;
            let mut found = Vec::new();
            for (server, keys) in groups {
                found.extend(fetch(&mut state, server, &keys)?);
            }
            Ok(found)
        })();
        match result {
            Ok(found) => {
                state.code = if found.is_empty() && !keys.is_empty() {
                    RES_NOTFOUND
                } else {
                    RES_SUCCESS
                };
                Some(found)
            }
            Err(code) => {
                state.code = code;
                None
            }
        }
    }

    /// `setMulti($items, $expiration)`.
    pub fn set_multi(&self, items: &[(&[u8], Value)], expiration: i64) -> bool {
        let mut state = self.state();
        let mut code = RES_SUCCESS;
        for (key, value) in items {
            let result = (|| {
                let server = server_of(&state, key)?;
                store(&mut state, server, key, value, expiration)
            })();
            if let Err(failure) = result {
                code = failure;
            }
        }
        state.code = code;
        code == RES_SUCCESS
    }

    /// `deleteMulti($keys)`: `true` or the result code of each key.
    pub fn delete_multi(&self, keys: &[&[u8]]) -> Vec<(Vec<u8>, Deleted)> {
        let mut state = self.state();
        let mut results = Vec::new();
        let mut code = RES_SUCCESS;
        for key in keys {
            let result = (|| {
                let server = server_of(&state, key)?;
                delete(&mut state, server, key)
            })();
            code = result.err().unwrap_or(RES_SUCCESS);
            results.push((
                key.to_vec(),
                if code == RES_SUCCESS {
                    Deleted::Yes
                } else {
                    Deleted::Code(code)
                },
            ));
        }
        state.code = code;
        results
    }

    /// `flush()`.
    pub fn flush(&self) -> bool {
        let mut state = self.state();
        if state.servers.is_empty() {
            state.code = RES_NO_SERVERS;
            return false;
        }
        let mut code = RES_SUCCESS;
        for server in 0..state.servers.len() {
            if let Err(failure) = flush_server(&mut state, server) {
                code = failure;
            }
        }
        state.code = code;
        code == RES_SUCCESS
    }

    /// `get($key, null, Memcached::GET_EXTENDED)`: the value and its CAS
    /// value, `None` (`false`) on a miss or an error.
    pub fn get_extended(&self, key: &[u8]) -> Option<(Value, u64)> {
        let mut state = self.state();
        let result = (|| {
            let server = server_of(&state, key)?;
            fetch_cas(&mut state, server, &[key], true)
        })();
        let found = match result {
            Ok(mut found) => found.pop(),
            Err(code) => {
                state.code = code;
                return None;
            }
        };
        state.code = if found.is_some() {
            RES_SUCCESS
        } else {
            RES_NOTFOUND
        };
        found.map(|(_, value, cas)| (value, cas))
    }

    /// `add($key, $value, $expiration)`: stores the value only when the
    /// key does not exist (`RES_NOTSTORED` otherwise, `RES_DATA_EXISTS` with
    /// the binary protocol).
    pub fn add(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.store_one(key, value, expiration, StoreMode::Add)
    }

    /// `replace($key, $value, $expiration)`: stores the value only when the
    /// key exists (`RES_NOTSTORED` otherwise, `RES_NOTFOUND` with the binary
    /// protocol).
    pub fn replace(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.store_one(key, value, expiration, StoreMode::Replace)
    }

    /// `cas($casToken, $key, $value, $expiration)`: stores the value only
    /// when the key's CAS value is still `cas_token` (`RES_DATA_EXISTS`
    /// otherwise, `RES_NOTFOUND` without the key).
    pub fn cas(&self, cas_token: u64, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.store_one(key, value, expiration, StoreMode::Cas(cas_token))
    }

    /// `set($key, $value, $expiration)`.
    pub fn set(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.store_one(key, value, expiration, StoreMode::Set)
    }

    /// `touch($key, $expiration)`: a new expiration time for the key
    /// (`RES_NOTFOUND` without it).
    pub fn touch(&self, key: &[u8], expiration: i64) -> bool {
        let mut state = self.state();
        let result = (|| {
            let server = server_of(&state, key)?;
            touch(&mut state, server, key, expiration)
        })();
        state.code = result.err().unwrap_or(RES_SUCCESS);
        state.code == RES_SUCCESS
    }

    /// `quit()`: closes the connections to the servers.
    pub fn quit(&self) -> bool {
        let mut state = self.state();
        for link in &mut state.links {
            link.stream = None;
        }
        state.code = RES_SUCCESS;
        true
    }

    /// `delete($key)`.
    pub fn delete(&self, key: &[u8]) -> bool {
        let mut state = self.state();
        let result = (|| {
            let server = server_of(&state, key)?;
            delete(&mut state, server, key)
        })();
        state.code = result.err().unwrap_or(RES_SUCCESS);
        state.code == RES_SUCCESS
    }

    fn store_one(&self, key: &[u8], value: &Value, expiration: i64, mode: StoreMode) -> bool {
        let mut state = self.state();
        let result = (|| {
            let server = server_of(&state, key)?;
            store_as(&mut state, server, key, value, expiration, mode)
        })();
        state.code = result.err().unwrap_or(RES_SUCCESS);
        state.code == RES_SUCCESS
    }
}

/// The key as sent: the prefix and the key, checked as libmemcached
/// checks it (250 bytes at most; no space or control byte with the text
/// protocol).
fn wire_key(state: &State, key: &[u8]) -> Result<Vec<u8>, Failure> {
    let prefix = state
        .options
        .get(&OPT_PREFIX_KEY)
        .and_then(Value::to_php_string)
        .unwrap_or_default();
    let full = [prefix.as_bytes(), key].concat();
    let binary = state.int(OPT_BINARY_PROTOCOL) != 0;
    if key.is_empty()
        || full.len() > 250
        || (!binary && full.iter().any(|&b| b <= b' ' || b == 0x7f))
    {
        return Err(RES_BAD_KEY_PROVIDED);
    }
    Ok(full)
}

/// The server a key goes to.
fn server_of(state: &State, key: &[u8]) -> Result<usize, Failure> {
    wire_key(state, key)?;
    route(state, key).ok_or(RES_NO_SERVERS)
}

/// The keys of each server, in the servers' order.
/// The keys of a server.
type ServerKeys<'a> = (usize, Vec<&'a [u8]>);

fn group<'a>(state: &State, keys: &[&'a [u8]]) -> Result<Vec<ServerKeys<'a>>, Failure> {
    let mut groups: IndexMap<usize, Vec<&'a [u8]>> = IndexMap::new();
    for key in keys {
        groups.entry(server_of(state, key)?).or_default().push(key);
    }
    groups.sort_keys();
    Ok(groups.into_iter().collect())
}

/// libhashkit's default hash (Jenkins' one-at-a-time).
fn one_at_a_time(key: &[u8]) -> u32 {
    let mut value: u32 = 0;
    for &byte in key {
        value = value.wrapping_add(u32::from(byte));
        value = value.wrapping_add(value << 10);
        value ^= value >> 6;
    }
    value = value.wrapping_add(value << 3);
    value ^= value >> 11;
    value.wrapping_add(value << 15)
}

/// libhashkit's MD5 hash: the digest's first 4 bytes, little-endian
/// (`ketama_server_hash()` takes the 4 bytes at `alignment * 4`).
fn md5_hash(key: &[u8], alignment: usize) -> u32 {
    use md5::Digest as _;
    let digest = md5::Md5::digest(key);
    let at = alignment * 4;
    u32::from_le_bytes([digest[at], digest[at + 1], digest[at + 2], digest[at + 3]])
}

/// The hash of `OPT_HASH` (MD5 or the default).
fn hash(state: &State, key: &[u8]) -> u32 {
    if state.int(OPT_HASH) == HASH_MD5 {
        md5_hash(key, 0)
    } else {
        one_at_a_time(key)
    }
}

/// The server of a key: libketama's continuum for the consistent
/// distributions, else the hash modulo the server count.
fn route(state: &State, key: &[u8]) -> Option<usize> {
    let count = state.servers.len();
    match count {
        0 => return None,
        1 => return Some(0),
        _ => {}
    }
    let distribution = state.int(OPT_DISTRIBUTION);
    if distribution != DISTRIBUTION_CONSISTENT && distribution != DISTRIBUTION_CONSISTENT_WEIGHTED {
        return Some(hash(state, key) as usize % count);
    }
    let continuum = continuum(state, distribution == DISTRIBUTION_CONSISTENT_WEIGHTED);
    let value = hash(state, key);
    let at = continuum.partition_point(|&(point, _)| point < value);
    continuum
        .get(at)
        .or_else(|| continuum.first())
        .map(|&(_, server)| server)
}

/// libmemcached's continuum: points of each server (160 shared by weight
/// for the weighted distribution, 4 per MD5 digest; else 100 per server,
/// one per hash), sorted.
fn continuum(state: &State, weighted: bool) -> Vec<(u32, usize)> {
    let weights: Vec<u64> = state
        .servers
        .iter()
        .map(|server| server.weight.max(1).unsigned_abs())
        .collect();
    let total: u64 = weights.iter().sum();
    let live = state.servers.len();
    let mut points = Vec::new();
    for (index, server) in state.servers.iter().enumerate() {
        let (per_server, per_hash) = if weighted {
            #[expect(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "libmemcached's floating point share of the 160 points"
            )]
            let share = ((weights[index] as f64 / total as f64) * 40.0 * live as f64
                + 0.000_000_000_1)
                .floor() as usize;
            (share * 4, 4)
        } else {
            (100, 1)
        };
        let host = String::from_utf8_lossy(&server.host);
        for pointer in 0..per_server / per_hash {
            let sort_host = if server.port == 11211 {
                format!("{host}-{pointer}")
            } else {
                format!(
                    "{host}:{}-{pointer}",
                    if server.is_socket() { 0 } else { server.port }
                )
            };
            if weighted {
                for alignment in 0..per_hash {
                    points.push((md5_hash(sort_host.as_bytes(), alignment), index));
                }
            } else {
                points.push((hash(state, sort_host.as_bytes()), index));
            }
        }
    }
    points.sort_by_key(|&(point, _)| point);
    points
}

/// The open connection to a server, connecting first: a server that
/// failed less than `OPT_RETRY_TIMEOUT` seconds ago is skipped.
fn connect(state: &mut State, server: usize) -> Result<&mut Stream, Failure> {
    let retry = Duration::from_secs(state.int(OPT_RETRY_TIMEOUT).max(0).unsigned_abs());
    let connect_timeout =
        Duration::from_millis(state.int(OPT_CONNECT_TIMEOUT).max(1).unsigned_abs());
    let poll_timeout = Duration::from_millis(state.int(OPT_POLL_TIMEOUT).max(1).unsigned_abs());
    let target = state.servers[server].clone();
    let link = &mut state.links[server];
    if link.stream.is_none() {
        if link.failed_at.is_some_and(|at| at.elapsed() < retry) {
            return Err(RES_SERVER_TEMPORARILY_DISABLED);
        }
        let Ok(stream) = open(&target, connect_timeout, poll_timeout) else {
            link.failed_at = Some(Instant::now());
            return Err(RES_CONNECTION_FAILURE);
        };
        link.stream = Some(stream);
        link.failed_at = None;
    }
    link.stream.as_mut().ok_or(RES_CONNECTION_FAILURE)
}

fn open(server: &Server, connect_timeout: Duration, timeout: Duration) -> std::io::Result<Stream> {
    if server.is_socket() {
        #[cfg(unix)]
        {
            let path = php2rs_compatibility_tools::value::path::to_path(&server.host)
                .ok_or(std::io::ErrorKind::InvalidInput)?;
            let stream = std::os::unix::net::UnixStream::connect(path)?;
            stream.set_read_timeout(Some(timeout))?;
            stream.set_write_timeout(Some(timeout))?;
            return Ok(Stream::Unix(BufReader::new(stream)));
        }
        #[cfg(not(unix))]
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    let host = String::from_utf8_lossy(&server.host);
    let port = u16::try_from(server.port).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    let mut last = std::io::Error::from(std::io::ErrorKind::NotFound);
    for address in std::net::ToSocketAddrs::to_socket_addrs(&(host.as_ref(), port))? {
        match TcpStream::connect_timeout(&address, connect_timeout) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(timeout))?;
                stream.set_write_timeout(Some(timeout))?;
                return Ok(Stream::Tcp(BufReader::new(stream)));
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Runs a request on a server's connection; an I/O error closes it and
/// is a connection failure.
fn exchange<T>(
    state: &mut State,
    server: usize,
    request: impl FnOnce(&mut Stream, bool) -> std::io::Result<Result<T, Failure>>,
) -> Result<T, Failure> {
    let binary = state.int(OPT_BINARY_PROTOCOL) != 0;
    let stream = connect(state, server)?;
    if let Ok(result) = request(stream, binary) {
        return result;
    }
    let link = &mut state.links[server];
    link.stream = None;
    link.failed_at = Some(Instant::now());
    Err(RES_CONNECTION_FAILURE)
}

const MAGIC_REQUEST: u8 = 0x80;
const OP_GET_KQ: u8 = 0x0d;
const OP_NOOP: u8 = 0x0a;
const OP_SET: u8 = 0x01;
const OP_ADD: u8 = 0x02;
const OP_REPLACE: u8 = 0x03;
const OP_DELETE: u8 = 0x04;
const OP_FLUSH: u8 = 0x08;
const OP_TOUCH: u8 = 0x1c;

/// A binary protocol request.
fn binary_request(opcode: u8, extras: &[u8], key: &[u8], value: &[u8]) -> Vec<u8> {
    binary_request_cas(opcode, extras, key, value, 0)
}

/// A binary protocol request with a CAS value.
fn binary_request_cas(opcode: u8, extras: &[u8], key: &[u8], value: &[u8], cas: u64) -> Vec<u8> {
    let body = extras.len() + key.len() + value.len();
    let mut packet = Vec::with_capacity(24 + body);
    packet.push(MAGIC_REQUEST);
    packet.push(opcode);
    packet.extend_from_slice(&u16::try_from(key.len()).unwrap_or(u16::MAX).to_be_bytes());
    packet.push(u8::try_from(extras.len()).unwrap_or(u8::MAX));
    packet.extend_from_slice(&[0, 0, 0]);
    packet.extend_from_slice(&u32::try_from(body).unwrap_or(u32::MAX).to_be_bytes());
    packet.extend_from_slice(&[0; 4]);
    packet.extend_from_slice(&cas.to_be_bytes());
    packet.extend_from_slice(extras);
    packet.extend_from_slice(key);
    packet.extend_from_slice(value);
    packet
}

/// A binary protocol response: opcode, status, extras, key, value.
struct Response {
    opcode: u8,
    status: u16,
    cas: u64,
    extras: Vec<u8>,
    key: Vec<u8>,
    value: Vec<u8>,
}

fn binary_response(stream: &mut Stream) -> std::io::Result<Response> {
    let header = stream.read_exact(24)?;
    let key_len = usize::from(u16::from_be_bytes([header[2], header[3]]));
    let extras_len = usize::from(header[4]);
    let status = u16::from_be_bytes([header[6], header[7]]);
    let body = u32::from_be_bytes([header[8], header[9], header[10], header[11]]) as usize;
    let mut data = stream.read_exact(body)?;
    if extras_len + key_len > data.len() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let value = data.split_off(extras_len + key_len);
    let key = data.split_off(extras_len);
    let mut cas = [0; 8];
    cas.copy_from_slice(&header[16..24]);
    Ok(Response {
        opcode: header[1],
        status,
        cas: u64::from_be_bytes(cas),
        extras: data,
        key,
        value,
    })
}

/// The prefix to take off the keys of a reply.
fn prefix(state: &State) -> Vec<u8> {
    state
        .options
        .get(&OPT_PREFIX_KEY)
        .and_then(Value::to_php_string)
        .map_or_else(Vec::new, |p| p.as_bytes().to_vec())
}

/// Fetches keys of one server.
fn fetch(
    state: &mut State,
    server: usize,
    keys: &[&[u8]],
) -> Result<Vec<(Vec<u8>, Value)>, Failure> {
    Ok(fetch_cas(state, server, keys, false)?
        .into_iter()
        .map(|(key, value, _)| (key, value))
        .collect())
}

/// A key found, its value and its CAS value.
type Fetched = (Vec<u8>, Value, u64);

/// Fetches keys of one server, with their CAS values (`gets` in the text
/// protocol when `with_cas` is set, as libmemcached does with
/// `MEMCACHED_BEHAVIOR_SUPPORT_CAS`).
fn fetch_cas(
    state: &mut State,
    server: usize,
    keys: &[&[u8]],
    with_cas: bool,
) -> Result<Vec<Fetched>, Failure> {
    let wire: Vec<Vec<u8>> = keys
        .iter()
        .map(|key| wire_key(state, key))
        .collect::<Result<_, _>>()?;
    let prefix = prefix(state);
    let raw = exchange(state, server, |stream, binary| {
        let mut found = Vec::new();
        if binary {
            let mut request = Vec::new();
            for key in &wire {
                request.extend(binary_request(OP_GET_KQ, &[], key, &[]));
            }
            request.extend(binary_request(OP_NOOP, &[], &[], &[]));
            stream.write_all(&request)?;
            loop {
                let response = binary_response(stream)?;
                if response.opcode == OP_NOOP {
                    break;
                }
                if response.status == 0 && response.extras.len() >= 4 {
                    let flags = u32::from_be_bytes([
                        response.extras[0],
                        response.extras[1],
                        response.extras[2],
                        response.extras[3],
                    ]);
                    found.push((response.key, flags, response.value, response.cas));
                }
            }
        } else {
            let mut request = if with_cas {
                b"gets".to_vec()
            } else {
                b"get".to_vec()
            };
            for key in &wire {
                request.push(b' ');
                request.extend_from_slice(key);
            }
            request.extend_from_slice(b"\r\n");
            stream.write_all(&request)?;
            loop {
                let line = stream.read_line()?;
                if line == b"END" {
                    break;
                }
                let mut parts = line.split(|&b| b == b' ');
                let (Some(b"VALUE"), Some(key), Some(flags), Some(len)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    return Ok(Err(RES_FAILURE));
                };
                let cas: u64 = parts
                    .next()
                    .and_then(|c| std::str::from_utf8(c).ok())
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(0);
                let flags: u32 = std::str::from_utf8(flags)
                    .ok()
                    .and_then(|f| f.parse().ok())
                    .unwrap_or(0);
                let len: usize = std::str::from_utf8(len)
                    .ok()
                    .and_then(|l| l.parse().ok())
                    .ok_or(std::io::ErrorKind::InvalidData)?;
                let mut data = stream.read_exact(len + 2)?;
                data.truncate(len);
                found.push((key.to_vec(), flags, data, cas));
            }
        }
        Ok(Ok(found))
    })?;
    let mut values = Vec::new();
    for (key, flags, data, cas) in raw {
        let key = key.strip_prefix(prefix.as_slice()).unwrap_or(&key).to_vec();
        if let Some(value) = decode(flags, &data) {
            values.push((key, value, cas));
        }
    }
    Ok(values)
}

/// The flags' value types (low 4 bits) and compression bits.
const TYPE_STRING: u32 = 0;
const TYPE_LONG: u32 = 1;
const TYPE_DOUBLE: u32 = 2;
const TYPE_BOOL: u32 = 3;
const TYPE_SERIALIZED: u32 = 4;
const COMPRESSED: u32 = 1 << 4;
const COMPRESSED_ZLIB: u32 = 1 << 5;
const COMPRESSED_FASTLZ: u32 = 1 << 6;

/// A stored value back: decompressed, then by its type. `None` when it
/// cannot be read.
fn decode(flags: u32, data: &[u8]) -> Option<Value> {
    let bytes = if flags & COMPRESSED == 0 {
        data.to_vec()
    } else {
        let (length, payload) = data.split_first_chunk::<4>()?;
        let length = u32::from_le_bytes(*length) as usize;
        let bytes = if flags & COMPRESSED_FASTLZ != 0 {
            fastlz::decompress(payload, length)?
        } else if flags & COMPRESSED_ZLIB != 0 {
            let mut out = Vec::with_capacity(length);
            flate2::read::ZlibDecoder::new(payload)
                .take(length as u64)
                .read_to_end(&mut out)
                .ok()?;
            out
        } else {
            return None;
        };
        (bytes.len() == length).then_some(bytes)?
    };
    let text = || std::str::from_utf8(&bytes).ok();
    Some(match flags & 0xf {
        TYPE_LONG => Value::Int(text()?.parse().ok()?),
        TYPE_DOUBLE => Value::Float(text()?.parse().ok()?),
        TYPE_BOOL => Value::Bool(bytes == b"1"),
        TYPE_SERIALIZED => DefaultMarshaller::new(None, false)
            .ok()?
            .unmarshall(&bytes)
            .ok()?,
        _ => Value::String(PhpString::from(bytes)),
    })
}

/// A value as stored: its bytes and flags, compressed when it has 2,000
/// bytes or more and compression saves a quarter of it.
fn encode(state: &State, value: &Value) -> (Vec<u8>, u32) {
    let (bytes, kind) = match value {
        Value::String(s) => (s.as_bytes().to_vec(), TYPE_STRING),
        Value::Int(i) => (i.to_string().into_bytes(), TYPE_LONG),
        Value::Float(f) => (
            php2rs_compatibility_tools::value::numeric::serialize_float(*f).into_bytes(),
            TYPE_DOUBLE,
        ),
        Value::Bool(b) => (if *b { b"1".to_vec() } else { Vec::new() }, TYPE_BOOL),
        other => (
            php2rs_compatibility_tools::value::serialize::serialize(other)
                .as_bytes()
                .to_vec(),
            TYPE_SERIALIZED,
        ),
    };
    let compression = state
        .options
        .get(&OPT_COMPRESSION)
        .is_some_and(Value::is_truthy);
    if !compression || bytes.len() < 2000 {
        return (bytes, kind);
    }
    let (payload, method) = if state.int(OPT_COMPRESSION_TYPE) == COMPRESSION_ZLIB {
        let level = u32::try_from(state.int(OPT_COMPRESSION_LEVEL).clamp(0, 9)).unwrap_or(6);
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
        if encoder.write_all(&bytes).is_err() {
            return (bytes, kind);
        }
        match encoder.finish() {
            Ok(payload) => (payload, COMPRESSED_ZLIB),
            Err(_) => return (bytes, kind),
        }
    } else {
        (fastlz::compress(&bytes), COMPRESSED_FASTLZ)
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "the extension's compression factor is a float"
    )]
    let saves = (payload.len() as f64) * 1.3 < bytes.len() as f64;
    if !saves {
        return (bytes, kind);
    }
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let mut data = length.to_le_bytes().to_vec();
    data.extend_from_slice(&payload);
    (data, kind | COMPRESSED | method)
}

/// How a value is stored: `set`, `add` (only a new key) or `cas` (only
/// when the CAS value still matches).
#[derive(Clone, Copy)]
enum StoreMode {
    Set,
    Add,
    Replace,
    Cas(u64),
}

fn store(
    state: &mut State,
    server: usize,
    key: &[u8],
    value: &Value,
    expiration: i64,
) -> Result<(), Failure> {
    store_as(state, server, key, value, expiration, StoreMode::Set)
}

fn store_as(
    state: &mut State,
    server: usize,
    key: &[u8],
    value: &Value,
    expiration: i64,
    mode: StoreMode,
) -> Result<(), Failure> {
    let wire = wire_key(state, key)?;
    let (data, flags) = encode(state, value);
    let expiration = u32::try_from(expiration).unwrap_or(0);
    exchange(state, server, |stream, binary| {
        if binary {
            let mut extras = flags.to_be_bytes().to_vec();
            extras.extend_from_slice(&expiration.to_be_bytes());
            let (opcode, cas) = match mode {
                StoreMode::Set => (OP_SET, 0),
                StoreMode::Add => (OP_ADD, 0),
                StoreMode::Replace => (OP_REPLACE, 0),
                StoreMode::Cas(cas) => (OP_SET, cas),
            };
            stream.write_all(&binary_request_cas(opcode, &extras, &wire, &data, cas))?;
            let response = binary_response(stream)?;
            return Ok(match (response.status, mode) {
                (0, _) => Ok(()),
                (1, _) => Err(RES_NOTFOUND),
                (2, _) => Err(RES_DATA_EXISTS),
                (3, _) => Err(RES_E2BIG),
                _ => Err(RES_FAILURE),
            });
        }
        let mut request = match mode {
            StoreMode::Set => b"set ".to_vec(),
            StoreMode::Add => b"add ".to_vec(),
            StoreMode::Replace => b"replace ".to_vec(),
            StoreMode::Cas(_) => b"cas ".to_vec(),
        };
        request.extend_from_slice(&wire);
        request.extend_from_slice(format!(" {flags} {expiration} {}", data.len()).as_bytes());
        if let StoreMode::Cas(cas) = mode {
            request.extend_from_slice(format!(" {cas}").as_bytes());
        }
        request.extend_from_slice(b"\r\n");
        request.extend_from_slice(&data);
        request.extend_from_slice(b"\r\n");
        stream.write_all(&request)?;
        let line = stream.read_line()?;
        Ok(match line.as_slice() {
            b"STORED" => Ok(()),
            b"NOT_STORED" => Err(RES_NOTSTORED),
            b"EXISTS" => Err(RES_DATA_EXISTS),
            b"NOT_FOUND" => Err(RES_NOTFOUND),
            line if line.starts_with(b"SERVER_ERROR object too large") => Err(RES_E2BIG),
            _ => Err(RES_FAILURE),
        })
    })
}

fn delete(state: &mut State, server: usize, key: &[u8]) -> Result<(), Failure> {
    let wire = wire_key(state, key)?;
    exchange(state, server, |stream, binary| {
        if binary {
            stream.write_all(&binary_request(OP_DELETE, &[], &wire, &[]))?;
            let response = binary_response(stream)?;
            return Ok(match response.status {
                0 => Ok(()),
                1 => Err(RES_NOTFOUND),
                _ => Err(RES_FAILURE),
            });
        }
        let mut request = b"delete ".to_vec();
        request.extend_from_slice(&wire);
        request.extend_from_slice(b"\r\n");
        stream.write_all(&request)?;
        let line = stream.read_line()?;
        Ok(match line.as_slice() {
            b"DELETED" => Ok(()),
            b"NOT_FOUND" => Err(RES_NOTFOUND),
            _ => Err(RES_FAILURE),
        })
    })
}

fn touch(state: &mut State, server: usize, key: &[u8], expiration: i64) -> Result<(), Failure> {
    let wire = wire_key(state, key)?;
    let expiration = u32::try_from(expiration).unwrap_or(0);
    exchange(state, server, |stream, binary| {
        if binary {
            let extras = expiration.to_be_bytes();
            stream.write_all(&binary_request(OP_TOUCH, &extras, &wire, &[]))?;
            let response = binary_response(stream)?;
            return Ok(match response.status {
                0 => Ok(()),
                1 => Err(RES_NOTFOUND),
                _ => Err(RES_FAILURE),
            });
        }
        let mut request = b"touch ".to_vec();
        request.extend_from_slice(&wire);
        request.extend_from_slice(format!(" {expiration}\r\n").as_bytes());
        stream.write_all(&request)?;
        let line = stream.read_line()?;
        Ok(match line.as_slice() {
            b"TOUCHED" => Ok(()),
            b"NOT_FOUND" => Err(RES_NOTFOUND),
            _ => Err(RES_FAILURE),
        })
    })
}

fn flush_server(state: &mut State, server: usize) -> Result<(), Failure> {
    exchange(state, server, |stream, binary| {
        if binary {
            stream.write_all(&binary_request(OP_FLUSH, &[], &[], &[]))?;
            let response = binary_response(stream)?;
            return Ok(if response.status == 0 {
                Ok(())
            } else {
                Err(RES_FAILURE)
            });
        }
        stream.write_all(b"flush_all\r\n")?;
        Ok(if stream.read_line()? == b"OK" {
            Ok(())
        } else {
            Err(RES_FAILURE)
        })
    })
}

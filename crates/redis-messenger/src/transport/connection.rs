//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\Connection.php.
//!
//! A Redis connection: a stream read by a consumer group, and a sorted set
//! (`<stream>__queue`) for the delayed messages. Upstream keeps the
//! closure that creates the client; here it is an [`Initializer`], whose
//! fields are the closure's variables. The client is a [`RedisClient`].
//! ext-redis is always loaded and Relay never is, as in a PHP install
//! with ext-redis only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/Connection.php

use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::json::{self, decode_assoc};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, WrappedList,
};

use super::php_redis::{self, PhpRedis, PhpRedisCluster};
use super::redis_client::{AddCommand, Client, ConnectArgs, OPT_SERIALIZER, is_redis_exception};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

/// The class name, as `Connection::class`.
pub const CLASS: &str = "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\Connection";

/// Bounds what a pipeline buffers and what a connection broken during its
/// round trip leaves unknown.
const MAX_PIPELINE_COMMANDS: usize = 1000;
const MAX_PIPELINE_SIZE: usize = 1_048_576;
const LISTING_BATCH_SIZE: i64 = 100;
const PENDING_PAGE_SIZE: usize = 100;

/// `DEFAULT_OPTIONS`, in upstream's order.
fn default_options() -> Vec<(&'static str, Value)> {
    vec![
        ("host", Value::from("127.0.0.1")),
        ("port", Value::Int(6379)),
        ("stream", Value::from("messages")),
        ("group", Value::from("symfony")),
        ("consumer", Value::from("consumer")),
        ("auto_setup", Value::Bool(true)),
        ("delete_after_ack", Value::Bool(true)),
        ("delete_after_reject", Value::Bool(true)),
        // any value higher than 0 defines an approximate maximum number of stream entries
        ("stream_max_entries", Value::Int(0)),
        ("dbindex", Value::Int(0)),
        // Timeout before redeliver messages still in pending state (seconds)
        ("redeliver_timeout", Value::Int(3600)),
        // Interval by which pending/abandoned messages should be checked
        ("claim_interval", Value::Int(60000)),
        ("lazy", Value::Bool(false)),
        ("auth", Value::Null),
        // see \Redis::SERIALIZER_NONE: another serializer makes the extension unserialize every field of the entries it reads
        ("serializer", Value::Int(0)),
        // String, master to look for (optional, default is NULL meaning Sentinel support is disabled)
        ("sentinel", Value::Null),
        // Float, value in seconds (optional, default is 0 meaning unlimited)
        ("timeout", Value::Float(0.0)),
        //  Float, value in seconds (optional, default is 0 meaning unlimited)
        ("read_timeout", Value::Float(0.0)),
        //  Int, value in milliseconds (optional, default is 0)
        ("retry_interval", Value::Int(0)),
        // String, persistent connection id (optional, default is NULL meaning not persistent)
        ("persistent_id", Value::Null),
        // see https://php.net/context.ssl
        ("ssl", Value::Null),
        // force use of cluster
        ("cluster", Value::Bool(false)),
    ]
}

/// `CLAIM_DELAYED_MESSAGE_SCRIPT`.
const CLAIM_DELAYED_MESSAGE_SCRIPT: &str = "local message = redis.call('ZRANGEBYSCORE', KEYS[1], '-inf', ARGV[1], 'WITHSCORES', 'LIMIT', 0, 1)
if message[1] then
    redis.call('ZADD', KEYS[1], 'XX', ARGV[2], message[1])
end
return message";

/// `CLAIM_HELD_MESSAGE_SCRIPT`: claims a pending message only if the
/// consumer still owns it. `replicate_commands()` allows the write after
/// `XPENDING` on Redis < 7.0 with "lua-replicate-commands no".
const CLAIM_HELD_MESSAGE_SCRIPT: &str = "redis.replicate_commands()
if redis.call('XPENDING', KEYS[1], ARGV[1], ARGV[3], ARGV[3], 1, ARGV[2])[1] then
    return redis.call('XCLAIM', KEYS[1], ARGV[1], ARGV[2], 0, ARGV[3], unpack(ARGV, 4))
end
return {}";

/// The SSL context options that upstream reads as booleans.
const BOOLEAN_SSL_OPTIONS: [&str; 7] = [
    "allow_self_signed",
    "capture_peer_cert",
    "capture_peer_cert_chain",
    "disable_compression",
    "SNI_enabled",
    "verify_peer",
    "verify_peer_name",
];

fn transport(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message).into_throwable()
}

fn transport_from(e: Throwable) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, e.message())
        .with_previous(e)
        .into_throwable()
}

fn invalid_argument(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

fn logic(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::Logic, message).into_throwable()
}

fn type_error(message: String) -> Throwable {
    Arc::new(Thrown::new("TypeError", message, 0))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `$array[$key] ?? null`.
fn get_or_null(array: &PhpArray, key: &str) -> Value {
    get(array, key).cloned().unwrap_or(Value::Null)
}

/// `isset($array[$key])`.
fn is_set(array: &PhpArray, key: &str) -> bool {
    get(array, key).is_some_and(|v| !matches!(v, Value::Null))
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// `microtime(true)`.
fn microtime() -> f64 {
    php2rs_compatibility_tools::value::clock::microtime()
}

/// `microtime()`: the milliseconds (three digits) and the seconds.
fn microtime_parts() -> (String, i64) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = i64::try_from(now.as_secs()).unwrap_or(i64::MAX);
    (format!("{:03}", now.subsec_millis()), seconds)
}

/// `filter_var($value, $filter, FILTER_NULL_ON_FAILURE)`, `None` for
/// `null`.
fn filter(value: &Value, filter: i64) -> Option<Value> {
    filter_var(value, filter, &Value::Int(FILTER_NULL_ON_FAILURE))
        .ok()
        .filter(|v| !matches!(v, Value::Null))
}

/// `filter_var($value, FILTER_VALIDATE_FLOAT, FILTER_NULL_ON_FAILURE)`,
/// `None` on failure. The compat `filter_var` has no float filter: a
/// float stays, an int widens, `true` is `1.0`, and a string must be a
/// numeric string after trimming.
fn validate_float(value: &Value) -> Option<Value> {
    match value {
        Value::Float(f) => Some(Value::Float(*f)),
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP widens int to float the same way"
        )]
        Value::Int(i) => Some(Value::Float(*i as f64)),
        Value::Bool(true) => Some(Value::Float(1.0)),
        Value::String(s) => match php2rs_compatibility_tools::value::numeric::numeric_value(
            s.as_bytes().trim_ascii(),
        )? {
            php2rs_compatibility_tools::value::Number::Int(i) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "PHP widens int to float the same way"
                )]
                let f = i as f64;
                Some(Value::Float(f))
            }
            php2rs_compatibility_tools::value::Number::Float(f) => Some(Value::Float(f)),
        },
        _ => None,
    }
}

/// `filter_var($value, FILTER_VALIDATE_BOOL)`.
fn validate_bool(value: &Value) -> bool {
    filter_var(value, FILTER_VALIDATE_BOOL, &Value::Null).is_ok_and(|v| v.is_truthy())
}

/// `array_merge($a, $b)`.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in a.iter().chain(b.iter()) {
        match k {
            Key::Int(_) => {
                let _ = out.push(v.clone());
            }
            Key::Str(_) => out.insert(k.clone(), v.clone()),
        }
    }
    out
}

/// `parse_str($string, $result)`.
fn parse_str(string: &Value) -> PhpArray {
    php2rs_compatibility_tools::value::vars::parse_str(string_of(string).as_bytes())
}

/// The variables of the closure that creates the client (upstream's
/// `$redisInitializer`).
#[derive(Clone)]
pub enum Initializer {
    /// `initializeRedisCluster($redis, $hosts, $auth, $options)`.
    Cluster {
        redis: Option<Client>,
        /// `$hosts`.
        hosts: Value,
        /// `$auth`.
        auth: Value,
        /// `$options`.
        options: PhpArray,
    },
    /// The Redis Sentinel lookup, then `initializeRedis()`.
    Redis {
        redis: Option<Client>,
        /// `$sentinelMaster`.
        sentinel_master: Value,
        /// `$host`.
        host: Value,
        /// `$port`.
        port: Value,
        /// `$options`.
        options: PhpArray,
        /// `$auth`.
        auth: Value,
        /// `$sentinelAuth`.
        sentinel_auth: Value,
    },
}

impl std::fmt::Debug for Initializer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cluster { hosts, .. } => f
                .debug_struct("Cluster")
                .field("hosts", hosts)
                .finish_non_exhaustive(),
            Self::Redis {
                sentinel_master,
                host,
                port,
                ..
            } => f
                .debug_struct("Redis")
                .field("sentinel_master", sentinel_master)
                .field("host", host)
                .field("port", port)
                .finish_non_exhaustive(),
        }
    }
}

impl Initializer {
    /// Calls the closure.
    fn call(&self) -> Result<Client> {
        match self {
            Self::Cluster {
                redis,
                hosts,
                auth,
                options,
            } => Connection::initialize_redis_cluster(redis.clone(), hosts, auth, options),
            Self::Redis {
                redis,
                sentinel_master,
                host,
                port,
                options,
                auth,
                sentinel_auth,
            } => {
                let mut host = host.clone();
                let mut port = port.clone();
                if !matches!(sentinel_master, Value::Null) {
                    (host, port) =
                        sentinel_lookup(sentinel_master, &host, &port, options, sentinel_auth)?;
                }
                let redis = redis
                    .clone()
                    .unwrap_or_else(|| Arc::new(PhpRedis::new()) as Client);
                Connection::initialize_redis(
                    redis,
                    &string_of(&host),
                    php2rs_compatibility_tools::value::ops::to_int(&port),
                    auth,
                    options,
                )
            }
        }
    }
}

/// The Redis Sentinel loop of the initializer: the master's host and port.
fn sentinel_lookup(
    sentinel_master: &Value,
    host: &Value,
    port: &Value,
    options: &PhpArray,
    sentinel_auth: &Value,
) -> Result<(Value, Value)> {
    let hosts: Vec<Value> = match host {
        Value::Array(hosts) => hosts.values().cloned().collect(),
        _ => vec![Value::Array({
            let mut h = PhpArray::new();
            h.insert("scheme", Value::from("tcp"));
            h.insert("host", host.clone());
            h.insert("port", port.clone());
            h
        })],
    };
    let mut redis_exception = None;
    let mut host = host.clone();
    let mut port = port.clone();
    let mut address = None;
    for entry in &hosts {
        let entry = match entry {
            Value::Array(entry) => entry.clone(),
            _ => PhpArray::new(),
        };
        host = get_or_null(&entry, "host");
        port = get(&entry, "port")
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
            .unwrap_or(Value::Int(0));
        let tls = get(&entry, "scheme").is_some_and(|s| *s == Value::from("tls"));
        // ext-redis >= 6.1 defines Redis::OPT_NULL_MULTIBULK_AS_NULL
        let pass_auth = !matches!(sentinel_auth, Value::Null);

        if is_set(&entry, "host") && tls {
            host = Value::from(format!("tls://{}", string_of(&host)));
        }

        let sentinel_host = string_of(&host);
        match php_redis::sentinel_master_address(
            &sentinel_host,
            php2rs_compatibility_tools::value::ops::to_int(&port),
            php2rs_compatibility_tools::value::ops::to_float(&get_or_null(options, "timeout")),
            php2rs_compatibility_tools::value::ops::to_float(&get_or_null(options, "read_timeout")),
            pass_auth.then_some(sentinel_auth),
            &get_or_null(options, "ssl"),
            &string_of(sentinel_master),
        ) {
            Ok(Some((master_host, master_port))) => {
                let tls = get(options, "tls").is_some_and(Value::is_truthy)
                    || sentinel_host.starts_with("tls://");
                host = Value::from(format!("{}{master_host}", if tls { "tls://" } else { "" }));
                port = Value::Int(i64::from(master_port));
                address = Some(());
                break;
            }
            Ok(None) => {}
            Err(e) if is_redis_exception(&e) => redis_exception = Some(e),
            Err(e) => return Err(e),
        }
    }

    if address.is_none() {
        let mut e = MessengerException::new(
            ExceptionClass::InvalidArgument,
            format!(
                "Failed to retrieve master information from sentinel \"{}\".",
                string_of(sentinel_master)
            ),
        );
        if let Some(previous) = redis_exception {
            e = e.with_previous(previous);
        }
        return Err(e.into_throwable());
    }

    Ok((host, port))
}

/// A message read from the stream: `['id' => $id, 'data' => $data]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// The entry's id: a string, or an int when the client gave an int key.
    pub id: Value,
    /// The entry's fields, or `null` for an entry deleted from the stream.
    pub data: Value,
}

/// The arguments of `add()`: `[$body, $headers, $delayInMs]`.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMessage {
    pub body: Value,
    pub headers: Value,
    pub delay_in_ms: i64,
}

/// What `addBatch()` gives, by the key of the messages.
#[derive(Debug, Clone, Default)]
pub struct AddedBatch {
    /// The ids of the added messages.
    pub ids: Vec<(Key, String)>,
    /// The exceptions that prevented adding the others.
    pub exceptions: WrappedList,
}

/// A message to add, encoded: the id of a delayed message, the message,
/// and the score of a delayed message.
struct Entry {
    id: Option<String>,
    message: String,
    score: Option<String>,
}

/// What upstream's `Connection` does, as the receiver and the sender call
/// it (upstream's tests mock the class).
pub trait ConnectionInterface: Any + Send + Sync {
    /// `get($fetchSize)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<Message>>>;

    /// `ack($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn ack(&self, id: &str) -> Result<()>;

    /// `reject($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn reject(&self, id: &str) -> Result<()>;

    /// `add($body, $headers, $delayInMs)`: the message's id.
    ///
    /// # Errors
    ///
    /// A `TransportException`, or PHP's `TypeError` for a body that is
    /// not a string or headers that are not an array.
    fn add(&self, body: &Value, headers: &Value, delay_in_ms: i64) -> Result<String>;

    /// `addBatch($messages)`: adds messages with one round trip per
    /// pipeline of commands, or per message on Redis Cluster.
    ///
    /// # Errors
    ///
    /// What `setup()` and the connection to Redis throw, or PHP's
    /// `TypeError` as for `add()`.
    fn add_batch(&self, messages: &[(Key, NewMessage)]) -> Result<AddedBatch>;

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// A `TransportException` or a `LogicException`.
    fn setup(&self) -> Result<()>;

    /// `keepalive($id, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()>;

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get_message_count(&self) -> Result<i64>;

    /// `findAll($limit)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn find_all(&self, limit: Option<i64>) -> Result<Vec<Message>>;

    /// `findAllInBatches()`: reads the stream in batches, so that it is
    /// not loaded in memory at once.
    ///
    /// The entries added after the listing started are not listed. An item
    /// is the `TransportException` of a read that failed; nothing follows
    /// it.
    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<Message>> + '_>;

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn find(&self, id: &Value) -> Result<Option<Message>>;

    /// `close()`.
    fn close(&self);
}

/// The properties that change.
#[derive(Clone)]
struct State {
    redis: Option<Client>,
    auto_setup: bool,
    next_claim: f64,
    last_pending_message_id: Option<String>,
    inflight_ids: PhpArray,
}

/// A Redis connection.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's properties: one bool per option"
)]
pub struct Connection {
    state: Mutex<State>,
    redis_initializer: Initializer,
    stream: String,
    queue: String,
    group: String,
    consumer: String,
    max_entries: i64,
    redeliver_timeout: i64,
    claim_interval: f64,
    delete_after_ack: bool,
    delete_after_reject: bool,
    recreate_missing_group: bool,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection")
            .field("stream", &self.stream)
            .field("group", &self.group)
            .field("consumer", &self.consumer)
            .finish_non_exhaustive()
    }
}

/// The properties of a connection but its client and its initializer, as
/// `assertEquals()` compares them property by property.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's properties: one bool per option"
)]
pub struct Properties {
    pub has_redis: bool,
    pub stream: String,
    pub queue: String,
    pub group: String,
    pub consumer: String,
    pub auto_setup: bool,
    pub max_entries: i64,
    pub redeliver_timeout: i64,
    pub next_claim: f64,
    pub claim_interval: f64,
    pub delete_after_ack: bool,
    pub delete_after_reject: bool,
    pub last_pending_message_id: Option<String>,
    pub inflight_ids: PhpArray,
}

/// `cleanup()`'s `static $unlink = true;`.
static UNLINK: AtomicBool = AtomicBool::new(true);

impl Connection {
    /// `new Connection($options, $redis)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for options that do not go together
    /// or a connection that failed, and what the client throws when it is
    /// not lazy.
    #[expect(
        clippy::too_many_lines,
        reason = "one step per option check of upstream's constructor"
    )]
    pub fn new(options: PhpArray, redis: Option<Client>) -> Result<Self> {
        let mut options = options;
        for (k, v) in default_options() {
            if get(&options, k).is_none() {
                options.insert(k, v);
            }
        }
        let host = get_or_null(&options, "host");
        let port = get_or_null(&options, "port");
        let auth = get_or_null(&options, "auth");

        let sentinel_auth = get_or_null(&options, "sentinel_auth");
        let sentinel_master = ["sentinel", "redis_sentinel", "sentinel_master"]
            .iter()
            .map(|k| get_or_null(&options, k))
            .find(|v| !matches!(v, Value::Null))
            .unwrap_or(Value::Null);

        let is_cluster = redis.as_ref().is_some_and(|r| r.is_cluster());
        if !matches!(sentinel_master, Value::Null)
            && (is_cluster || validate_bool(&get_or_null(&options, "cluster")))
        {
            return Err(invalid_argument(
                "Cannot configure Redis Sentinel and Redis Cluster at the same time.",
            ));
        }

        if let Some(Value::Array(ssl)) = get(&options, "ssl").cloned() {
            let mut ssl_out = ssl.clone();
            for (stream_option, value) in ssl.iter() {
                let name = match stream_option {
                    Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    Key::Int(i) => i.to_string(),
                };
                if BOOLEAN_SSL_OPTIONS.contains(&name.as_str()) && matches!(value, Value::String(_))
                {
                    let Some(flag) = filter(value, FILTER_VALIDATE_BOOL) else {
                        return Err(invalid_argument(format!(
                            "Option \"ssl[{name}]\" of the Redis Messenger transport must be a boolean."
                        )));
                    };
                    ssl_out.insert(stream_option.clone(), flag);
                }
            }
            options.insert("ssl", Value::Array(ssl_out));
        }

        let redis_initializer = if (matches!(host, Value::Array(_))
            && matches!(sentinel_master, Value::Null))
            || is_cluster
            || validate_bool(&get_or_null(&options, "cluster"))
        {
            // Always ensure we have an array
            let hosts = match &host {
                Value::String(h) => Value::Array(PhpArray::list([Value::from(format!(
                    "{}:{}",
                    String::from_utf8_lossy(h.as_bytes()),
                    string_of(&port)
                ))])),
                other => other.clone(),
            };
            // phpredis needs a stream context to use TLS for nodes discovered after connecting.
            if matches!(get_or_null(&options, "ssl"), Value::Null)
                && let Value::Array(hosts) = &hosts
                && hosts.values().next().is_some_and(|host| {
                    matches!(host, Value::String(host) if host.as_bytes().starts_with(b"tls://"))
                })
            {
                options.insert("ssl", Value::Array(PhpArray::new()));
            }
            Initializer::Cluster {
                redis,
                hosts,
                auth,
                options: options.clone(),
            }
        } else {
            Initializer::Redis {
                redis,
                sentinel_master,
                host,
                port,
                options: options.clone(),
                auth,
                sentinel_auth,
            }
        };

        let client = if get(&options, "lazy").is_some_and(Value::is_truthy) {
            None
        } else {
            Some(redis_initializer.call()?)
        };

        for key in ["stream", "group", "consumer"] {
            if get(&options, key).is_some_and(|v| *v == Value::from("")) {
                return Err(invalid_argument(format!(
                    "\"{key}\" should be configured, got an empty string."
                )));
            }
        }

        let stream = string_of(&get_or_null(&options, "stream"));
        Ok(Self {
            state: Mutex::new(State {
                redis: client,
                auto_setup: get(&options, "auto_setup").is_some_and(Value::is_truthy),
                next_claim: 0.0,
                last_pending_message_id: Some("0".to_owned()),
                inflight_ids: PhpArray::new(),
            }),
            redis_initializer,
            queue: format!("{stream}__queue"),
            stream,
            group: string_of(&get_or_null(&options, "group")),
            consumer: string_of(&get_or_null(&options, "consumer")),
            max_entries: php2rs_compatibility_tools::value::ops::to_int(&get_or_null(
                &options,
                "stream_max_entries",
            )),
            recreate_missing_group: get(&options, "auto_setup").is_some_and(Value::is_truthy),
            delete_after_ack: get(&options, "delete_after_ack").is_some_and(Value::is_truthy),
            delete_after_reject: get(&options, "delete_after_reject").is_some_and(Value::is_truthy),
            redeliver_timeout: php2rs_compatibility_tools::value::ops::to_int(&get_or_null(
                &options,
                "redeliver_timeout",
            ))
            .saturating_mul(1000),
            claim_interval: php2rs_compatibility_tools::value::ops::to_float(&get_or_null(
                &options,
                "claim_interval",
            )) / 1000.0,
        })
    }

    /// `initializeRedis($redis, $host, $port, $auth, $params)`.
    fn initialize_redis(
        redis: Client,
        host: &str,
        port: i64,
        auth: &Value,
        params: &PhpArray,
    ) -> Result<Client> {
        if redis.is_connected() {
            return Ok(redis);
        }

        let persistent = is_set(params, "persistent_id");
        let mut context = PhpArray::new();
        context.insert("stream", get_or_null(params, "ssl"));
        let persistent_id = get_or_null(params, "persistent_id");
        redis.connect(
            persistent,
            &ConnectArgs {
                host: host.to_owned(),
                port,
                timeout: php2rs_compatibility_tools::value::ops::to_float(&get_or_null(
                    params, "timeout",
                )),
                persistent_id: (!matches!(persistent_id, Value::Null))
                    .then(|| string_of(&persistent_id)),
                retry_interval: php2rs_compatibility_tools::value::ops::to_int(&get_or_null(
                    params,
                    "retry_interval",
                )),
                read_timeout: php2rs_compatibility_tools::value::ops::to_float(&get_or_null(
                    params,
                    "read_timeout",
                )),
                context,
            },
        )?;

        // the warning of a failed connect() is not kept: no client here
        // emits one
        if !redis.is_connected() {
            return Err(invalid_argument("Redis connection failed: "));
        }

        redis.set_option(OPT_SERIALIZER, &get_or_null(params, "serializer"))?;

        if !matches!(auth, Value::Null) && !redis.auth(auth)? {
            return Err(invalid_argument(format!(
                "Redis connection failed: {}",
                redis.get_last_error().unwrap_or_default()
            )));
        }

        let dbindex = get_or_null(params, "dbindex");
        if (persistent || dbindex.is_truthy())
            && !redis.select(php2rs_compatibility_tools::value::ops::to_int(&dbindex))?
        {
            return Err(invalid_argument(format!(
                "Redis connection failed: {}",
                redis.get_last_error().unwrap_or_default()
            )));
        }

        Ok(redis)
    }

    /// `initializeRedisCluster($redis, $hosts, $auth, $params)`.
    fn initialize_redis_cluster(
        redis: Option<Client>,
        hosts: &Value,
        auth: &Value,
        params: &PhpArray,
    ) -> Result<Client> {
        let redis = if let Some(redis) = redis {
            redis
        } else {
            {
                let hosts: Vec<String> = match hosts {
                    Value::Array(hosts) => hosts
                        .values()
                        .map(|h| match h {
                            Value::Array(h) => format!(
                                "{}:{}",
                                string_of(&get_or_null(h, "host")),
                                string_of(&get_or_null(h, "port"))
                            ),
                            other => string_of(other),
                        })
                        .collect(),
                    other => vec![string_of(other)],
                };
                Arc::new(PhpRedisCluster::connect(
                    &hosts,
                    php2rs_compatibility_tools::value::ops::to_float(&get_or_null(
                        params, "timeout",
                    )),
                    php2rs_compatibility_tools::value::ops::to_float(&get_or_null(
                        params,
                        "read_timeout",
                    )),
                    auth,
                    &get_or_null(params, "ssl"),
                )?) as Client
            }
        };
        redis.set_option(OPT_SERIALIZER, &get_or_null(params, "serializer"))?;

        Ok(redis)
    }

    /// `Connection::fromDsn($dsn, $options, $redis)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid DSN or option value, a
    /// `LogicException` for an unknown option, and what [`Self::new`]
    /// throws.
    #[expect(
        clippy::too_many_lines,
        reason = "one step per DSN part of upstream's fromDsn()"
    )]
    pub fn from_dsn(dsn: &str, options: &PhpArray, redis: Option<Client>) -> Result<Self> {
        let mut options = options.clone();
        let mut params;
        if dsn.contains(',') {
            let mut all_params = Vec::new();
            for partial_dsn in dsn.split(',') {
                all_params.push(Self::parse_dsn(partial_dsn, &mut options)?);
            }

            // Merge all the URLs, the last one overrides the previous ones
            params = PhpArray::new();
            for p in &all_params {
                params = array_merge(&params, p);
            }
            let scheme = get_or_null(&params, "scheme");
            let tls = scheme == Value::from("rediss") || scheme == Value::from("valkeys");

            // Regroup all the hosts in an array interpretable by RedisCluster
            let mut hosts = PhpArray::new();
            for host_params in &all_params {
                if !is_set(host_params, "host") {
                    return Err(invalid_argument(
                        "Missing host in DSN, it must be defined when using Redis Cluster.",
                    ));
                }
                if get_or_null(host_params, "scheme") != scheme {
                    return Err(invalid_argument(
                        "All the URLs of a Redis Cluster DSN must use the same scheme.",
                    ));
                }
                let mut host = string_of(&get_or_null(host_params, "host"));
                if tls {
                    host = format!("tls://{host}");
                }
                let port = get(host_params, "port")
                    .filter(|v| !matches!(v, Value::Null))
                    .map_or_else(|| "6379".to_owned(), string_of);
                let _ = hosts.push(Value::from(format!("{host}:{port}")));
            }
            params.insert("host", Value::Array(hosts));
        } else {
            params = Self::parse_dsn(dsn, &mut options)?;

            let scheme = get_or_null(&params, "scheme");
            if is_set(&params, "host")
                && (scheme == Value::from("rediss") || scheme == Value::from("valkeys"))
            {
                let host = string_of(&get_or_null(&params, "host"));
                params.insert("host", Value::from(format!("tls://{host}")));
            }
        }

        for (a, b) in [
            ("sentinel", "redis_sentinel"),
            ("sentinel", "sentinel_master"),
            ("redis_sentinel", "sentinel_master"),
        ] {
            if is_set(&options, a) && is_set(&options, b) && get(&options, a) != get(&options, b) {
                return Err(invalid_argument(format!(
                    "Cannot use both \"{a}\" and \"{b}\" at the same time."
                )));
            }
        }

        if !is_set(&options, "sentinel") {
            let sentinel = ["redis_sentinel", "sentinel_master"]
                .iter()
                .map(|k| get_or_null(&options, k))
                .find(|v| !matches!(v, Value::Null))
                .unwrap_or(Value::Null);
            options.insert("sentinel", sentinel);
        }
        options.remove(&Key::from("redis_sentinel"));
        options.remove(&Key::from("sentinel_master"));

        let defaults = default_options();
        let invalid_options: Vec<String> = options
            .keys()
            .map(|k| match k {
                Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                Key::Int(i) => i.to_string(),
            })
            .filter(|k| !defaults.iter().any(|(d, _)| d == k) && k != "host" && k != "port")
            .collect();
        if !invalid_options.is_empty() {
            return Err(logic(format!(
                "Invalid option(s) \"{}\" passed to the Redis Messenger transport.",
                invalid_options.join("\", \"")
            )));
        }
        for (k, v) in defaults {
            let given = get(&options, k)
                .filter(|v| !matches!(v, Value::Null))
                .cloned()
                .unwrap_or_else(|| v.clone());
            let value = match v {
                Value::Int(_) => filter(&given, FILTER_VALIDATE_INT).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the Redis Messenger transport must be an integer."
                    ))
                })?,
                Value::Bool(_) => filter(&given, FILTER_VALIDATE_BOOL).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the Redis Messenger transport must be a boolean."
                    ))
                })?,
                Value::Float(_) => validate_float(&given).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the Redis Messenger transport must be a number."
                    ))
                })?,
                _ => given,
            };
            options.insert(k, value);
        }

        let decoded = |key: &str| -> Value {
            match get(&params, key) {
                Some(v) if *v != Value::from("") && !matches!(v, Value::Null) => Value::String(
                    PhpString::from(php2rs_compatibility_tools::value::url::rawurldecode(
                        string_of(v).as_bytes(),
                    )),
                ),
                _ => Value::Null,
            }
        };
        let pass = decoded("pass");
        let user = decoded("user");
        let auth = match (&user, &pass) {
            (Value::Null, Value::Null) => Value::Null,
            (Value::Null, pass) => pass.clone(),
            (user, Value::Null) => user.clone(),
            (user, pass) => Value::Array(PhpArray::list([user.clone(), pass.clone()])),
        };
        if matches!(get_or_null(&options, "sentinel"), Value::Null) {
            if !is_set(&options, "auth") {
                options.insert("auth", auth);
            }
            options.insert("sentinel_auth", Value::Null);
        } else {
            options.insert("sentinel_auth", get_or_null(&options, "auth"));
            if !matches!(auth, Value::Null) {
                options.insert("auth", auth);
            }
        }

        if is_set(&params, "query") {
            let query = parse_str(&get_or_null(&params, "query"));

            if is_set(&query, "host") {
                let scheme = get_or_null(&params, "scheme");
                let tls = scheme == Value::from("rediss") || scheme == Value::from("valkeys");
                let tcp_scheme = if tls { "tls" } else { "tcp" };

                let Some(Value::Array(hosts)) = get(&query, "host").cloned() else {
                    return Err(invalid_argument(
                        "Invalid Redis DSN: query parameter \"host\" must be an array.",
                    ));
                };
                let mut out = hosts.clone();
                for (host, parameters) in hosts.iter() {
                    let Key::Str(host_key) = host else {
                        return Err(invalid_argument(
                            "Invalid Redis DSN: query parameter \"host\" must list hosts as keys, like \"host[hostname:port]\".",
                        ));
                    };
                    let host_name = String::from_utf8_lossy(host_key.as_bytes()).into_owned();
                    let parameters = match parameters {
                        Value::String(_) => parse_str(parameters),
                        Value::Array(a) => a.clone(),
                        _ => PhpArray::new(),
                    };
                    let mut entry = PhpArray::new();
                    match host_name.rfind(':') {
                        None => {
                            entry.insert("scheme", Value::from(tcp_scheme));
                            entry.insert("host", Value::from(host_name.as_str()));
                            entry.insert("port", Value::Int(6379));
                        }
                        Some(i)
                            if host_name.starts_with('/')
                                && php2rs_compatibility_tools::value::ops::to_int(
                                    &Value::from(&host_name[i + 1..]),
                                ) == 0 =>
                        {
                            entry.insert("scheme", Value::from("unix"));
                            entry.insert("host", Value::from(&host_name[..i]));
                        }
                        Some(i)
                            if i > 0
                                && !host_name[i + 1..].is_empty()
                                && host_name[i + 1..].bytes().all(|b| b.is_ascii_digit())
                                && php2rs_compatibility_tools::value::ops::to_int(
                                    &Value::from(&host_name[i + 1..]),
                                ) != 0 =>
                        {
                            entry.insert("scheme", Value::from(tcp_scheme));
                            entry.insert("host", Value::from(&host_name[..i]));
                            entry.insert(
                                "port",
                                Value::Int(php2rs_compatibility_tools::value::ops::to_int(
                                    &Value::from(&host_name[i + 1..]),
                                )),
                            );
                        }
                        Some(_) => {
                            return Err(invalid_argument(format!(
                                "Invalid Redis DSN: query parameter \"host[{host_name}]\" must be like \"host[hostname:port]\" or \"host[/path/to/socket:]\"."
                            )));
                        }
                    }
                    entry.union(&parameters);
                    out.insert(host.clone(), Value::Array(entry));
                }
                let main_host = match get(&params, "host") {
                    Some(Value::String(_)) => {
                        let host = string_of(&get_or_null(&params, "host"));
                        let port = Some(get_or_null(&params, "port"))
                            .filter(|port| !matches!(port, Value::Null))
                            .unwrap_or_else(|| get_or_null(&options, "port"));
                        let host = if tls {
                            host.strip_prefix("tls://").unwrap_or(&host)
                        } else {
                            &host
                        };
                        let mut entry = PhpArray::new();
                        entry.insert("scheme", Value::from(tcp_scheme));
                        entry.insert("host", Value::from(host));
                        entry.insert("port", port);
                        Some(Value::Array(entry))
                    }
                    _ => None,
                };
                params.insert(
                    "host",
                    Value::Array(PhpArray::list(
                        main_host.into_iter().chain(out.values().cloned()),
                    )),
                );
            }
        }

        if is_set(&params, "host") {
            options.insert("host", get_or_null(&params, "host"));
            if let Some(port) = get(&params, "port").filter(|v| !matches!(v, Value::Null)) {
                options.insert("port", port.clone());
            }

            let path = string_of(&get_or_null(&params, "path"));
            let path_parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
            for (i, key) in [(1, "stream"), (2, "group"), (3, "consumer")] {
                if let Some(part) = path_parts.get(i) {
                    options.insert(key, Value::from(*part));
                }
            }
        } else {
            if !is_set(&params, "path") {
                return Err(invalid_argument("Invalid Redis DSN: missing host."));
            }
            options.insert("host", get_or_null(&params, "path"));
            options.insert("port", Value::Int(0));
        }

        let scheme = get_or_null(&params, "scheme");
        options.insert(
            "tls",
            Value::Bool(scheme == Value::from("rediss") || scheme == Value::from("valkeys")),
        );

        Self::new(options, redis)
    }

    /// `parseDsn($dsn, &$options)`.
    fn parse_dsn(dsn: &str, options: &mut PhpArray) -> Result<PhpArray> {
        let mut url = dsn.to_owned();
        let scheme = ["redis", "rediss", "valkey", "valkeys"]
            .into_iter()
            .find(|s| dsn.starts_with(&format!("{s}:")))
            .ok_or_else(|| {
                invalid_argument(
                    "Invalid Redis DSN: it does not start with \"redis[s]:\" nor \"valkey[s]:\".",
                )
            })?;

        // '#^'.$scheme.':///([^:@])+$#'
        if let Some(rest) = dsn.strip_prefix(&format!("{scheme}:///"))
            && !rest.is_empty()
            && !rest.contains([':', '@'])
        {
            url = dsn.replace(&format!("{scheme}:"), "file:");
        }

        let mut auth: Option<PhpArray> = None;
        if let Some(rest) = url.strip_prefix(&format!("{scheme}:")) {
            let (slashes, rest) = rest
                .strip_prefix("//")
                .map_or(("", rest), |rest| ("//", rest));
            let mut consumed = 0;
            if let Some((user, password)) = match_credentials(rest) {
                let mut a = PhpArray::new();
                if let Some(user) = user
                    && user != "default"
                    && !user.is_empty()
                {
                    a.insert("user", Value::from(user));
                }
                a.insert("pass", Value::from(password));
                consumed = user.map_or(0, |u| u.len() + 1) + password.len() + 1;
                auth = Some(a);
            }
            url = format!("file:{slashes}{}", &rest[consumed..]);
        }

        // parse_url() rejects "//" when no host nor path follows
        if let Some(rest) = url.strip_prefix("file://?") {
            url = format!("file:?{rest}");
        }

        let Some(parsed) = php2rs_compatibility_tools::value::url::parse_url(url.as_bytes()) else {
            return Err(invalid_argument("The given Redis DSN is invalid."));
        };
        let mut params = parsed.to_array();

        if let Some(auth) = auth {
            // parse_url thinks //0@localhost/ is a username of "0"! doh!
            params.remove(&Key::from("user"));
            // But don't worry as $auth array will have user, user/pass or pass as needed
            params.union(&auth);
        }

        if is_set(&params, "query") {
            let dsn_options = parse_str(&get_or_null(&params, "query"));
            *options = array_merge(options, &dsn_options);
        }
        params.insert("scheme", Value::from(scheme));

        Ok(params)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn drop_redis(&self) {
        self.state().redis = None;
    }

    /// The variables of the closure that creates the client.
    pub const fn initializer(&self) -> &Initializer {
        &self.redis_initializer
    }

    /// The properties, as upstream's tests read them with reflection.
    pub fn properties(&self) -> Properties {
        let state = self.state().clone();
        Properties {
            has_redis: state.redis.is_some(),
            stream: self.stream.clone(),
            queue: self.queue.clone(),
            group: self.group.clone(),
            consumer: self.consumer.clone(),
            auto_setup: state.auto_setup,
            max_entries: self.max_entries,
            redeliver_timeout: self.redeliver_timeout,
            next_claim: state.next_claim,
            claim_interval: self.claim_interval,
            delete_after_ack: self.delete_after_ack,
            delete_after_reject: self.delete_after_reject,
            last_pending_message_id: state.last_pending_message_id,
            inflight_ids: state.inflight_ids,
        }
    }

    /// The stream's name (`$stream`).
    pub fn stream(&self) -> &str {
        &self.stream
    }

    /// The consumer group's name (`$group`).
    pub fn group(&self) -> &str {
        &self.group
    }

    /// `claimOldPendingMessages()`.
    fn claim_old_pending_messages(&self) -> Result<()> {
        let Some(id) = self.find_abandoned_message()? else {
            self.state().next_claim = microtime() + self.claim_interval;

            return Ok(());
        };

        let redis = self.get_redis()?;
        let claimed = self.redis_call(redis.xclaim(
            &self.stream,
            &self.group,
            &self.consumer,
            self.redeliver_timeout,
            &[id],
            &["JUSTID"],
        ))?;
        self.check_pending_result(claimed, "XCLAIM")?;

        self.state().last_pending_message_id = Some("0".to_owned());

        Ok(())
    }

    /// `findAbandonedMessage()`.
    fn find_abandoned_message(&self) -> Result<Option<String>> {
        let mut start = "-".to_owned();
        let consumer = Value::from(self.consumer.as_str());

        loop {
            let pending_messages = self.get_pending_messages(&start)?;

            for pending_message in pending_messages.values() {
                let field = |i: i64| match pending_message {
                    Value::Array(message) => {
                        message.get(&Key::Int(i)).cloned().unwrap_or(Value::Null)
                    }
                    _ => Value::Null,
                };
                let id = string_of(&field(0));
                // Messages that are still being handled must not hide the abandoned ones that come after them
                if field(1) != consumer && !less_than(&field(2), self.redeliver_timeout) {
                    return Ok(Some(id));
                }
                // Exclusive ranges need Redis 6.2: the next page starts with the last message of this one
                start = id;
            }

            if PENDING_PAGE_SIZE != pending_messages.len() {
                return Ok(None);
            }
        }
    }

    /// `getPendingMessages($start)`.
    fn get_pending_messages(&self, start: &str) -> Result<PhpArray> {
        let redis = self.get_redis()?;
        let count = i64::try_from(PENDING_PAGE_SIZE).unwrap_or(i64::MAX);
        let messages =
            self.redis_call(redis.xpending(&self.stream, &self.group, start, "+", count))?;

        self.check_pending_result(messages, "XPENDING")
    }

    /// `get($fetchSize)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn get(&self, fetch_size: i64) -> Result<Option<Vec<Message>>> {
        let fetch_size = usize::try_from(fetch_size.max(1)).unwrap_or(usize::MAX);

        if self.state().auto_setup {
            self.setup()?;
        }

        let mut delayed_messages_failure = None;
        if let Err(e) = self.handle_delayed_messages() {
            if e.is_a(TRANSPORT_EXCEPTION) {
                delayed_messages_failure = Some(e);
            } else {
                return Err(e);
            }
        }

        let mut messages = Vec::new();

        if let Err(e) = self.read_messages(fetch_size, &mut messages) {
            if e.is_a(TRANSPORT_EXCEPTION) {
                // a failed command may still have delivered messages, and the ones read so far are not returned: read the pending messages again
                let mut state = self.state();
                for message in &messages {
                    state
                        .inflight_ids
                        .remove(&Key::from(string_of(&message.id).as_str()));
                }
                state.last_pending_message_id = Some("0".to_owned());
            }

            return Err(e);
        }

        if messages.is_empty() {
            return match delayed_messages_failure {
                Some(e) => Err(e),
                None => Ok(None),
            };
        }

        Ok(Some(messages))
    }

    /// The `try` of `get()`: the pending messages, the claimed ones and the
    /// new ones, until there are `fetch_size`.
    fn read_messages(&self, fetch_size: usize, messages: &mut Vec<Message>) -> Result<()> {
        while messages.len() < fetch_size {
            let Some(message) = self.get_pending_message()? else {
                break;
            };
            messages.push(message);
        }

        if messages.len() < fetch_size {
            let (no_pending, next_claim) = {
                let state = self.state();
                (state.last_pending_message_id.is_none(), state.next_claim)
            };
            if no_pending && next_claim <= microtime() {
                self.claim_old_pending_messages()?;

                while messages.len() < fetch_size {
                    let Some(message) = self.get_pending_message()? else {
                        break;
                    };
                    messages.push(message);
                }
            }
        }

        if messages.len() < fetch_size {
            let count = i64::try_from(fetch_size - messages.len()).unwrap_or(i64::MAX);
            messages.extend(self.get_new_messages(count)?);
        }

        Ok(())
    }

    /// `handleDelayedMessages()`.
    fn handle_delayed_messages(&self) -> Result<()> {
        let (milliseconds, seconds) = microtime_parts();
        let now = format!("{seconds}{milliseconds}");
        let claim_expiry = format!(
            "{}{milliseconds}",
            seconds.saturating_add(self.redeliver_timeout.max(1000) / 1000)
        );

        let count = self.raw_command("ZCOUNT", vec![Value::Int(0), Value::from(now.as_str())])?;
        let mut queued_message_count = match count {
            Value::Null => 0,
            other => php2rs_compatibility_tools::value::ops::to_int(&other),
        };

        while queued_message_count != 0 {
            queued_message_count -= 1;
            let message = self.raw_command(
                "EVAL",
                vec![
                    Value::from(CLAIM_DELAYED_MESSAGE_SCRIPT),
                    Value::from(now.as_str()),
                    Value::from(claim_expiry.as_str()),
                ],
            )?;
            if !message.is_truthy() {
                break;
            }

            let entry = |i: i64| match &message {
                Value::Array(a) => a.get(&Key::Int(i)).cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let queued_message = entry(0);
            let expiry = entry(1);

            let queued = php2rs_compatibility_tools::value::ops::to_string(&queued_message)
                .unwrap_or_default();
            let decoded = decode_assoc(queued.as_bytes(), 512, false).unwrap_or(Value::Null);
            let (body, headers) = match &decoded {
                Value::Array(d) if is_queued_message(d) => (
                    get(d, "body")
                        .cloned()
                        .unwrap_or_else(|| queued_message.clone()),
                    get(d, "headers")
                        .filter(|v| !matches!(v, Value::Null))
                        .cloned()
                        .unwrap_or_else(|| Value::Array(PhpArray::new())),
                ),
                _ => (queued_message.clone(), Value::Array(PhpArray::new())),
            };

            if let Err(e) = self.add(&body, &headers, 0) {
                if let Err(zadd) =
                    self.raw_command("ZADD", vec![Value::from("XX"), expiry, queued_message])
                    && !zadd.is_a(TRANSPORT_EXCEPTION)
                {
                    return Err(zadd);
                }

                return Err(e);
            }

            self.raw_command("ZREM", vec![queued_message])?;
        }

        Ok(())
    }

    /// `getPendingMessage()`.
    fn get_pending_message(&self) -> Result<Option<Message>> {
        loop {
            let Some(last) = self.state().last_pending_message_id.clone() else {
                return Ok(None);
            };
            let messages = self.x_read_group(&last, 1)?;

            let entries = match get(&messages, &self.stream) {
                Some(Value::Array(entries)) if !entries.is_empty() => entries.clone(),
                Some(v) if v.is_truthy() => PhpArray::new(),
                _ => {
                    self.state().last_pending_message_id = None;

                    return Ok(None);
                }
            };
            let Some((key, data)) = entries.first() else {
                self.state().last_pending_message_id = None;

                return Ok(None);
            };

            let mut state = self.state();
            state.last_pending_message_id = Some(key_string(key));

            if state.inflight_ids.contains_key(key) {
                continue;
            }

            state.inflight_ids.insert(key.clone(), Value::Bool(true));

            return Ok(Some(Message {
                id: key.to_value(),
                data: data.clone(),
            }));
        }
    }

    /// `getNewMessages($count)`.
    fn get_new_messages(&self, count: i64) -> Result<Vec<Message>> {
        let messages = self.x_read_group(">", count)?;
        let mut result = Vec::new();

        if let Some(Value::Array(entries)) = get(&messages, &self.stream) {
            let mut state = self.state();
            for (key, message) in entries.iter() {
                state.inflight_ids.insert(key.clone(), Value::Bool(true));
                result.push(Message {
                    id: key.to_value(),
                    data: message.clone(),
                });
            }
        }

        Ok(result)
    }

    /// `xReadGroup($messageId, $count)`.
    fn x_read_group(&self, message_id: &str, count: i64) -> Result<PhpArray> {
        let mut retry = self.recreate_missing_group;

        loop {
            let error = match self.try_x_read_group(message_id, count)? {
                Ok(messages) => return Ok(messages),
                Err(error) => error,
            };

            // the stream or its group is gone, like after a restart of Redis without persistence
            if retry && error.as_deref().is_some_and(|e| e.starts_with("NOGROUP")) {
                self.setup()?;
                retry = false;

                continue;
            }

            return Err(transport(error.unwrap_or_else(|| {
                "Could not read messages from the redis stream.".to_owned()
            })));
        }
    }

    /// One `XREADGROUP`: the messages, or the client's last error.
    fn try_x_read_group(
        &self,
        message_id: &str,
        count: i64,
    ) -> Result<std::result::Result<PhpArray, Option<String>>> {
        let redis = self.get_redis()?;
        let mut streams = PhpArray::new();
        streams.insert(Key::from(self.stream.as_str()), Value::from(message_id));

        let messages = match redis.xreadgroup(&self.group, &self.consumer, &streams, count, 1) {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();
                return Err(transport_from(e));
            }
            Err(e) => return Err(e),
        };

        Ok(match messages {
            Value::Array(messages) => Ok(messages),
            _ => Err(last_error(&redis)),
        })
    }

    /// `ack($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn ack(&self, id: &str) -> Result<()> {
        self.acknowledge(id, self.delete_after_ack, "acknowledge")
    }

    /// `reject($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn reject(&self, id: &str) -> Result<()> {
        self.acknowledge(id, self.delete_after_reject, "reject")
    }

    /// `ack()` and `reject()`, which differ only in their option and their
    /// message.
    fn acknowledge(&self, id: &str, delete: bool, verb: &str) -> Result<()> {
        let redis = self.get_redis()?;
        let ids = [id.to_owned()];

        let result = (|| -> Result<Value> {
            let mut acknowledged = redis.xack(&self.stream, &self.group, &ids)?;

            // the ack decides the outcome: the entry may already be gone from the stream (e.g. trimmed), deleting it is best effort
            if acknowledged.is_truthy() && delete {
                self.delete_stream_entry(&redis, &ids)?;
            } else if !acknowledged.is_truthy() && delete {
                // entries listed with find() or findAll() were never delivered to the group, deleting them is the only way to ack them
                acknowledged = redis.xdel(&self.stream, &ids)?;
            }

            Ok(acknowledged)
        })();
        let acknowledged = match result {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                // the message stays pending: read it again with the other pending messages, like after a failed get()
                let mut state = self.state();
                state.redis = None;
                state.inflight_ids.remove(&Key::from(id));
                state.last_pending_message_id = Some("0".to_owned());
                drop(state);

                return Err(transport_from(e));
            }
            Err(e) => return Err(e),
        };

        if !acknowledged.is_truthy() {
            let error = last_error(&redis);
            return Err(transport(error.unwrap_or_else(|| {
                format!("Could not {verb} redis message \"{id}\".")
            })));
        }

        self.state().inflight_ids.remove(&Key::from(id));

        Ok(())
    }

    /// `deleteStreamEntry($redis, $id)`.
    fn delete_stream_entry(&self, redis: &Client, ids: &[String]) -> Result<()> {
        match redis.xdel(&self.stream, ids) {
            Ok(deleted) => {
                if deleted == Value::Bool(false) {
                    redis.clear_last_error();
                }
                Ok(())
            }
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// `add($body, $headers, $delayInMs)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`, or PHP's `TypeError` for a body that is
    /// not a string or headers that are not an array.
    pub fn add(&self, body: &Value, headers: &Value, delay_in_ms: i64) -> Result<String> {
        let (body, headers) = Self::add_arguments(body, headers)?;

        if self.state().auto_setup {
            self.setup()?;
        }
        let redis = self.get_redis()?;
        let entry = Self::encode_message(body, headers, delay_in_ms)?;

        let result = match &entry.score {
            Some(score) => self.raw_command(
                "ZADD",
                vec![
                    Value::from("NX"),
                    Value::from(score.as_str()),
                    Value::from(entry.message.as_str()),
                ],
            ),
            None => self.add_command(&entry).send(&*redis),
        };

        let added = match result {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();

                return Err(Self::add_failure(&redis, e));
            }
            Err(e) => return Err(e),
        };

        if !added.is_truthy() {
            let error = last_error(&redis);
            return Err(transport(error.unwrap_or_else(|| {
                "Could not add a message to the redis stream.".to_owned()
            })));
        }

        Ok(entry.id.unwrap_or_else(|| string_of(&added)))
    }

    /// `new TransportException($redis->getLastError() ?? $e->getMessage(), 0, $e)`.
    fn add_failure(redis: &Client, e: Throwable) -> Throwable {
        MessengerException::new(
            ExceptionClass::Transport,
            last_error(redis).map_or_else(|| e.message(), PhpString::from),
        )
        .with_previous(e)
        .into_throwable()
    }

    /// The parameter types of `add(string $body, array $headers)`.
    fn add_arguments<'a>(body: &Value, headers: &'a Value) -> Result<(PhpString, &'a PhpArray)> {
        let body = match body {
            Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
                php2rs_compatibility_tools::value::ops::to_string(body).unwrap_or_default()
            }
            other => {
                return Err(type_error(format!(
                    "{CLASS}::add(): Argument #1 ($body) must be of type string, {} given",
                    other.debug_type()
                )));
            }
        };
        let Value::Array(headers) = headers else {
            return Err(type_error(format!(
                "{CLASS}::add(): Argument #2 ($headers) must be of type array, {} given",
                headers.debug_type()
            )));
        };

        Ok((body, headers))
    }

    /// `addBatch($messages)`.
    ///
    /// # Errors
    ///
    /// See [`ConnectionInterface::add_batch`].
    pub fn add_batch(&self, messages: &[(Key, NewMessage)]) -> Result<AddedBatch> {
        if self.state().auto_setup {
            self.setup()?;
        }
        let redis = self.get_redis()?;
        // phpredis cannot pipeline commands sent to a cluster
        let max_commands = if redis.is_cluster() {
            1
        } else {
            MAX_PIPELINE_COMMANDS
        };
        let mut batch = AddedBatch::default();
        let mut pipelines: Vec<Vec<(Key, Entry)>> = Vec::new();
        let mut pipeline_size = 0;

        for (key, message) in messages {
            let (body, headers) = Self::add_arguments(&message.body, &message.headers)?;
            let entry = match Self::encode_message(body, headers, message.delay_in_ms) {
                Ok(entry) => entry,
                Err(e) if e.is_a(TRANSPORT_EXCEPTION) => {
                    batch.exceptions.push((key.clone(), e));

                    continue;
                }
                Err(e) => return Err(e),
            };

            let size = entry.message.len();

            match pipelines.last_mut() {
                Some(pipeline)
                    if pipeline.len() < max_commands
                        && pipeline_size + size <= MAX_PIPELINE_SIZE =>
                {
                    pipeline.push((key.clone(), entry));
                    pipeline_size += size;
                }
                _ => {
                    pipelines.push(vec![(key.clone(), entry)]);
                    pipeline_size = size;
                }
            }
        }

        for (i, pipeline) in pipelines.iter().enumerate() {
            let results = match self.exec_add_pipeline(&redis, pipeline) {
                Ok(results) => results,
                Err(e) if e.is_a(TRANSPORT_EXCEPTION) => {
                    // the next pipelines are likely to fail the same way, like when Redis cannot be reached
                    for (key, _) in pipelines.iter().skip(i).flatten() {
                        batch.exceptions.push((key.clone(), Arc::clone(&e)));
                    }

                    break;
                }
                Err(e) => return Err(e),
            };

            let mut error = None;

            for ((key, entry), result) in pipeline.iter().zip(results) {
                match result {
                    Err(e) => batch.exceptions.push((key.clone(), transport_from(e))),
                    Ok(result) if result.is_truthy() => batch.ids.push((
                        key.clone(),
                        entry.id.clone().unwrap_or_else(|| string_of(&result)),
                    )),
                    Ok(_) => {
                        // phpredis keeps the error of the last failed command only
                        let error = error.get_or_insert_with(|| {
                            let error = redis
                                .get_last_error()
                                .filter(|e| !e.is_empty() && e != "0")
                                .unwrap_or_else(|| {
                                    "Could not add a message to the redis stream.".to_owned()
                                });
                            redis.clear_last_error();
                            error
                        });

                        batch
                            .exceptions
                            .push((key.clone(), transport(error.as_str())));
                    }
                }
            }
        }

        Ok(batch)
    }

    /// `encodeMessage($body, $headers, $delayInMs)`.
    fn encode_message(body: PhpString, headers: &PhpArray, delay_in_ms: i64) -> Result<Entry> {
        let mut envelope = PhpArray::new();
        envelope.insert("body", Value::String(body));
        envelope.insert("headers", Value::Array(headers.clone()));

        if delay_in_ms <= 0 {
            return Ok(Entry {
                id: None,
                message: json_encode(&envelope)?,
                score: None,
            });
        }

        // the delay is <= 0 for queued messages
        let mut random = [0_u8; 9];
        getrandom::fill(&mut random).map_err(|e| transport(e.to_string()))?;
        let id = php2rs_compatibility_tools::value::base64::encode(&random);
        // Entry need to be unique in the sorted set else it would only be added once to the delayed messages queue
        envelope.insert("uniqid", Value::from(id.as_str()));
        let message = json_encode(&envelope)?;

        let (milliseconds, mut seconds) = microtime_parts();
        let too_big = || transport(format!("Message delay is too big: {delay_in_ms}ms."));
        let mut millis = delay_in_ms
            .checked_add(php2rs_compatibility_tools::value::ops::to_int(
                &Value::from(milliseconds.as_str()),
            ))
            .ok_or_else(too_big)?
            .to_string();
        if millis.len() < 3 {
            millis = format!("{millis:0>3}");
        }
        if millis.len() > 3 {
            let (head, tail) = millis.split_at(millis.len() - 3);
            seconds = seconds
                .checked_add(php2rs_compatibility_tools::value::ops::to_int(
                    &Value::from(head),
                ))
                .ok_or_else(too_big)?;
            millis = tail.to_owned();
        }

        Ok(Entry {
            id: Some(id),
            message,
            score: Some(format!("{seconds}{millis}")),
        })
    }

    /// `execAddPipeline($redis, $pipeline)`: the result of the command of
    /// each message.
    fn exec_add_pipeline(
        &self,
        redis: &Client,
        pipeline: &[(Key, Entry)],
    ) -> Result<Vec<Result<Value>>> {
        let mut commands = pipeline.iter().map(|(_, entry)| self.add_command(entry));
        let results = if redis.is_cluster() {
            commands
                .map(|command| command.send(&**redis).map(Ok))
                .collect::<Result<Vec<_>>>()
                .map(Some)
        } else {
            redis.pipeline(&commands.by_ref().collect::<Vec<_>>())
        };

        match results {
            Ok(Some(results)) => Ok(results),
            Ok(None) => Err(transport(last_error(redis).unwrap_or_else(|| {
                "Could not add messages to the redis stream.".to_owned()
            }))),
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();

                Err(Self::add_failure(redis, e))
            }
            Err(e) => Err(e),
        }
    }

    /// The command of `sendAddCommand($redis, $message, $score)`.
    fn add_command(&self, entry: &Entry) -> AddCommand {
        if let Some(score) = &entry.score {
            return AddCommand::ZAdd {
                key: self.queue.clone(),
                args: [&self.queue, "NX", score, &entry.message]
                    .map(Value::from)
                    .to_vec(),
            };
        }

        let mut values = PhpArray::new();
        values.insert("message", Value::from(entry.message.as_str()));

        AddCommand::XAdd {
            key: self.stream.clone(),
            values,
            max_len: (self.max_entries != 0).then_some((self.max_entries, true)),
        }
    }

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`, or a `LogicException` when another group
    /// reads the stream and messages are deleted after their ack.
    pub fn setup(&self) -> Result<()> {
        let redis = self.get_redis()?;

        let created = self.redis_call(redis.xgroup(
            "CREATE",
            &self.stream,
            &self.group,
            &Value::Int(0),
            true,
        ))?;

        if let Some(error) = last_error(&redis)
            && created == Value::Bool(false)
            && !error.starts_with("BUSYGROUP ")
        {
            return Err(transport(error));
        }

        if self.delete_after_ack || self.delete_after_reject {
            let groups = redis.xinfo("GROUPS", &self.stream)?;
            let many = match &groups {
                // support for Redis extension version 5+
                Value::Array(groups) => groups.len() > 1,
                // support for Redis extension version 4.x
                Value::String(s) => count_matches(s.as_bytes(), b"\"name\"") > 0,
                _ => false,
            };
            if many {
                return Err(logic(format!(
                    "More than one group exists for stream \"{}\", delete_after_ack and delete_after_reject cannot be enabled as it risks deleting messages before all groups could consume them.",
                    self.stream
                )));
            }
        }

        self.state().auto_setup = false;

        Ok(())
    }

    /// `keepalive($id, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        if let Some(seconds) = seconds
            && self.redeliver_timeout < seconds.saturating_mul(1000)
        {
            return Err(transport(format!(
                "Redis redeliver_timeout ({}s) cannot be smaller than the keepalive interval ({seconds}s).",
                self.redeliver_timeout / 1000
            )));
        }

        // a late keepalive must not take back a message that another consumer claimed after the redeliver timeout
        self.claim_held_message(id, &["JUSTID"])
    }

    /// `claimHeldMessage($id, ...$options)`.
    fn claim_held_message(&self, id: &str, options: &[&str]) -> Result<()> {
        let redis = self.get_redis()?;
        let args: Vec<Value> = [&self.stream, &self.group, &self.consumer, id]
            .into_iter()
            .chain(options.iter().copied())
            .map(Value::from)
            .collect();
        let claimed = self.redis_call(redis.eval(CLAIM_HELD_MESSAGE_SCRIPT, &args, 1))?;

        // an empty array means that there is nothing left to claim
        if claimed == Value::Bool(false) {
            return Err(transport(last_error(&redis).unwrap_or_else(|| {
                format!("Could not claim redis message \"{id}\".")
            })));
        }

        Ok(())
    }

    /// What a command of the client gave; the client's exception drops the
    /// client, and is wrapped in a `TransportException`.
    fn redis_call(&self, result: Result<Value>) -> Result<Value> {
        result.map_err(|e| {
            if is_redis_exception(&e) {
                self.drop_redis();
                transport_from(e)
            } else {
                e
            }
        })
    }

    /// `checkPendingResult($result, $command)`.
    fn check_pending_result(&self, result: Value, command: &str) -> Result<PhpArray> {
        if let Value::Array(result) = result {
            return Ok(result);
        }

        let redis = self.get_redis()?;
        let error = redis.get_last_error().unwrap_or_default();
        redis.clear_last_error();

        if self.recreate_missing_group && error.starts_with("NOGROUP") {
            // the next read creates the group again
            return Ok(PhpArray::new());
        }

        Err(transport(if error.is_empty() || error == "0" {
            format!("Could not run \"{command}\" on the Redis stream.")
        } else {
            error
        }))
    }

    /// `cleanup()`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    pub fn cleanup(&self) -> Result<()> {
        let redis = self.get_redis()?;
        let keys = [self.stream.as_str(), self.queue.as_str()];

        if UNLINK.load(Ordering::Relaxed) {
            let unlink = redis.unlink(&keys).is_ok_and(|v| v != Value::Bool(false));
            UNLINK.store(unlink, Ordering::Relaxed);
        }

        if !UNLINK.load(Ordering::Relaxed) {
            redis.del(&keys)?;
        }

        Ok(())
    }

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    pub fn get_message_count(&self) -> Result<i64> {
        let redis = self.get_redis()?;
        let groups = redis.xinfo("GROUPS", &self.stream)?;

        let mut last_delivered_id = None;
        if let Value::Array(groups) = &groups {
            for group in groups.values() {
                let Value::Array(group) = group else {
                    continue;
                };
                if get_or_null(group, "name") != Value::from(self.group.as_str()) {
                    continue;
                }

                // Use "lag" key provided by Redis 7.x. See https://redis.io/commands/xinfo-groups/#consumer-group-lag.
                if is_set(group, "lag") {
                    return Ok(php2rs_compatibility_tools::value::ops::to_int(
                        &get_or_null(group, "lag"),
                    ));
                }

                if !is_set(group, "last-delivered-id") {
                    return Ok(0);
                }

                last_delivered_id = Some(string_of(&get_or_null(group, "last-delivered-id")));
                break;
            }
        }

        let Some(mut last_delivered_id) = last_delivered_id else {
            return Ok(0);
        };

        // Iterate through the stream. See https://redis.io/commands/xrange/#iterating-a-stream.
        // (the ext-redis of the port is 6.3: the exclusive range interval is used)
        let mut total = 0_i64;
        loop {
            let range = redis.xrange(&self.stream, &last_delivered_id, "+", Some(100))?;
            let Value::Array(range) = range else {
                return Ok(total);
            };
            if range.is_empty() {
                return Ok(total);
            }

            total += i64::try_from(range.len()).unwrap_or(i64::MAX);

            let last_key = range
                .last()
                .map_or_else(String::new, |(k, _)| key_string(k));
            last_delivered_id = increment_trailing_number(&last_key);
        }
    }

    /// `rawCommand($command, ...$arguments)`.
    fn raw_command(&self, command: &str, mut arguments: Vec<Value>) -> Result<Value> {
        let redis = self.get_redis()?;
        let queue = Value::from(self.queue.as_str());
        if command == "EVAL" {
            let script = if arguments.is_empty() {
                Value::Null
            } else {
                arguments.remove(0)
            };
            let mut args = vec![script, Value::Int(1), queue];
            args.extend(arguments);
            arguments = args;
        } else {
            arguments.insert(0, queue);
        }

        let result = match redis.raw_command(&self.queue, command, &arguments) {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();
                return Err(transport_from(e));
            }
            Err(e) => return Err(e),
        };

        if result == Value::Bool(false) {
            let error = last_error(&redis);
            return Err(transport(error.unwrap_or_else(|| {
                format!("Could not run \"{command}\" on Redis queue.")
            })));
        }

        Ok(result)
    }

    /// `getRedis()`.
    fn get_redis(&self) -> Result<Client> {
        let redis = self.state().redis.clone();
        if let Some(redis) = redis {
            return Ok(redis);
        }
        match self.redis_initializer.call() {
            Ok(redis) => {
                self.state().redis = Some(Arc::clone(&redis));
                Ok(redis)
            }
            Err(e) if is_redis_exception(&e) || e.is_a(INVALID_ARGUMENT_EXCEPTION) => {
                Err(transport_from(e))
            }
            Err(e) => Err(e),
        }
    }

    /// `findAll($limit)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn find_all(&self, limit: Option<i64>) -> Result<Vec<Message>> {
        self.find_range("-", "+", limit, false)
    }

    /// `findAllInBatches()`: see
    /// [`ConnectionInterface::find_all_in_batches`].
    pub fn find_all_in_batches(&self) -> Batches<'_> {
        Batches {
            connection: self,
            position: Position::NotStarted,
            messages: Vec::new().into_iter(),
        }
    }

    /// `findRange($start, $end, $count, $reverse)`.
    fn find_range(
        &self,
        start: &str,
        end: &str,
        count: Option<i64>,
        reverse: bool,
    ) -> Result<Vec<Message>> {
        let redis = self.get_redis()?;

        let range = match count {
            Some(count) if reverse => redis.xrevrange(&self.stream, start, end, count),
            count => redis.xrange(&self.stream, start, end, count),
        };
        let range = match range {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();
                return Err(transport_from(e));
            }
            Err(e) => return Err(e),
        };

        let range = match range {
            Value::Array(range) if !range.is_empty() => range,
            _ => {
                last_error(&redis);

                return Ok(Vec::new());
            }
        };

        Ok(range
            .iter()
            .map(|(id, data)| Message {
                id: id.to_value(),
                data: data.clone(),
            })
            .collect())
    }

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn find(&self, id: &Value) -> Result<Option<Message>> {
        let Value::String(id) = id else {
            return Ok(None);
        };
        let id = String::from_utf8_lossy(id.as_bytes()).into_owned();

        let redis = self.get_redis()?;

        let range = match redis.xrange(&self.stream, &id, &id, Some(1)) {
            Ok(v) => v,
            Err(e) if is_redis_exception(&e) => {
                self.drop_redis();
                return Err(transport_from(e));
            }
            Err(e) => return Err(e),
        };

        let range = match range {
            Value::Array(range) if !range.is_empty() => range,
            _ => {
                last_error(&redis);

                return Ok(None);
            }
        };

        Ok(range.first().map(|(id, data)| Message {
            id: id.to_value(),
            data: data.clone(),
        }))
    }

    /// `close()`.
    pub fn close(&self) {
        let mut state = self.state();
        state.redis = None;
        state.last_pending_message_id = Some("0".to_owned());
        state.inflight_ids = PhpArray::new();
    }
}

/// Where a [`Batches`] is.
enum Position {
    NotStarted,
    /// The next batch reads from `start` to `last`.
    Reading {
        start: String,
        last: String,
    },
    Done,
}

/// The generator of `findAllInBatches()`.
pub struct Batches<'a> {
    connection: &'a Connection,
    position: Position,
    messages: std::vec::IntoIter<Message>,
}

impl Batches<'_> {
    /// Reads the next batch.
    fn read(&mut self) -> Result<()> {
        let (start, last) = match std::mem::replace(&mut self.position, Position::Done) {
            Position::NotStarted => {
                let last = self.connection.find_range("+", "-", Some(1), true)?;
                let Some(last) = last.first() else {
                    return Ok(());
                };
                ("-".to_owned(), string_of(&last.id))
            }
            Position::Reading { start, last } => (start, last),
            Position::Done => return Ok(()),
        };

        let messages =
            self.connection
                .find_range(&start, &last, Some(LISTING_BATCH_SIZE), false)?;

        if i64::try_from(messages.len()) == Ok(LISTING_BATCH_SIZE)
            && let Some(message) = messages.last()
        {
            // XRANGE includes its start, so the next batch starts at the id that follows the last one
            self.position = Position::Reading {
                start: increment_trailing_number(&string_of(&message.id)),
                last,
            };
        }
        self.messages = messages.into_iter();

        Ok(())
    }
}

impl Iterator for Batches<'_> {
    type Item = Result<Message>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(message) = self.messages.next() {
            return Some(Ok(message));
        }
        match self.read() {
            Ok(()) => self.messages.next().map(Ok),
            Err(e) => Some(Err(e)),
        }
    }
}

impl ConnectionInterface for Connection {
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<Message>>> {
        Self::get(self, fetch_size)
    }

    fn ack(&self, id: &str) -> Result<()> {
        Self::ack(self, id)
    }

    fn reject(&self, id: &str) -> Result<()> {
        Self::reject(self, id)
    }

    fn add(&self, body: &Value, headers: &Value, delay_in_ms: i64) -> Result<String> {
        Self::add(self, body, headers, delay_in_ms)
    }

    fn add_batch(&self, messages: &[(Key, NewMessage)]) -> Result<AddedBatch> {
        Self::add_batch(self, messages)
    }

    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<Message>> + '_> {
        Box::new(Self::find_all_in_batches(self))
    }

    fn setup(&self) -> Result<()> {
        Self::setup(self)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        Self::keepalive(self, id, seconds)
    }

    fn get_message_count(&self) -> Result<i64> {
        Self::get_message_count(self)
    }

    fn find_all(&self, limit: Option<i64>) -> Result<Vec<Message>> {
        Self::find_all(self, limit)
    }

    fn find(&self, id: &Value) -> Result<Option<Message>> {
        Self::find(self, id)
    }

    fn close(&self) {
        Self::close(self);
    }
}

/// `if ($error = $redis->getLastError() ?: null) { $redis->clearLastError(); }`.
fn last_error(redis: &Client) -> Option<String> {
    let error = redis.get_last_error().filter(|e| !e.is_empty() && e != "0");
    if error.is_some() {
        redis.clear_last_error();
    }
    error
}

/// `json_encode($value)`, or a `TransportException` with
/// `json_last_error_msg()`.
fn json_encode(value: &PhpArray) -> Result<String> {
    let encoded = json::encode(&Value::Array(value.clone()), 0, 512).map_err(|e| match e {
        json::EncodeFailure::Json { error, .. } => transport(error.message()),
        json::EncodeFailure::Thrown(thrown) => Arc::new(thrown) as Throwable,
    })?;
    match (encoded.json, encoded.error) {
        (Some(json), None) => Ok(json),
        (_, Some(error)) => Err(transport(error.message())),
        (None, None) => Err(transport("Unknown error")),
    }
}

/// Whether a decoded delayed message has the `body` and `headers` that
/// `add()` takes. Others are external payloads, which are added as they
/// are.
fn is_queued_message(message: &PhpArray) -> bool {
    matches!(
        get(message, "body"),
        None | Some(Value::Null | Value::String(_))
    ) && matches!(
        get(message, "headers"),
        None | Some(Value::Null | Value::Array(_))
    )
}

/// `$value < $int`.
fn less_than(value: &Value, int: i64) -> bool {
    match value {
        Value::Int(i) => *i < int,
        other => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP compares an int with a float as floats"
            )]
            let int = int as f64;
            php2rs_compatibility_tools::value::ops::to_float(other) < int
        }
    }
}

/// A key as the string PHP gives for it.
fn key_string(key: &Key) -> String {
    string_of(&key.to_value())
}

/// `substr_count($haystack, $needle)`.
fn count_matches(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|w| *w == needle)
        .count()
}

/// `preg_replace_callback('#\d+$#', fn ($m) => (int) $m[0] + 1, $id)`.
fn increment_trailing_number(id: &str) -> String {
    let digits = id.bytes().rev().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return id.to_owned();
    }
    let (head, tail) = id.split_at(id.len() - digits);
    let next = php2rs_compatibility_tools::value::ops::add(
        &Value::Int(php2rs_compatibility_tools::value::ops::to_int(
            &Value::from(tail),
        )),
        &Value::Int(1),
    )
    .unwrap_or(Value::Null);
    format!("{head}{}", string_of(&next))
}

/// The credentials of `#^scheme:(//)?(?:(?:(?<user>[^:@]*+):)?(?<password>[^@]*+)@)?#`
/// after the scheme and the slashes: the user (when the `user:` part
/// matched) and the password, if the `@` was found.
fn match_credentials(rest: &str) -> Option<(Option<&str>, &str)> {
    // with the user part: [^:@]*+ then ':'
    let user_end = rest.find([':', '@']).unwrap_or(rest.len());
    if rest[user_end..].starts_with(':') {
        let after = &rest[user_end + 1..];
        if let Some(at) = after.find('@') {
            return Some((Some(&rest[..user_end]), &after[..at]));
        }
    }
    // without it: [^@]*+ then '@'
    rest.find('@').map(|at| (None, &rest[..at]))
}

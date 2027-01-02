//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\Connection.php.
//!
//! An AMQP connection. The extension's objects come from an
//! [`AmqpFactory`]: the lapin client's by default, mocks in the tests.
//! The receiver and sender take the connection as
//! [`ConnectionInterface`], so that upstream's tests can mock it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/Connection.php

use std::any::Any;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};

use super::amqp_factory::{AmqpFactory, DefaultAmqpFactory};
use super::amqp_stamp::AmqpStamp;
use crate::ext_amqp::{
    AMQP_DURABLE, AMQP_EX_TYPE_DIRECT, AMQP_EX_TYPE_FANOUT, AMQP_JUST_CONSUME, AMQP_NOPARAM,
    AmqpChannel, AmqpEnvelope, AmqpException, AmqpExceptionClass, AmqpExchange, AmqpQueue,
    is_amqp_connection_exception, is_amqp_exception,
};
use crate::php::{
    array_merge, array_replace_recursive, get, get_array, is_numeric, is_set, key_text, string_of,
    text_of, time, to_bool, today, validate_bool, validate_float, validate_int,
};

const ARGUMENTS_AS_INTEGER: [&str; 7] = [
    "x-delay",
    "x-expires",
    "x-max-length",
    "x-max-length-bytes",
    "x-max-priority",
    "x-message-ttl",
    "x-delivery-limit",
];

const NACK_MESSAGE: &str =
    "Message publication failed due to a negative acknowledgment (nack) from the broker.";

/// @see <https://github.com/php-amqp/php-amqp/blob/master/amqp_connection_resource.h>
const AVAILABLE_OPTIONS: [&str; 27] = [
    "host",
    "port",
    "vhost",
    "user",
    "login",
    "password",
    "queues",
    "exchange",
    "delay",
    "auto_setup",
    "prefetch_count",
    "retry",
    "persistent",
    "frame_max",
    "channel_max",
    "heartbeat",
    "read_timeout",
    "write_timeout",
    "confirm_timeout",
    "connect_timeout",
    "rpc_timeout",
    "cacert",
    "cert",
    "key",
    "verify",
    "sasl_method",
    "connection_name",
];

const AVAILABLE_QUEUE_OPTIONS: [&str; 5] = [
    "binding_keys",
    "binding_arguments",
    "bindings",
    "flags",
    "arguments",
];

const AVAILABLE_BINDING_OPTIONS: [&str; 2] = ["binding_keys", "binding_arguments"];

const AVAILABLE_EXCHANGE_OPTIONS: [&str; 6] = [
    "name",
    "type",
    "default_publish_routing_key",
    "flags",
    "arguments",
    "bindings",
];

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn invalid_argument(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

fn logic(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::Logic, message).into_throwable()
}

fn transport(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message).into_throwable()
}

/// The arguments of [`Connection::publish()`] for one message of a batch.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchMessage {
    pub body: PhpString,
    pub headers: PhpArray,
    pub delay_in_ms: i64,
    pub amqp_stamp: Option<AmqpStamp>,
}

/// The methods of [`Connection`] that the receiver and sender call: what
/// upstream's tests mock with `createMock(Connection::class)`.
pub trait ConnectionInterface: Any + Send + Sync {
    /// `publish($body, $headers, $delayInMs, $amqpStamp)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn publish(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay_in_ms: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()>;

    /// `publishBatch($messages)`: the exceptions that prevented publishing
    /// some messages, by the key of the messages.
    ///
    /// # Errors
    ///
    /// `\AMQPException` when none of the messages could be published.
    fn publish_batch(&self, messages: Vec<(Key, BatchMessage)>) -> Result<Vec<(Key, Throwable)>>;

    /// `countMessagesInQueues()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn count_messages_in_queues(&self) -> Result<i64>;

    /// `get($queueName)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn get(&self, queue_name: &str) -> Result<Option<AmqpEnvelope>>;

    /// `consume($queueNames, $fetchSize)`: the messages with the name of
    /// the queue each was consumed from.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn consume(
        &self,
        queue_names: &[String],
        fetch_size: i64,
    ) -> Result<Vec<(String, AmqpEnvelope)>>;

    /// `getPrefetchCount()`.
    fn get_prefetch_count(&self) -> i64;

    /// `keepalive()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn keepalive(&self) -> Result<()>;

    /// `ack($message, $queueName)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn ack(&self, message: &AmqpEnvelope, queue_name: &str) -> Result<bool>;

    /// `nack($message, $queueName, $flags)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn nack(&self, message: &AmqpEnvelope, queue_name: &str, flags: i64) -> Result<bool>;

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn setup(&self) -> Result<()>;

    /// `getQueueNames()`.
    fn get_queue_names(&self) -> Vec<String>;

    /// `queue($queueName)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn queue(&self, queue_name: &str) -> Result<Arc<dyn AmqpQueue>>;

    /// `close()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    fn close(&self) -> Result<()>;

    /// `clear()`.
    fn clear(&self);
}

/// The connection's lazily made objects and counters.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two auto-setup flags"
)]
struct State {
    auto_setup_exchange: bool,
    auto_setup_delay_exchange: bool,
    amqp_channel: Option<Arc<dyn AmqpChannel>>,
    amqp_publish_channel: Option<Arc<dyn AmqpChannel>>,
    amqp_exchange: Option<Arc<dyn AmqpExchange>>,
    amqp_queues: Vec<(String, Arc<dyn AmqpQueue>)>,
    amqp_delay_exchange: Option<Arc<dyn AmqpExchange>>,
    last_activity_time: i64,
    last_publish_time: i64,
    in_flight_messages: i64,
    publish_seq_no: i64,
    applied_prefetch_count: i64,
    consumers: HashSet<String>,
}

/// The messages of a [`Connection::publish_batch()`], which the confirm
/// callbacks settle.
#[derive(Default)]
struct Batch {
    /// The messages that are not published, or not confirmed when confirms
    /// are enabled, so that a retry publishes only these.
    messages: Vec<(Key, BatchMessage)>,
    /// The keys of the messages waiting for a confirm, by their sequence
    /// number on the channel.
    pending: BTreeMap<i64, Key>,
    exceptions: Vec<(Key, Throwable)>,
}

impl Batch {
    /// The broker confirms messages by their sequence number on the
    /// channel, possibly out of order, and a confirm with the "multiple"
    /// flag settles all the messages up to that number. Tells whether
    /// messages still wait for a confirm.
    fn confirm(&mut self, seq_no: i64, multiple: bool, exception: Option<&Throwable>) -> bool {
        let first = if multiple { i64::MIN } else { seq_no };
        let settled: Vec<i64> = self
            .pending
            .range(first..=seq_no)
            .map(|(n, _)| *n)
            .collect();
        for n in settled {
            let Some(key) = self.pending.remove(&n) else {
                continue;
            };
            self.messages.retain(|(k, _)| *k != key);
            if let Some(exception) = exception {
                self.exceptions.push((key, Arc::clone(exception)));
            }
        }

        !self.pending.is_empty()
    }
}

/// An AMQP connection.
#[expect(
    clippy::struct_field_names,
    reason = "upstream's property names ($connectionOptions...)"
)]
pub struct Connection {
    connection_options: PhpArray,
    exchange_options: PhpArray,
    queues_options: PhpArray,
    amqp_factory: Arc<dyn AmqpFactory>,
    prefetch_count: i64,
    state: Mutex<State>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the connection options hold the password (#[\SensitiveParameter])
        f.debug_struct("Connection")
            .field("exchange_options", &self.exchange_options)
            .field("queues_options", &self.queues_options)
            .finish_non_exhaustive()
    }
}

/// `assertEquals()` of two connections: their options and settings.
impl PartialEq for Connection {
    fn eq(&self, other: &Self) -> bool {
        let options = |c: &Self| {
            let state = c.state();
            Value::Array(PhpArray::list([
                Value::Array(c.connection_options.clone()),
                Value::Array(c.exchange_options.clone()),
                Value::Array(c.queues_options.clone()),
                Value::Bool(state.auto_setup_exchange),
                Value::Bool(state.auto_setup_delay_exchange),
            ]))
        };
        loose_equals(&options(self), &options(other))
    }
}

fn setting(value: Option<&Value>) -> Value {
    value.cloned().unwrap_or(Value::Null)
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\Connection";

    /// `new Connection($connectionOptions, $exchangeOptions, $queuesOptions, $amqpFactory)`.
    pub fn new(
        connection_options: &PhpArray,
        exchange_options: PhpArray,
        queues_options: PhpArray,
        amqp_factory: Option<Arc<dyn AmqpFactory>>,
    ) -> Result<Self> {
        if 0.0
            > get(connection_options, "confirm_timeout")
                .map_or(0.0, php2rs_compatibility_tools::value::ops::to_float)
        {
            return Err(invalid_argument(
                "Option \"confirm_timeout\" of the AMQP Messenger transport must be greater than or equal to zero.",
            ));
        }

        let mut connection_options = connection_options.clone();
        if is_set(&connection_options, "user") {
            if !is_set(&connection_options, "login") {
                let user = setting(get(&connection_options, "user"));
                connection_options.insert("login", user);
            }
            connection_options.remove(&Key::from("user"));
        }

        let mut delay = PhpArray::new();
        delay.insert("exchange_name", Value::from("delays"));
        delay.insert(
            "queue_name_pattern",
            Value::from("delay_%exchange_name%_%routing_key%_%delay%"),
        );
        let mut defaults = PhpArray::new();
        defaults.insert("delay", Value::Array(delay));
        let auto_setup = get(&connection_options, "auto_setup").is_none_or(Value::is_truthy);
        let mut connection_options = array_replace_recursive(&defaults, &[&connection_options]);
        let prefetch_count = get(&connection_options, "prefetch_count")
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
            .max(0);
        if 0 < prefetch_count {
            // a consumer that never returns cannot be stopped, so an unlimited read timeout is not an option here
            let read_timeout = get(&connection_options, "read_timeout")
                .map_or(0.0, php2rs_compatibility_tools::value::ops::to_float);
            connection_options.insert(
                "read_timeout",
                Value::Float(if read_timeout == 0.0 {
                    1.0
                } else {
                    read_timeout
                }),
            );
        }

        Ok(Self {
            prefetch_count,
            connection_options,
            exchange_options,
            queues_options,
            amqp_factory: amqp_factory
                .unwrap_or_else(|| Arc::new(DefaultAmqpFactory::new()) as Arc<dyn AmqpFactory>),
            state: Mutex::new(State {
                auto_setup_exchange: auto_setup,
                auto_setup_delay_exchange: auto_setup,
                ..State::default()
            }),
        })
    }

    /// The connection options (`$connectionOptions`, read by the tests
    /// through reflection).
    #[must_use]
    pub const fn connection_options(&self) -> &PhpArray {
        &self.connection_options
    }

    /// `$exchangeOptions`.
    #[must_use]
    pub const fn exchange_options(&self) -> &PhpArray {
        &self.exchange_options
    }

    /// `$queuesOptions`.
    #[must_use]
    pub const fn queues_options(&self) -> &PhpArray {
        &self.queues_options
    }

    /// `$lastActivityTime`.
    #[must_use]
    pub fn last_activity_time(&self) -> i64 {
        self.state().last_activity_time
    }

    /// `$lastActivityTime = $time` (the tests set it through reflection).
    pub fn set_last_activity_time(&self, time: i64) {
        self.state().last_activity_time = time;
    }

    /// `$inFlightMessages`.
    #[must_use]
    pub fn in_flight_messages(&self) -> i64 {
        self.state().in_flight_messages
    }

    /// `$inFlightMessages = $count` (the tests set it through reflection).
    pub fn set_in_flight_messages(&self, count: i64) {
        self.state().in_flight_messages = count;
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Creates a connection based on the DSN and options.
    ///
    /// Available options:
    ///
    /// ```text
    ///   * host: Hostname of the AMQP service
    ///   * port: Port of the AMQP service
    ///   * vhost: Virtual Host to use with the AMQP service
    ///   * user|login: Username to use to connect the AMQP service
    ///   * password: Password to use to connect to the AMQP service
    ///   * read_timeout: Timeout in for income activity. Note: 0 or greater seconds. May be fractional.
    ///   * write_timeout: Timeout in for outcome activity. Note: 0 or greater seconds. May be fractional.
    ///   * connect_timeout: Connection timeout. Note: 0 or greater seconds. May be fractional.
    ///   * confirm_timeout: Timeout in seconds for confirmation, if none specified transport will not wait for message confirmation. Note: 0 or greater seconds. May be fractional.
    ///   * prefetch_count: Number of messages the broker may push per queue ahead of the acknowledgments (Default: 0).
    ///     Any value greater than zero makes the transport consume messages instead of fetching them one by one, which
    ///     is faster but lets the broker decide in which order the queues are served. The value should be greater than
    ///     the fetch size the worker uses, and it is also how many messages a stopping worker leaves to be redelivered.
    ///     Consuming needs a bounded "read_timeout", which then defaults to 1 second.
    ///   * queues[name]: An array of queues, keyed by the name
    ///     * binding_keys: The binding keys (if any) to bind to this queue
    ///     * binding_arguments: Arguments to be used while binding the queue.
    ///     * flags: Queue flags (Default: AMQP_DURABLE)
    ///     * arguments: Extra arguments
    ///     * bindings[name]: An array of the additional exchanges to bind this queue to, keyed by the name.
    ///       * binding_keys: The binding/routing keys to be used for the binding
    ///       * binding_arguments: Additional binding arguments
    ///   * queues: Set to false (or "queues=false" in the DSN query) to skip binding the default "messages" queue when no queues are defined
    ///   * exchange:
    ///     * name: Name of the exchange. An empty string (name: '') can be used to use the default exchange
    ///     * type: Type of exchange (Default: fanout)
    ///     * default_publish_routing_key: Routing key to use when publishing, if none is specified on the message
    ///     * flags: Exchange flags (Default: AMQP_DURABLE)
    ///     * arguments: Extra arguments
    ///     * bindings[name]: An array of the source exchanges to bind this exchange to, keyed by the name. Binding direction: source exchange -> this exchange
    ///       * binding_keys: The binding/routing keys to be used for the binding
    ///       * binding_arguments: Additional binding arguments
    ///   * delay:
    ///     * queue_name_pattern: Pattern to use to create the queues (Default: "delay_%exchange_name%_%routing_key%_%delay%")
    ///     * exchange_name: Name of the exchange to be used for the delayed/retried messages (Default: "delays")
    ///     * arguments: array of extra delay queue arguments (for example:  ['x-queue-type' => 'classic', 'x-message-deduplication' => true,])
    ///     * granularity: Delays are rounded up to a multiple of this many milliseconds before being used as the
    ///       queue name and the "x-message-ttl" of the delay queue. Since one distinct delay means one delay queue,
    ///       this bounds how many queues randomized delays can create, at the cost of releasing a message slightly
    ///       later than asked. Use a value that is small compared to your delays. By default, delays are rounded up
    ///       to two significant digits (e.g. 5234 becomes 5300 and 52345 becomes 53000), which bounds the number of
    ///       queues whatever the magnitude of the delay is and never delays a message by more than 10%.
    ///       Set it to 1 to publish delays as they are. (Default: 10 ** (floor(log10(delay)) - 1))
    ///     * daily_delay_queues: When true, the current date is appended to the delay queue names
    ///       (e.g. "delay_messages__5000_delay_2025-04-28") and their "x-expires" argument is increased by 24 hours
    ///       (24 * 60 * 60 * 1000 ms), so RabbitMQ deletes them automatically once the day is over. This is useful for
    ///       quorum queues, which do not allow redeclaring a queue to renew its lease. (Default: false)
    ///   * auto_setup: Enable or not the auto-setup of queues and exchanges (Default: true)
    ///
    ///   * Connection tuning options (see <http://www.rabbitmq.com/amqp-0-9-1-reference.html#connection.tune> for details):
    ///     * channel_max: Specifies highest channel number that the server permits. 0 means standard extension limit
    ///       (see PHP_AMQP_MAX_CHANNELS constant)
    ///     * frame_max: The largest frame size that the server proposes for the connection, including frame header
    ///       and end-byte. 0 means standard extension limit (depends on librabbimq default frame size limit)
    ///     * heartbeat: The delay, in seconds, of the connection heartbeat that the server wants.
    ///       0 means the server does not want a heartbeat. Note, librabbitmq has limited heartbeat support,
    ///       which means heartbeats checked only during blocking calls.
    ///
    ///   TLS support (see <https://www.rabbitmq.com/ssl.html> for details):
    ///     * cacert: Path to the CA cert file in PEM format.
    ///     * cert: Path to the client certificate in PEM format.
    ///     * key: Path to the client key in PEM format.
    ///     * verify: Enable or disable peer verification. If peer verification is enabled then the common name in the
    ///       server certificate must match the server name. Peer verification is enabled by default.
    /// ```
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` or `LogicException` for invalid options.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, ported statement by statement"
    )]
    pub fn from_dsn(
        dsn: &str,
        options: &PhpArray,
        amqp_factory: Option<Arc<dyn AmqpFactory>>,
    ) -> Result<Self> {
        let params =
            if let Some(url) = php2rs_compatibility_tools::value::url::parse_url(dsn.as_bytes()) {
                url.to_array()
            } else {
                // this is a valid URI that parse_url cannot handle when you want to pass all parameters as options
                if !["amqp://", "amqps://"].contains(&dsn) {
                    return Err(invalid_argument("The given AMQP DSN is invalid."));
                }
                PhpArray::new()
            };

        let use_amqps = dsn.starts_with("amqps://");
        let path_parts = trim_slashes(get(&params, "path"));
        let exchange_name = path_parts
            .get(1)
            .cloned()
            .unwrap_or_else(|| PhpString::from("messages"));
        let parsed_query = php2rs_compatibility_tools::value::vars::parse_str(
            get(&params, "query").map_or_default(string_of).as_bytes(),
        );
        let port = if use_amqps { 5671 } else { 5672 };

        let mut base = PhpArray::new();
        base.insert(
            "host",
            get(&params, "host")
                .cloned()
                .unwrap_or_else(|| Value::from("localhost")),
        );
        base.insert(
            "port",
            get(&params, "port").cloned().unwrap_or(Value::Int(port)),
        );
        base.insert(
            "vhost",
            path_parts.first().map_or_else(
                || Value::from("/"),
                |vhost| {
                    Value::String(PhpString::from(
                        php2rs_compatibility_tools::value::url::rawurldecode(vhost.as_bytes()),
                    ))
                },
            ),
        );
        let mut exchange = PhpArray::new();
        exchange.insert("name", Value::String(exchange_name.clone()));
        base.insert("exchange", Value::Array(exchange));
        let mut amqp_options = array_replace_recursive(&base, &[options, &parsed_query]);

        validate_options(&amqp_options)?;

        if let Some(user) = get(&params, "user") {
            amqp_options.insert(
                "login",
                Value::String(PhpString::from(
                    php2rs_compatibility_tools::value::url::rawurldecode(
                        string_of(user).as_bytes(),
                    ),
                )),
            );
        }

        if let Some(pass) = get(&params, "pass") {
            amqp_options.insert(
                "password",
                Value::String(PhpString::from(
                    php2rs_compatibility_tools::value::url::rawurldecode(
                        string_of(pass).as_bytes(),
                    ),
                )),
            );
        }

        let queues_options = match get(&amqp_options, "queues").cloned().unwrap_or(Value::Bool(true)) {
            Value::Array(queues) => queues,
            other => {
                if validate_bool(&other).ok_or_else(|| {
                    invalid_argument(
                        "Option \"queues\" of the AMQP Messenger transport must be an array or a boolean.",
                    )
                })? {
                    let mut queues = PhpArray::new();
                    queues.insert(exchange_name, Value::Array(PhpArray::new()));
                    queues
                } else {
                    PhpArray::new()
                }
            }
        };

        let exchange_options = match get(&amqp_options, "exchange") {
            Some(Value::Array(exchange)) => exchange.clone(),
            _ => PhpArray::new(),
        };
        amqp_options.remove(&Key::from("queues"));
        amqp_options.remove(&Key::from("exchange"));

        for k in ["heartbeat", "prefetch_count", "sasl_method"] {
            if let Some(value) = given(&amqp_options, k) {
                let int = validate_int(&value).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the AMQP Messenger transport must be an integer."
                    ))
                })?;
                amqp_options.insert(k, Value::Int(int));
            }
        }

        for k in [
            "read_timeout",
            "write_timeout",
            "connect_timeout",
            "rpc_timeout",
            "confirm_timeout",
        ] {
            if let Some(value) = given(&amqp_options, k) {
                let float = validate_float(&value).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the AMQP Messenger transport must be a number."
                    ))
                })?;
                amqp_options.insert(k, Value::Float(float));
            }
        }

        for (k, message) in [
            (
                "auto_setup",
                "Option \"auto_setup\" of the AMQP Messenger transport must be a boolean.",
            ),
            (
                "persistent",
                "Option \"persistent\" of the AMQP Messenger transport must be a boolean.",
            ),
        ] {
            if let Some(value) = get(&amqp_options, k).cloned() {
                let b = validate_bool(&value).ok_or_else(|| invalid_argument(message))?;
                amqp_options.insert(k, Value::Bool(b));
            }
        }

        if let Some(Value::Array(delay)) = get(&amqp_options, "delay").cloned()
            && let Some(daily) = get(&delay, "daily_delay_queues")
        {
            let b = validate_bool(daily).ok_or_else(|| {
                invalid_argument(
                    "Option \"delay.daily_delay_queues\" of the AMQP Messenger transport must be a boolean.",
                )
            })?;
            let mut delay = delay.clone();
            delay.insert("daily_delay_queues", Value::Bool(b));
            amqp_options.insert("delay", Value::Array(delay));
        }

        if let Some(Value::Array(delay)) = get(&amqp_options, "delay").cloned()
            && let Some(granularity) = get(&delay, "granularity")
        {
            let granularity = validate_int(granularity).filter(|g| *g >= 1).ok_or_else(|| {
                invalid_argument(format!(
                    "The \"delay.granularity\" option of the AMQP Messenger transport must be a positive integer, \"{}\" given.",
                    text_of(granularity)
                ))
            })?;
            let mut delay = delay.clone();
            delay.insert("granularity", Value::Int(granularity));
            amqp_options.insert("delay", Value::Array(delay));
        }

        let mut normalized_queues = PhpArray::new();
        for (name, options_of_queue) in queues_options.iter() {
            let mut one_queue = match options_of_queue {
                Value::Array(a) => a.clone(),
                _ => PhpArray::new(),
            };
            if let Some(arguments) = get_array(&one_queue, "arguments") {
                let arguments = normalize_queue_arguments(arguments)?;
                one_queue.insert("arguments", Value::Array(arguments));
            }
            normalized_queues.insert(name.clone(), Value::Array(one_queue));
        }

        if !use_amqps {
            for k in ["cacert", "cert", "key", "verify"] {
                amqp_options.remove(&Key::from(k));
            }
        }

        if use_amqps && !has_ca_cert_configured(&amqp_options) {
            return Err(invalid_argument(
                "No CA certificate has been provided. Set \"amqp.cacert\" in your php.ini or pass the \"cacert\" parameter in the DSN to use SSL. Alternatively, you can use amqp:// to use without SSL.",
            ));
        }

        // ext-amqp casts "verify" to an integer, which turns null and strings like "true" into false
        match get(&amqp_options, "verify").cloned() {
            None => {
                amqp_options.remove(&Key::from("verify"));
            }
            Some(verify) => {
                let b = validate_bool(&verify).ok_or_else(|| {
                    invalid_argument(
                        "Option \"verify\" of the AMQP Messenger transport must be a boolean.",
                    )
                })?;
                amqp_options.insert("verify", Value::Bool(b));
            }
        }

        Self::new(
            &amqp_options,
            exchange_options,
            normalized_queues,
            amqp_factory,
        )
    }

    /// `publish($body, $headers, $delayInMs, $amqpStamp)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn publish(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay_in_ms: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        self.clear_when_disconnected()?;

        if self.state().auto_setup_exchange {
            self.setup_exchange_and_queues()?; // also setup normal exchange for delayed messages so delay queue can DLX messages to it
        }

        self.with_connection_exception_retry(|| {
            self.publish_message(body, headers, delay_in_ms, amqp_stamp)?;

            if let Some(confirm_timeout) = self.confirm_timeout() {
                let channel = self.publish_channel()?;
                let seq_no = self.state().publish_seq_no;
                // the confirm of a message published before this one, which timed out, keeps the wait going
                channel.set_confirm_callback(
                    Some(Box::new(move |confirmed_seq_no, _| {
                        Ok(confirmed_seq_no < seq_no)
                    })),
                    Some(Box::new(move |confirmed_seq_no, _, _| {
                        if confirmed_seq_no < seq_no {
                            Ok(true)
                        } else {
                            Err(transport(NACK_MESSAGE))
                        }
                    })),
                )?;
                channel.wait_for_confirm(confirm_timeout)?;
            }
            Ok(())
        })
    }

    /// Publishes messages, waiting for the confirms of all of them at once when the `confirm_timeout` option is set.
    ///
    /// Gives the exceptions (`TransportException`) that prevented
    /// publishing some messages, by the key of the messages.
    ///
    /// # Errors
    ///
    /// `\AMQPException` when none of the messages could be published.
    pub fn publish_batch(
        &self,
        messages: Vec<(Key, BatchMessage)>,
    ) -> Result<Vec<(Key, Throwable)>> {
        self.clear_when_disconnected()?;

        if self.state().auto_setup_exchange {
            self.setup_exchange_and_queues()?;
        }

        let confirm_timeout = self.confirm_timeout();
        let batch = Arc::new(Mutex::new(Batch {
            messages,
            ..Batch::default()
        }));

        let published = self.with_connection_exception_retry(|| {
            let messages = {
                let mut batch = lock(&batch);
                batch.pending.clear();
                batch.messages.clone()
            };

            for (key, message) in messages {
                self.publish_message(
                    &message.body,
                    &message.headers,
                    message.delay_in_ms,
                    message.amqp_stamp.as_ref(),
                )?;

                let mut batch = lock(&batch);
                if confirm_timeout.is_none() {
                    batch.messages.retain(|(k, _)| *k != key);
                } else {
                    let seq_no = self.state().publish_seq_no;
                    batch.pending.insert(seq_no, key);
                }
            }

            match confirm_timeout {
                Some(timeout) => self.wait_for_confirms(&batch, timeout),
                None => Ok(()),
            }
        });

        let mut batch = std::mem::take(&mut *lock(&batch));
        match published {
            Ok(()) => {}
            Err(e) if is_amqp_exception(&e) => {
                let e = MessengerException::new(ExceptionClass::Transport, e.message())
                    .with_previous(e)
                    .into_throwable();
                for (key, _) in batch.messages {
                    if !batch.exceptions.iter().any(|(k, _)| *k == key) {
                        batch.exceptions.push((key, Arc::clone(&e)));
                    }
                }
            }
            Err(e) => return Err(e),
        }

        Ok(batch.exceptions)
    }

    /// `confirm_timeout`, when it is set.
    fn confirm_timeout(&self) -> Option<f64> {
        given(&self.connection_options, "confirm_timeout")
            .map(|t| php2rs_compatibility_tools::value::ops::to_float(&t))
    }

    fn publish_message(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay_in_ms: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        if 0 < delay_in_ms {
            return self.publish_with_delay(body, headers, delay_in_ms, amqp_stamp);
        }

        let exchange = if amqp_stamp.is_some_and(AmqpStamp::is_retry_attempt) {
            self.get_default_exchange()?
        } else {
            self.exchange()?
        };
        self.publish_on_exchange(
            &exchange,
            body,
            self.get_routing_key_for_message(amqp_stamp).as_deref(),
            headers,
            amqp_stamp,
        )
    }

    fn wait_for_confirms(&self, batch: &Arc<Mutex<Batch>>, timeout: f64) -> Result<()> {
        if lock(batch).pending.is_empty() {
            return Ok(());
        }

        let channel = self.publish_channel()?;
        let (acked, nacked) = (Arc::clone(batch), Arc::clone(batch));
        channel.set_confirm_callback(
            Some(Box::new(move |seq_no, multiple| {
                Ok(lock(&acked).confirm(seq_no, multiple, None))
            })),
            Some(Box::new(move |seq_no, multiple, _| {
                Ok(lock(&nacked).confirm(seq_no, multiple, Some(&transport(NACK_MESSAGE))))
            })),
        )?;

        // a basic.return from the broker also ends the wait
        while !lock(batch).pending.is_empty() {
            channel.wait_for_confirm(timeout)?;
        }
        Ok(())
    }

    /// Returns an approximate count of the messages in defined queues.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn count_messages_in_queues(&self) -> Result<i64> {
        let mut sum = 0;
        for queue_name in self.get_queue_names() {
            sum += self.queue(&queue_name)?.declare_queue()?;
        }
        Ok(sum)
    }

    fn publish_with_delay(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        let routing_key = self.get_routing_key_for_message(amqp_stamp);
        let is_retry_attempt = amqp_stamp.is_some_and(AmqpStamp::is_retry_attempt);

        // the delay is part of the queue name and of its "x-message-ttl", so each distinct value needs its
        // own queue; rounding up keeps randomized delays spread over a bounded number of queues. The default
        // keeps two significant digits, which bounds that number whatever the magnitude of the delay is.
        let granularity = self.delay_option("granularity").map_or_else(
            || 10_i64.pow(delay.checked_ilog10().unwrap_or_default().saturating_sub(1)),
            |g| php2rs_compatibility_tools::value::ops::to_int(&g),
        );
        let delay = if 1 < granularity {
            delay
                .saturating_add(granularity - 1)
                .div_euclid(granularity)
                .saturating_mul(granularity)
        } else {
            delay
        };

        let delay_queue_name =
            self.get_routing_key_for_delay(delay, routing_key.as_deref(), is_retry_attempt);
        self.setup_delay(
            delay,
            routing_key.as_deref(),
            is_retry_attempt,
            &delay_queue_name,
        )?;

        // an expiration shorter than the delay would release the message early, and the delay queue removes the expiration when it releases the message
        let stripped;
        let amqp_stamp = match amqp_stamp {
            Some(stamp) if is_set(stamp.get_attributes(), "expiration") => {
                let mut attributes = stamp.get_attributes().clone();
                attributes.remove(&Key::from("expiration"));
                stripped = AmqpStamp::new(
                    stamp.get_routing_key().map(str::to_owned),
                    stamp.get_flags(),
                    attributes,
                );
                Some(&stripped)
            }
            other => other,
        };

        self.publish_on_exchange(
            &self.get_delay_exchange()?,
            body,
            Some(&delay_queue_name),
            headers,
            amqp_stamp,
        )
    }

    fn publish_on_exchange(
        &self,
        exchange: &Arc<dyn AmqpExchange>,
        body: &PhpString,
        routing_key: Option<&str>,
        headers: &PhpArray,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        let mut attributes = amqp_stamp.map_or_default(|s| s.get_attributes().clone());
        let stamp_headers = get_array(&attributes, "headers")
            .cloned()
            .unwrap_or_default();
        attributes.insert(
            "headers",
            Value::Array(array_merge(&stamp_headers, headers)),
        );
        if !is_set(&attributes, "delivery_mode") {
            attributes.insert("delivery_mode", Value::Int(2));
        }
        if !is_set(&attributes, "timestamp") {
            attributes.insert("timestamp", Value::Int(time()));
        }

        {
            let mut state = self.state();
            state.last_activity_time = time();
            state.last_publish_time = state.last_activity_time;
        }

        exchange.publish(
            body,
            routing_key,
            amqp_stamp.map_or(AMQP_NOPARAM, AmqpStamp::get_flags),
            &attributes,
        )?;

        self.state().publish_seq_no += 1;
        Ok(())
    }

    fn delay_option(&self, key: &str) -> Option<Value> {
        get_array(&self.connection_options, "delay").and_then(|d| get(d, key).cloned())
    }

    fn daily_delay_queues(&self) -> bool {
        self.delay_option("daily_delay_queues")
            .is_some_and(|v| v.is_truthy())
    }

    fn setup_delay(
        &self,
        delay: i64,
        routing_key: Option<&str>,
        is_retry_attempt: bool,
        delay_queue_name: &str,
    ) -> Result<()> {
        if self.state().auto_setup_delay_exchange {
            self.setup_delay_exchange()?;
        }

        let queue =
            self.create_delay_queue(delay, routing_key, is_retry_attempt, delay_queue_name)?;
        queue.declare_queue()?; // the delay queue always need to be declared because the name is dynamic and cannot be declared in advance
        queue.bind(
            &self
                .delay_option("exchange_name")
                .map_or_default(|v| text_of(&v)),
            Some(delay_queue_name),
            &PhpArray::new(),
        )
    }

    fn get_delay_exchange(&self) -> Result<Arc<dyn AmqpExchange>> {
        let cached = self.state().amqp_delay_exchange.clone();
        if let Some(exchange) = cached {
            return Ok(exchange);
        }
        let exchange = self
            .amqp_factory
            .create_exchange(&self.publish_channel()?)?;
        exchange.set_name(Some(
            &self
                .delay_option("exchange_name")
                .map_or_default(|v| text_of(&v)),
        ));
        exchange.set_type(Some(AMQP_EX_TYPE_DIRECT));
        exchange.set_flags(Some(AMQP_DURABLE));
        self.state().amqp_delay_exchange = Some(Arc::clone(&exchange));
        Ok(exchange)
    }

    /// Creates a delay queue that will delay for a certain amount of time.
    ///
    /// This works by setting message TTL for the delay and pointing
    /// the dead letter exchange to the original exchange. The result
    /// is that after the TTL, the message is sent to the dead-letter-exchange,
    /// which is the original exchange, resulting on it being put back into
    /// the original queue.
    fn create_delay_queue(
        &self,
        delay: i64,
        routing_key: Option<&str>,
        is_retry_attempt: bool,
        delay_queue_name: &str,
    ) -> Result<Arc<dyn AmqpQueue>> {
        let queue = self.amqp_factory.create_queue(&self.publish_channel()?)?;
        queue.set_name(delay_queue_name);
        queue.set_flags(Some(AMQP_DURABLE));
        let queue_expiration_base = if self.daily_delay_queues() {
            24 * 60 * 60 * 1000
        } else {
            0
        };
        let mut arguments = PhpArray::new();
        arguments.insert("x-message-ttl", Value::Int(delay));
        // delete the delay queue 10 seconds after the message expires
        // publishing another message redeclares the queue which renews the lease;
        // quorum queues cannot be redeclared, so daily_delay_queues=true adds 24 hours (24 * 60 * 60 * 1000 ms)
        // to the lease and uses a per-day queue name instead, letting RabbitMQ clean up old queues by itself
        arguments.insert(
            "x-expires",
            Value::Int(queue_expiration_base + delay + 10000),
        );
        // message should be broadcast to all consumers during delay, but to only one queue during retry
        // empty name is default direct exchange
        arguments.insert(
            "x-dead-letter-exchange",
            if is_retry_attempt {
                Value::from("")
            } else {
                setting(get(&self.exchange_options, "name"))
            },
        );
        // after being released from to DLX, make sure the original routing key will be used
        // we must use an empty string instead of null for the argument to be picked up
        arguments.insert(
            "x-dead-letter-routing-key",
            Value::from(routing_key.unwrap_or_default()),
        );
        let extra = match self.delay_option("arguments") {
            Some(Value::Array(a)) => a,
            _ => PhpArray::new(),
        };
        queue.set_arguments(&array_merge(&arguments, &extra))?;

        Ok(queue)
    }

    fn get_routing_key_for_delay(
        &self,
        delay: i64,
        final_routing_key: Option<&str>,
        is_retry_attempt: bool,
    ) -> String {
        let action = if is_retry_attempt { "_retry" } else { "_delay" };
        let date = if self.daily_delay_queues() {
            format!("_{}", today())
        } else {
            String::new()
        };

        let pattern = self
            .delay_option("queue_name_pattern")
            .map_or_default(|v| text_of(&v));
        let exchange_name = get(&self.exchange_options, "name").map_or_default(text_of);
        // str_replace() replaces the search strings one after the other
        let name = pattern
            .replace("%delay%", &delay.to_string())
            .replace("%exchange_name%", &exchange_name)
            .replace("%routing_key%", final_routing_key.unwrap_or_default());
        format!("{name}{action}{date}")
    }

    /// Gets a message from the specified queue.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn get(&self, queue_name: &str) -> Result<Option<AmqpEnvelope>> {
        self.clear_when_disconnected()?;

        if self.state().auto_setup_exchange {
            self.setup_exchange_and_queues()?;
        }

        let queue = self.queue(queue_name)?;

        let message = self.hold_signals(|| queue.get(AMQP_NOPARAM))?;
        if message.is_some() {
            self.state().in_flight_messages += 1;
        }

        Ok(message)
    }

    /// Fetches up to `fetch_size` messages from the given queues, using a long lived consumer.
    ///
    /// Unlike `get()`, which asks the broker for one message at a time, this registers a consumer per
    /// queue and lets the broker push messages as they come. On an idle queue, the call returns once
    /// the connection read timeout expires.
    ///
    /// Gives the queue name each message was consumed from.
    ///
    /// # Errors
    ///
    /// `\AMQPException`, or a `LogicException` without the
    /// `prefetch_count` option.
    pub fn consume(
        &self,
        queue_names: &[String],
        fetch_size: i64,
    ) -> Result<Vec<(String, AmqpEnvelope)>> {
        if self.prefetch_count == 0 {
            return Err(logic(
                "Consuming requires the \"prefetch_count\" option to be set on the transport.",
            ));
        }

        self.clear_when_disconnected()?;

        if self.state().auto_setup_exchange {
            self.setup_exchange_and_queues()?;
        }

        let prefetch_count = self.prefetch_count.max(fetch_size);

        if prefetch_count != self.state().applied_prefetch_count {
            let channel = self.channel()?;
            self.state().applied_prefetch_count = prefetch_count;
            channel.set_prefetch_count(prefetch_count)?;
        }

        {
            let mut state = self.state();
            if state.consumers.is_empty() {
                // exchanges created before consuming use the consume channel, and publishing may now need a connection of its own
                state.amqp_exchange = None;
                state.amqp_delay_exchange = None;
            }
        }

        let mut any_queue = None;

        for queue_name in queue_names {
            let queue = self.queue(queue_name)?;

            if !self.state().consumers.contains(queue_name) {
                queue.consume(None, AMQP_NOPARAM)?;
                self.state().consumers.insert(queue_name.clone());
            }
            any_queue = Some(queue);
        }

        let Some(any_queue) = any_queue else {
            return Ok(Vec::new());
        };

        self.hold_signals(|| {
            let mut messages = Vec::new();
            // any queue of the channel reads every consumer of the connection, the extension routes
            // each message back to the queue its consumer tag belongs to
            self.wait_for_messages(&any_queue, &mut messages, 1)?;

            if !messages.is_empty() && 1 < fetch_size {
                // the rest of the batch is whatever the broker already pushed: filling it must not
                // hold the messages at hand for as long as the read timeout
                let amqp_connection = any_queue.get_connection();
                let read_timeout = amqp_connection.get_read_timeout();
                amqp_connection.set_read_timeout(0.001)?;

                let waited = self.wait_for_messages(&any_queue, &mut messages, fetch_size);
                amqp_connection.set_read_timeout(read_timeout)?;
                waited?;
            }

            Ok(messages)
        })
    }

    fn wait_for_messages(
        &self,
        queue: &Arc<dyn AmqpQueue>,
        messages: &mut Vec<(String, AmqpEnvelope)>,
        limit: i64,
    ) -> Result<()> {
        let mut callback = |envelope: AmqpEnvelope, queue: &dyn AmqpQueue| {
            messages.push((queue.get_name().unwrap_or_default(), envelope));
            self.state().in_flight_messages += 1;

            Ok(i64::try_from(messages.len()).unwrap_or(i64::MAX) < limit)
        };

        match queue.consume(Some(&mut callback), AMQP_JUST_CONSUME) {
            // the extension reports the read timeout as an error, it is the normal end of a wait
            Err(e)
                if e.is_a(AmqpExceptionClass::Queue.name())
                    && e.message()
                        .to_string_lossy()
                        .contains("Consumer timeout exceed") =>
            {
                Ok(())
            }
            result => result,
        }
    }

    /// Runs `fetch` with asynchronous signal dispatching suspended.
    ///
    /// Signals raised while the extension waits for the broker are dropped by PHP's engine when the
    /// wait ends by throwing, which is what a read timeout does. Holding the signals here and
    /// dispatching them once the extension is done costs nothing on engines that do not drop them:
    /// symfony/console's `pcntl` emulation, the source of the signals here, does not.
    fn hold_signals<T>(&self, fetch: impl FnOnce() -> Result<T>) -> Result<T> {
        #[cfg(feature = "console")]
        let async_signals = symfony_console::pcntl::pcntl_async_signals(Some(false));

        let fetched = fetch();
        self.state().last_activity_time = time();

        #[cfg(feature = "console")]
        if async_signals {
            symfony_console::pcntl::pcntl_async_signals(Some(true));
            symfony_console::pcntl::pcntl_signal_dispatch()
                .map_err(|e| Arc::new(e.into_thrown()) as Throwable)?;
        }

        fetched
    }

    /// `getPrefetchCount()`.
    #[must_use]
    pub const fn get_prefetch_count(&self) -> i64 {
        self.prefetch_count
    }

    fn after_acknowledge(&self) {
        let mut state = self.state();
        state.last_activity_time = time();
        state.in_flight_messages = 0.max(state.in_flight_messages - 1);
    }

    /// `ack($message, $queueName)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn ack(&self, message: &AmqpEnvelope, queue_name: &str) -> Result<bool> {
        let result = self
            .queue(queue_name)
            .and_then(|queue| queue.ack(message.get_delivery_tag(), AMQP_NOPARAM));
        self.after_acknowledge();
        result.map(|()| true)
    }

    /// `nack($message, $queueName, $flags)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn nack(&self, message: &AmqpEnvelope, queue_name: &str, flags: i64) -> Result<bool> {
        let result = self
            .queue(queue_name)
            .and_then(|queue| queue.nack(message.get_delivery_tag(), flags));
        self.after_acknowledge();
        result.map(|()| true)
    }

    /// `keepalive()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn keepalive(&self) -> Result<()> {
        // qos() with the current limits changes nothing on the channel, it is sent for the traffic it generates
        let channel = self.channel()?;
        let applied_prefetch_count = self.state().applied_prefetch_count;
        channel.qos(0, applied_prefetch_count)?;
        self.state().last_activity_time = time();
        Ok(())
    }

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn setup(&self) -> Result<()> {
        self.setup_exchange_and_queues()?;
        self.setup_delay_exchange()
    }

    fn exchange_name(&self) -> Value {
        setting(get(&self.exchange_options, "name"))
    }

    fn uses_named_exchange(&self) -> bool {
        // '' !== $this->exchangeOptions['name']
        !matches!(self.exchange_name(), Value::String(ref s) if s.as_bytes().is_empty())
    }

    fn setup_exchange_and_queues(&self) -> Result<()> {
        let exchange = self.exchange()?;
        if self.uses_named_exchange() {
            exchange.declare_exchange()?;
        }

        if let Some(bindings) = get_array(&self.exchange_options, "bindings") {
            for (exchange_name, exchange_config) in bindings.iter() {
                let exchange_name = key_text(exchange_name);
                let binding_keys = match exchange_config {
                    Value::Array(config) => match get(config, "binding_keys") {
                        Some(Value::Array(keys)) if !keys.is_empty() => {
                            Some((keys.clone(), config.clone()))
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let Some((binding_keys, config)) = binding_keys else {
                    return Err(invalid_argument(format!(
                        "The \"binding_keys\" option must be set to a non-empty array for exchange \"{exchange_name}\"."
                    )));
                };
                let arguments = get_array(&config, "binding_arguments")
                    .cloned()
                    .unwrap_or_default();
                for binding_key in binding_keys.values() {
                    self.exchange()?.bind(
                        &exchange_name,
                        Some(&text_of(binding_key)),
                        &arguments,
                    )?;
                }
            }
        }

        for (queue_name, queue_config) in self.queues_options.iter() {
            let queue_name = key_text(queue_name);
            self.queue(&queue_name)?.declare_queue()?;
            if self.uses_named_exchange() {
                let config = match queue_config {
                    Value::Array(c) => c.clone(),
                    _ => PhpArray::new(),
                };
                let binding_keys: Vec<Option<String>> = match get(&config, "binding_keys") {
                    Some(Value::Array(keys)) => keys
                        .values()
                        .map(|k| (!matches!(k, Value::Null)).then(|| text_of(k)))
                        .collect(),
                    Some(other) => vec![Some(text_of(other))],
                    None => vec![None],
                };
                let arguments = get_array(&config, "binding_arguments")
                    .cloned()
                    .unwrap_or_default();
                for binding_key in binding_keys {
                    self.queue(&queue_name)?.bind(
                        &text_of(&self.exchange_name()),
                        binding_key.as_deref(),
                        &arguments,
                    )?;
                }
            }

            let Value::Array(config) = queue_config else {
                continue;
            };
            let Some(bindings) = get_array(config, "bindings") else {
                continue;
            };
            for (exchange_name, queue_binding) in bindings.iter() {
                let config = match queue_binding {
                    Value::Array(c) => c.clone(),
                    _ => PhpArray::new(),
                };
                let binding_keys = match get(&config, "binding_keys") {
                    Some(Value::Array(keys)) => keys.values().cloned().collect(),
                    _ => vec![Value::Null],
                };
                let arguments = get_array(&config, "binding_arguments")
                    .cloned()
                    .unwrap_or_default();
                for binding_key in binding_keys {
                    let binding_key =
                        (!matches!(binding_key, Value::Null)).then(|| text_of(&binding_key));
                    self.queue(&queue_name)?.bind(
                        &key_text(exchange_name),
                        binding_key.as_deref(),
                        &arguments,
                    )?;
                }
            }
        }
        self.state().auto_setup_exchange = false;
        Ok(())
    }

    fn setup_delay_exchange(&self) -> Result<()> {
        self.get_delay_exchange()?.declare_exchange()?;
        self.state().auto_setup_delay_exchange = false;
        Ok(())
    }

    /// `getQueueNames()`.
    #[must_use]
    pub fn get_queue_names(&self) -> Vec<String> {
        self.queues_options.keys().map(key_text).collect()
    }

    fn persistent(&self) -> bool {
        get(&self.connection_options, "persistent").is_some_and(to_bool)
    }

    /// `channel()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException` when the broker cannot be reached.
    pub fn channel(&self) -> Result<Arc<dyn AmqpChannel>> {
        let channel = self.state().amqp_channel.clone();
        let Some(channel) = channel else {
            let channel = self.connect(self.persistent())?;
            self.state().amqp_channel = Some(Arc::clone(&channel));
            self.enable_confirms(&channel)?;
            self.state().last_activity_time = time();
            return Ok(channel);
        };

        let (last_activity_time, in_flight_messages) = {
            let state = self.state();
            (state.last_activity_time, state.in_flight_messages)
        };
        if self.heartbeat_expired(last_activity_time) && in_flight_messages == 0 {
            let connection = channel.get_connection();
            if self.persistent() {
                connection.pdisconnect()?;
            } else {
                connection.disconnect()?;
            }
        }

        Ok(channel)
    }

    /// `0 < $heartbeat && time() > $time + 2 * $heartbeat`.
    fn heartbeat_expired(&self, since: i64) -> bool {
        let heartbeat = setting(get(&self.connection_options, "heartbeat"));
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares the int time with the int or float heartbeat sum as numbers"
        )]
        let expired = time() as f64
            > since as f64 + 2.0 * php2rs_compatibility_tools::value::ops::to_float(&heartbeat);
        php2rs_compatibility_tools::value::ops::less(&Value::Int(0), &heartbeat) && expired
    }

    /// Returns the channel messages are published on.
    ///
    /// When the connection consumes, the broker pushes deliveries as soon as a prefetch slot is free.
    /// The extension fails when it reads a delivery while it waits for a publisher confirm, even on another channel of the same connection.
    /// So a consuming connection waits for confirms on a connection of its own.
    /// That connection is never persistent: only long running workers consume.
    fn publish_channel(&self) -> Result<Arc<dyn AmqpChannel>> {
        if self.state().consumers.is_empty() || self.confirm_timeout().is_none() {
            return self.channel();
        }

        let (channel, last_publish_time) = {
            let state = self.state();
            (state.amqp_publish_channel.clone(), state.last_publish_time)
        };
        let Some(channel) = channel else {
            let channel = self.connect(false)?;
            self.state().amqp_publish_channel = Some(Arc::clone(&channel));
            self.enable_confirms(&channel)?;
            self.state().last_publish_time = time();
            return Ok(channel);
        };
        if self.heartbeat_expired(last_publish_time) {
            channel.get_connection().disconnect()?;
        }

        Ok(channel)
    }

    fn connect(&self, persistent: bool) -> Result<Arc<dyn AmqpChannel>> {
        let connection = self
            .amqp_factory
            .create_connection(&self.connection_options)?;
        let connected = if persistent {
            connection.pconnect()
        } else {
            connection.connect()
        };
        if let Err(e) = connected {
            if is_amqp_connection_exception(&e) {
                return Err(AmqpException::new(
                    AmqpExceptionClass::Exception,
                    "Could not connect to the AMQP server. Please verify the provided DSN.",
                )
                .with_previous(e)
                .into_throwable());
            }
            return Err(e);
        }

        self.amqp_factory.create_channel(&connection)
    }

    fn enable_confirms(&self, channel: &Arc<dyn AmqpChannel>) -> Result<()> {
        if self.confirm_timeout().is_none() {
            return Ok(());
        }

        channel.confirm_select()?;
        self.state().publish_seq_no = 0;
        channel.set_confirm_callback(
            Some(Box::new(|_, _| Ok(false))),
            Some(Box::new(|_, _, _| Err(transport(NACK_MESSAGE)))),
        )
    }

    /// `queue($queueName)`.
    ///
    /// # Errors
    ///
    /// `\AMQPException` when the broker cannot be reached.
    pub fn queue(&self, queue_name: &str) -> Result<Arc<dyn AmqpQueue>> {
        if let Some((_, queue)) = self
            .state()
            .amqp_queues
            .iter()
            .find(|(name, _)| name == queue_name)
        {
            return Ok(Arc::clone(queue));
        }
        let queue_config = match self.queues_options.get(&Key::from(queue_name)) {
            Some(Value::Array(config)) => config.clone(),
            _ => PhpArray::new(),
        };

        let amqp_queue = self.amqp_factory.create_queue(&self.channel()?)?;
        amqp_queue.set_name(queue_name);
        amqp_queue.set_flags(Some(
            get(&queue_config, "flags")
                .map_or(AMQP_DURABLE, php2rs_compatibility_tools::value::ops::to_int),
        ));

        if let Some(arguments) = get(&queue_config, "arguments") {
            let arguments = match arguments {
                Value::Array(a) => a.clone(),
                _ => PhpArray::new(),
            };
            amqp_queue.set_arguments(&arguments)?;
        }

        self.state()
            .amqp_queues
            .push((queue_name.to_owned(), Arc::clone(&amqp_queue)));

        Ok(amqp_queue)
    }

    /// `exchange()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException` when the broker cannot be reached.
    pub fn exchange(&self) -> Result<Arc<dyn AmqpExchange>> {
        let cached = self.state().amqp_exchange.clone();
        if let Some(exchange) = cached {
            return Ok(exchange);
        }
        let exchange = self
            .amqp_factory
            .create_exchange(&self.publish_channel()?)?;
        let name = self.exchange_name();
        exchange.set_name(
            (!matches!(name, Value::Null))
                .then(|| text_of(&name))
                .as_deref(),
        );
        let default_exchange_type = if self.uses_named_exchange() {
            AMQP_EX_TYPE_FANOUT
        } else {
            AMQP_EX_TYPE_DIRECT
        };
        exchange.set_type(Some(
            &get(&self.exchange_options, "type")
                .map_or_else(|| default_exchange_type.to_owned(), text_of),
        ));
        if self.uses_named_exchange() {
            exchange.set_flags(Some(
                get(&self.exchange_options, "flags")
                    .map_or(AMQP_DURABLE, php2rs_compatibility_tools::value::ops::to_int),
            ));

            if let Some(arguments) = get(&self.exchange_options, "arguments") {
                let arguments = match arguments {
                    Value::Array(a) => a.clone(),
                    _ => PhpArray::new(),
                };
                exchange.set_arguments(&arguments)?;
            }
        }
        self.state().amqp_exchange = Some(Arc::clone(&exchange));

        Ok(exchange)
    }

    fn clear_when_disconnected(&self) -> Result<()> {
        if !self.channel()?.is_connected() {
            self.clear();
        } else if self.state().amqp_publish_channel.is_some()
            && !self.publish_channel()?.is_connected()
        {
            self.clear_publish_channel();
        }
        Ok(())
    }

    /// `close()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn close(&self) -> Result<()> {
        let (channel, publish_channel, consumes) = {
            let state = self.state();
            (
                state.amqp_channel.clone(),
                state.amqp_publish_channel.clone(),
                !state.consumers.is_empty(),
            )
        };
        if let Some(channel) = publish_channel {
            channel.get_connection().disconnect()?;
        }

        if let Some(channel) = channel {
            let connection = channel.get_connection();

            // clearing returns a persistent connection to the pool, unless it consumed: its channel and queues then reference each other, and it buffers prefetched messages that its next consumer would get
            if !connection.is_persistent() {
                connection.disconnect()?;
            } else if consumes {
                connection.pdisconnect()?;
            }
        }

        self.clear();
        Ok(())
    }

    /// Forgets the publish channel only, so that the messages in flight on a consuming connection stay acknowledgeable.
    fn clear_publish_channel(&self) {
        let mut state = self.state();
        state.amqp_publish_channel = None;
        state.amqp_exchange = None;
        state.amqp_delay_exchange = None;
    }

    /// `clear()`.
    pub fn clear(&self) {
        let mut state = self.state();
        state.amqp_channel = None;
        state.amqp_exchange = None;
        state.amqp_delay_exchange = None;
        state.amqp_publish_channel = None;
        state.amqp_queues.clear();
        state.consumers.clear();
        state.applied_prefetch_count = 0;
        state.in_flight_messages = 0;
    }

    fn get_default_publish_routing_key(&self) -> Option<String> {
        get(&self.exchange_options, "default_publish_routing_key").map(text_of)
    }

    /// `purgeQueues()`.
    ///
    /// # Errors
    ///
    /// `\AMQPException`.
    pub fn purge_queues(&self) -> Result<()> {
        for queue_name in self.get_queue_names() {
            self.queue(&queue_name)?.purge()?;
        }
        Ok(())
    }

    fn get_routing_key_for_message(&self, amqp_stamp: Option<&AmqpStamp>) -> Option<String> {
        amqp_stamp
            .and_then(AmqpStamp::get_routing_key)
            .map(str::to_owned)
            .or_else(|| self.get_default_publish_routing_key())
    }

    fn with_connection_exception_retry(&self, callable: impl Fn() -> Result<()>) -> Result<()> {
        let max_retries = 3;
        let mut retries = 0;

        loop {
            match callable() {
                Err(e) if is_amqp_connection_exception(&e) => {
                    retries += 1;
                    if retries <= max_retries {
                        if self.state().amqp_publish_channel.is_some() {
                            self.clear_publish_channel();
                        } else {
                            self.clear();
                        }
                        continue;
                    }
                    return Err(e);
                }
                result => return result,
            }
        }
    }

    /// The default exchange routes a message to the queue named by its routing key, which is how retries are sent back only to their original queue.
    fn get_default_exchange(&self) -> Result<Arc<dyn AmqpExchange>> {
        let exchange = self
            .amqp_factory
            .create_exchange(&self.publish_channel()?)?;
        exchange.set_name(Some(""));

        Ok(exchange)
    }
}

/// `explode('/', trim($params['path'], '/'))`.
fn trim_slashes(path: Option<&Value>) -> Vec<PhpString> {
    let Some(path) = path else {
        return Vec::new();
    };
    let path = string_of(path);
    let mut bytes = path.as_bytes();
    while let [b'/', rest @ ..] = bytes {
        bytes = rest;
    }
    while let [rest @ .., b'/'] = bytes {
        bytes = rest;
    }
    bytes.split(|b| *b == b'/').map(PhpString::from).collect()
}

/// `$options[$key]` when `'' !== ($options[$key] ?? '')`.
fn given(options: &PhpArray, key: &str) -> Option<Value> {
    get(options, key)
        .filter(|v| !matches!(v, Value::String(s) if s.as_bytes().is_empty()))
        .cloned()
}

fn validate_options(options: &PhpArray) -> Result<()> {
    let invalid: Vec<String> = options
        .keys()
        .map(key_text)
        .filter(|k| !AVAILABLE_OPTIONS.contains(&k.as_str()))
        .collect();
    if !invalid.is_empty() {
        return Err(logic(format!(
            "Invalid option(s) \"{}\" passed to the AMQP Messenger transport.",
            invalid.join("\", \"")
        )));
    }

    if let Some(queues) = get_array(options, "queues") {
        for queue in queues.values() {
            let Value::Array(queue) = queue else {
                continue;
            };

            let invalid: Vec<String> = queue
                .keys()
                .map(key_text)
                .filter(|k| !AVAILABLE_QUEUE_OPTIONS.contains(&k.as_str()))
                .collect();
            if !invalid.is_empty() {
                return Err(logic(format!(
                    "Invalid queue option(s) \"{}\" passed to the AMQP Messenger transport.",
                    invalid.join("\", \"")
                )));
            }

            for binding in get_array(queue, "bindings")
                .into_iter()
                .flat_map(PhpArray::values)
            {
                let Value::Array(binding) = binding else {
                    continue;
                };
                let invalid: Vec<String> = binding
                    .keys()
                    .map(key_text)
                    .filter(|k| !AVAILABLE_BINDING_OPTIONS.contains(&k.as_str()))
                    .collect();
                if !invalid.is_empty() {
                    return Err(logic(format!(
                        "Invalid binding option(s) \"{}\" passed to the AMQP Messenger transport.",
                        invalid.join("\", \"")
                    )));
                }
            }
        }
    }

    if let Some(exchange) = get_array(options, "exchange") {
        let invalid: Vec<String> = exchange
            .keys()
            .map(key_text)
            .filter(|k| !AVAILABLE_EXCHANGE_OPTIONS.contains(&k.as_str()))
            .collect();
        if !invalid.is_empty() {
            return Err(logic(format!(
                "Invalid exchange option(s) \"{}\" passed to the AMQP Messenger transport.",
                invalid.join("\", \"")
            )));
        }
    }
    Ok(())
}

fn normalize_queue_arguments(arguments: &PhpArray) -> Result<PhpArray> {
    let mut arguments = arguments.clone();
    for key in ARGUMENTS_AS_INTEGER {
        let Some(value) = arguments.get(&Key::from(key)).cloned() else {
            continue;
        };

        if !is_numeric(&value) {
            return Err(invalid_argument(format!(
                "Integer expected for queue argument \"{key}\", \"{}\" given.",
                value.debug_type()
            )));
        }

        arguments.insert(
            key,
            Value::Int(php2rs_compatibility_tools::value::ops::to_int(&value)),
        );
    }

    Ok(arguments)
}

/// ext-amqp reads `amqp.cacert` from php.ini; a Rust process has no
/// php.ini, so that setting is always empty here.
fn has_ca_cert_configured(amqp_options: &PhpArray) -> bool {
    !matches!(get(amqp_options, "cacert"), None | Some(Value::Bool(false)))
        && !matches!(get(amqp_options, "cacert"), Some(Value::String(s)) if s.as_bytes().is_empty())
}

impl ConnectionInterface for Connection {
    fn publish(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay_in_ms: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        Self::publish(self, body, headers, delay_in_ms, amqp_stamp)
    }

    fn publish_batch(&self, messages: Vec<(Key, BatchMessage)>) -> Result<Vec<(Key, Throwable)>> {
        Self::publish_batch(self, messages)
    }

    fn count_messages_in_queues(&self) -> Result<i64> {
        Self::count_messages_in_queues(self)
    }

    fn get(&self, queue_name: &str) -> Result<Option<AmqpEnvelope>> {
        Self::get(self, queue_name)
    }

    fn consume(
        &self,
        queue_names: &[String],
        fetch_size: i64,
    ) -> Result<Vec<(String, AmqpEnvelope)>> {
        Self::consume(self, queue_names, fetch_size)
    }

    fn get_prefetch_count(&self) -> i64 {
        Self::get_prefetch_count(self)
    }

    fn keepalive(&self) -> Result<()> {
        Self::keepalive(self)
    }

    fn ack(&self, message: &AmqpEnvelope, queue_name: &str) -> Result<bool> {
        Self::ack(self, message, queue_name)
    }

    fn nack(&self, message: &AmqpEnvelope, queue_name: &str, flags: i64) -> Result<bool> {
        Self::nack(self, message, queue_name, flags)
    }

    fn setup(&self) -> Result<()> {
        Self::setup(self)
    }

    fn get_queue_names(&self) -> Vec<String> {
        Self::get_queue_names(self)
    }

    fn queue(&self, queue_name: &str) -> Result<Arc<dyn AmqpQueue>> {
        Self::queue(self, queue_name)
    }

    fn close(&self) -> Result<()> {
        Self::close(self)
    }

    fn clear(&self) {
        Self::clear(self);
    }
}

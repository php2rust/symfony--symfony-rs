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
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::compare::loose_equals;
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};

use super::amqp_factory::{AmqpFactory, DefaultAmqpFactory};
use super::amqp_stamp::AmqpStamp;
use crate::ext_amqp::{
    AMQP_DURABLE, AMQP_EX_TYPE_DIRECT, AMQP_EX_TYPE_FANOUT, AMQP_NOPARAM, AmqpChannel,
    AmqpEnvelope, AmqpException, AmqpExceptionClass, AmqpExchange, AmqpQueue,
    is_amqp_connection_exception,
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

/// @see <https://github.com/php-amqp/php-amqp/blob/master/amqp_connection_resource.h>
const AVAILABLE_OPTIONS: [&str; 26] = [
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

const AVAILABLE_QUEUE_OPTIONS: [&str; 4] =
    ["binding_keys", "binding_arguments", "flags", "arguments"];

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
    amqp_exchange: Option<Arc<dyn AmqpExchange>>,
    amqp_queues: Vec<(String, Arc<dyn AmqpQueue>)>,
    amqp_delay_exchange: Option<Arc<dyn AmqpExchange>>,
    last_activity_time: i64,
    in_flight_messages: i64,
    publish_seq_no: i64,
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

/// `'' !== ($options[$key] ?? '')`.
fn is_given(options: &PhpArray, key: &str) -> bool {
    given(options, key).is_some()
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\Connection";

    /// `new Connection($connectionOptions, $exchangeOptions, $queuesOptions, $amqpFactory)`.
    #[must_use]
    pub fn new(
        connection_options: &PhpArray,
        exchange_options: PhpArray,
        queues_options: PhpArray,
        amqp_factory: Option<Arc<dyn AmqpFactory>>,
    ) -> Self {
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
        let connection_options = array_replace_recursive(&defaults, &[&connection_options]);

        Self {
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
        }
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
    ///   * queues[name]: An array of queues, keyed by the name
    ///     * binding_keys: The binding keys (if any) to bind to this queue
    ///     * binding_arguments: Arguments to be used while binding the queue.
    ///     * flags: Queue flags (Default: AMQP_DURABLE)
    ///     * arguments: Extra arguments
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
        let params = if let Some(url) = php_value::url::parse_url(dsn.as_bytes()) {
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
        let parsed_query =
            php_value::vars::parse_str(get(&params, "query").map_or_default(string_of).as_bytes());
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
                    Value::String(PhpString::from(php_value::url::rawurldecode(
                        vhost.as_bytes(),
                    )))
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
                Value::String(PhpString::from(php_value::url::rawurldecode(
                    string_of(user).as_bytes(),
                ))),
            );
        }

        if let Some(pass) = get(&params, "pass") {
            amqp_options.insert(
                "password",
                Value::String(PhpString::from(php_value::url::rawurldecode(
                    string_of(pass).as_bytes(),
                ))),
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

        for k in ["heartbeat", "sasl_method"] {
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

        Ok(Self::new(
            &amqp_options,
            exchange_options,
            normalized_queues,
            amqp_factory,
        ))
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
        })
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

        self.setup_delay(delay, routing_key.as_deref(), is_retry_attempt)?;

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
            Some(&self.get_routing_key_for_delay(delay, routing_key.as_deref(), is_retry_attempt)),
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

        self.state().last_activity_time = time();

        exchange.publish(
            body,
            routing_key,
            amqp_stamp.map_or(AMQP_NOPARAM, AmqpStamp::get_flags),
            &attributes,
        )?;

        if is_given(&self.connection_options, "confirm_timeout") {
            let seq_no = {
                let mut state = self.state();
                state.publish_seq_no += 1;
                state.publish_seq_no
            };
            let channel = self.channel()?;
            // the confirm of a message published before this one, which timed out, keeps the wait going
            channel.set_confirm_callback(
                Some(Box::new(move |confirmed_seq_no, _| Ok(confirmed_seq_no < seq_no))),
                Some(Box::new(move |confirmed_seq_no, _, _| {
                    if confirmed_seq_no < seq_no {
                        Ok(true)
                    } else {
                        Err(transport(
                            "Message publication failed due to a negative acknowledgment (nack) from the broker.",
                        ))
                    }
                })),
            )?;
            channel.wait_for_confirm(php_value::ops::to_float(&setting(get(
                &self.connection_options,
                "confirm_timeout",
            ))))?;
        }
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
    ) -> Result<()> {
        if self.state().auto_setup_delay_exchange {
            self.setup_delay_exchange()?;
        }

        let queue = self.create_delay_queue(delay, routing_key, is_retry_attempt)?;
        queue.declare_queue()?; // the delay queue always need to be declared because the name is dynamic and cannot be declared in advance
        queue.bind(
            &self
                .delay_option("exchange_name")
                .map_or_default(|v| text_of(&v)),
            Some(&self.get_routing_key_for_delay(delay, routing_key, is_retry_attempt)),
            &PhpArray::new(),
        )
    }

    fn get_delay_exchange(&self) -> Result<Arc<dyn AmqpExchange>> {
        let cached = self.state().amqp_delay_exchange.clone();
        if let Some(exchange) = cached {
            return Ok(exchange);
        }
        let exchange = self.amqp_factory.create_exchange(&self.channel()?)?;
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
    ) -> Result<Arc<dyn AmqpQueue>> {
        let queue = self.amqp_factory.create_queue(&self.channel()?)?;
        queue.set_name(&self.get_routing_key_for_delay(delay, routing_key, is_retry_attempt));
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

        if let Some(message) = self.queue(queue_name)?.get(AMQP_NOPARAM)? {
            let mut state = self.state();
            state.in_flight_messages += 1;
            state.last_activity_time = time();

            return Ok(Some(message));
        }

        self.state().last_activity_time = time();

        Ok(None)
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
            let connection = self
                .amqp_factory
                .create_connection(&self.connection_options)?;
            let connected = if self.persistent() {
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
            let channel = self.amqp_factory.create_channel(&connection)?;
            self.state().amqp_channel = Some(Arc::clone(&channel));

            if is_given(&self.connection_options, "confirm_timeout") {
                channel.confirm_select()?;
                self.state().publish_seq_no = 0;
                channel.set_confirm_callback(
                    Some(Box::new(|_, _| Ok(false))),
                    Some(Box::new(|_, _, _| {
                        Err(transport(
                            "Message publication failed due to a negative acknowledgment (nack) from the broker.",
                        ))
                    })),
                )?;
            }

            self.state().last_activity_time = time();
            return Ok(channel);
        };

        let heartbeat = setting(get(&self.connection_options, "heartbeat"));
        let (last_activity_time, in_flight_messages) = {
            let state = self.state();
            (state.last_activity_time, state.in_flight_messages)
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares the int time with the int or float heartbeat sum as numbers"
        )]
        let expired =
            time() as f64 > last_activity_time as f64 + 2.0 * php_value::ops::to_float(&heartbeat);
        if php_value::ops::less(&Value::Int(0), &heartbeat) && expired && in_flight_messages == 0 {
            let connection = channel.get_connection();
            if self.persistent() {
                connection.pdisconnect()?;
            } else {
                connection.disconnect()?;
            }
        }

        Ok(channel)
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
            get(&queue_config, "flags").map_or(AMQP_DURABLE, php_value::ops::to_int),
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
        let exchange = self.amqp_factory.create_exchange(&self.channel()?)?;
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
                get(&self.exchange_options, "flags").map_or(AMQP_DURABLE, php_value::ops::to_int),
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
        }
        Ok(())
    }

    /// `clear()`.
    pub fn clear(&self) {
        let mut state = self.state();
        state.amqp_channel = None;
        state.amqp_exchange = None;
        state.amqp_delay_exchange = None;
        state.amqp_queues.clear();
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
                        self.clear();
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
        let exchange = self.amqp_factory.create_exchange(&self.channel()?)?;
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

        arguments.insert(key, Value::Int(php_value::ops::to_int(&value)));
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

    fn count_messages_in_queues(&self) -> Result<i64> {
        Self::count_messages_in_queues(self)
    }

    fn get(&self, queue_name: &str) -> Result<Option<AmqpEnvelope>> {
        Self::get(self, queue_name)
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

    fn clear(&self) {
        Self::clear(self);
    }
}

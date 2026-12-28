//! The classes of PHP's AMQP extension (ext-amqp) that the transport
//! uses: `\AMQPConnection`, `\AMQPChannel`, `\AMQPQueue`, `\AMQPExchange`,
//! `\AMQPEnvelope`, their exceptions and constants.
//!
//! Each class is a trait, so that upstream's tests can mock it as
//! PHPUnit mocks the extension's classes; [`crate::lapin_client`]
//! implements them on the `lapin` client. An object of the extension
//! keeps its settings (`setName()`, `setFlags()`, `setArguments()`...)
//! until a call sends them to the broker, so the setters take `&self`.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Result, Throwable, ThrowableInterface};

/// `AMQP_NOPARAM`.
pub const AMQP_NOPARAM: i64 = 0;
/// `\AMQP_JUST_CONSUME`: read the messages of the consumers that are
/// registered, without a new consumer.
pub const AMQP_JUST_CONSUME: i64 = 1;
/// `AMQP_DURABLE`.
pub const AMQP_DURABLE: i64 = 2;
/// `AMQP_PASSIVE`.
pub const AMQP_PASSIVE: i64 = 4;
/// `AMQP_EXCLUSIVE`.
pub const AMQP_EXCLUSIVE: i64 = 8;
/// `AMQP_AUTODELETE`.
pub const AMQP_AUTODELETE: i64 = 16;
/// `AMQP_INTERNAL`.
pub const AMQP_INTERNAL: i64 = 32;
/// `AMQP_AUTOACK`.
pub const AMQP_AUTOACK: i64 = 128;
/// `AMQP_IFEMPTY`.
pub const AMQP_IFEMPTY: i64 = 256;
/// `AMQP_IFUNUSED`.
pub const AMQP_IFUNUSED: i64 = 512;
/// `AMQP_MANDATORY`.
pub const AMQP_MANDATORY: i64 = 1024;
/// `AMQP_IMMEDIATE`.
pub const AMQP_IMMEDIATE: i64 = 2048;
/// `AMQP_MULTIPLE`.
pub const AMQP_MULTIPLE: i64 = 4096;
/// `AMQP_NOWAIT`.
pub const AMQP_NOWAIT: i64 = 8192;
/// `AMQP_REQUEUE`.
pub const AMQP_REQUEUE: i64 = 16384;

/// `AMQP_EX_TYPE_DIRECT`.
pub const AMQP_EX_TYPE_DIRECT: &str = "direct";
/// `AMQP_EX_TYPE_FANOUT`.
pub const AMQP_EX_TYPE_FANOUT: &str = "fanout";
/// `AMQP_EX_TYPE_TOPIC`.
pub const AMQP_EX_TYPE_TOPIC: &str = "topic";
/// `AMQP_EX_TYPE_HEADERS`.
pub const AMQP_EX_TYPE_HEADERS: &str = "headers";

/// The exception classes of the extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmqpExceptionClass {
    /// `\AMQPException`.
    Exception,
    /// `\AMQPConnectionException`.
    Connection,
    /// `\AMQPChannelException`.
    Channel,
    /// `\AMQPQueueException`.
    Queue,
    /// `\AMQPExchangeException`.
    Exchange,
}

impl AmqpExceptionClass {
    /// The class name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Exception => "AMQPException",
            Self::Connection => "AMQPConnectionException",
            Self::Channel => "AMQPChannelException",
            Self::Queue => "AMQPQueueException",
            Self::Exchange => "AMQPExchangeException",
        }
    }
}

/// An exception of the extension: `\AMQPException` or one of its
/// subclasses (all of them extend `\AMQPException`, which extends
/// `\Exception`).
#[derive(Debug, Clone)]
pub struct AmqpException {
    class: AmqpExceptionClass,
    message: PhpString,
    code: i64,
    previous: Option<Throwable>,
}

impl AmqpException {
    /// `new $class($message)`.
    pub fn new(class: AmqpExceptionClass, message: impl Into<PhpString>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// `new $class($message, $code)`.
    #[must_use]
    pub const fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `new $class($message, $code, $previous)`.
    #[must_use]
    pub fn with_previous(mut self, previous: Throwable) -> Self {
        self.previous = Some(previous);
        self
    }

    /// The exception's class.
    #[must_use]
    pub const fn exception_class(&self) -> AmqpExceptionClass {
        self.class
    }

    /// The exception as a messenger [`Throwable`].
    #[must_use]
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

impl fmt::Display for AmqpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

/// `$e instanceof \AMQPException`.
pub fn is_amqp_exception(e: &Throwable) -> bool {
    e.is_a(AmqpExceptionClass::Exception.name())
}

/// `$e instanceof \AMQPConnectionException`.
pub fn is_amqp_connection_exception(e: &Throwable) -> bool {
    e.is_a(AmqpExceptionClass::Connection.name())
}

impl FlattenThrowable for AmqpException {
    fn class(&self) -> String {
        self.class.name().to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.previous
            .as_ref()
            .map(|previous| Box::new(previous.as_flatten_throwable()) as Box<dyn FlattenThrowable>)
    }
}

impl ThrowableInterface for AmqpException {
    fn class(&self) -> String {
        self.class.name().to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Throwable> {
        self.previous.clone()
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == self.class.name()
            || class == AmqpExceptionClass::Exception.name()
            || Thrown::new("Exception", self.message.clone(), 0).is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// `\AMQPEnvelope`: a message that `\AMQPQueue::get()` received, with its
/// properties. The getters return what the extension's return for a
/// property the message does not have (`null`, `0` or `[]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AmqpEnvelope {
    pub body: PhpString,
    pub routing_key: String,
    pub delivery_tag: Option<i64>,
    pub consumer_tag: Option<String>,
    pub exchange_name: Option<String>,
    pub is_redelivery: bool,
    pub content_type: Option<String>,
    pub content_encoding: Option<String>,
    /// The headers as PHP values.
    pub headers: PhpArray,
    pub delivery_mode: i64,
    pub priority: i64,
    pub correlation_id: Option<String>,
    pub reply_to: Option<String>,
    pub expiration: Option<String>,
    pub message_id: Option<String>,
    pub timestamp: Option<i64>,
    pub r#type: Option<String>,
    pub user_id: Option<String>,
    pub app_id: Option<String>,
    pub cluster_id: Option<String>,
}

impl AmqpEnvelope {
    /// `getBody()`.
    #[must_use]
    pub const fn get_body(&self) -> &PhpString {
        &self.body
    }

    /// `getRoutingKey()`.
    #[must_use]
    pub fn get_routing_key(&self) -> &str {
        &self.routing_key
    }

    /// `getDeliveryTag()`.
    #[must_use]
    pub const fn get_delivery_tag(&self) -> Option<i64> {
        self.delivery_tag
    }

    /// `isRedelivery()`.
    #[must_use]
    pub const fn is_redelivery(&self) -> bool {
        self.is_redelivery
    }

    /// `getHeaders()`.
    #[must_use]
    pub const fn get_headers(&self) -> &PhpArray {
        &self.headers
    }

    /// `getContentType()`.
    #[must_use]
    pub fn get_content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    /// `getContentEncoding()`.
    #[must_use]
    pub fn get_content_encoding(&self) -> Option<&str> {
        self.content_encoding.as_deref()
    }

    /// `getDeliveryMode()`.
    #[must_use]
    pub const fn get_delivery_mode(&self) -> i64 {
        self.delivery_mode
    }

    /// `getPriority()`.
    #[must_use]
    pub const fn get_priority(&self) -> i64 {
        self.priority
    }

    /// `getCorrelationId()`.
    #[must_use]
    pub fn get_correlation_id(&self) -> Option<&str> {
        self.correlation_id.as_deref()
    }

    /// `getReplyTo()`.
    #[must_use]
    pub fn get_reply_to(&self) -> Option<&str> {
        self.reply_to.as_deref()
    }

    /// `getExpiration()`.
    #[must_use]
    pub fn get_expiration(&self) -> Option<&str> {
        self.expiration.as_deref()
    }

    /// `getMessageId()`.
    #[must_use]
    pub fn get_message_id(&self) -> Option<&str> {
        self.message_id.as_deref()
    }

    /// `getTimestamp()`.
    #[must_use]
    pub const fn get_timestamp(&self) -> Option<i64> {
        self.timestamp
    }

    /// `getType()`.
    #[must_use]
    pub fn get_type(&self) -> Option<&str> {
        self.r#type.as_deref()
    }

    /// `getUserId()`.
    #[must_use]
    pub fn get_user_id(&self) -> Option<&str> {
        self.user_id.as_deref()
    }

    /// `getAppId()`.
    #[must_use]
    pub fn get_app_id(&self) -> Option<&str> {
        self.app_id.as_deref()
    }
}

/// `\AMQPConnection`.
pub trait AmqpConnection: Any + Send + Sync {
    /// `connect()`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the broker cannot be reached.
    fn connect(&self) -> Result<()>;

    /// `pconnect()`: a persistent connection.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the broker cannot be reached.
    fn pconnect(&self) -> Result<()>;

    /// `disconnect()`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException`.
    fn disconnect(&self) -> Result<()>;

    /// `pdisconnect()`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException`.
    fn pdisconnect(&self) -> Result<()>;

    /// `reconnect()`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the broker cannot be reached.
    fn reconnect(&self) -> Result<()>;

    /// `isConnected()`.
    fn is_connected(&self) -> bool;

    /// `isPersistent()`.
    fn is_persistent(&self) -> bool;

    /// `getReadTimeout()`, in seconds.
    fn get_read_timeout(&self) -> f64;

    /// `setReadTimeout($timeout)`, in seconds.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` for a negative timeout.
    fn set_read_timeout(&self, timeout: f64) -> Result<()>;
}

/// The callback of `\AMQPQueue::consume()`:
/// `fn(\AMQPEnvelope $envelope, \AMQPQueue $queue): bool`, `false` to stop
/// waiting.
pub type ConsumeCallback<'a> = &'a mut dyn FnMut(AmqpEnvelope, &dyn AmqpQueue) -> Result<bool>;

/// The callback of `setConfirmCallback()` for an ack:
/// `fn(int $deliveryTag, bool $multiple): bool`, `false` to stop waiting.
pub type AckCallback = Box<dyn FnMut(i64, bool) -> Result<bool> + Send>;

/// The callback of `setConfirmCallback()` for a nack:
/// `fn(int $deliveryTag, bool $multiple, bool $requeue): bool`.
pub type NackCallback = Box<dyn FnMut(i64, bool, bool) -> Result<bool> + Send>;

/// `\AMQPChannel`.
pub trait AmqpChannel: Any + Send + Sync {
    /// `isConnected()`.
    fn is_connected(&self) -> bool;

    /// `getConnection()`.
    fn get_connection(&self) -> Arc<dyn AmqpConnection>;

    /// `setPrefetchCount($count)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException`.
    fn set_prefetch_count(&self, count: i64) -> Result<()>;

    /// `qos($size, $count)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException`.
    fn qos(&self, size: i64, count: i64) -> Result<()>;

    /// `confirmSelect()`.
    ///
    /// # Errors
    ///
    /// `\AMQPChannelException`.
    fn confirm_select(&self) -> Result<()>;

    /// `setConfirmCallback($ackCallback, $nackCallback)`.
    ///
    /// # Errors
    ///
    /// `\AMQPChannelException`.
    fn set_confirm_callback(
        &self,
        ack_callback: Option<AckCallback>,
        nack_callback: Option<NackCallback>,
    ) -> Result<()>;

    /// `waitForConfirm($timeout)`: calls the confirm callbacks for the
    /// confirms that arrive, until one returns `false`.
    ///
    /// # Errors
    ///
    /// `\AMQPQueueException` on a timeout, or what a callback threw.
    fn wait_for_confirm(&self, timeout: f64) -> Result<()>;
}

/// `\AMQPQueue`.
pub trait AmqpQueue: Any + Send + Sync {
    /// `setName($name)`.
    fn set_name(&self, name: &str);

    /// `getName()`.
    fn get_name(&self) -> Option<String>;

    /// `setFlags($flags)`.
    fn set_flags(&self, flags: Option<i64>);

    /// `setArguments($arguments)`.
    ///
    /// # Errors
    ///
    /// `\AMQPQueueException` for an argument of an unsupported type.
    fn set_arguments(&self, arguments: &PhpArray) -> Result<()>;

    /// `declareQueue()`: the number of messages in the queue.
    ///
    /// # Errors
    ///
    /// `\AMQPQueueException`, `\AMQPChannelException` or
    /// `\AMQPConnectionException`.
    fn declare_queue(&self) -> Result<i64>;

    /// `bind($exchangeName, $routingKey, $arguments)`.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`].
    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()>;

    /// `get($flags)`: the next message, `None` when the queue is empty.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`].
    fn get(&self, flags: i64) -> Result<Option<AmqpEnvelope>>;

    /// `consume($callback, $flags)`: registers a consumer of the queue
    /// (unless `$flags` has `AMQP_JUST_CONSUME`), then gives `callback`
    /// the messages of every consumer of the channel, with the queue each
    /// comes from, until it returns `false`. Without a callback, it only
    /// registers the consumer.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`], and `\AMQPQueueException` ("Consumer
    /// timeout exceed") when no message comes during the connection's read
    /// timeout; or what the callback threw.
    fn consume(&self, callback: Option<ConsumeCallback<'_>>, flags: i64) -> Result<()>;

    /// `ack($deliveryTag, $flags)`.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`].
    fn ack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()>;

    /// `nack($deliveryTag, $flags)`.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`].
    fn nack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()>;

    /// `purge()`: the number of messages purged.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_queue`].
    fn purge(&self) -> Result<i64>;

    /// `getConnection()`.
    fn get_connection(&self) -> Arc<dyn AmqpConnection>;
}

/// `\AMQPExchange`.
pub trait AmqpExchange: Any + Send + Sync {
    /// `setName($name)`.
    fn set_name(&self, name: Option<&str>);

    /// `setType($type)`.
    fn set_type(&self, exchange_type: Option<&str>);

    /// `setFlags($flags)`.
    fn set_flags(&self, flags: Option<i64>);

    /// `setArguments($arguments)`.
    ///
    /// # Errors
    ///
    /// `\AMQPExchangeException` for an argument of an unsupported type.
    fn set_arguments(&self, arguments: &PhpArray) -> Result<()>;

    /// `declareExchange()`.
    ///
    /// # Errors
    ///
    /// `\AMQPExchangeException`, `\AMQPChannelException` or
    /// `\AMQPConnectionException`.
    fn declare_exchange(&self) -> Result<()>;

    /// `bind($exchangeName, $routingKey, $arguments)`.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_exchange`].
    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()>;

    /// `publish($message, $routingKey, $flags, $attributes)`.
    ///
    /// # Errors
    ///
    /// As [`Self::declare_exchange`].
    fn publish(
        &self,
        message: &PhpString,
        routing_key: Option<&str>,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<()>;
}

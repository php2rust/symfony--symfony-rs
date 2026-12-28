//! ext-amqp's `\AMQPConnection`, `\AMQPChannel`, `\AMQPQueue` and
//! `\AMQPExchange` on the `lapin` client (AMQP 0-9-1).
//!
//! ext-amqp blocks on each call; lapin is asynchronous, so each
//! connection owns a small tokio runtime and every call waits for its
//! result with `block_on`. lapin runs its socket loop on its own thread.
//!
//! What differs from ext-amqp (librabbitmq):
//!
//! - `pconnect()` and `pdisconnect()` work as `connect()` and
//!   `disconnect()`: a Rust process has no persistent connections shared
//!   between requests.
//! - `verify=false` (no check of the broker's certificate) is refused with
//!   an `\AMQPConnectionException`: lapin's TLS always checks it.
//! - `read_timeout`, `write_timeout` and `rpc_timeout` bound each blocking
//!   call (the shortest of them that is set); `connect_timeout` bounds the
//!   connection.
//! - `getReadTimeout()` is the wait of a consumer for its next message.
//! - The texts of the exceptions are lapin's, in ext-amqp's formats
//!   ("Server channel error: ...", "Server connection error: ...",
//!   "Library error: ...").
//!
//! Upstream: none

use std::collections::VecDeque;
use std::future::Future;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lapin::options::{
    BasicAckOptions, BasicConsumeOptions, BasicGetOptions, BasicNackOptions, BasicPublishOptions,
    BasicQosOptions, ConfirmSelectOptions, ExchangeBindOptions, ExchangeDeclareOptions,
    QueueBindOptions, QueueDeclareOptions, QueuePurgeOptions,
};
use lapin::tcp::{OwnedIdentity, OwnedTLSConfig};
use lapin::types::{AMQPValue, FieldArray, FieldTable, LongString, ShortString};
use lapin::uri::{AMQPAuthority, AMQPQueryString, AMQPScheme, AMQPUri, AMQPUserInfo};
use lapin::{
    BasicProperties, Confirmation, Connection as LapinConnectionHandle, ConnectionProperties,
    ExchangeKind, PublisherConfirm,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::exception::Result;

use crate::ext_amqp::{
    AMQP_AUTOACK, AMQP_AUTODELETE, AMQP_DURABLE, AMQP_EXCLUSIVE, AMQP_IMMEDIATE, AMQP_INTERNAL,
    AMQP_JUST_CONSUME, AMQP_MANDATORY, AMQP_MULTIPLE, AMQP_NOWAIT, AMQP_PASSIVE, AMQP_REQUEUE,
    AckCallback, AmqpChannel, AmqpConnection, AmqpEnvelope, AmqpException, AmqpExceptionClass,
    AmqpExchange, AmqpQueue, ConsumeCallback, NackCallback,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn exception(
    class: AmqpExceptionClass,
    message: impl Into<PhpString>,
) -> symfony_messenger::exception::Throwable {
    AmqpException::new(class, message).into_throwable()
}

/// A lapin error as ext-amqp's exception: a channel error (the broker
/// closed the channel) is `$class`, anything else an
/// `\AMQPConnectionException`.
fn amqp_error(
    class: AmqpExceptionClass,
    error: &lapin::Error,
) -> symfony_messenger::exception::Throwable {
    match error.kind() {
        lapin::ErrorKind::ProtocolError(amqp) if error.is_amqp_soft_error() => AmqpException::new(
            class,
            format!(
                "Server channel error: {}, message: {}",
                amqp.get_id(),
                amqp.get_message().as_str()
            ),
        )
        .with_code(i64::from(amqp.get_id()))
        .into_throwable(),
        lapin::ErrorKind::ProtocolError(amqp) => AmqpException::new(
            AmqpExceptionClass::Connection,
            format!(
                "Server connection error: {}, message: {}",
                amqp.get_id(),
                amqp.get_message().as_str()
            ),
        )
        .with_code(i64::from(amqp.get_id()))
        .into_throwable(),
        _ => exception(
            AmqpExceptionClass::Connection,
            format!("Library error: {error}"),
        ),
    }
}

/// The settings of `new \AMQPConnection($credentials)`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "ext-amqp's settings: verify, and whether TLS is used"
)]
struct Credentials {
    host: String,
    port: u16,
    vhost: String,
    login: String,
    password: String,
    heartbeat: Option<u16>,
    frame_max: Option<u32>,
    channel_max: Option<u16>,
    connect_timeout: Option<f64>,
    call_timeout: Option<f64>,
    read_timeout: f64,
    connection_name: Option<String>,
    cacert: Option<String>,
    cert: Option<String>,
    key: Option<String>,
    verify: bool,
    tls: bool,
}

fn string_option(credentials: &PhpArray, key: &str) -> Option<String> {
    match credentials.get(&Key::from(key)) {
        None | Some(Value::Null) => None,
        Some(value) => php2rs_compatibility_tools::value::ops::to_string(value)
            .ok()
            .map(|s| s.to_string_lossy().into_owned()),
    }
}

fn float_option(credentials: &PhpArray, key: &str) -> Result<Option<f64>> {
    match credentials.get(&Key::from(key)) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let seconds = php2rs_compatibility_tools::value::ops::to_float(value);
            if seconds < 0.0 {
                return Err(exception(
                    AmqpExceptionClass::Connection,
                    format!("Parameter '{key}' must be greater than or equal to zero."),
                ));
            }
            Ok(Some(seconds))
        }
    }
}

fn int_option<T: TryFrom<i64>>(credentials: &PhpArray, key: &str) -> Result<Option<T>> {
    match credentials.get(&Key::from(key)) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => T::try_from(php2rs_compatibility_tools::value::ops::to_int(value))
            .map(Some)
            .map_err(|_| {
                exception(
                    AmqpExceptionClass::Connection,
                    format!("Parameter '{key}' is out of range."),
                )
            }),
    }
}

impl Credentials {
    fn from_array(credentials: &PhpArray) -> Result<Self> {
        let port = int_option::<u16>(credentials, "port")?.unwrap_or(5672);
        let timeouts = [
            float_option(credentials, "read_timeout")?,
            float_option(credentials, "write_timeout")?,
            float_option(credentials, "rpc_timeout")?,
        ];
        let call_timeout = timeouts
            .into_iter()
            .flatten()
            .filter(|t| *t > 0.0)
            .reduce(f64::min);
        Ok(Self {
            host: string_option(credentials, "host").unwrap_or_else(|| "localhost".to_owned()),
            port,
            vhost: string_option(credentials, "vhost").unwrap_or_else(|| "/".to_owned()),
            login: string_option(credentials, "login").unwrap_or_else(|| "guest".to_owned()),
            password: string_option(credentials, "password").unwrap_or_else(|| "guest".to_owned()),
            heartbeat: int_option(credentials, "heartbeat")?,
            frame_max: int_option(credentials, "frame_max")?,
            channel_max: int_option(credentials, "channel_max")?,
            connect_timeout: float_option(credentials, "connect_timeout")?,
            call_timeout,
            connection_name: string_option(credentials, "connection_name"),
            cacert: string_option(credentials, "cacert").filter(|s| !s.is_empty()),
            cert: string_option(credentials, "cert").filter(|s| !s.is_empty()),
            key: string_option(credentials, "key").filter(|s| !s.is_empty()),
            verify: credentials
                .get(&Key::from("verify"))
                .is_none_or(Value::is_truthy),
            read_timeout: timeouts[0].unwrap_or_default(),
            tls: port == 5671 || credentials.contains_key(&Key::from("cacert")),
        })
    }

    fn uri(&self) -> AMQPUri {
        AMQPUri {
            scheme: if self.tls {
                AMQPScheme::AMQPS
            } else {
                AMQPScheme::AMQP
            },
            authority: AMQPAuthority {
                userinfo: AMQPUserInfo {
                    username: self.login.clone(),
                    password: self.password.clone(),
                },
                host: self.host.clone(),
                port: self.port,
            },
            vhost: self.vhost.clone(),
            query: AMQPQueryString {
                frame_max: self.frame_max.filter(|f| *f > 0),
                channel_max: self.channel_max.filter(|c| *c > 0),
                heartbeat: self.heartbeat,
                connection_timeout: self.connect_timeout.filter(|t| *t > 0.0).map(|t| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a timeout in milliseconds, checked to be positive"
                    )]
                    let ms = (t * 1000.0) as u64;
                    ms
                }),
                ..AMQPQueryString::default()
            },
        }
    }

    fn tls_config(&self) -> Result<OwnedTLSConfig> {
        if !self.tls {
            return Ok(OwnedTLSConfig::default());
        }
        if !self.verify {
            return Err(exception(
                AmqpExceptionClass::Connection,
                "Disabling the verification of the broker's certificate (verify=false) is not supported.",
            ));
        }
        let read = |path: &str| {
            std::fs::read(path).map_err(|e| {
                exception(
                    AmqpExceptionClass::Connection,
                    format!("Could not read \"{path}\": {e}"),
                )
            })
        };
        let cert_chain = match &self.cacert {
            Some(path) if std::path::Path::new(path).is_file() => {
                Some(String::from_utf8_lossy(&read(path)?).into_owned())
            }
            _ => None,
        };
        let identity = match (&self.cert, &self.key) {
            (Some(cert), Some(key)) => Some(OwnedIdentity::PKCS8 {
                pem: read(cert)?,
                key: read(key)?,
            }),
            _ => None,
        };
        Ok(OwnedTLSConfig {
            identity,
            cert_chain,
        })
    }
}

/// The runtime that runs lapin's futures for one connection.
struct Runtime {
    runtime: tokio::runtime::Runtime,
    call_timeout: Option<Duration>,
}

impl Runtime {
    /// Waits for `future`, at most the call timeout.
    fn run<T>(
        &self,
        class: AmqpExceptionClass,
        future: impl Future<Output = lapin::Result<T>>,
    ) -> Result<T> {
        let result = self.runtime.block_on(async {
            match self.call_timeout {
                Some(timeout) => tokio::time::timeout(timeout, future).await.ok(),
                None => Some(future.await),
            }
        });
        match result {
            Some(Ok(value)) => Ok(value),
            Some(Err(e)) => Err(amqp_error(class, &e)),
            None => Err(exception(
                AmqpExceptionClass::Connection,
                "Library error: request timed out",
            )),
        }
    }
}

/// `\AMQPConnection` on lapin.
pub struct LapinConnection {
    credentials: Credentials,
    runtime: Runtime,
    handle: Mutex<Option<Arc<LapinConnectionHandle>>>,
    read_timeout: Mutex<f64>,
}

impl LapinConnection {
    /// `new \AMQPConnection($credentials)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` for an invalid setting.
    pub fn new(credentials: &PhpArray) -> Result<Self> {
        let credentials = Credentials::from_array(credentials)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|e| {
                exception(
                    AmqpExceptionClass::Connection,
                    format!("Library error: {e}"),
                )
            })?;
        let call_timeout = credentials.call_timeout.map(Duration::from_secs_f64);
        let read_timeout = credentials.read_timeout;
        Ok(Self {
            credentials,
            runtime: Runtime {
                runtime,
                call_timeout,
            },
            handle: Mutex::new(None),
            read_timeout: Mutex::new(read_timeout),
        })
    }

    /// `getVerify()`: whether the broker's certificate is checked.
    #[must_use]
    pub const fn get_verify(&self) -> bool {
        self.credentials.verify
    }

    fn handle(&self) -> Result<Arc<LapinConnectionHandle>> {
        lock(&self.handle).clone().ok_or_else(|| {
            exception(
                AmqpExceptionClass::Connection,
                "Could not create channel. No connection available.",
            )
        })
    }

    fn open(&self) -> Result<()> {
        if self.is_connected() {
            return Ok(());
        }
        let tls = self.credentials.tls_config()?;
        let mut properties = ConnectionProperties::default();
        if let Some(name) = &self.credentials.connection_name {
            properties = properties.with_connection_name(LongString::from(name.as_str()));
        }
        let uri = self.credentials.uri();
        let connection = self
            .runtime
            .runtime
            .block_on(async {
                let runtime = lapin::runtime::default_runtime()?;
                LapinConnectionHandle::connect_uri_with_config(uri, properties, tls, runtime).await
            })
            .map_err(|e| {
                exception(
                    AmqpExceptionClass::Connection,
                    format!("Socket error: could not connect to host. {e}"),
                )
            })?;
        *lock(&self.handle) = Some(Arc::new(connection));
        Ok(())
    }

    fn close(&self) -> Result<()> {
        let Some(handle) = lock(&self.handle).take() else {
            return Ok(());
        };
        if handle.status().connected() {
            self.runtime.run(
                AmqpExceptionClass::Connection,
                handle.close(200, ShortString::from("Goodbye")),
            )?;
        }
        Ok(())
    }
}

impl AmqpConnection for LapinConnection {
    fn connect(&self) -> Result<()> {
        self.open()
    }

    fn pconnect(&self) -> Result<()> {
        self.open()
    }

    fn disconnect(&self) -> Result<()> {
        self.close()
    }

    fn pdisconnect(&self) -> Result<()> {
        self.close()
    }

    fn reconnect(&self) -> Result<()> {
        self.close()?;
        self.open()
    }

    fn is_connected(&self) -> bool {
        lock(&self.handle)
            .as_ref()
            .is_some_and(|handle| handle.status().connected())
    }

    fn is_persistent(&self) -> bool {
        false
    }

    fn get_read_timeout(&self) -> f64 {
        *lock(&self.read_timeout)
    }

    fn set_read_timeout(&self, timeout: f64) -> Result<()> {
        if timeout < 0.0 {
            return Err(exception(
                AmqpExceptionClass::Connection,
                "Parameter 'readTimeout' must be greater than or equal to zero.",
            ));
        }
        *lock(&self.read_timeout) = timeout;
        Ok(())
    }
}

/// The publisher confirms of a channel in confirm mode.
#[derive(Default)]
struct Confirms {
    enabled: bool,
    next: i64,
    pending: VecDeque<(i64, PublisherConfirm)>,
    ack: Option<AckCallback>,
    nack: Option<NackCallback>,
}

/// What a consumer gives: the name of its queue, and a message, the end of
/// the consumer (`None`) or an error.
type Consumed = (String, lapin::message::DeliveryResult);

/// The messages that the broker pushed to the consumers of a channel.
struct Consumers {
    sender: Sender<Consumed>,
    receiver: Receiver<Consumed>,
}

/// `\AMQPChannel` on lapin.
pub struct LapinChannel {
    connection: Arc<LapinConnection>,
    channel: lapin::Channel,
    confirms: Mutex<Confirms>,
    consumers: Mutex<Consumers>,
}

impl LapinChannel {
    /// `new \AMQPChannel($connection)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the connection is not open.
    pub fn new(connection: Arc<LapinConnection>) -> Result<Self> {
        let handle = connection.handle()?;
        let channel = connection
            .runtime
            .run(AmqpExceptionClass::Channel, handle.create_channel())?;
        let (sender, receiver) = mpsc::channel();
        Ok(Self {
            connection,
            channel,
            confirms: Mutex::new(Confirms::default()),
            consumers: Mutex::new(Consumers { sender, receiver }),
        })
    }

    fn run<T>(
        &self,
        class: AmqpExceptionClass,
        future: impl Future<Output = lapin::Result<T>>,
    ) -> Result<T> {
        self.connection.runtime.run(class, future)
    }
}

impl AmqpChannel for LapinChannel {
    fn is_connected(&self) -> bool {
        self.connection.is_connected() && self.channel.status().connected()
    }

    fn get_connection(&self) -> Arc<dyn AmqpConnection> {
        Arc::clone(&self.connection) as Arc<dyn AmqpConnection>
    }

    fn set_prefetch_count(&self, count: i64) -> Result<()> {
        self.qos(0, count)
    }

    fn qos(&self, _size: i64, count: i64) -> Result<()> {
        // RabbitMQ has no prefetch size: lapin always sends 0
        let count = u16::try_from(count).map_err(|_| {
            exception(
                AmqpExceptionClass::Connection,
                "Parameter 'prefetchCount' must be between 0 and 65535.",
            )
        })?;
        self.run(
            AmqpExceptionClass::Channel,
            self.channel.basic_qos(count, BasicQosOptions::default()),
        )
    }

    fn confirm_select(&self) -> Result<()> {
        self.run(
            AmqpExceptionClass::Channel,
            self.channel.confirm_select(ConfirmSelectOptions::default()),
        )?;
        let mut confirms = lock(&self.confirms);
        confirms.enabled = true;
        confirms.next = 1;
        confirms.pending.clear();
        Ok(())
    }

    fn set_confirm_callback(
        &self,
        ack_callback: Option<AckCallback>,
        nack_callback: Option<NackCallback>,
    ) -> Result<()> {
        let mut confirms = lock(&self.confirms);
        confirms.ack = ack_callback;
        confirms.nack = nack_callback;
        Ok(())
    }

    fn wait_for_confirm(&self, timeout: f64) -> Result<()> {
        let deadline =
            (timeout > 0.0).then(|| std::time::Instant::now() + Duration::from_secs_f64(timeout));
        loop {
            let Some((tag, confirm)) = lock(&self.confirms).pending.pop_front() else {
                return Err(exception(AmqpExceptionClass::Queue, "Wait timeout exceed"));
            };
            let confirmation = self.connection.runtime.runtime.block_on(async {
                match deadline {
                    Some(deadline) => {
                        tokio::time::timeout_at(tokio::time::Instant::from_std(deadline), confirm)
                            .await
                            .ok()
                    }
                    None => Some(confirm.await),
                }
            });
            let more = match confirmation {
                None => return Err(exception(AmqpExceptionClass::Queue, "Wait timeout exceed")),
                Some(Err(e)) => return Err(amqp_error(AmqpExceptionClass::Channel, &e)),
                Some(Ok(Confirmation::Nack(_))) => {
                    let callback = lock(&self.confirms).nack.take();
                    let Some(mut callback) = callback else {
                        return Ok(());
                    };
                    let more = callback(tag, false, false);
                    lock(&self.confirms).nack.get_or_insert(callback);
                    more?
                }
                Some(Ok(_)) => {
                    let callback = lock(&self.confirms).ack.take();
                    let Some(mut callback) = callback else {
                        return Ok(());
                    };
                    let more = callback(tag, false);
                    lock(&self.confirms).ack.get_or_insert(callback);
                    more?
                }
            };
            if !more {
                return Ok(());
            }
        }
    }
}

/// A PHP value as an AMQP field value, as ext-amqp converts it.
fn field_value(value: &Value) -> Result<AMQPValue> {
    Ok(match value {
        Value::Null => AMQPValue::Void,
        Value::Bool(b) => AMQPValue::Boolean(*b),
        Value::Int(i) => AMQPValue::LongLongInt(*i),
        Value::Float(f) => AMQPValue::Double(*f),
        Value::String(s) => AMQPValue::LongString(LongString::from(s.as_bytes().to_vec())),
        Value::Array(array) if array.is_list() => AMQPValue::FieldArray(FieldArray::from(
            array
                .values()
                .map(field_value)
                .collect::<Result<Vec<_>>>()?,
        )),
        Value::Array(array) => AMQPValue::FieldTable(field_table(array)?),
        other => {
            return Err(exception(
                AmqpExceptionClass::Exception,
                format!(
                    "Ignoring field of type {} unsupported in AMQP.",
                    other.debug_type()
                ),
            ));
        }
    })
}

/// A PHP array as an AMQP field table.
fn field_table(array: &PhpArray) -> Result<FieldTable> {
    let mut table = FieldTable::default();
    for (key, value) in array.iter() {
        let name = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        table.insert(ShortString::from(name), field_value(value)?);
    }
    Ok(table)
}

/// An AMQP field value as the PHP value ext-amqp gives.
fn php_value(value: &AMQPValue) -> Value {
    match value {
        AMQPValue::Boolean(b) => Value::Bool(*b),
        AMQPValue::ShortShortInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::ShortShortUInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::ShortInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::ShortUInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::LongInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::LongUInt(i) => Value::Int(i64::from(*i)),
        AMQPValue::LongLongInt(i) => Value::Int(*i),
        AMQPValue::Timestamp(t) => Value::Int(i64::try_from(*t).unwrap_or(i64::MAX)),
        AMQPValue::Float(f) => Value::Float(f64::from(*f)),
        AMQPValue::Double(f) => Value::Float(*f),
        AMQPValue::DecimalValue(d) => {
            Value::Float(f64::from(d.value) / 10f64.powi(i32::from(d.scale)))
        }
        AMQPValue::ShortString(s) => Value::from(s.as_str()),
        AMQPValue::LongString(s) => Value::String(PhpString::from(s.as_bytes())),
        AMQPValue::ByteArray(bytes) => Value::String(PhpString::from(bytes.as_slice())),
        AMQPValue::FieldArray(array) => {
            Value::Array(PhpArray::list(array.as_slice().iter().map(php_value)))
        }
        AMQPValue::FieldTable(table) => Value::Array(php_array(table)),
        AMQPValue::Void => Value::Null,
    }
}

fn php_array(table: &FieldTable) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in table.inner() {
        array.insert(name.as_str(), php_value(value));
    }
    array
}

/// The settings `\AMQPQueue` and `\AMQPExchange` keep until they are sent.
#[derive(Default)]
struct Settings {
    name: Option<String>,
    exchange_type: Option<String>,
    flags: i64,
    arguments: PhpArray,
}

/// `\AMQPQueue` on lapin.
pub struct LapinQueue {
    channel: Arc<LapinChannel>,
    settings: Mutex<Settings>,
}

impl LapinQueue {
    /// `new \AMQPQueue($channel)`.
    #[must_use]
    pub fn new(channel: Arc<LapinChannel>) -> Self {
        Self {
            channel,
            settings: Mutex::new(Settings::default()),
        }
    }

    fn name(&self) -> String {
        lock(&self.settings).name.clone().unwrap_or_default()
    }

    fn run<T>(&self, future: impl Future<Output = lapin::Result<T>>) -> Result<T> {
        self.channel.run(AmqpExceptionClass::Queue, future)
    }
}

impl LapinQueue {
    fn register_consumer(&self, flags: i64) -> Result<()> {
        let name = self.name();
        let consumer = self.run(self.channel.channel.basic_consume(
            short(&name),
            // the broker makes the consumer tag
            short(""),
            BasicConsumeOptions {
                no_ack: has(flags, AMQP_AUTOACK),
                exclusive: has(flags, AMQP_EXCLUSIVE),
                ..BasicConsumeOptions::default()
            },
            FieldTable::default(),
        ))?;
        let sender = lock(&self.channel.consumers).sender.clone();
        consumer.set_delegate(move |delivery| {
            // nobody reads the messages of a channel that is gone
            let _ = sender.send((name.clone(), delivery));
            std::future::ready(())
        });
        Ok(())
    }

    /// The next message of the channel's consumers, waiting for it at most
    /// the connection's read timeout (0: without a limit).
    fn next_delivery(&self) -> Result<Consumed> {
        let read_timeout = self.channel.connection.get_read_timeout();
        let consumers = lock(&self.channel.consumers);
        let delivery = if read_timeout > 0.0 {
            consumers
                .receiver
                .recv_timeout(Duration::from_secs_f64(read_timeout))
        } else {
            consumers
                .receiver
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected)
        };
        drop(consumers);
        delivery.map_err(|_| exception(AmqpExceptionClass::Queue, "Consumer timeout exceed"))
    }
}

const fn has(flags: i64, flag: i64) -> bool {
    flags & flag != 0
}

fn short(value: &str) -> ShortString {
    ShortString::from(value)
}

fn tag(delivery_tag: Option<i64>) -> u64 {
    delivery_tag
        .and_then(|t| u64::try_from(t).ok())
        .unwrap_or(0)
}

impl AmqpQueue for LapinQueue {
    fn set_name(&self, name: &str) {
        lock(&self.settings).name = Some(name.to_owned());
    }

    fn get_name(&self) -> Option<String> {
        lock(&self.settings).name.clone()
    }

    fn set_flags(&self, flags: Option<i64>) {
        lock(&self.settings).flags = flags.unwrap_or(0);
    }

    fn set_arguments(&self, arguments: &PhpArray) -> Result<()> {
        lock(&self.settings).arguments = arguments.clone();
        Ok(())
    }

    fn declare_queue(&self) -> Result<i64> {
        let (name, flags, arguments) = {
            let settings = lock(&self.settings);
            (
                settings.name.clone().unwrap_or_default(),
                settings.flags,
                field_table(&settings.arguments)?,
            )
        };
        let queue = self.run(self.channel.channel.queue_declare(
            short(&name),
            QueueDeclareOptions {
                passive: has(flags, AMQP_PASSIVE),
                durable: has(flags, AMQP_DURABLE),
                exclusive: has(flags, AMQP_EXCLUSIVE),
                auto_delete: has(flags, AMQP_AUTODELETE),
                nowait: has(flags, AMQP_NOWAIT),
            },
            arguments,
        ))?;
        if name.is_empty() {
            self.set_name(queue.name().as_str());
        }
        Ok(i64::from(queue.message_count()))
    }

    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()> {
        let arguments = field_table(arguments)?;
        self.run(self.channel.channel.queue_bind(
            short(&self.name()),
            short(exchange_name),
            short(routing_key.unwrap_or_default()),
            QueueBindOptions::default(),
            arguments,
        ))
    }

    fn get(&self, flags: i64) -> Result<Option<AmqpEnvelope>> {
        let message = self.run(self.channel.channel.basic_get(
            short(&self.name()),
            BasicGetOptions {
                no_ack: has(flags, AMQP_AUTOACK),
            },
        ))?;
        Ok(message.map(|message| envelope(message.delivery)))
    }

    fn consume(&self, callback: Option<ConsumeCallback<'_>>, flags: i64) -> Result<()> {
        if !has(flags, AMQP_JUST_CONSUME) {
            self.register_consumer(flags)?;
        }
        let Some(callback) = callback else {
            return Ok(());
        };

        loop {
            let (queue_name, delivery) = self.next_delivery()?;
            let delivery = match delivery {
                Ok(Some(delivery)) => delivery,
                Ok(None) => {
                    return Err(exception(
                        AmqpExceptionClass::Connection,
                        "Library error: the consumer was cancelled",
                    ));
                }
                Err(e) => return Err(amqp_error(AmqpExceptionClass::Queue, &e)),
            };
            let queue = Self::new(Arc::clone(&self.channel));
            queue.set_name(&queue_name);
            if !callback(envelope(delivery), &queue)? {
                return Ok(());
            }
        }
    }

    fn ack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()> {
        self.run(self.channel.channel.basic_ack(
            tag(delivery_tag),
            BasicAckOptions {
                multiple: has(flags, AMQP_MULTIPLE),
            },
        ))
    }

    fn nack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()> {
        self.run(self.channel.channel.basic_nack(
            tag(delivery_tag),
            BasicNackOptions {
                multiple: has(flags, AMQP_MULTIPLE),
                requeue: has(flags, AMQP_REQUEUE),
            },
        ))
    }

    fn purge(&self) -> Result<i64> {
        self.run(
            self.channel
                .channel
                .queue_purge(short(&self.name()), QueuePurgeOptions::default()),
        )
        .map(i64::from)
    }

    fn get_connection(&self) -> Arc<dyn AmqpConnection> {
        self.channel.get_connection()
    }
}

fn short_property(value: &ShortString) -> String {
    value.as_str().to_owned()
}

/// A delivery as `\AMQPEnvelope`.
fn envelope(delivery: lapin::message::Delivery) -> AmqpEnvelope {
    let properties = &delivery.properties;
    AmqpEnvelope {
        body: PhpString::from(delivery.data),
        routing_key: delivery.routing_key.as_str().to_owned(),
        delivery_tag: i64::try_from(delivery.delivery_tag).ok(),
        consumer_tag: None,
        exchange_name: Some(delivery.exchange.as_str().to_owned()),
        is_redelivery: delivery.redelivered,
        content_type: properties.content_type().as_ref().map(short_property),
        content_encoding: properties.content_encoding().as_ref().map(short_property),
        headers: properties.headers().as_ref().map_or_default(php_array),
        delivery_mode: properties.delivery_mode().map_or(1, i64::from),
        priority: properties.priority().map_or(0, i64::from),
        correlation_id: properties.correlation_id().as_ref().map(short_property),
        reply_to: properties.reply_to().as_ref().map(short_property),
        expiration: properties.expiration().as_ref().map(short_property),
        message_id: properties.message_id().as_ref().map(short_property),
        timestamp: properties.timestamp().and_then(|t| i64::try_from(t).ok()),
        r#type: properties.kind().as_ref().map(short_property),
        user_id: properties.user_id().as_ref().map(short_property),
        app_id: properties.app_id().as_ref().map(short_property),
        cluster_id: properties.cluster_id().as_ref().map(short_property),
    }
}

/// `\AMQPExchange` on lapin.
pub struct LapinExchange {
    channel: Arc<LapinChannel>,
    settings: Mutex<Settings>,
}

impl LapinExchange {
    /// `new \AMQPExchange($channel)`.
    #[must_use]
    pub fn new(channel: Arc<LapinChannel>) -> Self {
        Self {
            channel,
            settings: Mutex::new(Settings::default()),
        }
    }

    fn run<T>(&self, future: impl Future<Output = lapin::Result<T>>) -> Result<T> {
        self.channel.run(AmqpExceptionClass::Exchange, future)
    }
}

fn exchange_kind(exchange_type: Option<&str>) -> ExchangeKind {
    match exchange_type.unwrap_or_default() {
        "direct" | "" => ExchangeKind::Direct,
        "fanout" => ExchangeKind::Fanout,
        "topic" => ExchangeKind::Topic,
        "headers" => ExchangeKind::Headers,
        other => ExchangeKind::Custom(other.to_owned()),
    }
}

/// `$attributes` of `\AMQPExchange::publish()` as the message's
/// properties.
fn properties(attributes: &PhpArray) -> Result<BasicProperties> {
    let mut properties = BasicProperties::default();
    let text = |key: &str| string_option(attributes, key).map(ShortString::from);
    if let Some(v) = text("content_type") {
        properties = properties.with_content_type(v);
    }
    if let Some(v) = text("content_encoding") {
        properties = properties.with_content_encoding(v);
    }
    if let Some(v) = text("message_id") {
        properties = properties.with_message_id(v);
    }
    if let Some(v) = text("user_id") {
        properties = properties.with_user_id(v);
    }
    if let Some(v) = text("app_id") {
        properties = properties.with_app_id(v);
    }
    if let Some(v) = text("expiration") {
        properties = properties.with_expiration(v);
    }
    if let Some(v) = text("type") {
        properties = properties.with_type(v);
    }
    if let Some(v) = text("reply_to") {
        properties = properties.with_reply_to(v);
    }
    if let Some(v) = text("correlation_id") {
        properties = properties.with_correlation_id(v);
    }
    if let Some(v) = text("cluster_id") {
        properties = properties.with_cluster_id(v);
    }
    if let Some(v) = int_option::<u8>(attributes, "delivery_mode")? {
        properties = properties.with_delivery_mode(v);
    }
    if let Some(v) = int_option::<u8>(attributes, "priority")? {
        properties = properties.with_priority(v);
    }
    if let Some(v) = int_option::<u64>(attributes, "timestamp")? {
        properties = properties.with_timestamp(v);
    }
    if let Some(Value::Array(headers)) = attributes.get(&Key::from("headers")) {
        properties = properties.with_headers(field_table(headers)?);
    }
    Ok(properties)
}

impl AmqpExchange for LapinExchange {
    fn set_name(&self, name: Option<&str>) {
        lock(&self.settings).name = name.map(str::to_owned);
    }

    fn set_type(&self, exchange_type: Option<&str>) {
        lock(&self.settings).exchange_type = exchange_type.map(str::to_owned);
    }

    fn set_flags(&self, flags: Option<i64>) {
        lock(&self.settings).flags = flags.unwrap_or(0);
    }

    fn set_arguments(&self, arguments: &PhpArray) -> Result<()> {
        lock(&self.settings).arguments = arguments.clone();
        Ok(())
    }

    fn declare_exchange(&self) -> Result<()> {
        let (name, kind, flags, arguments) = {
            let settings = lock(&self.settings);
            (
                settings.name.clone().unwrap_or_default(),
                exchange_kind(settings.exchange_type.as_deref()),
                settings.flags,
                field_table(&settings.arguments)?,
            )
        };
        if name.is_empty() {
            return Err(exception(
                AmqpExceptionClass::Exchange,
                "Could not declare exchange. Exchanges must have a name.",
            ));
        }
        self.run(self.channel.channel.exchange_declare(
            short(&name),
            kind,
            ExchangeDeclareOptions {
                passive: has(flags, AMQP_PASSIVE),
                durable: has(flags, AMQP_DURABLE),
                auto_delete: has(flags, AMQP_AUTODELETE),
                internal: has(flags, AMQP_INTERNAL),
                nowait: has(flags, AMQP_NOWAIT),
            },
            arguments,
        ))
    }

    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()> {
        let name = lock(&self.settings).name.clone().unwrap_or_default();
        let arguments = field_table(arguments)?;
        self.run(self.channel.channel.exchange_bind(
            short(&name),
            short(exchange_name),
            short(routing_key.unwrap_or_default()),
            ExchangeBindOptions::default(),
            arguments,
        ))
    }

    fn publish(
        &self,
        message: &PhpString,
        routing_key: Option<&str>,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<()> {
        let name = lock(&self.settings).name.clone().unwrap_or_default();
        let properties = properties(attributes)?;
        let confirm = self.run(self.channel.channel.basic_publish(
            short(&name),
            short(routing_key.unwrap_or_default()),
            BasicPublishOptions {
                mandatory: has(flags, AMQP_MANDATORY),
                immediate: has(flags, AMQP_IMMEDIATE),
            },
            message.as_bytes(),
            properties,
        ))?;
        let mut confirms = lock(&self.channel.confirms);
        if confirms.enabled {
            let seq = confirms.next;
            confirms.next += 1;
            confirms.pending.push_back((seq, confirm));
        }
        Ok(())
    }
}

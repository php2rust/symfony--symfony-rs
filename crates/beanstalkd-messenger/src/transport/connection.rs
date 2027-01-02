//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\Connection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! The client is a [`BeanstalkdClient`]: Pheanstalk's subscriber,
//! publisher and manager interfaces together (upstream's intersection
//! type), which `pheanstalk::Pheanstalk` and upstream's test mocks
//! implement. A Pheanstalk exception goes through messenger as a
//! [`PheanstalkThrowable`].
//!
//! Upstream's `holdSignals()` suspends PHP's asynchronous signal dispatch
//! while a command waits for its answer, so that the keepalive signal
//! handler of `messenger:consume` cannot write on the socket in between.
//! Rust runs no signal handler inside a command, so the commands run as
//! they are; the `busy` flag still skips a keepalive asked for while a
//! command is in flight.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/Connection.php

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pheanstalk::contract::{
    DEFAULT_PORT, DEFAULT_PRIORITY, PheanstalkManagerInterface, PheanstalkPublisherInterface,
    PheanstalkSubscriberInterface,
};
use pheanstalk::exception::Error as PheanstalkError;
use pheanstalk::pheanstalk::Pheanstalk;
use pheanstalk::{JobId, JobIdInterface as _, TubeName};
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, json, ops, url, vars,
};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface,
};

/// Pheanstalk's subscriber, publisher and manager interfaces together:
/// the client the connection takes.
pub trait BeanstalkdClient:
    PheanstalkSubscriberInterface
    + PheanstalkPublisherInterface
    + PheanstalkManagerInterface
    + fmt::Debug
    + Send
    + Sync
{
}

impl<T> BeanstalkdClient for T where
    T: PheanstalkSubscriberInterface
        + PheanstalkPublisherInterface
        + PheanstalkManagerInterface
        + fmt::Debug
        + Send
        + Sync
{
}

/// A Pheanstalk exception (or an `\InvalidArgumentException`,
/// `\ValueError` or `\TypeError` of Pheanstalk's value objects) thrown
/// through messenger.
#[derive(Debug, Clone)]
pub struct PheanstalkThrowable(pub PheanstalkError);

impl PheanstalkThrowable {
    /// The exception as a messenger [`Throwable`].
    #[must_use]
    pub fn throwable(e: PheanstalkError) -> Throwable {
        Arc::new(Self(e))
    }

    fn thrown(&self) -> Thrown {
        Thrown::new(self.0.class(), PhpString::from(self.0.message()), 0)
    }
}

impl FlattenThrowable for PheanstalkThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }
}

impl ThrowableInterface for PheanstalkThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.message())
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class == self.0.class() {
            return true;
        }
        if !self.0.is_pheanstalk_exception() {
            return self.thrown().is_a(class);
        }
        // every Pheanstalk exception extends `Pheanstalk\Exception`, an
        // `\Exception`
        match class {
            "Pheanstalk\\Exception" | "Exception" | "Throwable" => true,
            "Pheanstalk\\Exception\\ClientException" => self.0.is_client_exception(),
            "Pheanstalk\\Exception\\ServerException" => self.0.is_server_exception(),
            _ => false,
        }
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// What [`Connection::get`] gives: the job's id and, when its data is a
/// messenger envelope, its body and headers.
#[derive(Debug, Clone, PartialEq)]
pub struct BeanstalkdEnvelope {
    /// `id`.
    pub id: String,
    /// `body`: `null` unless it is a string.
    pub body: Option<PhpString>,
    /// `headers`: `null` unless it is an array.
    pub headers: Option<PhpArray>,
}

/// What the receiver, the sender and the transport call: the methods of
/// upstream's `Connection` that its tests mock.
pub trait ConnectionInterface: Any + Send + Sync {
    /// `getTube()`.
    fn get_tube(&self) -> String;

    /// `send($body, $headers, $delay, $priority, $tube, $keepHeaders)`:
    /// the inserted id.
    ///
    /// * `delay`: the delay in milliseconds
    /// * `priority`: the priority at which the message will be reserved
    /// * `tube`: the tube to put the message in instead of the configured one
    /// * `keep_headers`: whether to put the headers in the job even with the
    ///   `body_only` option
    ///
    /// # Errors
    ///
    /// A `TransportException`, or the `\InvalidArgumentException` of an
    /// invalid tube name.
    fn send(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: i64,
        priority: Option<i64>,
        tube: Option<&str>,
        keep_headers: bool,
    ) -> Result<String>;

    /// `get()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get(&self) -> Result<Option<BeanstalkdEnvelope>>;

    /// `ack($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`, or the `\InvalidArgumentException` of an
    /// id that is not one.
    fn ack(&self, id: &str) -> Result<()>;

    /// `reject($id, $priority, $forceDelete)`.
    ///
    /// # Errors
    ///
    /// As [`ConnectionInterface::ack`].
    fn reject(&self, id: &str, priority: Option<i64>, force_delete: bool) -> Result<()>;

    /// `keepalive($id, $seconds)`: the receiver passes the seconds, which
    /// the connection does not use.
    ///
    /// # Errors
    ///
    /// As [`ConnectionInterface::ack`].
    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()>;

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get_message_count(&self) -> Result<i64>;

    /// `getMessagePriority($id)`.
    ///
    /// # Errors
    ///
    /// As [`ConnectionInterface::ack`].
    fn get_message_priority(&self, id: &str) -> Result<i64>;

    /// `close()`.
    fn close(&self);
}

/// `self::DEFAULT_OPTIONS`.
fn default_options() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("tube_name", Value::from("default"));
    options.insert("timeout", Value::Int(0));
    options.insert("ttr", Value::Int(90));
    options.insert("bury_on_reject", Value::Bool(false));
    options.insert("body_only", Value::Bool(false));
    options
}

/// `new \InvalidArgumentException` of messenger.
fn invalid_argument(message: String) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

/// `new TransportException($message, 0, $previous)`.
fn transport(message: impl Into<PhpString>, previous: Throwable) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message)
        .with_previous(previous)
        .into_throwable()
}

/// `array_replace_recursive($array, $replacement)`.
fn array_replace_recursive(array: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut result = array.clone();
    for (key, value) in replacement.iter() {
        let merged = match (result.get(key), value) {
            (Some(Value::Array(base)), Value::Array(value)) => {
                Value::Array(array_replace_recursive(base, value))
            }
            _ => value.clone(),
        };
        result.insert(key.clone(), merged);
    }
    result
}

/// `implode(', ', $keys)`.
fn implode_keys<'a>(keys: impl IntoIterator<Item = &'a Key>) -> String {
    keys.into_iter()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why a command failed: a Pheanstalk exception, which `withReconnect()`
/// wraps, or what it throws itself.
enum Failure {
    Pheanstalk(PheanstalkError),
    Thrown(Throwable),
}

/// The Beanstalkd connection of the transport.
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct Connection {
    configuration: PhpArray,
    client: Arc<dyn BeanstalkdClient>,
    tube: TubeName,
    timeout: i64,
    ttr: i64,
    bury_on_reject: bool,
    body_only: bool,
    used_tube: Mutex<Option<String>>,
    watching_tube: AtomicBool,
    busy: AtomicBool,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("configuration", &self.configuration)
            .field("client", &self.client)
            .field("tube", &self.tube)
            .field("timeout", &self.timeout)
            .field("ttr", &self.ttr)
            .field("bury_on_reject", &self.bury_on_reject)
            .field("body_only", &self.body_only)
            .field("used_tube", &self.used_tube)
            .field("watching_tube", &self.watching_tube)
            .field("busy", &self.busy)
            .finish()
    }
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\Connection";

    /// `new Connection($configuration, $client)`.
    ///
    /// Available options:
    ///
    /// * `tube_name`: name of the tube
    /// * `timeout`: message reservation timeout (in seconds)
    /// * `ttr`: the message time to run before it is put back in the ready queue (in seconds)
    /// * `bury_on_reject`: bury rejected messages instead of deleting them
    /// * `body_only`: put only the body of the messages in the jobs and read the jobs as message bodies, retries keep their headers
    ///
    /// # Errors
    ///
    /// The `\InvalidArgumentException` of an invalid tube name.
    pub fn new(configuration: &PhpArray, client: Arc<dyn BeanstalkdClient>) -> Result<Self> {
        let configuration = array_replace_recursive(&default_options(), configuration);
        let option = |name: &str| {
            configuration
                .get(&Key::from(name))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let tube_name = ops::to_string(&option("tube_name")).unwrap_or_default();
        let tube = TubeName::new(&String::from_utf8_lossy(tube_name.as_bytes()))
            .map_err(PheanstalkThrowable::throwable)?;
        Ok(Self {
            tube,
            timeout: ops::to_int(&option("timeout")),
            ttr: ops::to_int(&option("ttr")),
            bury_on_reject: option("bury_on_reject").is_truthy(),
            body_only: option("body_only").is_truthy(),
            configuration,
            client,
            used_tube: Mutex::new(None),
            watching_tube: AtomicBool::new(false),
            busy: AtomicBool::new(false),
        })
    }

    /// `Connection::fromDsn($dsn, $options)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid DSN or option.
    pub fn from_dsn(dsn: &str, options: &PhpArray) -> Result<Self> {
        let Some(components) = url::parse_url(dsn.as_bytes()) else {
            return Err(invalid_argument(
                "The given Beanstalkd DSN is invalid.".to_owned(),
            ));
        };

        let Some(host) = components.host.as_deref() else {
            return Err(Arc::new(Thrown::new(
                "TypeError",
                PhpString::from(
                    "Pheanstalk\\Pheanstalk::create(): Argument #1 ($host) must be of type string, null given",
                ),
                0,
            )));
        };
        let host = String::from_utf8_lossy(host).into_owned();
        let port = components
            .port
            .and_then(|port| u16::try_from(port).ok())
            .unwrap_or(DEFAULT_PORT);

        let query = components
            .query
            .as_deref()
            .map_or_else(PhpArray::new, vars::parse_str);

        let defaults = default_options();
        let mut configuration = PhpArray::new();
        for (k, v) in defaults.iter() {
            let value = [options.get(k), query.get(k)]
                .into_iter()
                .flatten()
                .find(|value| !matches!(value, Value::Null))
                .unwrap_or(v)
                .clone();
            let name = String::from_utf8_lossy(&k.bytes()).into_owned();

            let value = match v {
                Value::Int(_) => filter(&value, FILTER_VALIDATE_INT).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{name}\" of the Beanstalkd Messenger transport must be an integer."
                    ))
                })?,
                Value::Bool(_) => filter(&value, FILTER_VALIDATE_BOOL).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{name}\" of the Beanstalkd Messenger transport must be a boolean."
                    ))
                })?,
                _ => value,
            };
            configuration.insert(k.clone(), value);
        }

        // check for extra keys in options
        let options_extra_keys: Vec<&Key> = options
            .keys()
            .filter(|key| defaults.get(key).is_none())
            .collect();
        if !options_extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "Unknown option found : [{}]. Allowed options are [{}].",
                implode_keys(options_extra_keys),
                implode_keys(defaults.keys())
            )));
        }

        // check for extra keys in options
        let query_extra_keys: Vec<&Key> = query
            .keys()
            .filter(|key| defaults.get(key).is_none())
            .collect();
        if !query_extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "Unknown option found in DSN: [{}]. Allowed options are [{}].",
                implode_keys(query_extra_keys),
                implode_keys(defaults.keys())
            )));
        }

        Self::new(
            &configuration,
            Arc::new(Pheanstalk::create(&host, port, None, None)),
        )
    }

    /// `getConfiguration()`.
    #[must_use]
    pub const fn get_configuration(&self) -> &PhpArray {
        &self.configuration
    }

    fn job_id(id: &str) -> Result<JobId> {
        JobId::new(id).map_err(PheanstalkThrowable::throwable)
    }

    fn used_tube(&self) -> MutexGuard<'_, Option<String>> {
        self.used_tube
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn use_tube(&self, tube: &TubeName) -> std::result::Result<(), PheanstalkError> {
        if self.used_tube().as_deref() == Some(tube.value()) {
            return Ok(());
        }

        self.client.use_tube(tube)?;
        *self.used_tube() = Some(tube.value().to_owned());
        Ok(())
    }

    /// The data of a job with the headers: `$headersKey` is the name that
    /// they have in it.
    fn encode_job(body: &PhpString, headers: &PhpArray, headers_key: &str) -> Result<Vec<u8>> {
        let mut message = PhpArray::new();
        message.insert("body", Value::String(body.clone()));
        message.insert(headers_key, Value::Array(headers.clone()));
        json::encode(&Value::Array(message), json::JSON_THROW_ON_ERROR, 512)
            .map_or_else(
                |failure| match failure {
                    json::EncodeFailure::Json { error, .. } => Err(Some(error)),
                    json::EncodeFailure::Thrown(_) => Err(None),
                },
                |encoded| encoded.json.ok_or(encoded.error),
            )
            .map(|message| message.as_bytes().to_vec())
            .map_err(|error| {
                // `\JsonException`: only a string that is not UTF-8 fails here
                let message = error.map_or(
                    "Malformed UTF-8 characters, possibly incorrectly encoded",
                    json::JsonError::message,
                );
                let exception: Throwable =
                    Arc::new(Thrown::new("JsonException", PhpString::from(message), 0));
                transport(message, exception)
            })
    }

    fn watch_tube(&self) -> std::result::Result<(), PheanstalkError> {
        if self.watching_tube.load(Ordering::SeqCst) {
            return Ok(());
        }

        if self.client.watch(&self.tube)? > 1 {
            for tube in self.client.list_tubes_watched()? {
                if tube.value() != self.tube.value() {
                    self.client.ignore(&tube)?;
                }
            }
        }

        self.watching_tube.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// `withReconnect($command, $reservedJobId)`: `$reservedJobId` is the
    /// id of a job the command may only run on while holding its
    /// reservation, which then has to be reacquired after a reconnect
    /// before the command can be retried.
    fn with_reconnect<T>(
        &self,
        mut command: impl FnMut() -> std::result::Result<T, PheanstalkError>,
        reserved_job_id: Option<&JobId>,
    ) -> Result<T> {
        self.busy.store(true, Ordering::SeqCst);

        let result = match command() {
            Ok(value) => Ok(value),
            Err(PheanstalkError::Connection { .. }) => {
                self.close();

                let reacquired = match reserved_job_id {
                    None => Ok(()),
                    Some(job_id) => match self.client.reserve_job(job_id) {
                        Ok(_) => Ok(()),
                        Err(PheanstalkError::JobNotFound) => Err(Failure::Thrown(transport(
                            format!(
                                "Failed to reacquire the reservation for the Beanstalkd job \"{}\": the job no longer exists or was reserved by another consumer.",
                                job_id.get_id()
                            ),
                            PheanstalkThrowable::throwable(PheanstalkError::JobNotFound),
                        ))),
                        Err(e) => Err(Failure::Pheanstalk(e)),
                    },
                };
                reacquired.and_then(|()| command().map_err(Failure::Pheanstalk))
            }
            Err(e) => Err(Failure::Pheanstalk(e)),
        };

        let result = result.map_err(|failure| match failure {
            Failure::Pheanstalk(exception) if exception.is_pheanstalk_exception() => {
                if matches!(exception, PheanstalkError::Connection { .. }) {
                    // the next command opens a new session, which uses and watches the "default" tube
                    *self.used_tube() = None;
                    self.watching_tube.store(false, Ordering::SeqCst);
                }

                transport(
                    exception.message(),
                    PheanstalkThrowable::throwable(exception),
                )
            }
            Failure::Pheanstalk(exception) => PheanstalkThrowable::throwable(exception),
            Failure::Thrown(thrown) => thrown,
        });

        self.busy.store(false, Ordering::SeqCst);
        result
    }
}

/// `filter_var($value, $filter, FILTER_NULL_ON_FAILURE)`, `null` as
/// `None`.
fn filter(value: &Value, filter: i64) -> Option<Value> {
    filter_var(value, filter, &Value::Int(FILTER_NULL_ON_FAILURE))
        .ok()
        .filter(|value| !matches!(value, Value::Null))
}

/// `json_decode($data, true)` of a job's data, or `null`.
fn decode(data: &[u8]) -> Option<PhpArray> {
    match json::decode_assoc(data, 512, false) {
        Ok(Value::Array(array)) => Some(array),
        _ => None,
    }
}

impl ConnectionInterface for Connection {
    fn get_tube(&self) -> String {
        self.tube.value().to_owned()
    }

    fn send(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: i64,
        priority: Option<i64>,
        tube: Option<&str>,
        keep_headers: bool,
    ) -> Result<String> {
        let other_tube = tube
            .map(TubeName::new)
            .transpose()
            .map_err(PheanstalkThrowable::throwable)?;
        let tube = other_tube.as_ref().unwrap_or(&self.tube);

        let message = if self.body_only && !keep_headers {
            body.as_bytes().to_vec()
        } else {
            let headers_key = if self.body_only {
                "symfony_headers"
            } else {
                "headers"
            };
            Self::encode_job(body, headers, headers_key)?
        };

        self.with_reconnect(
            || {
                self.use_tube(tube)?;
                let job = self.client.put(
                    &message,
                    priority.unwrap_or(DEFAULT_PRIORITY),
                    // (int) ceil($delay / 1000)
                    delay.div_euclid(1000) + i64::from(delay.rem_euclid(1000) != 0),
                    self.ttr,
                )?;

                Ok(job.get_id().to_owned())
            },
            None,
        )
    }

    fn get(&self) -> Result<Option<BeanstalkdEnvelope>> {
        let job = self.with_reconnect(
            || {
                self.watch_tube()?;

                self.client.reserve_with_timeout(self.timeout)
            },
            None,
        )?;

        let Some(job) = job else {
            return Ok(None);
        };

        let beanstalkd_envelope = decode(job.get_data());

        if self.body_only {
            let (body, headers) = beanstalkd_envelope
                .as_ref()
                .filter(|envelope| envelope.len() == 2)
                .and_then(|envelope| {
                    match (
                        envelope.get(&Key::from("body")),
                        envelope.get(&Key::from("symfony_headers")),
                    ) {
                        (Some(Value::String(body)), Some(Value::Array(headers))) => {
                            Some((body.clone(), headers.clone()))
                        }
                        _ => None,
                    }
                })
                .unwrap_or_else(|| (PhpString::from(job.get_data()), PhpArray::new()));

            return Ok(Some(BeanstalkdEnvelope {
                id: job.get_id().to_owned(),
                body: Some(body),
                headers: Some(headers),
            }));
        }

        let field = |name: &str| {
            beanstalkd_envelope
                .as_ref()
                .and_then(|envelope| envelope.get(&Key::from(name)))
        };

        Ok(Some(BeanstalkdEnvelope {
            id: job.get_id().to_owned(),
            body: match field("body") {
                Some(Value::String(body)) => Some(body.clone()),
                _ => None,
            },
            headers: match field("headers") {
                Some(Value::Array(headers)) => Some(headers.clone()),
                _ => None,
            },
        }))
    }

    fn ack(&self, id: &str) -> Result<()> {
        let job_id = Self::job_id(id)?;

        self.with_reconnect(
            || {
                self.use_tube(&self.tube)?;
                self.client.delete(&job_id)
            },
            Some(&job_id),
        )
    }

    fn reject(&self, id: &str, priority: Option<i64>, force_delete: bool) -> Result<()> {
        let job_id = Self::job_id(id)?;

        self.with_reconnect(
            || {
                self.use_tube(&self.tube)?;

                if !force_delete && self.bury_on_reject {
                    self.client
                        .bury(&job_id, priority.unwrap_or(DEFAULT_PRIORITY))
                } else {
                    self.client.delete(&job_id)
                }
            },
            Some(&job_id),
        )
    }

    fn keepalive(&self, id: &str, _seconds: Option<i64>) -> Result<()> {
        // keepalive can be triggered by a signal while another command awaits its
        // response; a touch sent now would cross replies with it on the shared socket
        if self.busy.load(Ordering::SeqCst) {
            return Ok(());
        }

        let job_id = Self::job_id(id)?;

        self.with_reconnect(
            || {
                self.use_tube(&self.tube)?;
                self.client.touch(&job_id)
            },
            Some(&job_id),
        )
    }

    fn get_message_count(&self) -> Result<i64> {
        self.with_reconnect(
            || {
                self.use_tube(&self.tube)?;
                let tube_stats = self.client.stats_tube(&self.tube)?;

                Ok(tube_stats.current_jobs_ready)
            },
            None,
        )
    }

    fn get_message_priority(&self, id: &str) -> Result<i64> {
        let job_id = Self::job_id(id)?;
        self.with_reconnect(
            || {
                let job_stats = self.client.stats_job(&job_id)?;

                Ok(job_stats.priority)
            },
            None,
        )
    }

    fn close(&self) {
        self.client.disconnect();

        // the next command opens a new session, which uses and watches the "default" tube
        *self.used_tube() = None;
        self.watching_tube.store(false, Ordering::SeqCst);
    }
}

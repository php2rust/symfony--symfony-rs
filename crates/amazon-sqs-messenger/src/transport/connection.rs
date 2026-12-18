//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\Connection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! The client is an [`SqsApi`]: the methods of async-aws's `SqsClient`
//! that the connection calls, which `async_aws_sqs::SqsClient` and
//! upstream's test mocks implement. An async-aws exception goes through
//! messenger as an [`AsyncAwsThrowable`].
//!
//! Upstream's `holdSignals()` suspends PHP's asynchronous signal dispatch
//! while a request is in flight, so that the keepalive signal handler of
//! `messenger:consume` cannot reenter the HTTP client. Rust runs no signal
//! handler inside a request, so the requests run as they are; what
//! `holdSignals()` also does, resolving the result a command does not
//! read, is kept: async-aws sends the request when its result is resolved.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/Connection.php

use std::any::Any;
use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_aws_core::exception::{EXCEPTION, Error as AwsError, Result as AwsResult};
use async_aws_core::result::ResultBase;
use async_aws_core::{Configuration, SharedHttpClient, SharedLogger};
use async_aws_sqs::SqsClient;
use async_aws_sqs::enums::{message_system_attribute_name, queue_attribute_name};
use async_aws_sqs::input::{
    ChangeMessageVisibilityRequest, CreateQueueRequest, DeleteMessageRequest,
    GetQueueAttributesRequest, GetQueueUrlRequest, ReceiveMessageRequest, SendMessageRequest,
};
use async_aws_sqs::result::{
    CreateQueueResult, GetQueueAttributesResult, GetQueueUrlResult, QueueExistsWaiter,
    ReceiveMessageResult, SendMessageResult,
};
use async_aws_sqs::value_object::{MessageAttributeValue, MessageSystemAttributeValue};
use php_value::compare::loose_equals;
use php_value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php_value::{Key, PhpArray, PhpString, Thrown, Value, json, ops, url, vars};
use sha1::{Digest as _, Sha1};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface,
};

const AWS_SQS_FIFO_SUFFIX: &str = ".fifo";
const MESSAGE_ATTRIBUTE_NAME: &str = "X-Symfony-Messenger";

/// `__METHOD__` of `send()`: the message group of a FIFO message that
/// names none.
const SEND_METHOD: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\Connection::send";

/// The default endpoint of `DEFAULT_OPTIONS`.
const DEFAULT_ENDPOINT: &str = "https://sqs.eu-west-1.amazonaws.com";

/// The options of async-aws's `Configuration` (`AVAILABLE_OPTIONS`).
const CLIENT_OPTIONS: [&str; 18] = [
    "region",
    "debug",
    "profile",
    "accessKeyId",
    "accessKeySecret",
    "sessionToken",
    "sharedCredentialsFile",
    "sharedConfigFile",
    "endpoint",
    "roleArn",
    "webIdentityTokenFile",
    "roleSessionName",
    "containerCredentialsRelativeUri",
    "endpointDiscoveryEnabled",
    "pathStyleEndpoint",
    "sendChunkedBody",
    "podIdentityCredentialsFullUri",
    "podIdentityAuthorizationTokenFile",
];

/// The methods of async-aws's `SqsClient` that the connection calls
/// (upstream's tests mock them on `SqsClient`).
pub trait SqsApi: Any + Send + Sync {
    /// `changeMessageVisibility($input)`.
    fn change_message_visibility(
        &self,
        input: &ChangeMessageVisibilityRequest,
    ) -> AwsResult<ResultBase>;

    /// `createQueue($input)`.
    fn create_queue(&self, input: &CreateQueueRequest) -> AwsResult<CreateQueueResult>;

    /// `deleteMessage($input)`.
    fn delete_message(&self, input: &DeleteMessageRequest) -> AwsResult<ResultBase>;

    /// `getQueueAttributes($input)`.
    fn get_queue_attributes(
        &self,
        input: &GetQueueAttributesRequest,
    ) -> AwsResult<GetQueueAttributesResult>;

    /// `getQueueUrl($input)`.
    fn get_queue_url(&self, input: &GetQueueUrlRequest) -> AwsResult<GetQueueUrlResult>;

    /// `queueExists($input)`.
    fn queue_exists(&self, input: &GetQueueUrlRequest) -> AwsResult<QueueExistsWaiter>;

    /// `receiveMessage($input)`.
    fn receive_message(&self, input: &ReceiveMessageRequest) -> AwsResult<ReceiveMessageResult>;

    /// `sendMessage($input)`.
    fn send_message(&self, input: &SendMessageRequest) -> AwsResult<SendMessageResult>;

    /// The client, when this is an `SqsClient` (for `==` of connections).
    fn as_sqs_client(&self) -> Option<&SqsClient> {
        None
    }
}

impl SqsApi for SqsClient {
    fn change_message_visibility(
        &self,
        input: &ChangeMessageVisibilityRequest,
    ) -> AwsResult<ResultBase> {
        Self::change_message_visibility(self, input)
    }

    fn create_queue(&self, input: &CreateQueueRequest) -> AwsResult<CreateQueueResult> {
        Self::create_queue(self, input)
    }

    fn delete_message(&self, input: &DeleteMessageRequest) -> AwsResult<ResultBase> {
        Self::delete_message(self, input)
    }

    fn get_queue_attributes(
        &self,
        input: &GetQueueAttributesRequest,
    ) -> AwsResult<GetQueueAttributesResult> {
        Self::get_queue_attributes(self, input)
    }

    fn get_queue_url(&self, input: &GetQueueUrlRequest) -> AwsResult<GetQueueUrlResult> {
        Self::get_queue_url(self, input)
    }

    fn queue_exists(&self, input: &GetQueueUrlRequest) -> AwsResult<QueueExistsWaiter> {
        Self::queue_exists(self, input)
    }

    fn receive_message(&self, input: &ReceiveMessageRequest) -> AwsResult<ReceiveMessageResult> {
        Self::receive_message(self, input)
    }

    fn send_message(&self, input: &SendMessageRequest) -> AwsResult<SendMessageResult> {
        Self::send_message(self, input)
    }

    fn as_sqs_client(&self) -> Option<&SqsClient> {
        Some(self)
    }
}

/// `$a == $b` for two `SqsClient`s, as `assertEquals()` compares them: the
/// same configuration (in any order) and the same HTTP client.
fn same_client(a: &SqsClient, b: &SqsClient) -> bool {
    let (left, right) = (a.get_configuration(), b.get_configuration());
    CLIENT_OPTIONS.iter().all(|name| {
        left.value(name) == right.value(name)
            && left.default_option(name) == right.default_option(name)
    }) && Arc::ptr_eq(a.api().http_client(), b.api().http_client())
}

/// An async-aws exception thrown through messenger.
#[derive(Debug, Clone)]
pub struct AsyncAwsThrowable(pub AwsError);

impl AsyncAwsThrowable {
    /// The exception as a messenger [`Throwable`].
    #[must_use]
    pub fn throwable(e: AwsError) -> Throwable {
        Arc::new(Self(e))
    }
}

impl FlattenThrowable for AsyncAwsThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.get_message())
    }
}

impl ThrowableInterface for AsyncAwsThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.get_message())
    }

    fn code(&self) -> Value {
        Value::Int(self.0.get_code())
    }

    fn is_a(&self, class: &str) -> bool {
        self.0.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// `$e instanceof AsyncAwsException`.
pub fn is_async_aws_exception(e: &Throwable) -> bool {
    e.is_a(EXCEPTION)
}

/// What [`ConnectionInterface::get`] gives for one message.
#[derive(Debug, Clone, PartialEq)]
pub struct SqsEnvelope {
    /// `id`: the receipt handle.
    pub id: String,
    /// `body`.
    pub body: PhpString,
    /// `headers`.
    pub headers: PhpArray,
}

/// What the receiver, the sender and the transport call: the methods of
/// upstream's `Connection` that its tests mock.
pub trait ConnectionInterface: Any + Send + Sync {
    /// `get($fetchSize)`: up to `fetch_size` messages, `None` for none.
    ///
    /// # Errors
    ///
    /// What the client throws, or an `InvalidArgumentException` or
    /// `TransportException` of the setup.
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<SqsEnvelope>>>;

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// As [`ConnectionInterface::get`].
    fn setup(&self) -> Result<()>;

    /// `delete($id)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn delete(&self, id: &str) -> Result<()>;

    /// `reject($id)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn reject(&self, id: &str) -> Result<()>;

    /// `keepalive($id, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the visibility timeout does not fit,
    /// or what the client throws.
    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()>;

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn get_message_count(&self) -> Result<i64>;

    /// `send($body, $headers, $delay, $messageGroupId,
    /// $messageDeduplicationId, $xrayTraceId)`.
    ///
    /// # Errors
    ///
    /// As [`ConnectionInterface::get`].
    fn send(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: Option<i64>,
        message_group_id: Option<&str>,
        message_deduplication_id: Option<&str>,
        xray_trace_id: Option<&str>,
    ) -> Result<()>;

    /// `reset()`: the messages fetched and not given out yet go back to
    /// the queue.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn reset(&self) -> Result<()>;
}

/// `self::DEFAULT_OPTIONS`.
fn default_options() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("buffer_size", Value::Int(9));
    options.insert("wait_time", Value::Int(20));
    options.insert("poll_timeout", Value::Float(0.1));
    options.insert("visibility_timeout", Value::Null);
    options.insert("delete_on_rejection", Value::Bool(true));
    options.insert("retry_delay", Value::Int(0));
    options.insert("auto_setup", Value::Bool(true));
    options.insert("access_key", Value::Null);
    options.insert("secret_key", Value::Null);
    options.insert("session_token", Value::Null);
    options.insert("endpoint", Value::from(DEFAULT_ENDPOINT));
    options.insert("region", Value::from("eu-west-1"));
    options.insert("queue_name", Value::from("messages"));
    options.insert("queue_attributes", Value::Null);
    options.insert("queue_tags", Value::Null);
    options.insert("account", Value::Null);
    options.insert("sslmode", Value::Null);
    options.insert("debug", Value::Null);
    options
}

/// `new \InvalidArgumentException` of messenger.
fn invalid_argument(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

/// `new TransportException($message)`.
fn transport(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message).into_throwable()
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

/// `$left + $right`: the keys of `right` that `left` lacks, added.
fn array_union(left: &PhpArray, right: &PhpArray) -> PhpArray {
    let mut result = left.clone();
    for (key, value) in right.iter() {
        if result.get(key).is_none() {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `implode(', ', $keys)`.
fn implode_keys<'a>(keys: impl IntoIterator<Item = &'a Key>) -> String {
    keys.into_iter()
        .map(key_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

fn string_of(value: &Value) -> String {
    ops::to_string(value).map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned())
}

/// `filter_var($value, $filter, FILTER_NULL_ON_FAILURE) ?? throw new
/// InvalidArgumentException($message)`.
fn filter(value: &Value, filter: i64, message: &str) -> Result<Value> {
    match filter_var(value, filter, &Value::Int(FILTER_NULL_ON_FAILURE)) {
        Ok(Value::Null) | Err(_) => Err(invalid_argument(message.to_owned())),
        Ok(value) => Ok(value),
    }
}

fn integer_option(options: &PhpArray, name: &str) -> Result<Value> {
    filter(
        &get(options, name),
        FILTER_VALIDATE_INT,
        &format!("Option \"{name}\" of the Amazon SQS Messenger transport must be an integer."),
    )
}

fn boolean_option(options: &PhpArray, name: &str) -> Result<Value> {
    filter(
        &get(options, name),
        FILTER_VALIDATE_BOOL,
        &format!("Option \"{name}\" of the Amazon SQS Messenger transport must be a boolean."),
    )
}

/// `$array[$name]`, `null` when unset.
fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// A string-keyed array of strings as name-value pairs (`null` for none).
fn string_pairs(value: &Value) -> Option<Vec<(String, String)>> {
    match value {
        Value::Array(array) => Some(
            array
                .iter()
                .map(|(key, value)| (key_string(key), string_of(value)))
                .collect(),
        ),
        _ => None,
    }
}

/// `str_ends_with($queueName, self::AWS_SQS_FIFO_SUFFIX)`.
fn is_fifo_queue(queue_name: &str) -> bool {
    queue_name.ends_with(AWS_SQS_FIFO_SUFFIX)
}

/// `preg_match(';^sqs\.([^\.]++)\.amazonaws\.(?:com(?:\.cn)?|eu)$;', $host,
/// $matches)`: the region of an AWS host.
fn aws_host_region(host: &str) -> Option<&str> {
    let rest = host.strip_prefix("sqs.")?;
    let (region, domain) = rest.split_once('.')?;
    (!region.is_empty()
        && matches!(
            domain,
            "amazonaws.com" | "amazonaws.com.cn" | "amazonaws.eu"
        ))
    .then_some(region)
}

/// Whether a header must go in the `X-Symfony-Messenger` attribute: SQS
/// refuses it as an attribute name.
fn is_special_header(name: &str) -> bool {
    name.starts_with('.')
        || name == MESSAGE_ATTRIBUTE_NAME
        || name.len() > 256
        || name.ends_with('.')
        || name.starts_with("AWS.")
        || name.starts_with("Amazon.")
        // preg_match('/([^a-zA-Z0-9_\.-]+|\.\.)/', $name)
        || name
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')))
        || name.contains("..")
}

/// `json_encode($value)`, `false` as an empty string.
fn json_encode(value: &Value) -> String {
    json::encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `sha1($data)`.
fn sha1(data: &[u8]) -> String {
    let mut hex = String::with_capacity(40);
    for byte in Sha1::digest(data) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn aws(e: AwsError) -> Throwable {
    AsyncAwsThrowable::throwable(e)
}

/// The Amazon SQS connection of the transport.
pub struct Connection {
    configuration: Mutex<PhpArray>,
    client: Arc<dyn SqsApi>,
    current_response: Mutex<Option<ReceiveMessageResult>>,
    buffer: Mutex<VecDeque<SqsEnvelope>>,
    queue_url: Mutex<Option<String>>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("configuration", &*lock(&self.configuration))
            .field("queue_url", &*lock(&self.queue_url))
            .finish_non_exhaustive()
    }
}

/// `$a == $b`, as `assertEquals()` compares two connections: the same
/// configuration, queue URL and client.
impl PartialEq for Connection {
    fn eq(&self, other: &Self) -> bool {
        let same_client = match (self.client.as_sqs_client(), other.client.as_sqs_client()) {
            (Some(a), Some(b)) => same_client(a, b),
            _ => Arc::ptr_eq(&self.client, &other.client),
        };
        same_client
            && *lock(&self.queue_url) == *lock(&other.queue_url)
            && loose_equals(
                &Value::Array(lock(&self.configuration).clone()),
                &Value::Array(lock(&other.configuration).clone()),
            )
    }
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\Connection";

    /// `new Connection($configuration, $client, $queueUrl)`: without a
    /// client, `new SqsClient([])`.
    ///
    /// # Errors
    ///
    /// What async-aws's client constructor throws.
    pub fn new(
        configuration: &PhpArray,
        client: Option<Arc<dyn SqsApi>>,
        queue_url: Option<String>,
    ) -> Result<Self> {
        let client = match client {
            Some(client) => client,
            None => {
                Arc::new(SqsClient::new(Configuration::default(), None, None, None).map_err(aws)?)
            }
        };
        Ok(Self {
            configuration: Mutex::new(array_replace_recursive(&default_options(), configuration)),
            client,
            current_response: Mutex::new(None),
            buffer: Mutex::new(VecDeque::new()),
            queue_url: Mutex::new(queue_url),
        })
    }

    /// Creates a connection based on the DSN and options.
    ///
    /// Available options:
    ///
    /// * `endpoint`: absolute URL to the SQS service (Default: <https://sqs.eu-west-1.amazonaws.com>)
    /// * `region`: name of the AWS region (Default: eu-west-1)
    /// * `queue_name`: name of the queue (Default: messages)
    /// * `queue_attributes`: attributes of the queue, `array<QueueAttributeName::*, string>`
    /// * `queue_tags`: tags of the queue, `array<string, string>`
    /// * `account`: identifier of the AWS account
    /// * `access_key`: AWS access key
    /// * `secret_key`: AWS secret key
    /// * `session_token`: AWS session token (required only when using temporary credentials)
    /// * `buffer_size`: number of messages to prefetch (Default: 9, Max: 10)
    /// * `wait_time`: long polling duration in seconds (Default: 20)
    /// * `poll_timeout`: amount of seconds the transport should wait for new message
    /// * `visibility_timeout`: amount of seconds the message won't be visible
    /// * `delete_on_rejection`: Whether to delete message on rejection or allow SQS to handle retries. (Default: true).
    /// * `retry_delay`: amount of seconds the message won't be visible before retry. (Default: 0).
    /// * `sslmode`: Can be "disable" to use http for a custom endpoint
    /// * `auto_setup`: Whether the queue should be created automatically during send / get (Default: true)
    /// * `debug`: Log all HTTP requests and responses as `LoggerInterface::DEBUG` (Default: false)
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid DSN or option, or what
    /// async-aws's client constructor throws.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub fn from_dsn(
        dsn: &str,
        options: &PhpArray,
        client: Option<SharedHttpClient>,
        logger: Option<SharedLogger>,
    ) -> Result<Self> {
        let Some(params) = url::parse_url(dsn.as_bytes()) else {
            return Err(invalid_argument("The given Amazon SQS DSN is invalid."));
        };
        let part =
            |part: Option<&[u8]>| part.map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        let host = part(params.host.as_deref());
        let path = part(params.path.as_deref());
        let scheme = part(params.scheme.as_deref());

        let query = params
            .query
            .as_deref()
            .map_or_else(PhpArray::new, vars::parse_str);

        let defaults = default_options();

        // check for extra keys in options
        let options_extra_keys: Vec<&Key> = options
            .keys()
            .filter(|key| defaults.get(key).is_none())
            .collect();
        if !options_extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "Unknown option found: [{}]. Allowed options are [{}].",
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

        let options = array_union(&array_union(&query, options), &defaults);
        let option = |name: &str| get(&options, name);

        let mut configuration = PhpArray::new();
        configuration.insert("buffer_size", integer_option(&options, "buffer_size")?);
        configuration.insert("wait_time", integer_option(&options, "wait_time")?);
        configuration.insert("poll_timeout", option("poll_timeout"));
        let visibility_timeout = if option("visibility_timeout").is_null() {
            Value::Null
        } else {
            integer_option(&options, "visibility_timeout")?
        };
        configuration.insert("visibility_timeout", visibility_timeout);
        configuration.insert(
            "delete_on_rejection",
            boolean_option(&options, "delete_on_rejection")?,
        );
        configuration.insert("retry_delay", integer_option(&options, "retry_delay")?);
        configuration.insert("auto_setup", boolean_option(&options, "auto_setup")?);
        configuration.insert(
            "queue_name",
            Value::String(ops::to_string(&option("queue_name")).unwrap_or_default()),
        );
        configuration.insert("queue_attributes", option("queue_attributes"));
        configuration.insert("queue_tags", option("queue_tags"));

        // rawurldecode($params['user'] ?? '') ?: $options['access_key'] ?? null
        let credential = |part: Option<&[u8]>, name: &str| {
            let decoded =
                Value::String(PhpString::from(url::rawurldecode(part.unwrap_or_default())));
            if decoded.is_truthy() {
                decoded
            } else {
                option(name)
            }
        };
        let mut client_configuration = PhpArray::new();
        client_configuration.insert("region", option("region"));
        client_configuration.insert(
            "accessKeyId",
            credential(params.user.as_deref(), "access_key"),
        );
        client_configuration.insert(
            "accessKeySecret",
            credential(params.pass.as_deref(), "secret_key"),
        );
        if !option("session_token").is_null() {
            client_configuration.insert("sessionToken", option("session_token"));
        }
        if !option("debug").is_null() {
            client_configuration.insert("debug", option("debug"));
        }

        let mut is_aws_host = false;
        match host.as_deref() {
            Some(host) if host != "default" => {
                let scheme =
                    if string_of(&option("sslmode")) == "disable" && !option("sslmode").is_null() {
                        "http"
                    } else {
                        "https"
                    };
                let port_suffix = params
                    .port
                    .filter(|port| *port != 0)
                    .map_or_else(String::new, |port| format!(":{port}"));
                client_configuration.insert(
                    "endpoint",
                    Value::from(format!("{scheme}://{host}{port_suffix}")),
                );
                // Every AWS partition that serves SQS under amazonaws: aws, aws-cn and aws-eusc
                if let Some(region) = aws_host_region(host) {
                    client_configuration.insert("region", Value::from(region));
                    is_aws_host = true;
                }
            }
            _ => {
                if !matches!(option("endpoint"), Value::String(ref endpoint) if endpoint.as_bytes() == DEFAULT_ENDPOINT.as_bytes())
                {
                    client_configuration.insert("endpoint", option("endpoint"));
                }
            }
        }

        let path_or_root = path.unwrap_or_else(|| "/".to_owned());
        let parsed_path: Vec<&str> = path_or_root.trim_start_matches('/').split('/').collect();
        if let Some(queue_name) = parsed_path
            .last()
            .filter(|name| !name.is_empty() && **name != "0")
        {
            configuration.insert("queue_name", Value::from(*queue_name));
        }
        let account = if parsed_path.len() == 2 {
            Value::from(parsed_path[0])
        } else {
            option("account")
        };
        configuration.insert("account", account.clone());

        // When the DSN looks like a QueueUrl, we can directly inject it in the connection
        // https://sqs.REGION.amazonaws.com/ACCOUNT/QUEUE
        let queue_name = string_of(&get(&configuration, "queue_name"));
        let queue_url = (is_aws_host
            && scheme.as_deref() == Some("https")
            && path_or_root == format!("/{}/{queue_name}", string_of(&account)))
        .then(|| format!("https://{}{path_or_root}", host.unwrap_or_default()));

        let client = SqsClient::new(
            Configuration::create(&client_configuration).map_err(aws)?,
            None,
            client,
            logger,
        )
        .map_err(aws)?;

        Self::new(&configuration, Some(Arc::new(client)), queue_url)
    }

    /// The queue URL the connection knows (upstream's private `$queueUrl`,
    /// which its tests read by reflection).
    #[must_use]
    pub fn queue_url(&self) -> Option<String> {
        lock(&self.queue_url).clone()
    }

    fn option(&self, name: &str) -> Value {
        get(&lock(&self.configuration), name)
    }

    fn int_option(&self, name: &str) -> Option<i64> {
        let value = self.option(name);
        (!value.is_null()).then(|| ops::to_int(&value))
    }

    fn string_option(&self, name: &str) -> Option<String> {
        let value = self.option(name);
        (!value.is_null()).then(|| string_of(&value))
    }

    fn queue_name(&self) -> String {
        self.string_option("queue_name").unwrap_or_default()
    }

    /// `getPendingMessages($fetchSize)`.
    fn get_pending_messages(&self, fetch_size: usize) -> Vec<SqsEnvelope> {
        let mut buffer = lock(&self.buffer);
        let count = fetch_size.min(buffer.len());
        buffer.drain(..count).collect()
    }

    /// `fetchMessages($fetchSize)`.
    fn fetch_messages(&self, fetch_size: i64) -> Result<bool> {
        let mut current = lock(&self.current_response);
        if current.is_none() {
            let input = ReceiveMessageRequest {
                queue_url: Some(self.get_queue_url()?),
                visibility_timeout: self.int_option("visibility_timeout"),
                // SQS limitation
                max_number_of_messages: Some(fetch_size.min(10)),
                message_attribute_names: Some(vec!["All".to_owned()]),
                wait_time_seconds: self.int_option("wait_time"),
                ..ReceiveMessageRequest::default()
            };
            *current = Some(self.client.receive_message(&input).map_err(aws)?);
        }

        match self.fetch_pending_messages(&mut current) {
            Ok(fetched) => Ok(fetched),
            Err(e) => {
                // a failed response keeps throwing, discard it so that the next call sends a new request
                if let Some(response) = current.take() {
                    // cancel() of a response does not throw in PHP
                    let _cancelled = response.base().cancel();
                }
                Err(e)
            }
        }
    }

    /// `fetchPendingMessages()`.
    fn fetch_pending_messages(&self, current: &mut Option<ReceiveMessageResult>) -> Result<bool> {
        let Some(response) = current.as_ref() else {
            return Ok(false);
        };
        let poll_timeout = self.option("poll_timeout");
        let timeout = (!poll_timeout.is_null()).then(|| ops::to_float(&poll_timeout));
        if !response.base().resolve(timeout).map_err(aws)? {
            return Ok(false);
        }

        let messages = response.get_messages().map_err(aws)?;
        let mut buffer = lock(&self.buffer);
        for message in messages {
            let mut headers = PhpArray::new();
            let mut attributes: Vec<(String, MessageAttributeValue)> =
                message.get_message_attributes().to_vec();
            if let Some(index) = attributes.iter().position(|(name, attribute)| {
                name == MESSAGE_ATTRIBUTE_NAME && attribute.get_data_type() == "String"
            }) {
                let (_, attribute) = attributes.remove(index);
                let json = attribute.get_string_value().unwrap_or_default();
                if let Ok(Value::Array(decoded)) = json::decode_assoc(json.as_bytes(), 512, false) {
                    headers = decoded;
                }
            }
            for (name, attribute) in attributes {
                if attribute.get_data_type() != "String" {
                    continue;
                }
                headers.insert(
                    name.as_str(),
                    attribute
                        .get_string_value()
                        .map_or(Value::Null, Value::from),
                );
            }

            buffer.push_back(SqsEnvelope {
                id: message.get_receipt_handle().unwrap_or_default().to_owned(),
                body: PhpString::from(message.get_body().unwrap_or_default()),
                headers,
            });
        }

        *current = None;

        Ok(true)
    }

    /// `getQueueUrl()`.
    fn get_queue_url(&self) -> Result<String> {
        let known = lock(&self.queue_url).clone();
        if let Some(queue_url) = known {
            return Ok(queue_url);
        }

        let result = self
            .client
            .get_queue_url(&GetQueueUrlRequest {
                queue_name: Some(self.queue_name()),
                queue_owner_aws_account_id: self.string_option("account"),
                ..GetQueueUrlRequest::default()
            })
            .map_err(aws)?;
        let queue_url = result.get_queue_url().map_err(aws)?.ok_or_else(|| {
            Arc::new(Thrown::new(
                "TypeError",
                PhpString::from(format!(
                    "{}::getQueueUrl(): Return value must be of type string, null returned",
                    Self::CLASS
                )),
                0,
            )) as Throwable
        })?;
        *lock(&self.queue_url) = Some(queue_url.clone());
        Ok(queue_url)
    }

    fn change_message_visibility(&self, id: &str, visibility_timeout: i64) -> Result<()> {
        let result = self
            .client
            .change_message_visibility(&ChangeMessageVisibilityRequest {
                queue_url: Some(self.get_queue_url()?),
                receipt_handle: Some(id.to_owned()),
                visibility_timeout: Some(visibility_timeout),
                ..ChangeMessageVisibilityRequest::default()
            })
            .map_err(aws)?;
        result.resolve(None).map_err(aws)?;
        Ok(())
    }
}

impl ConnectionInterface for Connection {
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<SqsEnvelope>>> {
        if self.option("auto_setup").is_truthy() {
            self.setup()?;
        }

        let fetch_size = fetch_size.max(1);

        let buffered = lock(&self.buffer).len();
        if i64::try_from(buffered).unwrap_or(i64::MAX) < fetch_size {
            let buffer_size = self.int_option("buffer_size").unwrap_or_default();
            self.fetch_messages(fetch_size.max(buffer_size))?;
        }

        let messages = self.get_pending_messages(usize::try_from(fetch_size).unwrap_or(usize::MAX));
        Ok((!messages.is_empty()).then_some(messages))
    }

    fn setup(&self) -> Result<()> {
        // Set to false to disable setup more than once
        lock(&self.configuration).insert("auto_setup", Value::Bool(false));
        let queue_name = self.queue_name();
        let account = self.string_option("account");
        let exists = self
            .client
            .queue_exists(&GetQueueUrlRequest {
                queue_name: Some(queue_name.clone()),
                queue_owner_aws_account_id: account.clone(),
                ..GetQueueUrlRequest::default()
            })
            .map_err(aws)?;
        if exists.is_success().map_err(aws)? {
            return Ok(());
        }

        if account.is_some() {
            return Err(invalid_argument(format!(
                "The Amazon SQS queue \"{queue_name}\" does not exist (or you don't have permissions on it), and can't be created when an account is provided."
            )));
        }

        let mut attributes = string_pairs(&self.option("queue_attributes"));
        if is_fifo_queue(&queue_name) {
            let attributes = attributes.get_or_insert_with(Vec::new);
            match attributes
                .iter_mut()
                .find(|(name, _)| name == queue_attribute_name::FIFO_QUEUE)
            {
                Some(entry) => "true".clone_into(&mut entry.1),
                None => attributes.push((
                    queue_attribute_name::FIFO_QUEUE.to_owned(),
                    "true".to_owned(),
                )),
            }
        }
        let parameters = CreateQueueRequest {
            queue_name: Some(queue_name.clone()),
            attributes,
            tags: string_pairs(&self.option("queue_tags")),
            ..CreateQueueRequest::default()
        };

        let created = self.client.create_queue(&parameters).map_err(aws)?;
        // the result is freed here in PHP, which sends the request
        created.base().resolve(None).map_err(aws)?;
        let exists = self
            .client
            .queue_exists(&GetQueueUrlRequest {
                queue_name: Some(queue_name.clone()),
                ..GetQueueUrlRequest::default()
            })
            .map_err(aws)?;
        // Blocking call to wait for the queue to be created
        exists.wait(None, None).map_err(aws)?;
        if !exists.is_success().map_err(aws)? {
            return Err(transport(format!(
                "Failed to create the Amazon SQS queue \"{queue_name}\"."
            )));
        }
        *lock(&self.queue_url) = None;
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<()> {
        let result = self
            .client
            .delete_message(&DeleteMessageRequest {
                queue_url: Some(self.get_queue_url()?),
                receipt_handle: Some(id.to_owned()),
                ..DeleteMessageRequest::default()
            })
            .map_err(aws)?;
        result.resolve(None).map_err(aws)?;
        Ok(())
    }

    fn reject(&self, id: &str) -> Result<()> {
        if self.option("delete_on_rejection").is_truthy() {
            self.delete(id)
        } else {
            self.change_message_visibility(id, self.int_option("retry_delay").unwrap_or_default())
        }
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        let visibility_timeout = self.int_option("visibility_timeout");
        if let (Some(visibility_timeout), Some(seconds)) = (visibility_timeout, seconds)
            && visibility_timeout < seconds
        {
            return Err(transport(format!(
                "SQS visibility_timeout ({visibility_timeout}s) cannot be smaller than the keepalive interval ({seconds}s)."
            )));
        }

        // the timeout the queue applies on its own is not known here, so a transport that
        // configures none hides the message for the time it takes to reach the next keepalive
        let Some(visibility_timeout) = visibility_timeout.or(seconds) else {
            return Err(transport(
                "Cannot keep an Amazon SQS message alive without a \"visibility_timeout\" option on the transport.",
            ));
        };

        self.change_message_visibility(id, visibility_timeout)
    }

    fn get_message_count(&self) -> Result<i64> {
        let result = self
            .client
            .get_queue_attributes(&GetQueueAttributesRequest {
                queue_url: Some(self.get_queue_url()?),
                attribute_names: Some(vec![
                    queue_attribute_name::APPROXIMATE_NUMBER_OF_MESSAGES.to_owned(),
                ]),
                ..GetQueueAttributesRequest::default()
            })
            .map_err(aws)?;
        let attributes = result.get_attributes().map_err(aws)?;

        Ok(attributes
            .iter()
            .find(|(name, _)| name == queue_attribute_name::APPROXIMATE_NUMBER_OF_MESSAGES)
            .map_or(0, |(_, count)| ops::to_int(&Value::from(count.as_str()))))
    }

    fn send(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: Option<i64>,
        message_group_id: Option<&str>,
        message_deduplication_id: Option<&str>,
        xray_trace_id: Option<&str>,
    ) -> Result<()> {
        if self.option("auto_setup").is_truthy() {
            self.setup()?;
        }

        let mut parameters = SendMessageRequest {
            queue_url: Some(self.get_queue_url()?),
            message_body: Some(body.to_string_lossy().into_owned()),
            message_attributes: Some(Vec::new()),
            message_system_attributes: Some(Vec::new()),
            ..SendMessageRequest::default()
        };

        if let Some(delay) = delay {
            // Maximum delay is 15 minutes. See https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-message-timers.html.
            parameters.delay_seconds = Some(delay.min(900));
        }

        let mut attributes: Vec<(String, MessageAttributeValue)> = Vec::new();
        let mut special_headers = PhpArray::new();
        for (key, value) in headers.iter() {
            let name = key_string(key);
            if is_special_header(&name) {
                special_headers.insert(key.clone(), value.clone());

                continue;
            }

            attributes.push((
                name,
                MessageAttributeValue {
                    data_type: "String".to_owned(),
                    string_value: Some(string_of(value)),
                    ..MessageAttributeValue::default()
                },
            ));
        }

        if !special_headers.is_empty() {
            attributes.push((
                MESSAGE_ATTRIBUTE_NAME.to_owned(),
                MessageAttributeValue {
                    data_type: "String".to_owned(),
                    string_value: Some(json_encode(&Value::Array(special_headers))),
                    ..MessageAttributeValue::default()
                },
            ));
        }
        parameters.message_attributes = Some(attributes);

        if let Some(xray_trace_id) = xray_trace_id {
            parameters.message_system_attributes = Some(vec![(
                message_system_attribute_name::AWSTRACE_HEADER.to_owned(),
                MessageSystemAttributeValue {
                    data_type: "String".to_owned(),
                    string_value: Some(xray_trace_id.to_owned()),
                    ..MessageSystemAttributeValue::default()
                },
            )]);
        }

        if is_fifo_queue(&self.queue_name()) {
            parameters.message_group_id = Some(message_group_id.unwrap_or(SEND_METHOD).to_owned());
            parameters.message_deduplication_id = Some(message_deduplication_id.map_or_else(
                || {
                    let mut data = PhpArray::new();
                    data.insert("body", Value::String(body.clone()));
                    data.insert("headers", Value::Array(headers.clone()));
                    sha1(json_encode(&Value::Array(data)).as_bytes())
                },
                str::to_owned,
            ));
            parameters.delay_seconds = None;
        }

        let result = self.client.send_message(&parameters).map_err(aws)?;
        result.base().resolve(None).map_err(aws)?;
        Ok(())
    }

    fn reset(&self) -> Result<()> {
        {
            let mut current = lock(&self.current_response);
            if current.is_some() {
                // fetch current response in order to requeue in transit messages
                match self.fetch_pending_messages(&mut current) {
                    Ok(true) => {}
                    Ok(false) => {
                        if let Some(response) = current.take() {
                            let _cancelled = response.base().cancel();
                        }
                    }
                    Err(_) => {
                        // discard the in-flight response that cannot be reused so the connection stays usable
                        if let Some(response) = current.take() {
                            let _cancelled = response.base().cancel();
                        }
                    }
                }
            }
        }

        let buffered = lock(&self.buffer).len();
        let pending = self.get_pending_messages(buffered);
        for message in pending {
            self.change_message_visibility(&message.id, 0)?;
        }
        Ok(())
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // requeuing in-transit messages on shutdown is best effort and must not throw from a destructor
        let _reset = self.reset();
    }
}

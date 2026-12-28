//! `DynamoDbStore`: a lock store on an Amazon `DynamoDB` table, on the Rust
//! port of async-aws/dynamo-db.
//!
//! Upstream: symfony/amazon-dynamo-db-lock Store/DynamoDbStore.php

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use async_aws_core::SharedHttpClient;
use async_aws_core::configuration::Configuration;
use async_aws_core::exception::Error as AwsError;
use async_aws_dynamo_db::DynamoDbClient;
use async_aws_dynamo_db::input::{
    CreateTableInput, DeleteItemInput, DescribeTableInput, GetItemInput, PutItemInput,
};
use async_aws_dynamo_db::value_object::{
    AttributeDefinition, AttributeValue, KeySchemaElement, ProvisionedThroughput, attribute,
};
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var,
};
use php2rs_compatibility_tools::value::{
    Key as ArrayKey, PhpArray, PhpString, Value, ops, url, vars,
};
use symfony_lock::exception::{Exception, ExceptionClass, Result};
use symfony_lock::key::Key;
use symfony_lock::persisting_store_interface::PersistingStoreInterface;
use symfony_lock::php;
use symfony_lock::store::expiring_store_trait::check_not_expired;

/// `__CLASS__`: the key state name of the token.
const CLASS: &str = "Symfony\\Component\\Lock\\Bridge\\DynamoDb\\Store\\DynamoDbStore";

/// The async-aws exception classes `ConditionalCheckFailedException` and
/// `ResourceNotFoundException`.
const CONDITIONAL_CHECK_FAILED: &str =
    "AsyncAws\\DynamoDb\\Exception\\ConditionalCheckFailedException";
const RESOURCE_NOT_FOUND: &str = "AsyncAws\\DynamoDb\\Exception\\ResourceNotFoundException";

/// The options of `DEFAULT_OPTIONS`, in order, with their defaults
/// (`http_client` is the separate `http_client` argument of
/// [`DynamoDbStore::from_dsn`]).
fn default_options() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("session_token", Value::Null);
    options.insert("endpoint", Value::Null);
    options.insert("region", Value::Null);
    options.insert("table_name", Value::from("lock_keys"));
    options.insert("id_attr", Value::from("key_id"));
    options.insert("token_attr", Value::from("key_token"));
    options.insert("expiration_attr", Value::from("key_expiration"));
    options.insert("read_capacity_units", Value::Int(10));
    options.insert("write_capacity_units", Value::Int(20));
    options.insert("ssl", Value::Null);
    options.insert("sslmode", Value::Null);
    options.insert("debug", Value::Null);
    options.insert("http_client", Value::Null);
    options
}

/// The client options `assertEquals()` compares on two clients.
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

/// The async-aws classes an exception can be, for `instanceof` on the
/// lock exception that carries it.
const AWS_PARENTS: [&str; 10] = [
    "AsyncAws\\Core\\Exception\\Http\\ClientException",
    "AsyncAws\\Core\\Exception\\Http\\ServerException",
    "AsyncAws\\Core\\Exception\\Http\\RedirectionException",
    "AsyncAws\\Core\\Exception\\Http\\HttpException",
    "AsyncAws\\Core\\Exception\\Http\\NetworkException",
    "AsyncAws\\Core\\Exception\\Exception",
    "InvalidArgumentException",
    "LogicException",
    "RuntimeException",
    "Exception",
];

/// An async-aws exception as the lock exception that PHP would throw on:
/// its class, message, code and `instanceof` parents.
fn aws(error: &AwsError) -> Exception {
    let mut parents: Vec<Cow<'static, str>> = AWS_PARENTS
        .iter()
        .filter(|parent| error.is_a(parent))
        .map(|parent| Cow::Borrowed(*parent))
        .collect();
    parents.push(Cow::Borrowed("Throwable"));
    Exception::with(
        ExceptionClass::Other {
            class: Cow::Borrowed(error.class()),
            parents,
        },
        error.get_message(),
        error.get_code(),
        None,
    )
}

/// `$a == $b` for two `DynamoDbClient`s, as `assertEquals()` compares them:
/// the same configuration and the same HTTP client.
fn same_client(a: &DynamoDbClient, b: &DynamoDbClient) -> bool {
    let (left, right) = (a.get_configuration(), b.get_configuration());
    CLIENT_OPTIONS.iter().all(|name| {
        left.value(name) == right.value(name)
            && left.default_option(name) == right.default_option(name)
    }) && Arc::ptr_eq(a.api().http_client(), b.api().http_client())
}

/// `$options[$name]`, `null` when it is missing.
fn get(options: &PhpArray, name: &str) -> Value {
    options
        .get(&ArrayKey::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$left + $right`.
fn array_union(left: &PhpArray, right: &PhpArray) -> PhpArray {
    let mut result = left.clone();
    for (key, value) in right.iter() {
        if result.get(key).is_none() {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `implode(', ', array_keys($array))`.
fn implode_keys<'a>(keys: impl IntoIterator<Item = &'a ArrayKey>) -> String {
    keys.into_iter()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    ops::to_string(value).map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned())
}

/// `$options[$name] ?? $default` as a string property.
fn string_option(options: &PhpArray, name: &str, default: &str) -> String {
    match get(options, name) {
        Value::Null => default.to_owned(),
        value => string_of(&value),
    }
}

/// `$options[$name] ?? $default` as an int property.
fn int_option(options: &PhpArray, name: &str, default: i64) -> i64 {
    match get(options, name) {
        Value::Null => default,
        value => ops::to_int(&value),
    }
}

/// `isSslEnabled($options, $scheme)`: the `ssl` option, a boolean, else
/// `sslmode=disable`, the legacy spelling of `ssl=false`.
fn is_ssl_enabled(options: &PhpArray, scheme: &str) -> Result<bool> {
    let ssl = get(options, "ssl");
    if ssl.is_null() {
        let sslmode = get(options, "sslmode");
        return Ok(sslmode.is_null() || string_of(&sslmode) != "disable");
    }
    match filter_var(
        &ssl,
        FILTER_VALIDATE_BOOL,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Bool(enabled)) => Ok(enabled),
        _ => Err(Exception::invalid_argument(format!(
            "Invalid value for the \"ssl\" option of the \"{scheme}\" DSN, expected a boolean."
        ))),
    }
}

/// The region of an AWS `DynamoDB` host:
/// `preg_match(';^dynamodb\.([^\.]++)\.amazonaws\.com$;', $host)`.
fn aws_host_region(host: &str) -> Option<&str> {
    let region = host
        .strip_prefix("dynamodb.")?
        .strip_suffix(".amazonaws.com")?;
    (!region.is_empty() && !region.contains('.')).then_some(region)
}

/// The client or the DSN of [`DynamoDbStore::new`]
/// (`DynamoDbClient|string $clientOrDsn`).
pub enum ClientOrDsn<'a> {
    /// A configured client.
    Client(DynamoDbClient),
    /// A `dynamodb://` DSN.
    Dsn(&'a str),
}

/// `DynamoDbStore`.
pub struct DynamoDbStore {
    client: DynamoDbClient,
    table_name: String,
    id_attr: String,
    token_attr: String,
    expiration_attr: String,
    read_capacity_units: i64,
    write_capacity_units: i64,
    initial_ttl: i64,
}

impl fmt::Debug for DynamoDbStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynamoDbStore")
            .field("table_name", &self.table_name)
            .field("id_attr", &self.id_attr)
            .field("token_attr", &self.token_attr)
            .field("expiration_attr", &self.expiration_attr)
            .field("read_capacity_units", &self.read_capacity_units)
            .field("write_capacity_units", &self.write_capacity_units)
            .field("initial_ttl", &self.initial_ttl)
            .finish_non_exhaustive()
    }
}

/// `assertEquals()`: the same client (see [`same_client`]) and the same
/// properties.
impl PartialEq for DynamoDbStore {
    fn eq(&self, other: &Self) -> bool {
        same_client(&self.client, &other.client)
            && self.table_name == other.table_name
            && self.id_attr == other.id_attr
            && self.token_attr == other.token_attr
            && self.expiration_attr == other.expiration_attr
            && self.read_capacity_units == other.read_capacity_units
            && self.write_capacity_units == other.write_capacity_units
            && self.initial_ttl == other.initial_ttl
    }
}

impl DynamoDbStore {
    /// The default `$initialTtl`.
    pub const DEFAULT_INITIAL_TTL: i64 = 300;

    /// `new DynamoDbStore($clientOrDsn, $options, $initialTtl)`. The
    /// `http_client` option, an object, is the `http_client` argument; the
    /// array keeps the other options (an `http_client` key there counts as
    /// a known option, as upstream).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unsupported or invalid DSN or
    /// an unknown option, or what the client's constructor throws.
    pub fn new(
        client_or_dsn: ClientOrDsn<'_>,
        options: &PhpArray,
        http_client: Option<SharedHttpClient>,
        initial_ttl: i64,
    ) -> Result<Self> {
        let defaults = default_options();
        let (client, options) = match client_or_dsn {
            ClientOrDsn::Client(client) => (client, options.clone()),
            ClientOrDsn::Dsn(dsn) => Self::client_from_dsn(dsn, options, http_client, &defaults)?,
        };
        Ok(Self {
            client,
            table_name: string_option(&options, "table_name", "lock_keys"),
            id_attr: string_option(&options, "id_attr", "key_id"),
            token_attr: string_option(&options, "token_attr", "key_token"),
            expiration_attr: string_option(&options, "expiration_attr", "key_expiration"),
            read_capacity_units: int_option(&options, "read_capacity_units", 10),
            write_capacity_units: int_option(&options, "write_capacity_units", 20),
            initial_ttl,
        })
    }

    /// The DSN part of the constructor: the client, and the options merged
    /// with the DSN's query and the defaults.
    fn client_from_dsn(
        dsn: &str,
        options: &PhpArray,
        http_client: Option<SharedHttpClient>,
        defaults: &PhpArray,
    ) -> Result<(DynamoDbClient, PhpArray)> {
        if !dsn.starts_with("dynamodb:") {
            return Err(Exception::invalid_argument("Unsupported DSN for DynamoDB."));
        }
        let Some(params) = url::parse_url(dsn.as_bytes()) else {
            return Err(Exception::invalid_argument(
                "The given Amazon DynamoDB DSN is invalid.",
            ));
        };

        let query = params
            .query
            .as_deref()
            .map_or_else(PhpArray::new, vars::parse_str);

        // check for extra keys in options
        let options_extra_keys: Vec<&ArrayKey> = options
            .keys()
            .filter(|key| defaults.get(key).is_none())
            .collect();
        if !options_extra_keys.is_empty() {
            return Err(Exception::invalid_argument(format!(
                "Unknown option found: [{}]. Allowed options are [{}].",
                implode_keys(options_extra_keys),
                implode_keys(defaults.keys())
            )));
        }

        // check for extra keys in query
        let query_extra_keys: Vec<&ArrayKey> = query
            .keys()
            .filter(|key| defaults.get(key).is_none())
            .collect();
        if !query_extra_keys.is_empty() {
            return Err(Exception::invalid_argument(format!(
                "Unknown option found in DSN: [{}]. Allowed options are [{}].",
                implode_keys(query_extra_keys),
                implode_keys(defaults.keys())
            )));
        }

        let mut options = array_union(&array_union(&query, options), defaults);
        let option = |name: &str| get(&options, name);

        let mut configuration = PhpArray::new();
        configuration.insert("region", option("region"));
        configuration.insert("accessKeyId", credential(params.user.as_deref()));
        configuration.insert("accessKeySecret", credential(params.pass.as_deref()));
        if !option("session_token").is_null() {
            configuration.insert("sessionToken", option("session_token"));
        }
        if !option("debug").is_null() {
            configuration.insert("debug", option("debug"));
        }

        let host = params
            .host
            .as_deref()
            .map(|host| String::from_utf8_lossy(host).into_owned());
        match host.as_deref() {
            Some(host) if host != "default" => {
                let dsn_scheme = params.scheme.as_deref().map_or_else(
                    || "dynamodb".to_owned(),
                    |scheme| String::from_utf8_lossy(scheme).into_owned(),
                );
                let scheme = if is_ssl_enabled(&options, &dsn_scheme)? {
                    "https"
                } else {
                    "http"
                };
                let port = params
                    .port
                    .filter(|port| *port != 0)
                    .map_or_else(String::new, |port| format!(":{port}"));
                configuration.insert("endpoint", Value::from(format!("{scheme}://{host}{port}")));
                if let Some(region) = aws_host_region(host) {
                    configuration.insert("region", Value::from(region));
                }
            }
            _ => {
                if !option("endpoint").is_null() {
                    configuration.insert("endpoint", option("endpoint"));
                }
            }
        }

        let path = params.path.as_deref().map_or_else(
            || "/".to_owned(),
            |path| String::from_utf8_lossy(path).into_owned(),
        );
        if let Some(table_name) = path
            .trim_start_matches('/')
            .split('/')
            .next_back()
            .filter(|name| !name.is_empty() && *name != "0")
        {
            options.insert("table_name", Value::from(table_name));
        }

        let configuration = Configuration::create(&configuration).map_err(|error| aws(&error))?;
        let client = DynamoDbClient::new(configuration, None, http_client, None)
            .map_err(|error| aws(&error))?;
        Ok((client, options))
    }

    /// The client.
    #[must_use]
    pub const fn client(&self) -> &DynamoDbClient {
        &self.client
    }

    /// `createTable()`: creates the lock table and waits until it exists.
    ///
    /// # Errors
    ///
    /// What the `CreateTable` and `DescribeTable` requests throw.
    pub fn create_table(&self) -> Result<()> {
        let input = CreateTableInput {
            table_name: Some(self.table_name.clone()),
            attribute_definitions: Some(vec![AttributeDefinition::new(self.id_attr.as_str(), "S")]),
            key_schema: Some(vec![KeySchemaElement::new(self.id_attr.as_str(), "HASH")]),
            provisioned_throughput: Some(ProvisionedThroughput {
                read_capacity_units: self.read_capacity_units,
                write_capacity_units: self.write_capacity_units,
            }),
            ..CreateTableInput::default()
        };
        let created = self
            .client
            .create_table(&input)
            .map_err(|error| aws(&error))?;
        created.base().destruct().map_err(|error| aws(&error))?;

        let waiter = self
            .client
            .table_exists(&DescribeTableInput {
                table_name: Some(self.table_name.clone()),
                ..DescribeTableInput::default()
            })
            .map_err(|error| aws(&error))?;
        waiter.wait(None, None).map_err(|error| aws(&error))?;
        Ok(())
    }

    /// `getHashedKey($key)`.
    fn hashed_key(key: &Key) -> String {
        php::sha256_hex(key.to_string().as_bytes())
    }

    /// `getUniqueToken($key)`.
    fn unique_token(key: &Key) -> String {
        if !key.has_state(CLASS) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        match key.get_state(CLASS) {
            Some(Value::String(token)) => token.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }

    /// The item of a key: its hashed key, token and expiration time.
    fn item(&self, key: &Key, token: &str, ttl: f64) -> Vec<(String, AttributeValue)> {
        vec![
            (
                self.id_attr.clone(),
                AttributeValue::string(Self::hashed_key(key)),
            ),
            (self.token_attr.clone(), AttributeValue::string(token)),
            (
                self.expiration_attr.clone(),
                AttributeValue::number(php::float_to_string(php::microtime() + ttl)),
            ),
        ]
    }

    /// `$this->client->putItem($input)`: sends the request, and throws its
    /// error as the result's destructor does.
    fn put_item(&self, input: &PutItemInput) -> std::result::Result<(), AwsError> {
        self.client.put_item(input)?.base().destruct()
    }
}

impl PersistingStoreInterface for DynamoDbStore {
    fn save(&self, key: &Key) -> Result<()> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP adds the int TTL to a float"
        )]
        let ttl = self.initial_ttl as f64;
        key.reduce_lifetime(ttl);

        let input = PutItemInput {
            table_name: Some(self.table_name.clone()),
            item: Some(self.item(key, &Self::unique_token(key), ttl)),
            condition_expression: Some(
                "attribute_not_exists(#key) OR #expires_at < :now".to_owned(),
            ),
            expression_attribute_names: Some(vec![
                ("#key".to_owned(), self.id_attr.clone()),
                ("#expires_at".to_owned(), self.expiration_attr.clone()),
            ]),
            expression_attribute_values: Some(vec![(
                ":now".to_owned(),
                AttributeValue::number(php::float_to_string(php::microtime())),
            )]),
            ..PutItemInput::default()
        };

        match self.put_item(&input) {
            Ok(()) => {}
            Err(error) if error.is_a(RESOURCE_NOT_FOUND) => {
                self.create_table()?;
                match self.put_item(&input) {
                    Ok(()) => {}
                    Err(error) if error.is_a(CONDITIONAL_CHECK_FAILED) => {
                        self.put_off_expiration(key, ttl)?;
                    }
                    Err(error) => return Err(aws(&error)),
                }
            }
            Err(error) if error.is_a(CONDITIONAL_CHECK_FAILED) => {
                // the lock is already acquired. It could be us. Let's try to put off.
                self.put_off_expiration(key, ttl)?;
            }
            Err(error) => {
                return Err(Exception::with(
                    ExceptionClass::LockAcquiring,
                    "Failed to acquire lock.",
                    0,
                    Some(aws(&error)),
                ));
            }
        }

        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let input = DeleteItemInput {
            table_name: Some(self.table_name.clone()),
            key: Some(vec![(
                self.id_attr.clone(),
                AttributeValue::string(Self::hashed_key(key)),
            )]),
            condition_expression: Some("#token = :token".to_owned()),
            expression_attribute_names: Some(vec![("#token".to_owned(), self.token_attr.clone())]),
            expression_attribute_values: Some(vec![(
                ":token".to_owned(),
                AttributeValue::string(Self::unique_token(key)),
            )]),
            ..DeleteItemInput::default()
        };
        match self
            .client
            .delete_item(&input)
            .and_then(|result| result.base().destruct())
        {
            // the lock is held by someone else, or it doesn't exist anymore
            Err(error) if error.is_a(CONDITIONAL_CHECK_FAILED) => Ok(()),
            Err(error) => Err(aws(&error)),
            Ok(()) => Ok(()),
        }
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let input = GetItemInput {
            table_name: Some(self.table_name.clone()),
            consistent_read: Some(true),
            key: Some(vec![(
                self.id_attr.clone(),
                AttributeValue::string(Self::hashed_key(key)),
            )]),
            ..GetItemInput::default()
        };
        let item = self
            .client
            .get_item(&input)
            .and_then(|existing_lock| existing_lock.get_item())
            .map_err(|error| aws(&error))?;

        // Item not found at all
        if item.is_empty() {
            return Ok(false);
        }

        // We are not the owner
        let token = Self::unique_token(key);
        if attribute(&item, &self.token_attr).and_then(AttributeValue::get_s) != Some(&token) {
            return Ok(false);
        }

        // If item is expired, consider it doesn't exist
        Ok(
            attribute(&item, &self.expiration_attr).is_some_and(|expiration| {
                let expires_at = expiration
                    .get_n()
                    .map_or(0.0, |n| ops::to_float(&Value::from(n)));
                expires_at > php::microtime()
            }),
        )
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        if ttl < 1.0 {
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!(
                    "\"{CLASS}::putOffExpiration()\" expects a TTL greater or equals to 1 second. Got \"{}\".",
                    php::float_to_string(ttl)
                ),
            ));
        }

        if !key.has_state(CLASS) {
            return Err(Exception::conflicted());
        }

        key.reduce_lifetime(ttl);

        let unique_token = Self::unique_token(key);
        let input = PutItemInput {
            table_name: Some(self.table_name.clone()),
            item: Some(self.item(key, &unique_token, ttl)),
            condition_expression: Some(
                "attribute_exists(#key) AND (#token = :token OR #expires_at <= :now)".to_owned(),
            ),
            expression_attribute_names: Some(vec![
                ("#key".to_owned(), self.id_attr.clone()),
                ("#expires_at".to_owned(), self.expiration_attr.clone()),
                ("#token".to_owned(), self.token_attr.clone()),
            ]),
            expression_attribute_values: Some(vec![
                (
                    ":now".to_owned(),
                    AttributeValue::number(php::float_to_string(php::microtime())),
                ),
                (":token".to_owned(), AttributeValue::string(unique_token)),
            ]),
            ..PutItemInput::default()
        };

        match self.put_item(&input) {
            Ok(()) => {}
            // The item doesn't exist or was acquired by someone else
            Err(error) if error.is_a(CONDITIONAL_CHECK_FAILED) => {
                return Err(Exception::conflicted());
            }
            Err(error) => {
                return Err(Exception::with(
                    ExceptionClass::LockAcquiring,
                    "Failed to acquire lock.",
                    0,
                    Some(aws(&error)),
                ));
            }
        }

        check_not_expired(self, key)
    }
}

/// `rawurldecode($part ?? '') ?: null`: the user or the password of a DSN.
fn credential(part: Option<&[u8]>) -> Value {
    let decoded = Value::String(PhpString::from(url::rawurldecode(part.unwrap_or_default())));
    if decoded.is_truthy() {
        decoded
    } else {
        Value::Null
    }
}

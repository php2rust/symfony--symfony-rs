//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\AmpSqlTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/AmpSqlTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::url::{Url, parse_url, rawurldecode};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, vars};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::amp_sql_transport::AmpSqlTransport;
use super::backend::{BackendInterface, MysqlBackend, PostgresBackend, SqliteBackend};
use super::connection::{Configuration, Connection};
use crate::sql::{
    ConnectContext, MysqlConfig, PostgresConfig, SqlConnectionPool, SqliteConfig,
    SqliteTransactionMode, TlsContext,
};

const INVALID_DSN: &str = "The given AMPHP SQL Messenger DSN is invalid.";
const NO_DATABASE_PATH: &str = "The AMPHP SQL Messenger DSN must contain a file database path.";
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

/// The names of `DEFAULT_OPTIONS`.
const OPTIONS: [&str; 6] = [
    "auto_setup",
    "queue_name",
    "redeliver_timeout",
    "table_name",
    "max_connections",
    "idle_timeout",
];

/// Creates the transports of `amp-sqlite://`, `amp-mysql://` and
/// `amp-postgres://` DSNs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmpSqlTransportFactory;

/// `new InvalidArgumentException($message)`.
fn invalid(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

/// An exception of a driver's configuration.
fn thrown(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

/// The options of a transport.
struct Configured {
    connection: Configuration,
    max_connections: usize,
    idle_timeout: u64,
    /// All options, the ones of the backend included.
    all: PhpArray,
}

impl Configured {
    /// `isset($configuration[$option])`: the value that is not `null`.
    fn backend_option(&self, option: &str) -> Option<&Value> {
        self.all.get(&Key::from(option)).filter(|v| !v.is_null())
    }

    /// `isset($configuration[$option]) ? nonEmptyString(..) : null`.
    fn backend_string(&self, option: &str) -> Result<Option<String>> {
        self.backend_option(option)
            .map(|value| non_empty_string(value, option).map(|s| s.to_string_lossy().into_owned()))
            .transpose()
    }
}

/// `parseDsn($dsn, $scheme, $databaseRequired)`.
fn parse_dsn(dsn: &str, scheme: &str) -> Result<Url> {
    let params = parse_url(dsn.as_bytes())
        .filter(|params| {
            params.scheme.as_deref() == Some(scheme.as_bytes())
                && params.fragment.is_none()
                && params.host.is_some()
        })
        .ok_or_else(|| invalid(INVALID_DSN))?;
    if params.port.is_some_and(|port| port < 1) {
        return Err(invalid(
            "The given AMPHP SQL Messenger DSN has an invalid port.",
        ));
    }

    Ok(params)
}

/// The server, the account and the database of a DSN.
struct Server {
    host: String,
    port: Option<i64>,
    user: Option<String>,
    password: Option<String>,
    database: String,
}

/// `parseDsn($dsn, $scheme, true)`: the parameters and the query.
fn parse_server_dsn(dsn: &str, scheme: &str) -> Result<(Server, Option<Vec<u8>>)> {
    let decode = |bytes: &[u8]| String::from_utf8_lossy(&rawurldecode(bytes)).into_owned();

    let params = parse_dsn(dsn, scheme)?;
    let path = params.path.unwrap_or_default();
    let start = path.iter().take_while(|byte| **byte == b'/').count();
    let database = decode(&path[start..]);
    if database.is_empty() {
        return Err(invalid(
            "The AMPHP SQL Messenger DSN must contain a database name.",
        ));
    }
    let host = params.host.unwrap_or_default();

    Ok((
        Server {
            host: if host.starts_with(b"[") {
                String::from_utf8_lossy(&host).into_owned()
            } else {
                decode(&host)
            },
            port: params.port,
            user: params.user.as_deref().map(decode),
            password: params.pass.as_deref().map(decode),
            database,
        },
        params.query,
    ))
}

/// The keys of `$options` that are not allowed.
fn unknown_options(options: &PhpArray, allowed: &[&str]) -> Vec<String> {
    options
        .keys()
        .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
        .filter(|key| !allowed.contains(&key.as_str()))
        .collect()
}

/// `configure($params, $options, $backendOptions)`.
fn configure(
    query: Option<&[u8]>,
    options: &PhpArray,
    backend_options: &[&str],
) -> Result<Configured> {
    let query = query.map_or_default(vars::parse_str);
    let allowed: Vec<&str> = OPTIONS.iter().chain(backend_options).copied().collect();
    for (set, location) in [(options, ""), (&query, " in DSN")] {
        let extra = unknown_options(set, &allowed);
        if !extra.is_empty() {
            return Err(invalid(format!(
                "Unknown option found{location}: [{}]. Allowed options are [{}].",
                extra.join(", "),
                allowed.join(", ")
            )));
        }
    }

    let defaults = Configuration::default();
    let defaults: PhpArray = [
        ("auto_setup", Value::Bool(defaults.auto_setup)),
        ("queue_name", Value::String(defaults.queue_name)),
        ("redeliver_timeout", Value::Int(defaults.redeliver_timeout)),
        ("table_name", Value::from(defaults.table_name)),
        ("max_connections", Value::Int(10)),
        ("idle_timeout", Value::Int(60)),
    ]
    .into_iter()
    .collect();
    let mut all = query;
    all.union(options);
    all.union(&defaults);
    let option = |name: &str| all.get(&Key::from(name)).cloned().unwrap_or(Value::Null);

    let auto_setup = boolean(&option("auto_setup"), "auto_setup")?;
    let redeliver_timeout =
        non_negative_integer(&option("redeliver_timeout"), "redeliver_timeout")?;
    let max_connections = positive_integer(&option("max_connections"), "max_connections")?;
    let idle_timeout = positive_integer(&option("idle_timeout"), "idle_timeout")?;
    let queue_name = non_empty_string(&option("queue_name"), "queue_name")?;
    if 190 < queue_name.as_bytes().len() {
        return Err(invalid(
            "The \"queue_name\" option must be at most 190 bytes long.",
        ));
    }
    let table_name = non_empty_string(&option("table_name"), "table_name")?;
    let table_name = table_name
        .to_str()
        .filter(|name| is_table_name(name))
        .ok_or_else(|| {
            invalid(
                "The \"table_name\" option must be a valid unquoted SQL identifier of at most 38 characters.",
            )
        })?
        .to_owned();

    Ok(Configured {
        connection: Configuration {
            auto_setup,
            queue_name,
            redeliver_timeout,
            table_name,
        },
        max_connections: usize::try_from(max_connections).unwrap_or(usize::MAX),
        idle_timeout: idle_timeout.unsigned_abs(),
        all,
    })
}

/// `preg_match('/^[A-Za-z_][A-Za-z0-9_]{0,37}$/D', $name)`.
fn is_table_name(name: &str) -> bool {
    name.len() <= 38
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `boolean($value, $option)`.
fn boolean(value: &Value, option: &str) -> Result<bool> {
    match filter_var(
        value,
        FILTER_VALIDATE_BOOL,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Bool(parsed)) => Ok(parsed),
        _ => Err(invalid(format!(
            "The \"{option}\" option must be a boolean."
        ))),
    }
}

/// `filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => $min]])`.
fn integer(value: &Value, min: i64) -> Option<i64> {
    let range: PhpArray = std::iter::once(("min_range", Value::Int(min))).collect();
    let options: PhpArray = std::iter::once(("options", Value::Array(range))).collect();
    match filter_var(value, FILTER_VALIDATE_INT, &Value::Array(options)) {
        Ok(Value::Int(parsed)) => Some(parsed),
        _ => None,
    }
}

/// `nonNegativeInteger($value, $option)`.
fn non_negative_integer(value: &Value, option: &str) -> Result<i64> {
    integer(value, 0).ok_or_else(|| {
        invalid(format!(
            "The \"{option}\" option must be a non-negative integer."
        ))
    })
}

/// `positiveInteger($value, $option)`.
fn positive_integer(value: &Value, option: &str) -> Result<i64> {
    integer(value, 1).ok_or_else(|| {
        invalid(format!(
            "The \"{option}\" option must be a positive integer."
        ))
    })
}

/// `nonEmptyString($value, $option)`.
fn non_empty_string(value: &Value, option: &str) -> Result<PhpString> {
    match value {
        Value::String(value) if !value.as_bytes().is_empty() => Ok(value.clone()),
        _ => Err(invalid(format!(
            "The \"{option}\" option must be a non-empty string."
        ))),
    }
}

/// The transport on the pools that `pool` creates.
fn transport(
    pool: impl Fn() -> SqlConnectionPool + Send + Sync + 'static,
    backend: Box<dyn BackendInterface>,
    configuration: Configuration,
    serializer: Arc<dyn SerializerInterface>,
) -> AmpSqlTransport {
    AmpSqlTransport::new(
        Arc::new(Connection::new(
            Box::new(move || Ok(Arc::new(pool()))),
            backend,
            configuration,
        )),
        serializer,
    )
}

/// The path of the database file of an `amp-sqlite` DSN.
fn sqlite_path(params: Url, is_absolute_path: bool) -> Vec<u8> {
    let mut path = params.path.unwrap_or_default();
    let host = params.host.unwrap_or_default();
    if host == b"localhost" {
        if !is_absolute_path && !path.is_empty() {
            path.remove(0);
        }
    } else {
        path.splice(0..0, host);
    }
    let path = rawurldecode(&path);

    // `#^/[A-Za-z]:/#`
    match path.as_slice() {
        [b'/', rest @ ..]
            if cfg!(windows)
                && matches!(rest, [drive, b':', b'/', ..] if drive.is_ascii_alphabetic()) =>
        {
            rest.to_vec()
        }
        _ => path,
    }
}

impl AmpSqlTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlTransportFactory";

    /// `createTransport($dsn, $options, $serializer)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN or an option that is not
    /// valid.
    pub fn create(
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<AmpSqlTransport> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        // `strtok($dsn, ':')`
        let transport = match dsn.trim_start_matches(':').split(':').next() {
            Some("amp-sqlite") => Self::create_sqlite_transport(dsn, &options, serializer),
            Some("amp-mysql") => Self::create_mysql_transport(dsn, &options, serializer),
            Some("amp-postgres") => Self::create_postgres_transport(dsn, &options, serializer),
            _ => Err(invalid(INVALID_DSN)),
        };

        transport.map_err(|e| {
            if e.is_a(INVALID_ARGUMENT_EXCEPTION) {
                return e;
            }
            let exception = MessengerException::new(ExceptionClass::InvalidArgument, INVALID_DSN);
            if parse_url(dsn.as_bytes())
                .is_some_and(|params| params.user.is_none() && params.pass.is_none())
            {
                exception.with_previous(e).into_throwable()
            } else {
                exception.into_throwable()
            }
        })
    }

    fn create_sqlite_transport(
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<AmpSqlTransport> {
        if dsn == "amp-sqlite://" {
            return Err(invalid(NO_DATABASE_PATH));
        }

        let absolute_path = dsn.strip_prefix("amp-sqlite:///");
        let params = absolute_path.map_or_else(
            || parse_dsn(dsn, "amp-sqlite"),
            |path| parse_dsn(&format!("amp-sqlite://localhost/{path}"), "amp-sqlite"),
        )?;
        if params.user.is_some() || params.port.is_some() {
            return Err(invalid(INVALID_DSN));
        }
        let configuration = configure(params.query.as_deref(), options, &["busy_timeout"])?;
        let path = sqlite_path(params, absolute_path.is_some());
        let slashes = path.iter().take_while(|byte| **byte == b'/').count();
        if path.is_empty() || &path[slashes..] == b":memory:" {
            return Err(invalid(NO_DATABASE_PATH));
        }
        let busy_timeout = configuration
            .backend_option("busy_timeout")
            .map_or(Ok(5000), |value| {
                non_negative_integer(value, "busy_timeout")
            })?;
        let config = SqliteConfig::new(path)
            .map_err(thrown)?
            .with_busy_timeout(busy_timeout)
            .with_transaction_mode(SqliteTransactionMode::Immediate);
        let (max_connections, idle_timeout) =
            (configuration.max_connections, configuration.idle_timeout);

        Ok(transport(
            move || SqlConnectionPool::sqlite(&config, max_connections, idle_timeout),
            Box::new(SqliteBackend),
            configuration.connection,
            serializer,
        ))
    }

    /// The driver's configuration that the transport of a DSN has.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN or an option that is not
    /// valid.
    pub fn mysql_config(dsn: &str, options: &PhpArray) -> Result<MysqlConfig> {
        Self::configure_mysql(dsn, options).map(|(config, _)| config)
    }

    fn configure_mysql(dsn: &str, options: &PhpArray) -> Result<(MysqlConfig, Configured)> {
        let (params, query) = parse_server_dsn(dsn, "amp-mysql")?;
        let configuration = configure(
            query.as_deref(),
            options,
            &["tls_ca", "tls_cert", "tls_key"],
        )?;
        let mut context = ConnectContext::default().with_tcp_no_delay();
        let has = |option| configuration.backend_option(option).is_some();
        if has("tls_ca") || has("tls_cert") || has("tls_key") {
            let ca_file = configuration.backend_string("tls_ca")?;
            let certificate = configuration.backend_string("tls_cert")?;
            if certificate.is_none() && has("tls_key") {
                return Err(invalid("The \"tls_key\" option requires \"tls_cert\"."));
            }
            context = context.with_tls_context(TlsContext {
                ca_file,
                certificate,
                key: configuration.backend_string("tls_key")?,
            });
        }

        Ok((
            MysqlConfig::new(
                params.host,
                params.port.unwrap_or(MysqlConfig::DEFAULT_PORT),
                params.user,
                params.password,
                params.database,
                context,
            ),
            configuration,
        ))
    }

    fn create_mysql_transport(
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<AmpSqlTransport> {
        if !cfg!(feature = "mysql") {
            return Err(invalid(
                "The \"amphp/mysql\" package is required to use the amp-mysql transport.",
            ));
        }
        let (config, configuration) = Self::configure_mysql(dsn, options)?;
        let (max_connections, idle_timeout) =
            (configuration.max_connections, configuration.idle_timeout);

        Ok(transport(
            move || SqlConnectionPool::mysql(&config, max_connections, idle_timeout),
            Box::new(MysqlBackend),
            configuration.connection,
            serializer,
        ))
    }

    fn create_postgres_transport(
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<AmpSqlTransport> {
        if !cfg!(feature = "postgres") {
            return Err(invalid(
                "The \"amphp/postgres\" package is required to use the amp-postgres transport.",
            ));
        }
        let (params, query) = parse_server_dsn(dsn, "amp-postgres")?;
        let configuration = configure(query.as_deref(), options, &["sslmode"])?;
        let config = PostgresConfig::new(
            params.host.trim_matches(['[', ']']).to_owned(),
            params.port.unwrap_or(PostgresConfig::DEFAULT_PORT),
            params.user,
            params.password,
            params.database,
            configuration.backend_string("sslmode")?,
        )
        .map_err(thrown)?;
        let (max_connections, idle_timeout) =
            (configuration.max_connections, configuration.idle_timeout);

        Ok(transport(
            move || SqlConnectionPool::postgres(&config, max_connections, idle_timeout),
            Box::new(PostgresBackend),
            configuration.connection,
            serializer,
        ))
    }
}

impl TransportFactoryInterface for AmpSqlTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(Arc::new(Self::create(dsn, options, serializer)?))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        ["amp-sqlite://", "amp-mysql://", "amp-postgres://"]
            .iter()
            .any(|scheme| dsn.starts_with(scheme))
    }
}

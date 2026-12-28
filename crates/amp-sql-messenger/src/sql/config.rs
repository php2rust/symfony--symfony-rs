//! The configurations of the drivers: `Fabpot\Amp\Sqlite\SqliteConfig`,
//! `Amp\Mysql\MysqlConfig` and `Amp\Postgres\PostgresConfig`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

/// `Fabpot\Amp\Sqlite\SqliteTransactionMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SqliteTransactionMode {
    #[default]
    Deferred,
    Immediate,
    Exclusive,
}

/// `Fabpot\Amp\Sqlite\SqliteConfig`: a file (or `:memory:`), opened in the
/// WAL journal mode with foreign keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqliteConfig {
    pub(super) path: Vec<u8>,
    pub(super) busy_timeout: i64,
    pub(super) transaction_mode: SqliteTransactionMode,
}

impl SqliteConfig {
    /// `new SqliteConfig($path)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an empty path, a path with a NUL
    /// byte or a `file:` URI.
    pub fn new(path: impl Into<Vec<u8>>) -> Result<Self, Thrown> {
        let path = path.into();
        let invalid = |message: &str| Err(Thrown::new("InvalidArgumentException", message, 0));
        if path.is_empty() {
            return invalid("SQLite database path must not be empty");
        }
        if path.contains(&0) {
            return invalid("SQLite database path must not contain null bytes");
        }
        if path
            .get(..5)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"file:"))
        {
            return invalid("SQLite URI filenames are not supported");
        }

        Ok(Self {
            path,
            busy_timeout: 5000,
            transaction_mode: SqliteTransactionMode::Deferred,
        })
    }

    /// `withBusyTimeout($busyTimeout)`, in milliseconds.
    #[must_use]
    pub const fn with_busy_timeout(mut self, busy_timeout: i64) -> Self {
        self.busy_timeout = busy_timeout;
        self
    }

    /// `withTransactionMode($transactionMode)`.
    #[must_use]
    pub const fn with_transaction_mode(mut self, transaction_mode: SqliteTransactionMode) -> Self {
        self.transaction_mode = transaction_mode;
        self
    }

    /// `getPath()`.
    #[must_use]
    pub fn get_path(&self) -> &[u8] {
        &self.path
    }

    /// `getBusyTimeout()`.
    #[must_use]
    pub const fn get_busy_timeout(&self) -> i64 {
        self.busy_timeout
    }
}

/// `Amp\Socket\ClientTlsContext`: the files of a TLS connection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TlsContext {
    /// `withCaFile()`.
    pub ca_file: Option<String>,
    /// `withCertificate()`: the certificate.
    pub certificate: Option<String>,
    /// `withCertificate()`: its key.
    pub key: Option<String>,
}

/// `Amp\Socket\ConnectContext`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConnectContext {
    pub(super) tcp_no_delay: bool,
    pub(super) tls: Option<TlsContext>,
}

impl ConnectContext {
    /// `withTcpNoDelay()`.
    #[must_use]
    pub const fn with_tcp_no_delay(mut self) -> Self {
        self.tcp_no_delay = true;
        self
    }

    /// `withTlsContext($tlsContext)`.
    #[must_use]
    pub fn with_tls_context(mut self, tls: TlsContext) -> Self {
        self.tls = Some(tls);
        self
    }

    /// `hasTcpNoDelay()`.
    #[must_use]
    pub const fn has_tcp_no_delay(&self) -> bool {
        self.tcp_no_delay
    }

    /// `getTlsContext()`.
    #[must_use]
    pub const fn get_tls_context(&self) -> Option<&TlsContext> {
        self.tls.as_ref()
    }
}

/// The server and the account of a connection (`Amp\Sql\SqlConfig`).
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Server {
    pub(super) host: String,
    pub(super) port: i64,
    pub(super) user: Option<String>,
    pub(super) password: Option<String>,
    pub(super) database: String,
}

impl std::fmt::Debug for Server {
    /// Without the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

/// `Amp\Mysql\MysqlConfig`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlConfig {
    pub(super) server: Server,
    pub(super) context: Arc<ConnectContext>,
}

impl MysqlConfig {
    /// `DEFAULT_PORT`.
    pub const DEFAULT_PORT: i64 = 3306;

    /// `new MysqlConfig($host, $port, $user, $password, $database, $context)`.
    #[must_use]
    pub fn new(
        host: String,
        port: i64,
        user: Option<String>,
        password: Option<String>,
        database: String,
        context: ConnectContext,
    ) -> Self {
        Self {
            server: Server {
                host,
                port,
                user,
                password,
                database,
            },
            context: Arc::new(context),
        }
    }

    /// `getConnectContext()`.
    #[must_use]
    pub fn get_connect_context(&self) -> &ConnectContext {
        &self.context
    }
}

/// `Amp\Postgres\PostgresConfig`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresConfig {
    pub(super) server: Server,
    pub(super) ssl_mode: Option<String>,
}

impl PostgresConfig {
    /// `DEFAULT_PORT`.
    pub const DEFAULT_PORT: i64 = 5432;
    /// `SSL_MODES`.
    pub const SSL_MODES: [&'static str; 6] = [
        "disable",
        "allow",
        "prefer",
        "require",
        "verify-ca",
        "verify-full",
    ];

    /// `new PostgresConfig($host, $port, $user, $password, $database, sslMode: $sslMode)`.
    ///
    /// # Errors
    ///
    /// An `\Error` for an SSL mode that is not one of
    /// [`SSL_MODES`](Self::SSL_MODES).
    pub fn new(
        host: String,
        port: i64,
        user: Option<String>,
        password: Option<String>,
        database: String,
        ssl_mode: Option<String>,
    ) -> Result<Self, Thrown> {
        if ssl_mode
            .as_deref()
            .is_some_and(|mode| !Self::SSL_MODES.contains(&mode))
        {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Invalid SSL mode, must be one of: {}",
                    Self::SSL_MODES.join(", ")
                ),
                0,
            ));
        }

        Ok(Self {
            server: Server {
                host,
                port,
                user,
                password,
                database,
            },
            ssl_mode,
        })
    }
}

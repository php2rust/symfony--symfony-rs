//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\SessionHandlerFactory.php:
//! a session handler for a connection object or a DSN.
//!
//! The connection is a [`Connection`]: a `\PDO` (feature `pdo`), a DSN, or
//! another object, named by its class. `file://` gives a
//! `StrictSessionHandler` around a `NativeFileSessionHandler`; the PDO
//! DSNs give a `PdoSessionHandler` (feature `pdo`) with the DSN's query
//! as options. The Redis and Memcached DSNs need symfony/cache, which
//! depends on this crate: here they give upstream's error for an
//! application without symfony/cache, and symfony-cache's
//! `session_handler_factory` makes their handlers. `pdo_oci://` needs
//! the native `oci` connection of DBAL, which `symfony_php_pdo` does not
//! offer: it gives upstream's error for an application without
//! doctrine/dbal.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/SessionHandlerFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
#[cfg(feature = "pdo")]
use symfony_php_pdo::PdoInterface;

use super::SessionHandlerInterface;
use super::native_file_session_handler::NativeFileSessionHandler;
use super::strict_session_handler::StrictSessionHandler;
use crate::exception::{Class, Error};
use crate::streamed_response::Throwable;

/// `SessionHandlerFactory::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\SessionHandlerFactory";

/// `object|string $connection`.
#[derive(Debug, Clone)]
pub enum Connection {
    /// A `\PDO`.
    #[cfg(feature = "pdo")]
    Pdo(Arc<dyn PdoInterface>),
    /// A DSN.
    Dsn(String),
    /// Another object: `get_debug_type()` of it.
    Object(String),
}

fn invalid_argument(message: impl Into<String>) -> Throwable {
    Arc::new(Error::new(Class::PhpInvalidArgument, message.into()))
}

/// `$options` after `parse_str()` of the DSN's query: the query's keys
/// win.
#[cfg(feature = "pdo")]
fn options_with_query(dsn: &str, options: &PhpArray) -> PhpArray {
    // parse_url() is not used because it rejects DSNs without a host, like the ones of Unix sockets and SQLite files
    let Some((_, query)) = dsn.split_once('?') else {
        return options.clone();
    };
    let query = query.split_once('#').map_or(query, |(query, _)| query);
    let mut merged = php2rs_compatibility_tools::value::vars::parse_str(query.as_bytes());
    for (key, value) in options.iter() {
        if !merged.contains_key(key) {
            merged.insert(key.clone(), value.clone());
        }
    }
    merged
}

/// `SessionHandlerFactory::createHandler($connection, $options)`.
///
/// # Errors
///
/// `\InvalidArgumentException` for an unsupported connection or DSN,
/// or what the handler's constructor throws.
pub fn create_handler(
    connection: Connection,
    options: &PhpArray,
) -> Result<Arc<dyn SessionHandlerInterface>, Throwable> {
    #[cfg(not(feature = "pdo"))]
    let _ = options;
    let dsn = match connection {
        #[cfg(feature = "pdo")]
        Connection::Pdo(pdo) => {
            return Ok(Arc::new(
                super::pdo_session_handler::PdoSessionHandler::new(
                    super::pdo_session_handler::PdoOrDsn::Pdo(pdo),
                    super::pdo_session_handler::Options::default(),
                )?,
            ));
        }
        Connection::Object(class) => {
            return Err(invalid_argument(format!(
                "Unsupported Connection: \"{class}\"."
            )));
        }
        Connection::Dsn(dsn) => dsn,
    };
    if let Some(save_path) = dsn.strip_prefix("file://") {
        let save_path = (!save_path.is_empty()).then_some(save_path.as_bytes());
        let handler =
            NativeFileSessionHandler::new(save_path).map_err(|e| Arc::new(e) as Throwable)?;
        return Ok(Arc::new(
            StrictSessionHandler::new(Arc::new(handler)).map_err(|e| Arc::new(e) as Throwable)?,
        ));
    }
    if ["redis:", "rediss:", "valkey:", "valkeys:", "memcached:"]
        .iter()
        .any(|scheme| dsn.starts_with(scheme))
    {
        return Err(invalid_argument(
            "Unsupported Redis or Memcached DSN. Try running \"composer require symfony/cache\".",
        ));
    }
    if dsn.starts_with("pdo_oci://") {
        return Err(invalid_argument(
            "Unsupported PDO OCI DSN. Try running \"composer require doctrine/dbal\".",
        ));
    }
    #[cfg(feature = "pdo")]
    if [
        "mssql://",
        "mysql://",
        "mysql2://",
        "pgsql://",
        "postgres://",
        "postgresql://",
        "sqlsrv://",
        "sqlite://",
        "sqlite3://",
    ]
    .iter()
    .any(|scheme| dsn.starts_with(scheme))
    {
        let options = options_with_query(&dsn, options);
        return Ok(Arc::new(
            super::pdo_session_handler::PdoSessionHandler::new(
                super::pdo_session_handler::PdoOrDsn::Dsn(dsn),
                super::pdo_session_handler::Options::from_array(&options),
            )?,
        ));
    }
    Err(invalid_argument(
        "No session handler supports the given DSN.",
    ))
}

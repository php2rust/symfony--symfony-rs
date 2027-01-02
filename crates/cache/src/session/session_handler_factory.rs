//! Port of the part of Symfony\Component\HttpFoundation\Session\Storage\Handler\SessionHandlerFactory.php
//! that needs symfony/cache (feature `session`): the handlers of Redis and
//! Memcached connections and of `redis:`, `rediss:`, `valkey:`,
//! `valkeys:` and `memcached:` DSNs, whose connections
//! `AbstractAdapter::createConnection()` makes (lazy). Every other
//! connection goes to symfony-http-foundation's `create_handler()`.
//!
//! A `\Closure` given as the `ttl` option is the `ttl` argument.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/SessionHandlerFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::Throwable;
use symfony_http_foundation::session::storage::handler::{
    SessionHandlerInterface, Ttl, session_handler_factory as base,
};

use super::memcached_session_handler::{MemcachedInterface, MemcachedSessionHandler};
use super::redis_session_handler::RedisSessionHandler;
use crate::redis_trait::RedisConnection;

/// `object|string $connection`.
#[derive(Debug, Clone)]
pub enum Connection {
    /// A `\Redis`, `\RedisArray`, `\RedisCluster` or
    /// `\Predis\ClientInterface`.
    Redis(RedisConnection),
    /// A `\Memcached`.
    Memcached(Arc<dyn MemcachedInterface>),
    /// Another connection, which symfony-http-foundation's factory takes.
    Other(base::Connection),
}

/// The handler `createHandler()` gives.
#[derive(Debug, Clone)]
pub enum Handler {
    /// A `RedisSessionHandler`.
    Redis(Arc<RedisSessionHandler>),
    /// A `MemcachedSessionHandler`.
    Memcached(Arc<MemcachedSessionHandler>),
    /// The handler of symfony-http-foundation's factory.
    Other(Arc<dyn SessionHandlerInterface>),
}

impl Handler {
    /// The handler as a `\SessionHandlerInterface`.
    pub fn into_dyn(self) -> Arc<dyn SessionHandlerInterface> {
        match self {
            Self::Redis(handler) => handler,
            Self::Memcached(handler) => handler,
            Self::Other(handler) => handler,
        }
    }
}

/// `preg_replace('/([?&])prefix=[^&]*+&?/', '\1', $connection)`.
fn without_prefix(dsn: &str) -> String {
    let mut out = String::with_capacity(dsn.len());
    let mut rest = dsn;
    while let Some(at) = rest.find(['?', '&']) {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        if let Some(value) = rest.strip_prefix("prefix=") {
            let end = value.find('&').map_or(value.len(), |end| end + 1);
            rest = &value[end..];
        }
    }
    out.push_str(rest);
    out
}

/// `array_intersect_key($options, ['prefix' => 1, 'ttl' => 1])`.
fn prefix_and_ttl(options: &PhpArray) -> PhpArray {
    let mut kept = PhpArray::new();
    for (key, value) in options.iter() {
        if [b"prefix".as_slice(), b"ttl"].contains(&key.bytes().as_ref()) {
            kept.insert(key.clone(), value.clone());
        }
    }
    kept
}

/// `$options` after `parse_str()` of the DSN's query: the query's keys
/// win.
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

/// `SessionHandlerFactory::createHandler($connection, $options)`; `ttl`
/// is `$options['ttl']` when it is a `\Closure`.
///
/// # Errors
///
/// `\InvalidArgumentException` for an unsupported connection or DSN,
/// what `createConnection()` throws, or what the handler's constructor
/// throws.
pub fn create_handler(
    connection: Connection,
    options: &PhpArray,
    ttl: Option<Ttl>,
) -> Result<Handler, Throwable> {
    let dsn = match connection {
        Connection::Redis(redis) => {
            return Ok(Handler::Redis(Arc::new(RedisSessionHandler::new(
                redis,
                &PhpArray::new(),
            )?)));
        }
        Connection::Memcached(memcached) => {
            return Ok(Handler::Memcached(Arc::new(MemcachedSessionHandler::new(
                memcached,
                &PhpArray::new(),
            )?)));
        }
        Connection::Other(base::Connection::Dsn(dsn))
            if ["redis:", "rediss:", "valkey:", "valkeys:", "memcached:"]
                .iter()
                .any(|scheme| dsn.starts_with(scheme)) =>
        {
            dsn
        }
        Connection::Other(other) => {
            return base::create_handler(other, options).map(Handler::Other);
        }
    };
    let options = prefix_and_ttl(&options_with_query(&dsn, options));
    let connection = without_prefix(&dsn);
    let mut lazy = PhpArray::new();
    lazy.insert("lazy", Value::Bool(true));
    if dsn.starts_with("memcached:") {
        let memcached =
            crate::memcached_adapter::create_connection(&Value::from(connection.as_str()), &lazy)?;
        let handler = MemcachedSessionHandler::new(Arc::new(memcached), &options)?;
        return Ok(Handler::Memcached(Arc::new(match ttl {
            Some(ttl) => handler.with_ttl(ttl),
            None => handler,
        })));
    }
    let redis = crate::redis_trait::create_connection(&connection, &lazy)?;
    let handler = RedisSessionHandler::new(redis, &options)?;
    Ok(Handler::Redis(Arc::new(match ttl {
        Some(ttl) => handler.with_ttl(ttl),
        None => handler,
    })))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::without_prefix;

    #[rstest]
    #[case::only("redis://h?prefix=foo", "redis://h?")]
    #[case::first("redis://h?prefix=foo&ttl=1", "redis://h?ttl=1")]
    #[case::last("redis://h?ttl=1&prefix=foo", "redis://h?ttl=1&")]
    #[case::middle("redis://h?a=1&prefix=foo&b=2", "redis://h?a=1&b=2")]
    #[case::none("redis://h?myprefix=foo", "redis://h?myprefix=foo")]
    fn removes_the_prefix_parameter(#[case] dsn: &str, #[case] expected: &str) {
        assert_eq!(expected, without_prefix(dsn));
    }
}

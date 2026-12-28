//! Port of Symfony\Component\Cache\Adapter\CouchbaseCollectionAdapter.php:
//! an [`AbstractAdapter`] over ext-couchbase 3's `\Couchbase\Collection`
//! ([`crate::php_couchbase`]), and `createConnection()` with its DSNs.
//!
//! `createConnection()` turns PHP's warnings into an `ErrorException`, as
//! upstream does with `set_error_handler()`: an unparsable DSN (`$params`
//! is `false`), a query option without `=` and a DSN without a bucket give
//! the warnings PHP gives there. It always returns a collection (upstream's
//! `Bucket|Collection` return type allows a bucket, which it never gives).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/CouchbaseCollectionAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::exception::Exception;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};
use crate::php_couchbase::{Collection, LcbError};
use crate::value_wrapper::Packed;

/// `CouchbaseCollectionAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\CouchbaseCollectionAdapter";

/// `MAX_KEY_LENGTH`.
const MAX_KEY_LENGTH: usize = 250;

/// `Symfony\Component\Cache\Adapter\CouchbaseCollectionAdapter`.
pub type CouchbaseCollectionAdapter = AbstractAdapter<CouchbaseBackend>;

/// The collection and marshaller behind a [`CouchbaseCollectionAdapter`].
#[derive(Clone)]
pub struct CouchbaseBackend {
    connection: Collection,
    marshaller: Arc<dyn MarshallerInterface>,
}

impl std::fmt::Debug for CouchbaseBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CouchbaseBackend")
            .field("connection", &self.connection)
            .finish_non_exhaustive()
    }
}

impl AbstractAdapter<CouchbaseBackend> {
    /// `new CouchbaseCollectionAdapter($connection, $namespace,
    /// $defaultLifetime, $marshaller)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a namespace with reserved
    /// characters.
    pub fn create(
        connection: Collection,
        namespace: &[u8],
        default_lifetime: i64,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let marshaller = match marshaller {
            Some(marshaller) => marshaller,
            None => Arc::new(DefaultMarshaller::new(None, false)?),
        };
        let adapter = Self::new(
            CouchbaseBackend {
                connection,
                marshaller,
            },
            namespace,
            default_lifetime,
        )?;
        adapter.enable_versioning(true);
        Ok(adapter)
    }

    /// `isSupported()`: ext-couchbase >= 3.0.5 < 4.0 (3.2.1 here).
    #[must_use]
    pub const fn is_supported() -> bool {
        true
    }

    /// The collection.
    #[must_use]
    pub fn connection(&self) -> &Collection {
        &self.backend().connection
    }
}

impl Backend for CouchbaseBackend {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(MAX_KEY_LENGTH)
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let mut results = Vec::new();
        for id in ids {
            let result = match self.connection.get(id) {
                Ok(result) => result,
                Err(e) if LcbError::of(&e) == Some(LcbError::DocumentNotFound) => continue,
                Err(e) => return Err(e),
            };
            let content = result.content()?;
            if let Some(packed) = marshaller::unpack(self.marshaller.unmarshall(&content)?) {
                results.push((id.clone(), packed));
            }
        }
        Ok(results)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.connection.exists(id)
    }

    fn do_clear(&self, _namespace: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let mut errors = false;
        for id in ids {
            match self.connection.remove(id) {
                Ok(token) => errors |= token.is_none(),
                Err(e) if LcbError::of(&e) == Some(LcbError::DocumentNotFound) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(!errors)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        let (values, failed) = self.marshaller.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed.is_empty());
        }
        // `catch (\Exception)`: a failed upsert marks its key.
        let ko = values
            .iter()
            .filter(|(key, value)| {
                self.connection
                    .upsert(key, value.as_bytes(), lifetime)
                    .is_err()
            })
            .count();
        Ok(ko == 0)
    }

    fn duplicate(&self) -> Self {
        self.clone()
    }
}

fn error_exception(message: &str) -> Throwable {
    PhpException::thrown("ErrorException", message)
}

/// The bucket, scope and collection of a DSN's path
/// (`$pathPattern`), or `None` when it does not match.
fn path_parts(path: &str) -> Option<(String, Option<(String, String)>)> {
    let path = path
        .strip_suffix('/')
        .filter(|p| !p.is_empty())
        .unwrap_or(path);
    let rest = path.strip_prefix('/')?;
    let mut parts = rest.split('/');
    let bucket = parts.next().filter(|b| !b.is_empty() && !b.contains('?'))?;
    match (parts.next(), parts.next(), parts.next()) {
        (None, _, _) => Some((bucket.to_owned(), None)),
        (Some(scope), Some(collection), None)
            if !scope.is_empty() && !collection.is_empty() && !collection.contains('?') =>
        {
            Some((
                bucket.to_owned(),
                Some((scope.to_owned(), collection.to_owned())),
            ))
        }
        _ => None,
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `CouchbaseCollectionAdapter::createConnection($dsn, $options)`:
/// `username` and `password` come from the options, then from each DSN's
/// credentials; the hosts of all DSNs make the connection string (ports
/// are dropped, as `$params['host']` drops them); the last DSN's path
/// names the bucket and, optionally, a scope and collection.
///
/// # Errors
///
/// An `InvalidArgumentException` for a DSN that is not `couchbase:`, the
/// `ErrorException` of PHP's warnings, and the extension's exceptions
/// when connecting.
pub fn create_connection(
    dsn: &Value,
    options: &php2rs_compatibility_tools::value::PhpArray,
) -> Result<Collection, Throwable> {
    let dsns: Vec<Value> = match dsn {
        Value::Array(list) => list.values().cloned().collect(),
        other => vec![other.clone()],
    };
    let option = |name: &str| {
        options
            .get(&php2rs_compatibility_tools::value::Key::from(name))
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| lossy(s.as_bytes()))
    };
    let mut username = option("username");
    let mut password = option("password");
    let mut protocol = "couchbase".to_owned();
    let mut hosts = Vec::new();
    let mut path = String::new();
    for server in &dsns {
        let server = server.to_php_string().unwrap_or_default();
        let server = server.as_bytes();
        if !server.starts_with(b"couchbase:") {
            return Err(Exception::invalid_argument(
                "Invalid Couchbase DSN: it does not start with \"couchbase:\".",
            ));
        }
        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(server) else {
            return Err(error_exception("Trying to access array offset on false"));
        };
        if let Some(user) = &params.user {
            username = lossy(&php2rs_compatibility_tools::value::url::rawurldecode(user));
        }
        if let Some(pass) = &params.pass {
            password = lossy(&php2rs_compatibility_tools::value::url::rawurldecode(pass));
        }
        if let Some(scheme) = &params.scheme {
            protocol = lossy(scheme);
        }
        if let Some(query) = &params.query {
            // `[$key, $value] = explode('=', $option)`.
            if lossy(query).split('&').any(|option| !option.contains('=')) {
                return Err(error_exception("Undefined array key 1"));
            }
        }
        let Some(host) = &params.host else {
            return Err(error_exception("Undefined array key \"host\""));
        };
        hosts.push(lossy(host).trim_matches(['[', ']']).to_owned());
        path = params.path.as_deref().map_or_else(String::new, lossy);
    }
    if protocol != "couchbase" {
        // `couchbases://` needs TLS, which this client does not have (a
        // libcouchbase built without OpenSSL has none either).
        return Err(LcbError::SdkFeatureUnavailable.thrown());
    }
    let Some((bucket, scope_collection)) = path_parts(&path) else {
        return Err(error_exception("Undefined array key \"bucketName\""));
    };
    Collection::connect(
        &hosts,
        &username,
        &password,
        &bucket,
        scope_collection
            .as_ref()
            .map(|(s, c)| (s.as_str(), c.as_str())),
    )
}

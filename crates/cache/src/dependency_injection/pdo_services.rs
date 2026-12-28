//! The class metadata a container creates PDO pools from (features
//! `dependency-injection` and `pdo`): `new PdoAdapter(...)`, giving a
//! [`PdoAdapterObject`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use super::connection_services::{ConnectionObject, marshaller};
use super::system_cache::{add_constructor, argument, error, int_argument, string_argument};
use crate::adapter::AdapterInterface;
use crate::connection::Connection;
use crate::pdo_adapter::{self, ConnOrDsn, Options, PdoAdapter};

/// What a `PdoAdapter` is an instance of.
const PDO_ADAPTER_TYPES: &[&str] = &[
    pdo_adapter::CLASS,
    crate::abstract_adapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    super::PRUNEABLE_INTERFACE,
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A `PdoAdapter` as a container value.
#[derive(Debug)]
pub struct PdoAdapterObject(pub Arc<PdoAdapter>);

impl php2rs_compatibility_tools::value::PhpObject for PdoAdapterObject {
    fn class(&self) -> &str {
        pdo_adapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        PDO_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        crate::abstract_adapter::object_methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        crate::abstract_adapter::call_object_method(&self.0, name, arguments)
    }
}

/// `new PdoAdapter(#[\SensitiveParameter] \PDO|string $connOrDsn, string
/// $namespace = '', int $defaultLifetime = 0, array $options = [],
/// ?MarshallerInterface $marshaller = null)`: a DSN, or a connection made
/// by `AbstractAdapter::createConnection()`.
fn new_pdo_adapter(arguments: &PhpArray) -> Result<Value> {
    let given = argument(arguments, 0, "connOrDsn").unwrap_or_default();
    let connection = match given.as_object().and_then(|object| {
        object
            .downcast_ref::<ConnectionObject>()
            .map(|connection| connection.0.clone())
    }) {
        Some(Connection::Pdo(connection)) => Some(connection),
        _ => given
            .as_string()
            .map(|dsn| ConnOrDsn::Dsn(dsn.to_string_lossy().into_owned())),
    };
    let Some(connection) = connection else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #1 ($connOrDsn) must be of type PDO|string, {} given",
                pdo_adapter::CLASS,
                given.debug_type()
            ),
        ));
    };
    let options = match argument(arguments, 3, "options") {
        Some(Value::Array(options)) => Options::from_array(&options),
        _ => Options::default(),
    };
    let adapter = PdoAdapter::create(
        connection,
        &string_argument(arguments, 1, "namespace", b""),
        int_argument(arguments, 2, "defaultLifetime"),
        options,
        marshaller(arguments, 4),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(PdoAdapterObject(Arc::new(adapter))))
}

/// The pool of a [`PdoAdapterObject`].
pub(super) fn pdo_pool_of(
    object: &php2rs_compatibility_tools::value::value::Object,
) -> Option<Arc<dyn AdapterInterface>> {
    object
        .downcast_ref::<PdoAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn AdapterInterface>)
}

/// Registers the constructor of `PdoAdapter`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_constructor(
        registry,
        pdo_adapter::CLASS,
        Some(crate::abstract_adapter::CLASS),
        &[super::PRUNEABLE_INTERFACE],
        new_pdo_adapter,
    );
}

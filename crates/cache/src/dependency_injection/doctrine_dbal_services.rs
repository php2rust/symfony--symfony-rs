//! The class metadata a container creates Doctrine DBAL pools from
//! (features `dependency-injection` and `doctrine-dbal`):
//! `new DoctrineDbalAdapter(...)`, giving a [`DoctrineDbalAdapterObject`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_doctrine_dbal::Connection;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};

use super::system_cache::{add_constructor, argument, error, int_argument, string_argument};
use crate::adapter::AdapterInterface;
use crate::doctrine_dbal_adapter::{
    self, ConnOrDsn, DoctrineDbalAdapter, DoctrineDbalAdapterObject, Options,
};
use crate::marshaller::MarshallerObject;

/// `new DoctrineDbalAdapter(Connection|string $connOrDsn, string
/// $namespace = '', int $defaultLifetime = 0, array $options = [],
/// ?MarshallerInterface $marshaller = null)`: a DSN, or a connection
/// object that `connection_of` reads.
fn new_doctrine_dbal_adapter(
    arguments: &PhpArray,
    connection_of: impl FnOnce(&Value) -> Option<Arc<Connection>>,
) -> Result<Value> {
    let connection = argument(arguments, 0, "connOrDsn").unwrap_or_default();
    let conn_or_dsn = if let Some(connection) = connection_of(&connection) {
        ConnOrDsn::Connection(connection)
    } else if let Value::String(dsn) = &connection {
        ConnOrDsn::Dsn(dsn.to_string_lossy().into_owned())
    } else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #1 ($connOrDsn) must be of type Doctrine\\DBAL\\Connection|string, {} given",
                doctrine_dbal_adapter::CLASS,
                connection.debug_type()
            ),
        ));
    };
    let options = match argument(arguments, 3, "options") {
        Some(Value::Array(options)) => Options::from_array(&options),
        _ => Options::default(),
    };
    let marshaller = argument(arguments, 4, "marshaller").and_then(|value| {
        value
            .as_object()?
            .downcast_ref::<MarshallerObject>()
            .map(|m| Arc::clone(&m.0))
    });
    let adapter = DoctrineDbalAdapter::create(
        conn_or_dsn,
        &string_argument(arguments, 1, "namespace", b""),
        int_argument(arguments, 2, "defaultLifetime"),
        options,
        marshaller,
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(DoctrineDbalAdapterObject(Arc::new(
        adapter,
    ))))
}

/// The pool of a [`DoctrineDbalAdapterObject`].
pub(super) fn dbal_pool_of(
    object: &php2rs_compatibility_tools::value::value::Object,
) -> Option<Arc<dyn AdapterInterface>> {
    object
        .downcast_ref::<DoctrineDbalAdapterObject>()
        .map(|pool| pool.0.clone() as Arc<dyn AdapterInterface>)
}

/// Registers the constructor of `DoctrineDbalAdapter`, in place of the one
/// the registry may have; its other metadata is kept.
///
/// This crate knows no connection object of a container: the crate that
/// has one (the Doctrine bundle) calls this with its `connection_of`.
pub fn register_classes(
    registry: &mut ClassRegistry,
    connection_of: impl Fn(&Value) -> Option<Arc<Connection>> + Send + Sync + 'static,
) {
    add_constructor(
        registry,
        doctrine_dbal_adapter::CLASS,
        Some(crate::abstract_adapter::CLASS),
        &[super::PRUNEABLE_INTERFACE],
        move |arguments| new_doctrine_dbal_adapter(arguments, &connection_of),
    );
}

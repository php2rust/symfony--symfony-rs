//! `NotifierHandler` as a service (`notifier.monolog_handler`, feature
//! `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use monolog::handler::HandlerInterface;
use monolog::{Level, LevelSpec};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{add_class, argument, typed_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::from_thrown;
use symfony_notifier::dependency_injection::notifier_of;

use crate::handler::NotifierHandler;
use crate::handler::notifier_handler::CLASS;

/// `Monolog\Handler\HandlerInterface`.
const HANDLER_INTERFACE: &str = "Monolog\\Handler\\HandlerInterface";

struct HandlerObject(Arc<NotifierHandler>);

impl std::fmt::Debug for HandlerObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HandlerObject")
    }
}

impl PhpObject for HandlerObject {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [CLASS, HANDLER_INTERFACE]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }
}

/// The Monolog handler that the service `value` holds.
#[must_use]
pub fn handler_of(value: &Value) -> Option<Arc<dyn HandlerInterface>> {
    let object = value.as_object()?.downcast_ref::<HandlerObject>()?;
    Some(Arc::clone(&object.0) as _)
}

/// Declares the constructor of `NotifierHandler` to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, CLASS, &[HANDLER_INTERFACE], notifier_handler);
}

/// `new NotifierHandler($notifier, $level = Level::Error, $bubble = true)`.
fn notifier_handler(arguments: &PhpArray) -> Result<Value> {
    let notifier = typed_argument(
        arguments,
        CLASS,
        (0, "notifier"),
        "Symfony\\Component\\Notifier\\NotifierInterface",
        notifier_of,
    )?;
    let level = match argument(arguments, 1, "level") {
        Value::Null => LevelSpec::Level(Level::Error),
        Value::Int(level) => LevelSpec::Int(level),
        level => LevelSpec::Name(
            level
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    };
    let bubble = argument(arguments, 2, "bubble");
    let bubble = bubble.is_null() || bubble.is_truthy();
    let handler = NotifierHandler::new(notifier, level, bubble)
        .map_err(|thrown| from_thrown(&thrown.class, &thrown.message.to_string_lossy()))?;
    Ok(Value::Object(Arc::new(HandlerObject(Arc::new(handler)))))
}

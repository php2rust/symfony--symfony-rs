//! Port of Symfony\Component\HttpKernel\Attribute\AsControllerAttributeListener.php:
//! the service tag that autoconfigures a listener for a controller
//! attribute event.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/AsControllerAttributeListener.php

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::attribute::AsEventListener;

use crate::http_kernel::KernelEvents;

/// `AsControllerAttributeListener::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\AsControllerAttributeListener";

/// `#[\Attribute(\Attribute::TARGET_CLASS | \Attribute::TARGET_METHOD |
/// \Attribute::IS_REPEATABLE)]`.
const TARGETS: i64 = 1 | 4 | 64;

/// The constructor's parameters, in order.
const PARAMETERS: [&str; 6] = [
    "kernelEvent",
    "attributeClass",
    "method",
    "priority",
    "before",
    "after",
];

/// `new AsControllerAttributeListener($kernelEvent, $attributeClass)`: the
/// `AsEventListener` that its parent constructor makes. Its other public
/// fields are the other arguments.
pub fn as_controller_attribute_listener(
    kernel_event: &str,
    attribute_class: &str,
) -> AsEventListener {
    let kernel_event = KernelEvents::ALIASES
        .iter()
        .find(|(class, _)| *class == kernel_event)
        .map_or(kernel_event, |(_, name)| *name);
    AsEventListener {
        event: Some(format!("{kernel_event}.{attribute_class}")),
        ..AsEventListener::default()
    }
}

/// `new AsControllerAttributeListener(...$arguments)`, as
/// `\ReflectionAttribute::newInstance()` runs it.
///
/// # Errors
///
/// `\ArgumentCountError` without the two first arguments, `\Error` for an
/// unknown name, and `\TypeError` for a value of another type.
pub fn from_arguments(arguments: &PhpArray) -> Result<AsEventListener> {
    let mut parent = PhpArray::new();
    let mut required = [None, None];
    for (key, value) in arguments.iter() {
        let position = match key {
            Key::Int(i) => usize::try_from(*i).ok(),
            Key::Str(name) => PARAMETERS
                .iter()
                .position(|p| name.as_bytes() == p.as_bytes()),
        };
        match position {
            Some(i @ (0 | 1)) => required[i] = value.to_php_string(),
            Some(i) if i < PARAMETERS.len() => {
                parent.insert(PARAMETERS[i], value.clone());
            }
            _ => {
                return Err(Error::new(
                    ErrorKind::Other("Error".to_owned()),
                    format!(
                        "Unknown named parameter ${}",
                        key.to_value()
                            .to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                    ),
                ));
            }
        }
    }
    let [Some(kernel_event), Some(attribute_class)] = required else {
        return Err(Error::new(
            ErrorKind::Other("ArgumentCountError".to_owned()),
            format!(
                "Too few arguments to function {CLASS}::__construct(), {} passed and at least 2 expected",
                arguments.len()
            ),
        ));
    };
    let listener = as_controller_attribute_listener(
        &kernel_event.to_string_lossy(),
        &attribute_class.to_string_lossy(),
    );
    let mut attribute = AsEventListener::from_attribute(&AttributeMetadata {
        class: CLASS.to_owned(),
        arguments: parent,
    })?;
    attribute.event = listener.event;
    Ok(attribute)
}

/// Declares the attribute's class to `registry`.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    let mut attribute = ClassMetadata::class(CLASS)
        .with_parent(AsEventListener::CLASS)
        .with_constructor(|arguments| {
            Ok(Value::new_object(GenericObject::new(
                CLASS,
                from_arguments(arguments)?.to_vars(),
            )))
        });
    attribute.attributes = vec![AttributeMetadata {
        class: "Attribute".to_owned(),
        arguments: PhpArray::list([Value::Int(TARGETS)]),
    }];
    registry.add_class(attribute);
}

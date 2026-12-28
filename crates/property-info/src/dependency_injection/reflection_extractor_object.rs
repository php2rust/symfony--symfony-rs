//! The `property_info.reflection_extractor` service: a
//! [`ReflectionExtractor`] as a PHP object, which the services that take
//! it (`PropertyAccessor`) read with [`ReflectionExtractorObject::of`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::exception::Error;

use crate::extractor::reflection_extractor::{
    ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PUBLIC, ReflectionExtractor,
};

/// `Symfony\Component\PropertyInfo\Extractor\ReflectionExtractor`.
pub const CLASS: &str = "Symfony\\Component\\PropertyInfo\\Extractor\\ReflectionExtractor";

/// The classes and interfaces a `ReflectionExtractor` is an instance of.
const TYPES: &[&str] = &[
    CLASS,
    "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyNameExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorArgumentTypeExtractorInterface",
];

/// A shared [`ReflectionExtractor`] as a PHP object.
#[derive(Debug, Clone)]
pub struct ReflectionExtractorObject(pub Arc<ReflectionExtractor>);

impl ReflectionExtractorObject {
    /// The extractor of a value that holds a `ReflectionExtractorObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<ReflectionExtractor>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for ReflectionExtractorObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        TYPES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }
}

fn argument<'a>(arguments: &'a PhpArray, position: i64, name: &str) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .filter(|value| !value.is_null())
}

/// A `?array` of prefixes.
fn prefixes(arguments: &PhpArray, position: i64, name: &str) -> Option<Vec<String>> {
    let Some(Value::Array(prefixes)) = argument(arguments, position, name) else {
        return None;
    };
    Some(
        prefixes
            .values()
            .filter_map(Value::to_php_string)
            .map(|prefix| prefix.to_string_lossy().into_owned())
            .collect(),
    )
}

/// `new ReflectionExtractor($mutatorPrefixes, $accessorPrefixes,
/// $arrayMutatorPrefixes, $enableConstructorExtraction, $accessFlags,
/// $inflector, $magicMethodsFlags)`; an inflector service is not ported.
pub fn construct(arguments: &PhpArray) -> Result<Value> {
    if argument(arguments, 5, "inflector").is_some() {
        return Err(Error::logic(
            "An inflector service is not ported: ReflectionExtractor takes only null.",
        ));
    }
    let int = |position: i64, name: &str, default: i64| {
        argument(arguments, position, name)
            .map_or(default, php2rs_compatibility_tools::value::ops::to_int)
    };
    let extractor = ReflectionExtractor::new(
        prefixes(arguments, 0, "mutatorPrefixes"),
        prefixes(arguments, 1, "accessorPrefixes"),
        prefixes(arguments, 2, "arrayMutatorPrefixes"),
        argument(arguments, 3, "enableConstructorExtraction").is_none_or(Value::is_truthy),
        int(4, "accessFlags", ALLOW_PUBLIC),
        None,
        int(6, "magicMethodsFlags", ALLOW_MAGIC_GET | ALLOW_MAGIC_SET),
    );
    Ok(Value::new_object(ReflectionExtractorObject(Arc::new(
        extractor,
    ))))
}

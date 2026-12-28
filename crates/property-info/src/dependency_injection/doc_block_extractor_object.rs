//! The `property_info.phpstan_extractor` and
//! `property_info.php_doc_extractor` services: a [`PhpStanExtractor`] or
//! a [`PhpDocExtractor`] as a PHP object, which the `PropertyInfoExtractor`
//! and `ConstructorExtractor` services read from their iterables.
//! `FrameworkBundle` gives the first one the string type resolver and the
//! type context factory of type-info, when those services exist; the other
//! arguments are the extractors' defaults.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_type_info::services::{Service, TypeInfoObject};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;

use crate::extractor::php_stan_extractor::AccessFilter;
use crate::extractor::{PhpDocExtractor, PhpStanExtractor};
use crate::{
    ConstructorArgumentTypeExtractor, PropertyDescriptionExtractor, PropertyTypeExtractor,
};

/// `Symfony\Component\PropertyInfo\Extractor\PhpStanExtractor`.
pub const PHP_STAN_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Extractor\\PhpStanExtractor";

/// `Symfony\Component\PropertyInfo\Extractor\PhpDocExtractor`.
pub const PHP_DOC_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\Extractor\\PhpDocExtractor";

/// The interfaces both extractors implement.
const INTERFACES: &[&str] = &[
    "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
    "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorArgumentTypeExtractorInterface",
];

/// A shared doc block extractor as a PHP object.
#[derive(Clone)]
pub struct DocBlockExtractorObject {
    class: &'static str,
    /// `PropertyTypeExtractorInterface`.
    pub types: Arc<dyn PropertyTypeExtractor>,
    /// `PropertyDescriptionExtractorInterface`.
    pub descriptions: Arc<dyn PropertyDescriptionExtractor>,
    /// `ConstructorArgumentTypeExtractorInterface`.
    pub constructor: Arc<dyn ConstructorArgumentTypeExtractor>,
}

impl std::fmt::Debug for DocBlockExtractorObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocBlockExtractorObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl DocBlockExtractorObject {
    /// The object of a value that holds a `DocBlockExtractorObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }

    fn new<E>(class: &'static str, extractor: E) -> Self
    where
        E: PropertyTypeExtractor
            + PropertyDescriptionExtractor
            + ConstructorArgumentTypeExtractor
            + 'static,
    {
        let extractor = Arc::new(extractor);
        Self {
            class,
            types: Arc::clone(&extractor) as Arc<dyn PropertyTypeExtractor>,
            descriptions: Arc::clone(&extractor) as Arc<dyn PropertyDescriptionExtractor>,
            constructor: extractor,
        }
    }
}

impl PhpObject for DocBlockExtractorObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || INTERFACES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The type-info service of the argument `position` or `name`.
fn type_info_service(arguments: &PhpArray, position: i64, name: &str) -> Option<Service> {
    let value = arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))?;
    TypeInfoObject::of(value)
}

/// `new PhpStanExtractor(stringTypeResolver: $stringTypeResolver,
/// typeContextFactory: $typeContextFactory)`: `null` or an argument that
/// is not given takes PHP's default.
#[must_use]
pub fn construct_php_stan_extractor(arguments: &PhpArray) -> Value {
    let string_type_resolver = match type_info_service(arguments, 4, "stringTypeResolver") {
        Some(Service::String(resolver)) => resolver,
        _ => Arc::new(StringTypeResolver::default()),
    };
    let type_context_factory = match type_info_service(arguments, 5, "typeContextFactory") {
        Some(Service::TypeContextFactory(factory)) => factory,
        _ => Arc::new(TypeContextFactory::with_string_type_resolver(
            Arc::clone(&string_type_resolver),
            Vec::new(),
        )),
    };
    Value::new_object(DocBlockExtractorObject::new(
        PHP_STAN_EXTRACTOR,
        PhpStanExtractor::with_type_resolver(
            None,
            None,
            None,
            AccessFilter::AllowPrivate,
            string_type_resolver,
            type_context_factory,
        ),
    ))
}

/// `new PhpDocExtractor()`.
#[must_use]
pub fn construct_php_doc_extractor(_arguments: &PhpArray) -> Value {
    Value::new_object(DocBlockExtractorObject::new(
        PHP_DOC_EXTRACTOR,
        PhpDocExtractor::default(),
    ))
}

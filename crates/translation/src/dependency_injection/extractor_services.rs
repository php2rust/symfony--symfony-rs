//! The reader and extractor services of symfony/translation as PHP object
//! values, with the class registry constructors a container creates them
//! with: `translation.reader` (`addLoader()` calls), `translation.extractor`
//! (`addExtractor()` calls) and, with the `php-ast` feature,
//! `translation.extractor.php_ast` and its visitors.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::class_metadata::ClassMetadata;

#[cfg(feature = "php-ast")]
use super::services::argument;
use super::services::string_of;
use crate::exception::Error;
use crate::extractor::{ChainExtractor, ExtractorInterface, Resource};
use crate::loader::LoaderObject;
use crate::message_catalogue::MessageCatalogue;
use crate::reader::{TranslationReader, TranslationReaderInterface};

/// `TranslationReader::class`.
pub const TRANSLATION_READER: &str = "Symfony\\Component\\Translation\\Reader\\TranslationReader";
/// `ChainExtractor::class`.
pub const CHAIN_EXTRACTOR: &str = "Symfony\\Component\\Translation\\Extractor\\ChainExtractor";

const READER_TYPES: &[&str] = &[
    TRANSLATION_READER,
    "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface",
];
const EXTRACTOR_INTERFACE: &str = "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface";

/// The `TypeError` of a method given an argument of the wrong type.
pub(super) fn type_error(
    method: &str,
    position: usize,
    name: &str,
    expected: &str,
    given: &Value,
) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

pub(super) fn string_argument(arguments: &[Value], index: usize) -> String {
    arguments.get(index).and_then(string_of).unwrap_or_default()
}

pub(super) fn downcast<T: Send + Sync + 'static>(value: &Value) -> Option<Arc<T>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
    any.downcast::<T>().ok()
}

/// A [`TranslationReader`] held as a PHP object; `addLoader()` adds to it.
#[derive(Debug, Default)]
pub struct ReaderObject(Mutex<TranslationReader>);

impl ReaderObject {
    /// The reader a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn TranslationReaderInterface>> {
        downcast::<Self>(value).map(|reader| reader as Arc<dyn TranslationReaderInterface>)
    }
}

impl TranslationReaderInterface for ReaderObject {
    fn read(&self, directory: &[u8], catalogue: &MessageCatalogue) -> Result<(), Error> {
        let reader = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        reader.read(directory, catalogue)
    }
}

impl PhpObject for ReaderObject {
    fn class(&self) -> &str {
        TRANSLATION_READER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        READER_TYPES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["addLoader".to_owned(), "read".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("addLoader") {
            return None;
        }
        let loader = arguments.get(1).cloned().unwrap_or_default();
        let Some(loader_impl) = LoaderObject::of(&loader) else {
            return Some(Err(type_error(
                "Symfony\\Component\\Translation\\Reader\\TranslationReader::addLoader",
                2,
                "loader",
                "Symfony\\Component\\Translation\\Loader\\LoaderInterface",
                &loader,
            )));
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add_loader(&string_argument(arguments, 0), loader_impl);
        Some(Ok(Value::Null))
    }
}

/// An extractor held as a PHP object: a [`ChainExtractor`]
/// (`addExtractor()` adds to it) or another extractor of `class`.
pub struct ExtractorObject {
    class: String,
    chain: Option<Mutex<ChainExtractor>>,
    extractor: Option<Arc<dyn ExtractorInterface>>,
}

impl std::fmt::Debug for ExtractorObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractorObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ExtractorObject {
    /// `extractor` as a value of class `class`.
    pub fn value(class: &str, extractor: Arc<dyn ExtractorInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.to_owned(),
            chain: None,
            extractor: Some(extractor),
        }))
    }

    /// `new ChainExtractor()`.
    pub fn chain() -> Value {
        Value::Object(Arc::new(Self {
            class: CHAIN_EXTRACTOR.to_owned(),
            chain: Some(Mutex::new(ChainExtractor::new())),
            extractor: None,
        }))
    }

    /// The extractor a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn ExtractorInterface>> {
        downcast::<Self>(value).map(|extractor| extractor as Arc<dyn ExtractorInterface>)
    }
}

impl ExtractorInterface for ExtractorObject {
    fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error> {
        match (&self.chain, &self.extractor) {
            (Some(chain), _) => {
                let chain = chain.lock().unwrap_or_else(PoisonError::into_inner).clone();
                chain.extract(resource, catalogue)
            }
            (None, Some(extractor)) => extractor.extract(resource, catalogue),
            (None, None) => Ok(()),
        }
    }

    fn set_prefix(&self, prefix: &str) {
        match (&self.chain, &self.extractor) {
            (Some(chain), _) => chain
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .set_prefix(prefix),
            (None, Some(extractor)) => extractor.set_prefix(prefix),
            (None, None) => {}
        }
    }
}

impl PhpObject for ExtractorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(EXTRACTOR_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["extract".to_owned(), "setPrefix".to_owned()];
        if self.chain.is_some() {
            methods.push("addExtractor".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("setPrefix") {
            self.set_prefix(&string_argument(arguments, 0));
            return Some(Ok(Value::Null));
        }
        let chain = self.chain.as_ref()?;
        if !name.eq_ignore_ascii_case("addExtractor") {
            return None;
        }
        let extractor = arguments.get(1).cloned().unwrap_or_default();
        let Some(extractor_impl) = Self::of(&extractor) else {
            return Some(Err(type_error(
                "Symfony\\Component\\Translation\\Extractor\\ChainExtractor::addExtractor",
                2,
                "extractor",
                EXTRACTOR_INTERFACE,
                &extractor,
            )));
        };
        chain
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add_extractor(&string_argument(arguments, 0), extractor_impl);
        Some(Ok(Value::Null))
    }
}

#[cfg(feature = "php-ast")]
mod php_ast {
    //! `translation.extractor.php_ast` and its visitors.

    use std::sync::{Arc, Mutex, OnceLock, PoisonError};

    use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

    use super::{ExtractorObject, argument, downcast, string_of};
    use crate::dependency_injection::services::iterable;
    use crate::exception::{Class, Error};
    use crate::extractor::visitor::{
        ConstraintVisitor, NodeVisitor, TransMethodVisitor, TranslatableMessageVisitor,
    };
    use crate::extractor::{ExtractorInterface, PhpAstExtractor, Resource};
    use crate::message_catalogue::MessageCatalogue;

    /// `PhpAstExtractor::class`.
    pub const PHP_AST_EXTRACTOR: &str =
        "Symfony\\Component\\Translation\\Extractor\\PhpAstExtractor";
    const TRANS_METHOD_VISITOR: &str =
        "Symfony\\Component\\Translation\\Extractor\\Visitor\\TransMethodVisitor";
    const TRANSLATABLE_MESSAGE_VISITOR: &str =
        "Symfony\\Component\\Translation\\Extractor\\Visitor\\TranslatableMessageVisitor";
    const CONSTRAINT_VISITOR: &str =
        "Symfony\\Component\\Translation\\Extractor\\Visitor\\ConstraintVisitor";
    const ABSTRACT_VISITOR: &str =
        "Symfony\\Component\\Translation\\Extractor\\Visitor\\AbstractVisitor";

    /// A visitor held as a PHP object.
    pub struct VisitorObject {
        class: &'static str,
        visitor: Arc<dyn NodeVisitor>,
    }

    impl std::fmt::Debug for VisitorObject {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("VisitorObject")
                .field("class", &self.class)
                .finish_non_exhaustive()
        }
    }

    impl VisitorObject {
        fn value(class: &'static str, visitor: Arc<dyn NodeVisitor>) -> Value {
            Value::Object(Arc::new(Self { class, visitor }))
        }

        /// The visitor a value holds.
        pub fn of(value: &Value) -> Option<Arc<dyn NodeVisitor>> {
            downcast::<Self>(value).map(|object| Arc::clone(&object.visitor))
        }
    }

    impl PhpObject for VisitorObject {
        fn class(&self) -> &str {
            self.class
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }

        fn instance_of(&self, class: &str) -> bool {
            let class = class.trim_start_matches('\\');
            [self.class, ABSTRACT_VISITOR, "PhpParser\\NodeVisitor"]
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
        }
    }

    /// `new PhpAstExtractor($visitors, $prefix)`: the visitors (a tagged
    /// iterator) are read at the first `extract()`, as PHP iterates them
    /// there.
    struct LazyPhpAstExtractor {
        visitors: Value,
        prefix: Mutex<String>,
        extractor: OnceLock<PhpAstExtractor>,
    }

    impl LazyPhpAstExtractor {
        fn extractor(&self) -> Result<&PhpAstExtractor, Error> {
            if let Some(extractor) = self.extractor.get() {
                return Ok(extractor);
            }
            let visitors = iterable(&self.visitors)
                .map_err(|e| Error::new(Class::Runtime, e.message.as_bytes().to_vec()))?
                .iter()
                .filter_map(VisitorObject::of)
                .collect();
            let prefix = self
                .prefix
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            Ok(self
                .extractor
                .get_or_init(|| PhpAstExtractor::new(visitors, prefix.as_bytes())))
        }
    }

    impl ExtractorInterface for LazyPhpAstExtractor {
        fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error> {
            self.extractor()?.extract(resource, catalogue)
        }

        fn set_prefix(&self, prefix: &str) {
            match self.extractor.get() {
                Some(extractor) => extractor.set_prefix(prefix),
                None => {
                    prefix.clone_into(
                        &mut self.prefix.lock().unwrap_or_else(PoisonError::into_inner),
                    );
                }
            }
        }
    }

    fn construct_php_ast_extractor(arguments: &PhpArray) -> Value {
        let visitors = argument(arguments, 0, "visitors")
            .cloned()
            .unwrap_or_default();
        let prefix = argument(arguments, 1, "prefix")
            .and_then(string_of)
            .unwrap_or_default();
        ExtractorObject::value(
            PHP_AST_EXTRACTOR,
            Arc::new(LazyPhpAstExtractor {
                visitors,
                prefix: Mutex::new(prefix),
                extractor: OnceLock::new(),
            }),
        )
    }

    fn construct_constraint_visitor(arguments: &PhpArray) -> Value {
        let names = match argument(arguments, 0, "constraintClassNames") {
            Some(Value::Array(names)) => names
                .iter()
                .filter_map(|(_, name)| string_of(name))
                .map(String::into_bytes)
                .collect(),
            _ => Vec::new(),
        };
        VisitorObject::value(CONSTRAINT_VISITOR, Arc::new(ConstraintVisitor::new(names)))
    }

    type Constructor = fn(&PhpArray) -> Value;

    pub(super) const CONSTRUCTORS: [(&str, Constructor); 4] = [
        (PHP_AST_EXTRACTOR, construct_php_ast_extractor),
        (TRANS_METHOD_VISITOR, |_| {
            VisitorObject::value(TRANS_METHOD_VISITOR, Arc::new(TransMethodVisitor::new()))
        }),
        (TRANSLATABLE_MESSAGE_VISITOR, |_| {
            VisitorObject::value(
                TRANSLATABLE_MESSAGE_VISITOR,
                Arc::new(TranslatableMessageVisitor::new()),
            )
        }),
        (CONSTRAINT_VISITOR, construct_constraint_visitor),
    ];
}

#[cfg(feature = "php-ast")]
pub use php_ast::{PHP_AST_EXTRACTOR, VisitorObject};

/// Declares to `registry` the constructors of the reader and extractor
/// services. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut add = |class: &str, constructor: fn(&PhpArray) -> Value| {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |arguments| Ok(constructor(arguments)));
        registry.add_class(metadata);
    };
    add(TRANSLATION_READER, |_| {
        Value::Object(Arc::new(ReaderObject::default()))
    });
    add(CHAIN_EXTRACTOR, |_| ExtractorObject::chain());
    #[cfg(feature = "php-ast")]
    for (class, constructor) in php_ast::CONSTRUCTORS {
        add(class, constructor);
    }
}

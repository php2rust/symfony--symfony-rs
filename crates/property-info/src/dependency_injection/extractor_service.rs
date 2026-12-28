//! An extractor service of another package (a `DoctrineExtractor`, ...)
//! as a PHP object: the extractor interfaces it implements, which the
//! `PropertyInfoExtractor` service reads from its iterables.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::{
    PropertyAccessExtractor, PropertyInitializableExtractor, PropertyListExtractor,
    PropertyNameExtractor, PropertyTypeExtractor,
};

const NAMESPACE: &str = "Symfony\\Component\\PropertyInfo\\";

/// An extractor service: the interfaces it implements.
#[derive(Clone, Default)]
pub struct ExtractorService {
    /// The class (`get_debug_type()`).
    pub class: String,
    /// Its parent classes (`instanceof`): the bridge's `DoctrineExtractor`
    /// for the bundle's, which extends it.
    pub parents: Vec<String>,
    /// `PropertyListExtractorInterface`.
    pub list: Option<Arc<dyn PropertyListExtractor>>,
    /// `PropertyTypeExtractorInterface`.
    pub types: Option<Arc<dyn PropertyTypeExtractor>>,
    /// `PropertyAccessExtractorInterface`.
    pub access: Option<Arc<dyn PropertyAccessExtractor>>,
    /// `PropertyInitializableExtractorInterface`.
    pub initializable: Option<Arc<dyn PropertyInitializableExtractor>>,
    /// `PropertyNameExtractorInterface`.
    pub names: Option<Arc<dyn PropertyNameExtractor>>,
}

impl fmt::Debug for ExtractorService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtractorService")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ExtractorService {
    /// The service as a value.
    #[must_use]
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }
}

impl PhpObject for ExtractorService {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(&self.class)
            || self
                .parents
                .iter()
                .any(|parent| class.eq_ignore_ascii_case(parent))
        {
            return true;
        }
        let Some(short) = class
            .get(..NAMESPACE.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(NAMESPACE))
            .and_then(|_| class.get(NAMESPACE.len()..))
        else {
            return false;
        };
        match short {
            "PropertyListExtractorInterface" => self.list.is_some(),
            "PropertyTypeExtractorInterface" => self.types.is_some(),
            "PropertyAccessExtractorInterface" => self.access.is_some(),
            "PropertyInitializableExtractorInterface" => self.initializable.is_some(),
            "PropertyNameExtractorInterface" => self.names.is_some(),
            _ => false,
        }
    }
}

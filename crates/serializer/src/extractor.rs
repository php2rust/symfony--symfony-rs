//! Port of Symfony\Component\Serializer\Extractor\*.php: the properties of
//! an object, read from the class that a resolver gives for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Extractor/ObjectPropertyListExtractorInterface.php Extractor/ObjectPropertyListExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_property_info::{Context, PropertyListExtractor};

use crate::exception::Error;
use crate::php;

/// `ObjectPropertyListExtractorInterface`.
pub trait ObjectPropertyListExtractorInterface: Send + Sync {
    /// `getProperties($object, $context)`: the list of properties available
    /// for the given object.
    ///
    /// # Errors
    ///
    /// What the object class resolver and the list extractor throw.
    fn get_properties(
        &self,
        object: &Object,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Error>;
}

/// `ObjectPropertyListExtractor`.
pub struct ObjectPropertyListExtractor {
    property_list_extractor: Arc<dyn PropertyListExtractor>,
    /// The callable that gives the class of an object; `None` is
    /// `get_class`.
    object_class_resolver: Option<Value>,
}

impl ObjectPropertyListExtractor {
    /// `new ObjectPropertyListExtractor($propertyListExtractor,
    /// $objectClassResolver)`.
    pub fn new(
        property_list_extractor: Arc<dyn PropertyListExtractor>,
        object_class_resolver: Option<Value>,
    ) -> Self {
        Self {
            property_list_extractor,
            object_class_resolver,
        }
    }
}

impl ObjectPropertyListExtractorInterface for ObjectPropertyListExtractor {
    fn get_properties(
        &self,
        object: &Object,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Error> {
        let class = match &self.object_class_resolver {
            None => object.class().to_owned(),
            Some(resolver) => php::call(resolver, &[Value::Object(object.clone())])
                .map_err(Error::php)?
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned()),
        };
        Ok(self
            .property_list_extractor
            .get_properties(&class, context)?)
    }
}

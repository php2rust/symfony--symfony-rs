//! Port of Symfony\Component\PropertyInfo\PropertyInfoExtractor.php and
//! PropertyInfoExtractorInterface.php: the extractor that asks a list of
//! extractors in turn and returns the first answer.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyInfoExtractor.php PropertyInfoExtractorInterface.php

use std::fmt;
use std::sync::Arc;

use symfony_type_info::{Exception, Type};

use crate::{
    Context, PropertyAccessExtractor, PropertyDescriptionExtractor, PropertyInitializableExtractor,
    PropertyListExtractor, PropertyNameExtractor, PropertyTypeExtractor,
};

/// `PropertyInfoExtractorInterface`: the property list, type,
/// description and access extractors in one.
pub trait PropertyInfoExtractorInterface:
    PropertyTypeExtractor
    + PropertyDescriptionExtractor
    + PropertyAccessExtractor
    + PropertyListExtractor
{
}

impl<T> PropertyInfoExtractorInterface for T where
    T: PropertyTypeExtractor
        + PropertyDescriptionExtractor
        + PropertyAccessExtractor
        + PropertyListExtractor
{
}

/// The default `PropertyInfoExtractorInterface`: each question goes to
/// the extractors of its kind, in order, until one answers.
#[derive(Default, Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields keep upstream's constructor argument names"
)]
pub struct PropertyInfoExtractor {
    list_extractors: Vec<Arc<dyn PropertyListExtractor>>,
    type_extractors: Vec<Arc<dyn PropertyTypeExtractor>>,
    description_extractors: Vec<Arc<dyn PropertyDescriptionExtractor>>,
    access_extractors: Vec<Arc<dyn PropertyAccessExtractor>>,
    initializable_extractors: Vec<Arc<dyn PropertyInitializableExtractor>>,
    property_name_extractors: Vec<Arc<dyn PropertyNameExtractor>>,
}

impl fmt::Debug for PropertyInfoExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyInfoExtractor")
            .field("list_extractors", &self.list_extractors.len())
            .field("type_extractors", &self.type_extractors.len())
            .field("description_extractors", &self.description_extractors.len())
            .field("access_extractors", &self.access_extractors.len())
            .field(
                "initializable_extractors",
                &self.initializable_extractors.len(),
            )
            .field(
                "property_name_extractors",
                &self.property_name_extractors.len(),
            )
            .finish()
    }
}

impl PropertyInfoExtractor {
    /// `new PropertyInfoExtractor($listExtractors, $typeExtractors,
    /// $descriptionExtractors, $accessExtractors,
    /// $initializableExtractors)`.
    pub const fn new(
        list_extractors: Vec<Arc<dyn PropertyListExtractor>>,
        type_extractors: Vec<Arc<dyn PropertyTypeExtractor>>,
        description_extractors: Vec<Arc<dyn PropertyDescriptionExtractor>>,
        access_extractors: Vec<Arc<dyn PropertyAccessExtractor>>,
        initializable_extractors: Vec<Arc<dyn PropertyInitializableExtractor>>,
    ) -> Self {
        Self {
            list_extractors,
            type_extractors,
            description_extractors,
            access_extractors,
            initializable_extractors,
            property_name_extractors: Vec::new(),
        }
    }

    /// The constructor's `$propertyNameExtractors` argument.
    #[must_use]
    pub fn with_property_name_extractors(
        mut self,
        property_name_extractors: Vec<Arc<dyn PropertyNameExtractor>>,
    ) -> Self {
        self.property_name_extractors = property_name_extractors;
        self
    }
}

/// `extract()`: the first answer of the extractors.
pub(crate) fn first<E: ?Sized, T>(
    extractors: &[Arc<E>],
    ask: impl Fn(&E) -> Result<Option<T>, Exception>,
) -> Result<Option<T>, Exception> {
    for extractor in extractors {
        if let Some(value) = ask(extractor)? {
            return Ok(Some(value));
        }
    }

    Ok(None)
}

impl PropertyNameExtractor for PropertyInfoExtractor {
    fn get_property_name(
        &self,
        class: &str,
        method: &str,
        context: &Context,
    ) -> Result<Option<String>, Exception> {
        first(&self.property_name_extractors, |e| {
            e.get_property_name(class, method, context)
        })
    }
}

impl PropertyListExtractor for PropertyInfoExtractor {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        first(&self.list_extractors, |e| e.get_properties(class, context))
    }
}

impl PropertyDescriptionExtractor for PropertyInfoExtractor {
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.description_extractors
            .iter()
            .find_map(|e| e.get_short_description(class, property, context))
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Option<String> {
        self.description_extractors
            .iter()
            .find_map(|e| e.get_long_description(class, property, context))
    }
}

impl PropertyTypeExtractor for PropertyInfoExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, Exception> {
        first(&self.type_extractors, |e| {
            e.get_type(class, property, context)
        })
    }
}

impl PropertyAccessExtractor for PropertyInfoExtractor {
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception> {
        first(&self.access_extractors, |e| {
            e.is_readable(class, property, context)
        })
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<bool>, Exception> {
        first(&self.access_extractors, |e| {
            e.is_writable(class, property, context)
        })
    }
}

impl PropertyInitializableExtractor for PropertyInfoExtractor {
    fn is_initializable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        self.initializable_extractors
            .iter()
            .find_map(|e| e.is_initializable(class, property, context))
    }
}

//! The Mapping namespace of symfony/json-streamer: property metadata and
//! their loaders.
//!
//! A loader gives `array<string, PropertyMetadata>`, the metadata by
//! streamed name: here a list of pairs whose keys follow PHP's array keys
//! (`"12"` is the int key 12) and stay unique ([`Metadata::set`]).
//!
//! Upstream: none

pub mod generic_type_property_metadata_loader;
pub mod property_metadata;
pub mod property_metadata_loader;
pub mod property_metadata_loader_interface;
pub mod read;
pub mod write;

pub use generic_type_property_metadata_loader::GenericTypePropertyMetadataLoader;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::reflection::PropertyInfo;
pub use property_metadata::{PropertyMetadata, ValueTransformerRef};
pub use property_metadata_loader::PropertyMetadataLoader;
pub use property_metadata_loader_interface::{Context, Metadata, PropertyMetadataLoaderInterface};
use symfony_type_info::class_table;

use crate::attribute::{self, ValueTransformer};
use crate::transformer::PropertyValueTransformerInterface;
use crate::transformers::{Transformer, Transformers};
use crate::{Error, Result};

const PROPERTY_VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\PropertyValueTransformerInterface";
const VALUE_OBJECT_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\ValueObjectTransformerInterface";

/// `new \ReflectionProperty($className, $name)`, a `RuntimeException`
/// when it fails.
pub(crate) fn reflection_property(class_name: &str, name: &str) -> Result<PropertyInfo> {
    let Some(entry) = class_table::get(class_name) else {
        return Err(reflection_error(format!(
            "Class \"{class_name}\" does not exist"
        )));
    };
    entry.info.get_property(name).cloned().ok_or_else(|| {
        reflection_error(format!(
            "Property {}::${name} does not exist",
            entry.info.name
        ))
    })
}

/// A `ReflectionException` rethrown as a `RuntimeException`.
pub(crate) fn reflection_error(message: String) -> Error {
    Error::runtime(message.clone())
        .with_code(-1)
        .with_previous(crate::exception::Previous::Thrown(Thrown::new(
            "ReflectionException",
            message,
            -1,
        )))
}

/// The `#[StreamedName]` and `#[ValueTransformer]` of a property.
pub(crate) fn property_attributes(
    property: &PropertyInfo,
) -> Result<(Option<String>, Option<ValueTransformer>)> {
    let attributes = symfony_php_classes::property_attributes(property);
    let name = attribute::streamed_name(&attributes)?.map(|n| n.name().to_owned());
    Ok((name, attribute::value_transformer(&attributes)?))
}

/// `getAndValidatePropertyValueTransformerService($id)`.
pub(crate) fn property_value_transformer_service(
    transformers: &dyn Transformers,
    id: &str,
) -> Result<std::sync::Arc<dyn PropertyValueTransformerInterface>> {
    if !transformers.has(id) {
        return Err(Error::invalid_argument(format!(
            "You have requested a non-existent property value transformer service \"{id}\". Did you implement \"{PROPERTY_VALUE_TRANSFORMER_INTERFACE}\"?"
        )));
    }
    match transformers.get(id) {
        Some(Transformer::Property(transformer)) => Ok(transformer),
        Some(Transformer::ValueObject(_)) => Err(Error::invalid_argument(format!(
            "\"{id}\" is a \"{VALUE_OBJECT_TRANSFORMER_INTERFACE}\" and must not be specified as a property value transformer."
        ))),
        Some(Transformer::Other(_)) | None => Err(Error::invalid_argument(format!(
            "The \"{id}\" property value transformer service does not implement \"{PROPERTY_VALUE_TRANSFORMER_INTERFACE}\"."
        ))),
    }
}

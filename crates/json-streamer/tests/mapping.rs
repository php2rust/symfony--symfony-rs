//! Tests of the Mapping namespace.
//!
//! Upstream: none

mod generic_type_property_metadata_loader_test;
mod property_metadata_loader_test;
mod read;
mod write;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use php2rs_rustfony_json_streamer::mapping::{Context, Metadata, PropertyMetadata};
use symfony_type_info::Type;
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};

/// `TypeResolver::create()`.
pub fn type_resolver() -> Arc<dyn TypeResolverInterface> {
    Arc::new(TypeResolver::create(None))
}

/// `['original_type' => $type]`.
pub fn context(ty: Type) -> Context {
    Context::new(ty)
}

/// No options.
pub fn no_options() -> PhpArray {
    PhpArray::new()
}

/// `[$name => $metadata, ...]`.
pub fn metadata(entries: Vec<(&str, PropertyMetadata)>) -> Metadata {
    let mut metadata = Metadata::default();
    for (name, value) in entries {
        metadata.set(name, value);
    }
    metadata
}

/// `array_keys($metadata)` as strings.
pub fn keys(metadata: &Metadata) -> Vec<String> {
    metadata
        .keys()
        .into_iter()
        .map(|k| match k {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        })
        .collect()
}

/// `new PropertyMetadata($name, $type, $valueTransformers)`.
pub fn property(name: &str, ty: Type) -> PropertyMetadata {
    PropertyMetadata::new(Some(name.to_owned()), ty, Vec::new())
}

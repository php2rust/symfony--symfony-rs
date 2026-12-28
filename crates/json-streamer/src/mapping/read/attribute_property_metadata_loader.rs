//! Port of symfony/json-streamer Mapping/Read/AttributePropertyMetadataLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/Read/AttributePropertyMetadataLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::reflection::Subject;
use symfony_type_info::type_resolver::TypeResolverInterface;

use crate::mapping::{
    Context, Metadata, PropertyMetadataLoaderInterface, ValueTransformerRef, property_attributes,
    property_value_transformer_service, reflection_property,
};
use crate::transformers::Transformers;
use crate::{Error, Result};

/// The streamed names (`#[StreamedName]`) and the stream-to-native value
/// transformers (`#[ValueTransformer]`) of the decorated loader's
/// properties; a transformed property gets the transformer's type.
pub struct AttributePropertyMetadataLoader {
    decorated: Arc<dyn PropertyMetadataLoaderInterface>,
    transformers: Arc<dyn Transformers>,
    type_resolver: Arc<dyn TypeResolverInterface>,
}

impl AttributePropertyMetadataLoader {
    /// `new AttributePropertyMetadataLoader($decorated, $transformers,
    /// $typeResolver)`.
    pub fn new(
        decorated: Arc<dyn PropertyMetadataLoaderInterface>,
        transformers: Arc<dyn Transformers>,
        type_resolver: Arc<dyn TypeResolverInterface>,
    ) -> Self {
        Self {
            decorated,
            transformers,
            type_resolver,
        }
    }
}

impl PropertyMetadataLoaderInterface for AttributePropertyMetadataLoader {
    fn load(&self, class_name: &str, options: &PhpArray, context: &Context) -> Result<Metadata> {
        let initial_result = self.decorated.load(class_name, options, context)?;
        let mut result = Metadata::default();
        for (initial_streamed_name, initial_metadata) in initial_result {
            let Some(initial_name) = initial_metadata
                .name()
                .filter(|n| !n.is_empty() && *n != "0")
            else {
                continue;
            };
            let property = reflection_property(class_name, initial_name)?;
            let (name, value_transformer) = property_attributes(&property)?;
            let streamed_name = name.map_or_else(|| initial_streamed_name.clone(), Into::into);
            let Some(value_transformer) = value_transformer
                .as_ref()
                .and_then(|v| v.stream_to_native())
                .cloned()
            else {
                result.set(streamed_name, initial_metadata);
                continue;
            };
            match value_transformer {
                ValueTransformerRef::Service(ref id) => {
                    let service = property_value_transformer_service(&*self.transformers, id)?;
                    result.set(
                        streamed_name,
                        initial_metadata
                            .with_type(service.stream_value_type())
                            .with_additional_value_transformer(value_transformer.clone())?,
                    );
                }
                ValueTransformerRef::Closure(ref closure) => {
                    let function = closure.reflection();
                    let Some(parameter) = function.info().parameters.first() else {
                        return Err(Error::invalid_argument(format!(
                            "\"{}\" property's streamToNative callable has no parameter.",
                            key_string(&initial_streamed_name)
                        )));
                    };
                    let ty = self
                        .type_resolver
                        .resolve(
                            &Subject::Parameter {
                                function,
                                parameter,
                            },
                            None,
                        )
                        .map_err(|e| {
                            Error::from(e).cannot_resolve(&format!(
                            "the type of \"{class_name}::${}\" from its streamToNative callable",
                            initial_metadata.name().unwrap_or_default()
                        ))
                        })?;
                    result.set(
                        streamed_name,
                        initial_metadata
                            .with_type(ty)
                            .with_additional_value_transformer(value_transformer.clone())?,
                    );
                }
            }
        }
        Ok(result)
    }
}

/// A key as PHP prints it.
fn key_string(key: &php2rs_compatibility_tools::value::Key) -> String {
    match key {
        php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
        php2rs_compatibility_tools::value::Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

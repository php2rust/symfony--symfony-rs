//! Port of Symfony\Component\Serializer\Normalizer\ArrayDenormalizer.php:
//! denormalizes an array into an array of objects (`Foo[]`) through the
//! denormalizer it is given.
//!
//! The legacy property-info `Type` branch is not ported: symfony-rs has
//! only the type-info `Type`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/ArrayDenormalizer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_property_info::TypeValue;
use symfony_type_info::{Type, TypeIdentifier};

use super::abstract_normalizer::{OBJECT_TO_POPULATE, has_enough_errors};
use super::{
    DenormalizerAwareInterface, DenormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::exception::Error;
use crate::php::{self, ArrayExt};
use crate::{Context, Link, LinkSlot, Result, SerializerComponent};

/// `ArrayDenormalizer`.
#[derive(Debug, Default)]
pub struct ArrayDenormalizer {
    denormalizer: LinkSlot,
}

impl ArrayDenormalizer {
    /// `new ArrayDenormalizer()`.
    pub const fn new() -> Self {
        Self {
            denormalizer: LinkSlot::new(),
        }
    }
}

/// `$context[$key]` when it is a `Type`.
fn context_type(context: &Context, key: &str) -> Option<Type> {
    match context.get_str(key) {
        Some(Value::Object(object)) => object.downcast_ref::<TypeValue>().map(|t| t.0.clone()),
        _ => None,
    }
}

/// `while ($type instanceof WrappingTypeInterface) $type = $type->getWrappedType();`
fn unwrapped(ty: &Type) -> &Type {
    let mut ty = ty;
    while let Some(wrapped) = ty.get_wrapped_type() {
        ty = wrapped;
    }
    ty
}

/// `validateKeyType($typeIdentifiers, $key, $path)`.
fn validate_key_type(type_identifiers: &[TypeIdentifier], key: &Key, path: &str) -> Result<()> {
    if type_identifiers.is_empty() {
        return Ok(());
    }
    for type_identifier in type_identifiers {
        let matches = match type_identifier {
            TypeIdentifier::Int => matches!(key, Key::Int(_)),
            TypeIdentifier::String => matches!(key, Key::Str(_)),
            TypeIdentifier::Array
            | TypeIdentifier::Bool
            | TypeIdentifier::Callable
            | TypeIdentifier::Float
            | TypeIdentifier::Iterable
            | TypeIdentifier::Null
            | TypeIdentifier::Object
            | TypeIdentifier::Resource => {
                php::is_callable(&key.to_value()) && *type_identifier == TypeIdentifier::Callable
            }
            other => {
                return Err(Error::php(Thrown::new(
                    "Error",
                    format!("Call to undefined function is_{}()", other.value()),
                    0,
                )));
            }
        };
        if matches {
            return Ok(());
        }
    }
    let names: Vec<&str> = type_identifiers.iter().map(|t| t.value()).collect();
    let key_value = key.to_value();
    Err(Error::for_unexpected_data_type(
        format!(
            "The type of the key \"{}\" must be \"{}\" (\"{}\" given).",
            crate::attribute::key_string(key),
            names.join("\", \""),
            key_value.debug_type()
        ),
        &key_value,
        &names,
        Some(path),
        true,
    ))
}

impl SupportedTypesInterface for ArrayDenormalizer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let _ = format;
        vec![("object".to_owned(), None), ("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for ArrayDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let Some(denormalizer_component) = self.denormalizer.get() else {
            return Err(Error::bad_method_call(
                "Please set a denormalizer before calling denormalize()!",
            ));
        };
        let Some(denormalizer) = denormalizer_component.as_denormalizer() else {
            return Err(Error::bad_method_call(
                "Please set a denormalizer before calling denormalize()!",
            ));
        };
        let path = php::non_null(context, "deserialization_path")
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned());
        let Value::Array(data) = data else {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Data expected to be \"{ty}\", \"{}\" given.",
                    data.debug_type()
                ),
                &data,
                &["array"],
                path.as_deref(),
                false,
            ));
        };
        let Some(item_type) = ty.strip_suffix("[]") else {
            return Err(Error::invalid_argument(format!("Unsupported class: {ty}")));
        };

        let mut type_identifiers: Vec<TypeIdentifier> = Vec::new();
        if let Some(key_type) = context_type(context, "key_type") {
            let key_type = unwrapped(&key_type);
            let key_types: Vec<Type> = match key_type.as_union() {
                Some(union) => union.get_types().to_vec(),
                None => vec![key_type.clone()],
            };
            for t in &key_types {
                let t = unwrapped(t);
                match t {
                    Type::Builtin(builtin)
                        if builtin.get_type_identifier() != TypeIdentifier::Mixed =>
                    {
                        type_identifiers.push(builtin.get_type_identifier());
                    }
                    _ => {
                        type_identifiers.clear();
                        break;
                    }
                }
            }
        }

        let mut context = context.clone();
        if let Some(value_type) = context_type(&context, "value_type")
            && let Some(collection) = value_type.as_collection()
        {
            context.insert(
                "key_type",
                Value::new_object(TypeValue(collection.get_collection_key_type())),
            );
            context.insert(
                "value_type",
                Value::new_object(TypeValue(collection.get_collection_value_type())),
            );
        }

        let objects_to_populate = match context.get_str(OBJECT_TO_POPULATE) {
            Some(Value::Array(objects)) => {
                let objects = objects.clone();
                context.unset(OBJECT_TO_POPULATE);
                if objects.is_list() {
                    // positions are not identities, the payload can list different items
                    PhpArray::new()
                } else {
                    objects
                }
            }
            _ => PhpArray::new(),
        };

        let mut result = PhpArray::new();
        for (key, value) in data.iter() {
            if has_enough_errors(&context) {
                // the errors collected so far are reported without denormalizing the remaining items
                break;
            }
            let mut sub_context = context.clone();
            let key_text = crate::attribute::key_string(key);
            let element_path = match path.as_deref() {
                Some(path) if !path.is_empty() && path != "0" => format!("{path}[{key_text}]"),
                _ => format!("[{key_text}]"),
            };
            sub_context.insert("deserialization_path", Value::from(element_path.as_str()));
            if let Some(object) = objects_to_populate.get(key)
                && matches!(object, Value::Object(_) | Value::Array(_))
            {
                sub_context.insert(OBJECT_TO_POPULATE, object.clone());
            }
            validate_key_type(&type_identifiers, key, &element_path)?;
            let item = denormalizer.denormalize(value.clone(), item_type, format, &sub_context)?;
            result.insert(key.clone(), item);
        }
        Ok(Value::Array(result))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let denormalizer_component = self.denormalizer.get();
        let Some(denormalizer) = denormalizer_component
            .as_ref()
            .and_then(|c| c.as_denormalizer())
        else {
            return Err(Error::bad_method_call(
                "The nested denormalizer needs to be set to allow \"Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer::supportsDenormalization()\" to be used.",
            ));
        };
        let (Some(item_type), Value::Array(data)) = (ty.strip_suffix("[]"), data) else {
            return Ok(false);
        };
        match data.values().next() {
            Some(item) => denormalizer.supports_denormalization(item, item_type, format, context),
            None => Ok(true),
        }
    }
}

impl DenormalizerAwareInterface for ArrayDenormalizer {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.denormalizer.set(denormalizer);
    }
}

impl SerializerComponent for ArrayDenormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer".to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        Some(self)
    }
}

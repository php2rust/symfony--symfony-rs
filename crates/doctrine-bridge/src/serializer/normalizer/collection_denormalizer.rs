//! Port of Symfony\Bridge\Doctrine\Serializer\Normalizer\CollectionDenormalizer:
//! denormalizes arrays into Doctrine collections.
//!
//! The element type is read from the `value_type` context entry: elements
//! that already have it, as the `Serializer` passes them, are kept as is,
//! and the other ones are denormalized into it.
//!
//! A collection class is one of the class table that symfony-serializer
//! can create (`symfony_serializer::php::register_class`);
//! [`CollectionDenormalizer::new`] declares `ArrayCollection` and its
//! interfaces when nothing did before.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Serializer/Normalizer/CollectionDenormalizer.php

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, ParameterKind,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use php2rust_doctrine_collections::object::{ARRAY_COLLECTION, ArrayCollectionObject};
use symfony_property_info::TypeValue;
use symfony_serializer::normalizer::abstract_normalizer::OBJECT_TO_POPULATE;
use symfony_serializer::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Error, Link, LinkSlot, Result, SerializerComponent, php};
use symfony_type_info::{Identifier, Type, TypeIdentifier, class_table};

/// `Doctrine\Common\Collections\Collection`.
const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";

/// `CollectionDenormalizer`.
#[derive(Debug)]
pub struct CollectionDenormalizer {
    /// The collection class built when the target type is an interface.
    collection_class: String,
    denormalizer: LinkSlot,
}

impl CollectionDenormalizer {
    /// `CollectionDenormalizer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Serializer\\Normalizer\\CollectionDenormalizer";

    /// `new CollectionDenormalizer()`: builds an `ArrayCollection` when the
    /// target type is an interface.
    #[must_use]
    pub fn new() -> Self {
        declare_collections();
        Self {
            collection_class: ARRAY_COLLECTION.to_owned(),
            denormalizer: LinkSlot::new(),
        }
    }

    /// `new CollectionDenormalizer($collectionClass)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a class that is not a `Collection`.
    pub fn with_collection_class(collection_class: &str) -> Result<Self> {
        let this = Self::new();
        if !php::is_a(collection_class, COLLECTION) {
            return Err(Error::invalid_argument(format!(
                "The collection class \"{collection_class}\" must implement \"{COLLECTION}\"."
            )));
        }
        Ok(Self {
            collection_class: collection_class.trim_start_matches('\\').to_owned(),
            ..this
        })
    }

    /// `resolveCollectionClass($type)`.
    fn resolve_collection_class<'a>(&'a self, ty: &'a str) -> &'a str {
        if php::class_exists(ty) && is_instantiable_collection(ty) {
            ty
        } else {
            &self.collection_class
        }
    }

    /// An element that is not of `value_type` yet.
    fn denormalize_element(
        &self,
        element: &Element<'_>,
        value_type: &Type,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let Some(element_class) = element_class(value_type) else {
            let name = value_type.to_string();
            return Err(Error::for_unexpected_data_type(
                format!(
                    "The type of the element \"{}\" must be \"{name}\" (\"{}\" given).",
                    key_string(element.key),
                    element.value.debug_type()
                ),
                element.value,
                &[&name],
                Some(&element.path),
                false,
            ));
        };

        let component = self.denormalizer.get();
        let Some(denormalizer) = component.as_ref().and_then(|c| c.as_denormalizer()) else {
            return Err(Error::bad_method_call(
                "Please set a denormalizer before calling denormalize()!",
            ));
        };

        let mut child_context = context.clone();
        child_context.insert("deserialization_path", Value::from(element.path.as_str()));
        child_context.remove(&Key::from(OBJECT_TO_POPULATE));
        denormalizer.denormalize(element.value.clone(), element_class, format, &child_context)
    }
}

impl Default for CollectionDenormalizer {
    fn default() -> Self {
        Self::new()
    }
}

/// An element of the data with its path.
struct Element<'a> {
    key: &'a Key,
    value: &'a Value,
    path: String,
}

/// Declares `ArrayCollection` and its interfaces, as PHP's autoloader
/// finds them; an application's own declarations stay.
fn declare_collections() {
    let name = |short: &str| format!("Doctrine\\Common\\Collections\\{short}");
    for (interface, parents) in [
        (
            name("ReadableCollection"),
            vec!["Countable".to_owned(), "IteratorAggregate".to_owned()],
        ),
        (name("Selectable"), Vec::new()),
        (
            COLLECTION.to_owned(),
            vec![name("ReadableCollection"), "ArrayAccess".to_owned()],
        ),
    ] {
        if !class_table::exists(&interface) {
            let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
            class_table::declare_interface(&interface, &parents);
        }
    }
    if !class_table::exists(ARRAY_COLLECTION) {
        let mut constructor = MethodInfo::new("__construct").parameter(
            ParameterInfo::new("elements")
                .typed("array")
                .optional(Value::Array(PhpArray::new())),
        );
        ARRAY_COLLECTION.clone_into(&mut constructor.class);
        let info = ClassInfo::new(ARRAY_COLLECTION)
            .implements(COLLECTION)
            .implements(&name("Selectable"))
            .implements("Stringable")
            .method(constructor);
        class_table::declare_class(info);
    }
}

/// `new $collectionClass()`.
fn new_collection(class: &str) -> Result<Object> {
    let class = class.trim_start_matches('\\');
    if class.eq_ignore_ascii_case(ARRAY_COLLECTION) {
        return Ok(ArrayCollectionObject::new(PhpArray::new()));
    }
    php::new_instance(class).map_err(Error::php)
}

/// `isInstantiableCollection($class)`: whether the class can be created
/// without arguments, so elements can be added to it.
fn is_instantiable_collection(class: &str) -> bool {
    php::is_instantiable(class)
        && php::class_info(class).is_none_or(|info| {
            info.constructor().is_none_or(|constructor| {
                constructor.parameters.iter().all(|parameter| {
                    matches!(
                        parameter.kind,
                        ParameterKind::Optional | ParameterKind::Variadic
                    )
                })
            })
        })
}

/// `$context[$key]` when it is a `Type`.
fn context_type(context: &Context, key: &str) -> Option<Type> {
    context
        .get(&Key::from(key))?
        .as_object()?
        .downcast_ref::<TypeValue>()
        .map(|ty| ty.0.clone())
}

/// `getElementClass($valueType)`.
fn element_class(value_type: &Type) -> Option<&str> {
    // elements that are collections themselves are built before they reach this denormalizer
    if value_type.as_collection().is_some() {
        return None;
    }
    let mut ty = value_type;
    while let Some(wrapped) = ty.get_wrapped_type() {
        ty = wrapped;
    }
    ty.get_class_name()
}

/// `getKeyTypeIdentifiers($keyType)`.
fn key_type_identifiers(key_type: Option<&Type>) -> Vec<TypeIdentifier> {
    let Some(key_type) = key_type else {
        return Vec::new();
    };
    let types = key_type.as_union().map_or_else(
        || vec![key_type.clone()],
        |union| union.get_types().to_vec(),
    );
    // only int and string keys can be validated this way, any other key type is left as is
    types
        .iter()
        .filter_map(|ty| match ty {
            Type::Builtin(builtin) => Some(builtin.get_type_identifier()),
            _ => None,
        })
        .filter(|identifier| matches!(identifier, TypeIdentifier::Int | TypeIdentifier::String))
        .collect()
}

/// `validateKeyType($typeIdentifiers, $key, $path)`.
fn validate_key_type(type_identifiers: &[TypeIdentifier], key: &Key, path: &str) -> Result<()> {
    let identifier = match key {
        Key::Int(_) => TypeIdentifier::Int,
        Key::Str(_) => TypeIdentifier::String,
    };
    if type_identifiers.is_empty() || type_identifiers.contains(&identifier) {
        return Ok(());
    }

    let names: Vec<&str> = type_identifiers.iter().map(|t| t.value()).collect();
    let key_value = key.to_value();
    Err(Error::for_unexpected_data_type(
        format!(
            "The type of the key \"{}\" must be \"{}\" (\"{}\" given).",
            key_string(key),
            names.join("\", \""),
            key_value.debug_type()
        ),
        &key_value,
        &names,
        Some(path),
        true,
    ))
}

/// An array key in a string.
fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

impl SupportedTypesInterface for CollectionDenormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(COLLECTION.to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for CollectionDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let path = context
            .get(&Key::from("deserialization_path"))
            .and_then(Value::to_php_string)
            .map(|path| path.to_string_lossy().into_owned());
        let Value::Array(data) = data else {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Data expected to be \"array\", \"{}\" given.",
                    data.debug_type()
                ),
                &data,
                &["array"],
                path.as_deref(),
                false,
            ));
        };

        let value_type = context_type(context, "value_type");
        let key_type_identifiers = key_type_identifiers(context_type(context, "key_type").as_ref());
        let collection = new_collection(self.resolve_collection_class(ty))?;

        for (key, value) in data.iter() {
            let path = match path.as_deref() {
                Some(path) if !path.is_empty() && path != "0" => {
                    format!("{path}[{}]", key_string(key))
                }
                _ => format!("[{}]", key_string(key)),
            };

            validate_key_type(&key_type_identifiers, key, &path)?;

            let value = match &value_type {
                Some(value_type) if !value_type.accepts(value).map_err(Error::php)? => {
                    let element = Element { key, value, path };
                    self.denormalize_element(&element, value_type, format, context)?
                }
                _ => value.clone(),
            };

            collection
                .call_method("set", &[key.to_value(), value])
                .unwrap_or_else(|| {
                    Err(Thrown::new(
                        "Error",
                        format!("Call to undefined method {}::set()", collection.class()),
                        0,
                    ))
                })
                .map_err(Error::php)?;
        }

        Ok(Value::Object(collection))
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        // without a known element type, e.g. for "Collection|Item[]", the elements are left to the other members of the type
        if !php::is_a(ty, COLLECTION)
            || context_type(context, "value_type").is_none_or(|value_type| {
                value_type.is_identified_by(&[Identifier::Type(TypeIdentifier::Mixed)])
            })
        {
            return Ok(false);
        }

        // an interface is built from the configured collection class, a concrete class must be instantiable without arguments so that the elements can be added one by one
        Ok(if php::class_exists(ty) {
            is_instantiable_collection(ty)
        } else {
            php::is_a(&self.collection_class, ty)
        })
    }
}

impl DenormalizerAwareInterface for CollectionDenormalizer {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.denormalizer.set(denormalizer);
    }
}

impl SerializerComponent for CollectionDenormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        Some(self)
    }
}

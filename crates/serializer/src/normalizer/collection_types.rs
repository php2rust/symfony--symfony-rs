//! The collection classes and the template types of the attributes that
//! `AbstractObjectNormalizer` denormalizes: when a collection class is
//! built from its elements, when a plain array of the elements is enough,
//! and the types that stand for the templates of a generic class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/AbstractObjectNormalizer.php

use php2rs_compatibility_tools::value::reflection::{ParameterKind, Type as ReflectionType};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_property_info::TypeValue;
use symfony_type_info::ty::IsList;
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use super::abstract_normalizer::OBJECT_TO_POPULATE;
use super::abstract_object_normalizer::{AbstractObjectNormalizer, ObjectNormalizerBehavior};
use crate::exception::Error;
use crate::php::{self, ArrayExt};
use crate::{Context, Result};

/// `createArrayOfElements($type)`: the type of a plain array of the
/// elements when the type is a collection class of known elements that has
/// array keys, keeping it nullable and union members; `None` when there is
/// no collection class to build.
pub(super) fn create_array_of_elements(ty: &Type) -> Option<Type> {
    if let Type::Nullable(nullable) = ty {
        return Type::nullable(create_array_of_elements(nullable.get_wrapped_type())?).ok();
    }
    if let Some(union) = ty.as_union() {
        // a member without a collection class, e.g. "User[]", is already an array of elements and is kept as is
        let mut changed = false;
        let mut array_types: Vec<Type> = Vec::new();
        for member in union.get_types() {
            let array_type = match create_array_of_elements(member) {
                Some(array_type) => {
                    changed = true;
                    array_type
                }
                None => member.clone(),
            };
            let name = array_type.to_string();
            if !array_types.iter().any(|t| t.to_string() == name) {
                array_types.push(array_type);
            }
        }
        if !changed {
            return None;
        }
        if array_types.len() == 1 {
            return array_types.pop();
        }
        return Type::union(array_types).ok();
    }
    let collection = ty.as_collection()?;
    let value_type = collection.get_collection_value_type();
    if !is_object_container(collection.get_wrapped_type())
        || value_type.is_identified_by(&[Identifier::Type(TypeIdentifier::Mixed)])
    {
        return None;
    }
    // object keys, as in SplObjectStorage or WeakMap, cannot be the keys of an array
    Type::array(
        Some(value_type),
        Some(collection.get_collection_key_type()),
        if collection.is_list() {
            IsList::Yes
        } else {
            IsList::No
        },
    )
    .ok()
}

/// `null !== getCollectionContainerClass($type)`: the container of the
/// collection type is an object (e.g. `ArrayCollection` for
/// `ArrayCollection<int, User>`).
fn is_object_container(container: &Type) -> bool {
    let mut container = container;
    while let Some(wrapped) = container.get_wrapped_type() {
        container = wrapped;
    }
    container.is_object_type()
}

/// `acceptsArrayInType($type)`: the parameter or property accepts a plain
/// array or iterable of elements; without a type it accepts anything.
pub(super) fn accepts_array_in_type(ty: Option<&ReflectionType>) -> bool {
    let accepts = |name: &str| {
        ["array", "iterable", "mixed"]
            .iter()
            .any(|accepted| name.eq_ignore_ascii_case(accepted))
    };
    match ty {
        None => true,
        Some(ReflectionType::Named(name)) => accepts(name),
        Some(ReflectionType::Union(members)) => members
            .iter()
            .any(|member| matches!(member, ReflectionType::Named(name) if accepts(name))),
        Some(ReflectionType::Intersection(_)) => false,
    }
}

/// `acceptsArrayInConstructor($class)`: the collection class can be built
/// from an array of elements.
fn accepts_array_in_constructor(class: &str) -> bool {
    let Some(info) = php::class_info(class) else {
        return false;
    };
    // without a constructor taking the elements, the collection cannot be built from the array
    let Some((elements, others)) = info
        .constructor()
        .and_then(|constructor| constructor.parameters.split_first())
    else {
        return false;
    };
    accepts_array_in_type(elements.ty.as_ref())
        && others
            .iter()
            .all(|parameter| parameter.kind != ParameterKind::Required)
}

/// `buildCollection($class, $elements, $attribute, $format, $context,
/// $keyType, $valueType)`: the declared collection class made of its
/// denormalized elements.
///
/// A class whose constructor takes the elements is instantiated with them,
/// an interface is delegated to the denormalizer that supports it, and the
/// elements are returned as an array otherwise.
#[expect(clippy::too_many_arguments, reason = "upstream's method")]
pub(super) fn build_collection<B: ObjectNormalizerBehavior + ?Sized>(
    this: &B,
    class: Option<&str>,
    elements: Value,
    attribute: &str,
    format: Option<&str>,
    context: &Context,
    key_type: Option<&Type>,
    value_type: Option<&Type>,
) -> Result<Value> {
    let Some(class) = class else {
        return Ok(elements);
    };
    if !matches!(elements, Value::Array(_)) {
        return Ok(elements);
    }
    if php::class_exists(class)
        && php::is_a(class, "Traversable")
        && php::is_instantiable(class)
        && accepts_array_in_constructor(class)
    {
        return php::new_instance_args(class, &PhpArray::list([elements]))
            .map(Value::Object)
            .map_err(Error::php);
    }
    let serializer = this.abstract_object_normalizer().base.serializer.get();
    let Some(denormalizer) = serializer
        .as_ref()
        .and_then(|s| s.as_denormalizer())
        .filter(|_| php::interface_exists(class))
    else {
        return Ok(elements);
    };
    let mut context = this.create_child_context(context, attribute, format)?;
    // the elements are new ones, as for an array: the collection being populated is left to the write target, which diffs it with adders and removers
    context.unset(OBJECT_TO_POPULATE);
    let type_value =
        |ty: Option<&Type>| ty.map_or(Value::Null, |ty| Value::new_object(TypeValue(ty.clone())));
    context.insert("key_type", type_value(key_type));
    context.insert("value_type", type_value(value_type));
    if denormalizer.supports_denormalization(&elements, class, format, &context)? {
        denormalizer.denormalize(elements, class, format, &context)
    } else {
        Ok(elements)
    }
}

/// `findGenericType($type)`: the generic type that declares the variable
/// types of the type.
///
/// Collections are skipped: their variable types describe keys and values,
/// not templates.
pub(super) fn find_generic_type(ty: &Type) -> Option<&Type> {
    let mut ty = ty;
    loop {
        if ty.as_collection().is_some() {
            return None;
        }
        if let Type::Generic(generic) = ty {
            return generic.get_wrapped_type().is_object_type().then_some(ty);
        }
        ty = ty.get_wrapped_type()?;
    }
}

/// `replaceTemplateTypes($type, $templateTypes)`.
pub(super) fn replace_template_types(ty: &Type, template_types: &[(String, Type)]) -> Result<Type> {
    Ok(ty.map(&mut |t: Type| {
        let replacement = match &t {
            Type::Template(template) => template_types
                .iter()
                .find(|(name, _)| name == template.get_name())
                .map(|(_, ty)| ty.clone()),
            _ => None,
        };
        replacement.unwrap_or(t)
    })?)
}

/// `$context['template_types'] ?? []`.
pub(super) fn context_template_types(context: &Context) -> Vec<(String, Type)> {
    let Some(Value::Array(types)) = context.get_str("template_types") else {
        return Vec::new();
    };
    types
        .iter()
        .filter_map(|(name, ty)| match ty {
            Value::Object(object) => object
                .downcast_ref::<TypeValue>()
                .map(|ty| (crate::attribute::key_string(name), ty.0.clone())),
            _ => None,
        })
        .collect()
}

impl AbstractObjectNormalizer {
    /// `getTemplateTypes($mappedClass, $genericType)`: the variable types
    /// of a generic type by the names of the templates of the mapped class.
    ///
    /// The variable types are given for the templates of the generic
    /// class. A mapped child class can give them other names in its
    /// `@extends` and `@implements` tags. Templates that have no variable
    /// type are left as is, so that they fall back to their bound.
    pub(super) fn get_template_types(
        &self,
        mapped_class: &str,
        generic_type: Option<&Type>,
    ) -> Result<Vec<(String, Type)>> {
        let Some(Type::Generic(generic)) = generic_type else {
            return Ok(Vec::new());
        };
        let variable_types = generic.get_variable_types();
        let Some(generic_class) = generic.get_wrapped_type().get_class_name() else {
            return Ok(Vec::new());
        };
        if variable_types.is_empty() || !php::is_a(mapped_class, generic_class) {
            return Ok(Vec::new());
        }
        let inherited = self
            .type_context_factory
            .create_from_class_name(mapped_class, Some(generic_class))?;
        let declared = self
            .type_context_factory
            .create_from_class_name(generic_class, None)?;
        let mut template_types: Vec<(String, Type)> = Vec::new();
        for ((template, _), variable_type) in declared.templates.iter().zip(variable_types) {
            let mapped_template = match inherited.inherited_template_type(template) {
                None => template.as_str(),
                Some(Type::Template(mapped)) => mapped.get_name(),
                Some(_) => continue,
            };
            if !template_types
                .iter()
                .any(|(name, _)| name == mapped_template)
            {
                template_types.push((mapped_template.to_owned(), variable_type.clone()));
            }
        }
        Ok(template_types)
    }
}

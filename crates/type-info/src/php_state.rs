//! The properties PHP's type objects hold, for an exporter
//! (symfony/var-exporter): [`Type::php_properties`] reads them, with the
//! class that declares each one, and [`Type::from_php_properties`] makes
//! the type again.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};

use crate::ty::{
    ArrayShapeType, BackedEnumType, BuiltinType, CollectionType, EnumType, GenericType,
    IntersectionType, IsList, NullableType, ObjectShapeType, ObjectType, TemplateType, UnionType,
};
use crate::{Exception, ShapeItem, Type, TypeIdentifier, TypeValue};

const TYPE_IDENTIFIER: &str = "Symfony\\Component\\TypeInfo\\TypeIdentifier";
const NAMESPACE: &str = "Symfony\\Component\\TypeInfo\\Type\\";

/// A property: the short name of the class that declares it, its name and
/// its value.
type Property = (&'static str, &'static str, Value);

/// The case of `TypeIdentifier`.
fn case(identifier: TypeIdentifier) -> Value {
    let value = identifier.value();
    let case: Object = Arc::new(EnumCase::new(
        TYPE_IDENTIFIER,
        value.to_ascii_uppercase(),
        Some(Value::from(value)),
    ));
    Value::Object(case)
}

fn object(ty: &Type) -> Value {
    TypeValue(ty.clone()).value()
}

fn list(types: &[Type]) -> Value {
    Value::Array(PhpArray::list(types.iter().map(object)))
}

pub(crate) fn shape(items: &[(Key, ShapeItem)]) -> Value {
    let mut shape = PhpArray::new();
    for (key, item) in items {
        let item = php_array!["type" => object(&item.ty), "optional" => item.optional];
        shape.insert(key.clone(), Value::Array(item));
    }
    Value::Array(shape)
}

fn optional(ty: Option<&Type>) -> Value {
    ty.map_or(Value::Null, object)
}

fn collection(ty: &CollectionType) -> [Property; 2] {
    [
        ("CollectionType", "type", object(ty.get_wrapped_type())),
        ("CollectionType", "isList", Value::Bool(ty.is_list())),
    ]
}

impl TypeIdentifier {
    /// The enum's class.
    pub const CLASS: &'static str = TYPE_IDENTIFIER;

    /// The case `$name` as a PHP value.
    #[must_use]
    pub fn php_case(name: &str) -> Option<Value> {
        let identifier = Self::try_from_value(&name.to_ascii_lowercase())?;
        let value = case(identifier);
        (name == name.to_ascii_uppercase()).then_some(value)
    }
}

impl Type {
    /// The names of the type classes.
    pub const PHP_CLASSES: [&'static str; 12] = [
        "Symfony\\Component\\TypeInfo\\Type\\ArrayShapeType",
        "Symfony\\Component\\TypeInfo\\Type\\BackedEnumType",
        "Symfony\\Component\\TypeInfo\\Type\\BuiltinType",
        "Symfony\\Component\\TypeInfo\\Type\\CollectionType",
        "Symfony\\Component\\TypeInfo\\Type\\EnumType",
        "Symfony\\Component\\TypeInfo\\Type\\GenericType",
        "Symfony\\Component\\TypeInfo\\Type\\IntersectionType",
        "Symfony\\Component\\TypeInfo\\Type\\NullableType",
        "Symfony\\Component\\TypeInfo\\Type\\ObjectShapeType",
        "Symfony\\Component\\TypeInfo\\Type\\ObjectType",
        "Symfony\\Component\\TypeInfo\\Type\\TemplateType",
        "Symfony\\Component\\TypeInfo\\Type\\UnionType",
    ];

    /// The properties of the PHP object: the class that declares it (its
    /// scope), the name and the value (a type is a [`TypeValue`]).
    pub fn php_properties(&self) -> Vec<(String, &'static str, Value)> {
        let properties: Vec<Property> = match self {
            Self::Builtin(ty) => vec![(
                "BuiltinType",
                "typeIdentifier",
                case(ty.get_type_identifier()),
            )],
            Self::Object(ty) => vec![("ObjectType", "className", ty.get_class_name().into())],
            Self::Enum(ty) => vec![("ObjectType", "className", ty.get_class_name().into())],
            Self::BackedEnum(ty) => vec![
                (
                    "BackedEnumType",
                    "backingType",
                    object(&Self::Builtin(ty.get_backing_type())),
                ),
                ("ObjectType", "className", ty.get_class_name().into()),
            ],
            Self::ObjectShape(ty) => vec![("ObjectShapeType", "shape", shape(ty.get_shape()))],
            Self::Generic(ty) => vec![
                (
                    "GenericType",
                    "variableTypes",
                    list(ty.get_variable_types()),
                ),
                ("GenericType", "type", object(ty.get_wrapped_type())),
            ],
            Self::Collection(ty) => collection(ty).into(),
            Self::ArrayShape(ty) => {
                let mut properties = vec![
                    ("ArrayShapeType", "shape", shape(ty.get_shape())),
                    (
                        "ArrayShapeType",
                        "extraKeyType",
                        optional(ty.get_extra_key_type()),
                    ),
                    (
                        "ArrayShapeType",
                        "extraValueType",
                        optional(ty.get_extra_value_type()),
                    ),
                ];
                properties.extend(collection(ty.as_collection()));
                properties
            }
            Self::Template(ty) => vec![
                ("TemplateType", "name", ty.get_name().into()),
                ("TemplateType", "bound", object(ty.get_bound())),
            ],
            Self::Union(ty) => vec![("UnionType", "types", list(ty.get_types()))],
            Self::Nullable(ty) => vec![
                ("NullableType", "type", object(ty.get_wrapped_type())),
                ("UnionType", "types", list(ty.get_types())),
            ],
            Self::Intersection(ty) => vec![("IntersectionType", "types", list(ty.get_types()))],
        };
        properties
            .into_iter()
            .map(|(scope, name, value)| (format!("{NAMESPACE}{scope}"), name, value))
            .collect()
    }

    /// The type of the class `class` with the properties that
    /// [`Self::php_properties`] gives: `property($name)` is a property's
    /// value. (`type` of an `ArrayShapeType` is not read: it follows from
    /// the shape.)
    ///
    /// # Errors
    ///
    /// `class` is not a type class, a property is missing or has another
    /// type, or what the type's constructor throws.
    pub fn from_php_properties(
        class: &str,
        property: &dyn Fn(&str) -> Option<Value>,
    ) -> Result<Self, Exception> {
        let invalid = |name: &str| {
            Exception::invalid_argument(format!(
                "The property \"${name}\" of \"{class}\" is invalid."
            ))
        };
        let ty = |name: &str| {
            property(name)
                .and_then(|value| TypeValue::of(&value).cloned())
                .ok_or_else(|| invalid(name))
        };
        let optional_type = |name: &str| match property(name) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => TypeValue::of(&value)
                .cloned()
                .map(Some)
                .ok_or_else(|| invalid(name)),
        };
        let string = |name: &str| {
            property(name)
                .and_then(|value| value.to_php_string())
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| invalid(name))
        };
        let types = |name: &str| match property(name) {
            Some(Value::Array(types)) => types
                .values()
                .map(|value| TypeValue::of(value).cloned())
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| invalid(name)),
            _ => Err(invalid(name)),
        };
        let shape = |name: &str| match property(name) {
            Some(Value::Array(shape)) => shape
                .iter()
                .map(|(key, item)| {
                    let Value::Array(item) = item else {
                        return None;
                    };
                    let ty = item.get(&Key::from("type")).and_then(TypeValue::of)?;
                    let optional = item.get(&Key::from("optional"));
                    let optional = optional.is_some_and(Value::is_truthy);
                    Some((key.clone(), ShapeItem::new(ty.clone(), optional)))
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| invalid(name)),
            _ => Err(invalid(name)),
        };
        let is_list = || IsList::from(property("isList").is_some_and(|value| value.is_truthy()));

        let short = class
            .trim_start_matches('\\')
            .strip_prefix(NAMESPACE)
            .unwrap_or_default();
        Ok(match short {
            "BuiltinType" => {
                let name = "typeIdentifier";
                let case = property(name).ok_or_else(|| invalid(name))?;
                let value = case
                    .as_object()
                    .and_then(|case| case.downcast_ref::<EnumCase>())
                    .map(|case| case.name().to_ascii_lowercase())
                    .ok_or_else(|| invalid(name))?;
                let identifier =
                    TypeIdentifier::try_from_value(&value).ok_or_else(|| invalid(name))?;
                Self::Builtin(BuiltinType::new(identifier))
            }
            "ObjectType" => Self::Object(ObjectType::new(string("className")?)),
            "EnumType" => Self::Enum(EnumType::new(string("className")?)),
            "BackedEnumType" => {
                let Self::Builtin(backing_type) = ty("backingType")? else {
                    return Err(invalid("backingType"));
                };
                Self::BackedEnum(BackedEnumType::new(string("className")?, backing_type)?)
            }
            "ObjectShapeType" => Self::ObjectShape(ObjectShapeType::new(shape("shape")?)),
            "GenericType" => Self::Generic(GenericType::new(ty("type")?, types("variableTypes")?)?),
            "CollectionType" => Self::Collection(CollectionType::new(ty("type")?, is_list())?),
            "ArrayShapeType" => Self::ArrayShape(ArrayShapeType::with_list(
                shape("shape")?,
                optional_type("extraKeyType")?,
                optional_type("extraValueType")?,
                is_list(),
            )?),
            "TemplateType" => Self::Template(TemplateType::new(string("name")?, ty("bound")?)),
            "UnionType" => Self::Union(UnionType::new(types("types")?)?),
            "NullableType" => Self::Nullable(NullableType::new(ty("type")?)?),
            "IntersectionType" => Self::Intersection(IntersectionType::new(types("types")?)?),
            _ => {
                return Err(Exception::invalid_argument(format!(
                    "\"{class}\" is not a type class."
                )));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(ty: &Type) -> Result<Type, Exception> {
        let properties = ty.php_properties();
        let property = |name: &str| {
            properties
                .iter()
                .find(|(_, n, _)| *n == name)
                .map(|(_, _, value)| value.clone())
        };
        assert!(Type::PHP_CLASSES.contains(&ty.php_class()));
        Type::from_php_properties(ty.php_class(), &property)
    }

    #[test]
    fn every_type_is_made_again_from_its_properties() -> Result<(), Exception> {
        let object = Type::Object(ObjectType::new("stdClass"));
        let int_list = Type::list(Some(Type::int()))?;
        let item = |ty: Type, optional| ShapeItem::new(ty, optional);
        let types = [
            Type::int(),
            object.clone(),
            Type::Enum(EnumType::new("Suit")),
            Type::BackedEnum(BackedEnumType::new(
                "Suit",
                BuiltinType::new(TypeIdentifier::String),
            )?),
            Type::ObjectShape(ObjectShapeType::new(vec![(
                Key::from("a"),
                item(Type::int(), true),
            )])),
            Type::Generic(GenericType::new(object.clone(), vec![Type::string()])?),
            int_list.clone(),
            Type::ArrayShape(ArrayShapeType::new(
                vec![(Key::from("a"), item(int_list, false))],
                Some(Type::string()),
                Some(Type::int()),
            )?),
            Type::Template(TemplateType::new("T", object)),
            Type::Union(UnionType::new(vec![Type::int(), Type::string()])?),
            Type::Nullable(NullableType::new(Type::int())?),
            Type::Intersection(IntersectionType::new(vec![
                Type::Object(ObjectType::new("Countable")),
                Type::Object(ObjectType::new("Traversable")),
            ])?),
        ];
        for ty in types {
            assert_eq!(ty, round_trip(&ty)?);
        }
        Ok(())
    }
}

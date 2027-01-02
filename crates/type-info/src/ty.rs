//! Port of Symfony\Component\TypeInfo\Type.php, TypeFactoryTrait.php and
//! the composite and wrapping type interfaces.
//!
//! PHP's class hierarchy of types is the [`Type`] enum: one variant per
//! final class. `$type instanceof ObjectType` is
//! [`Type::is_object_type`] (enums are object types),
//! `instanceof CollectionType` is [`Type::as_collection`] (array shapes
//! are collections), `instanceof UnionType` is [`Type::as_union`]
//! (nullable types are unions), `instanceof WrappingTypeInterface` is
//! [`Type::get_wrapped_type`] and `instanceof CompositeTypeInterface` is
//! [`Type::is_composite`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type.php TypeFactoryTrait.php Type/CompositeTypeInterface.php Type/WrappingTypeInterface.php

mod array_shape_type;
mod backed_enum_type;
mod builtin_type;
pub(crate) mod by_name;
mod collection_type;
mod enum_type;
mod generic_type;
mod intersection_type;
mod mapping;
mod mismatches;
mod nullable_type;
mod object_shape_type;
mod object_type;
mod template_type;
mod union_type;

use std::collections::HashSet;
use std::convert::Infallible;
use std::fmt;

pub use array_shape_type::ArrayShapeType;
pub use backed_enum_type::BackedEnumType;
pub use builtin_type::BuiltinType;
pub use collection_type::{CollectionType, IsList};
pub use enum_type::EnumType;
pub use generic_type::GenericType;
pub use intersection_type::IntersectionType;
pub use nullable_type::NullableType;
pub use object_shape_type::ObjectShapeType;
pub use object_type::ObjectType;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, Thrown, Value, stream};
pub use template_type::TemplateType;
pub use union_type::UnionType;

use crate::{Exception, TypeIdentifier, class_table, php};

/// A type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Builtin(BuiltinType),
    Object(ObjectType),
    Enum(EnumType),
    BackedEnum(BackedEnumType),
    ObjectShape(ObjectShapeType),
    Generic(GenericType),
    Collection(CollectionType),
    ArrayShape(ArrayShapeType),
    Template(TemplateType),
    Union(UnionType),
    Nullable(NullableType),
    Intersection(IntersectionType),
}

/// An argument of `isIdentifiedBy()`: a `TypeIdentifier` or a string (a
/// builtin type's name or a class name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identifier<'a> {
    Type(TypeIdentifier),
    Name(&'a str),
}

impl From<TypeIdentifier> for Identifier<'_> {
    fn from(identifier: TypeIdentifier) -> Self {
        Self::Type(identifier)
    }
}

impl<'a> From<&'a str> for Identifier<'a> {
    fn from(name: &'a str) -> Self {
        Self::Name(name)
    }
}

/// The parts `traverse()` goes into: its `$traverseComposite` and
/// `$traverseWrapped` arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Traversal {
    /// `traverse()`: composed parts, else the wrapped type.
    #[default]
    All,
    /// `traverse(true, false)`: composed parts only.
    Composite,
    /// `traverse(false)`: the wrapped type only.
    Wrapped,
    /// `traverse(false, false)`: the type itself.
    None,
}

/// A shape entry: `['type' => $type, 'optional' => $optional]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShapeItem {
    pub ty: Type,
    pub optional: bool,
}

impl ShapeItem {
    pub const fn new(ty: Type, optional: bool) -> Self {
        Self { ty, optional }
    }
}

/// A bare type in a shape: a required entry.
impl From<Type> for ShapeItem {
    fn from(ty: Type) -> Self {
        Self::new(ty, false)
    }
}

/// `array_values(array_unique($types))`: the first of the types with the
/// same string form.
pub(crate) fn unique(types: Vec<Type>) -> Vec<Type> {
    let mut seen = HashSet::new();
    types
        .into_iter()
        .filter(|t| seen.insert(t.to_string()))
        .collect()
}

/// The first of the types that are equal in structure, not only in their
/// string form, sorted by string form.
pub(crate) fn sort_unique(types: Vec<Type>) -> Vec<Type> {
    let mut types = without_equal(types);
    types.sort_by_cached_key(ToString::to_string);
    types
}

/// The first of the types that are equal (`in_array($type, $types)`).
pub(crate) fn without_equal(types: Vec<Type>) -> Vec<Type> {
    let mut unique = Vec::with_capacity(types.len());
    for ty in types {
        if !unique.contains(&ty) {
            unique.push(ty);
        }
    }
    unique
}

/// `Type::accepts()` as the base class has it, for a wrapping type
/// without its own (generic) and as `parent::accepts()`.
pub(crate) fn base_accepts(this: &Type, value: &Value) -> Result<bool, Thrown> {
    fn specification(t: &Type, value: &Value) -> Result<bool, Thrown> {
        if let Some(wrapped) = t.get_wrapped_type() {
            return wrapped.satisfied(&mut |x| specification(x, value));
        }
        if t.is_composite() {
            return t.composed_satisfied(&mut |x| specification(x, value));
        }
        t.accepts(value)
    }
    this.satisfied(&mut |t| specification(t, value))
}

impl Type {
    /// The PHP class of the type.
    pub const fn php_class(&self) -> &'static str {
        match self {
            Self::Builtin(_) => "Symfony\\Component\\TypeInfo\\Type\\BuiltinType",
            Self::Object(_) => "Symfony\\Component\\TypeInfo\\Type\\ObjectType",
            Self::Enum(_) => "Symfony\\Component\\TypeInfo\\Type\\EnumType",
            Self::BackedEnum(_) => "Symfony\\Component\\TypeInfo\\Type\\BackedEnumType",
            Self::ObjectShape(_) => "Symfony\\Component\\TypeInfo\\Type\\ObjectShapeType",
            Self::Generic(_) => "Symfony\\Component\\TypeInfo\\Type\\GenericType",
            Self::Collection(_) => "Symfony\\Component\\TypeInfo\\Type\\CollectionType",
            Self::ArrayShape(_) => "Symfony\\Component\\TypeInfo\\Type\\ArrayShapeType",
            Self::Template(_) => "Symfony\\Component\\TypeInfo\\Type\\TemplateType",
            Self::Union(_) => "Symfony\\Component\\TypeInfo\\Type\\UnionType",
            Self::Nullable(_) => "Symfony\\Component\\TypeInfo\\Type\\NullableType",
            Self::Intersection(_) => "Symfony\\Component\\TypeInfo\\Type\\IntersectionType",
        }
    }

    /// `$type instanceof ObjectType` (an enum type is one).
    pub const fn is_object_type(&self) -> bool {
        matches!(self, Self::Object(_) | Self::Enum(_) | Self::BackedEnum(_))
    }

    /// `getClassName()` of an object type.
    pub fn get_class_name(&self) -> Option<&str> {
        match self {
            Self::Object(t) => Some(t.get_class_name()),
            Self::Enum(t) => Some(t.get_class_name()),
            Self::BackedEnum(t) => Some(t.get_class_name()),
            _ => None,
        }
    }

    /// `getTypeIdentifier()` of a builtin, object or object shape type.
    pub const fn get_type_identifier(&self) -> Option<TypeIdentifier> {
        match self {
            Self::Builtin(t) => Some(t.get_type_identifier()),
            Self::Object(_) | Self::Enum(_) | Self::BackedEnum(_) | Self::ObjectShape(_) => {
                Some(TypeIdentifier::Object)
            }
            _ => None,
        }
    }

    /// `$type instanceof CollectionType` (an array shape is one).
    pub const fn as_collection(&self) -> Option<&CollectionType> {
        match self {
            Self::Collection(t) => Some(t),
            Self::ArrayShape(t) => Some(t.as_collection()),
            _ => None,
        }
    }

    /// `$type instanceof UnionType` (a nullable type is one).
    pub const fn as_union(&self) -> Option<&UnionType> {
        match self {
            Self::Union(t) => Some(t),
            Self::Nullable(t) => Some(t.as_union()),
            _ => None,
        }
    }

    /// `$type instanceof CompositeTypeInterface`.
    pub const fn is_composite(&self) -> bool {
        matches!(
            self,
            Self::Union(_) | Self::Nullable(_) | Self::Intersection(_)
        )
    }

    /// `getTypes()` of a composite type.
    pub fn get_types(&self) -> Option<&[Self]> {
        match self {
            Self::Union(t) => Some(t.get_types()),
            Self::Nullable(t) => Some(t.get_types()),
            Self::Intersection(t) => Some(t.get_types()),
            _ => None,
        }
    }

    /// `getWrappedType()` of a wrapping type (`WrappingTypeInterface`).
    pub fn get_wrapped_type(&self) -> Option<&Self> {
        match self {
            Self::Generic(t) => Some(t.get_wrapped_type()),
            Self::Collection(t) => Some(t.get_wrapped_type()),
            Self::ArrayShape(t) => Some(t.as_collection().get_wrapped_type()),
            Self::Template(t) => Some(t.get_wrapped_type()),
            Self::Nullable(t) => Some(t.get_wrapped_type()),
            _ => None,
        }
    }

    fn satisfied<E>(
        &self,
        specification: &mut dyn FnMut(&Self) -> Result<bool, E>,
    ) -> Result<bool, E> {
        if self.get_wrapped_type().is_some() && self.wrapped_satisfied(specification)? {
            return Ok(true);
        }
        if self.is_composite() && self.composed_satisfied(specification)? {
            return Ok(true);
        }
        specification(self)
    }

    fn wrapped_satisfied<E>(
        &self,
        specification: &mut dyn FnMut(&Self) -> Result<bool, E>,
    ) -> Result<bool, E> {
        match self.get_wrapped_type() {
            Some(wrapped) => wrapped.satisfied(specification),
            None => Ok(false),
        }
    }

    fn composed_satisfied<E>(
        &self,
        specification: &mut dyn FnMut(&Self) -> Result<bool, E>,
    ) -> Result<bool, E> {
        match self {
            Self::Union(_) | Self::Nullable(_) => {
                for ty in self.get_types().unwrap_or_default() {
                    if ty.satisfied(specification)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Self::Intersection(t) => {
                for ty in t.get_types() {
                    if !ty.satisfied(specification)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// `isSatisfiedBy($specification)`: the type, or one of its wrapped
    /// or composed parts, satisfies `specification`.
    pub fn is_satisfied_by(&self, specification: &dyn Fn(&Self) -> bool) -> bool {
        self.satisfied::<Infallible>(&mut |t| Ok(specification(t)))
            .unwrap_or_else(|never| match never {})
    }

    /// `wrappedTypeIsSatisfiedBy()` of a wrapping type; false for another.
    pub fn wrapped_type_is_satisfied_by(&self, specification: &dyn Fn(&Self) -> bool) -> bool {
        self.wrapped_satisfied::<Infallible>(&mut |t| Ok(specification(t)))
            .unwrap_or_else(|never| match never {})
    }

    /// `composedTypesAreSatisfiedBy()` of a composite type (any part of a
    /// union, every part of an intersection); false for another.
    pub fn composed_types_are_satisfied_by(&self, specification: &dyn Fn(&Self) -> bool) -> bool {
        self.composed_satisfied::<Infallible>(&mut |t| Ok(specification(t)))
            .unwrap_or_else(|never| match never {})
    }

    /// `isIdentifiedBy(...$identifiers)`: the type, or one of its wrapped
    /// or composed parts, is identified by one of `identifiers`.
    pub fn is_identified_by(&self, identifiers: &[Identifier<'_>]) -> bool {
        match self {
            Self::Builtin(t) => t.is_identified_by(identifiers),
            Self::Object(t) => t.is_identified_by(identifiers),
            Self::Enum(t) => t.is_identified_by(identifiers),
            Self::BackedEnum(t) => t.is_identified_by(identifiers),
            Self::ObjectShape(_) => ObjectShapeType::is_identified_by(identifiers),
            _ => {
                let specification = |t: &Self| t.is_identified_by(identifiers);
                (self.get_wrapped_type().is_some()
                    && self.wrapped_type_is_satisfied_by(&specification))
                    || (self.is_composite() && self.composed_types_are_satisfied_by(&specification))
            }
        }
    }

    pub const fn is_nullable(&self) -> bool {
        match self {
            Self::Builtin(t) => t.is_nullable(),
            Self::Nullable(_) => true,
            _ => false,
        }
    }

    /// `accepts($value)`: the type, or one of its wrapped or composed
    /// parts, accepts `value`. Errs with what user code threw while the
    /// value was iterated.
    pub fn accepts(&self, value: &Value) -> Result<bool, Thrown> {
        match self {
            Self::Builtin(t) => Ok(t.accepts(value)),
            Self::Object(t) => Ok(t.accepts(value)),
            Self::Enum(t) => Ok(t.accepts(value)),
            Self::BackedEnum(t) => Ok(t.accepts(value)),
            Self::ObjectShape(t) => t.accepts(value),
            Self::Collection(t) => t.accepts(self, value),
            Self::ArrayShape(t) => t.accepts(value),
            Self::Union(t) => any_accepts(t.get_types(), value),
            Self::Nullable(t) => {
                Ok(matches!(value, Value::Null) || any_accepts(t.get_types(), value)?)
            }
            Self::Intersection(t) => {
                for ty in t.get_types() {
                    if !ty.accepts(value)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Self::Template(t) => t.get_bound().accepts(value),
            Self::Generic(_) => base_accepts(self, value),
        }
    }

    /// `traverse($traverseComposite, $traverseWrapped)`: the type, then
    /// its composed parts or else its wrapped type.
    pub fn traverse(&self, traversal: Traversal) -> Vec<Self> {
        let traverse_composite = matches!(traversal, Traversal::All | Traversal::Composite);
        let traverse_wrapped = matches!(traversal, Traversal::All | Traversal::Wrapped);
        let mut types = vec![self.clone()];
        if let Some(parts) = self.get_types().filter(|_| traverse_composite) {
            types.extend(parts.iter().cloned());
            return types;
        }
        if let Some(wrapped) = self.get_wrapped_type().filter(|_| traverse_wrapped) {
            types.push(wrapped.clone());
        }
        types
    }
}

fn any_accepts(types: &[Type], value: &Value) -> Result<bool, Thrown> {
    for ty in types {
        if ty.accepts(value)? {
            return Ok(true);
        }
    }
    Ok(false)
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Builtin(t) => t.fmt(f),
            Self::Object(t) => t.fmt(f),
            Self::Enum(t) => t.fmt(f),
            Self::BackedEnum(t) => t.fmt(f),
            Self::ObjectShape(t) => t.fmt(f),
            Self::Generic(t) => t.fmt(f),
            Self::Collection(t) => t.fmt(f),
            Self::ArrayShape(t) => t.fmt(f),
            Self::Template(t) => t.fmt(f),
            Self::Union(t) => t.fmt(f),
            Self::Nullable(t) => t.fmt(f),
            Self::Intersection(t) => t.fmt(f),
        }
    }
}

/// `TypeFactoryTrait`: helpers to create any type.
impl Type {
    pub const fn builtin(identifier: TypeIdentifier) -> Self {
        Self::Builtin(BuiltinType::new(identifier))
    }

    /// `builtin('int')`: `TypeIdentifier::from()` of the string.
    pub fn builtin_named(identifier: &str) -> Result<Self, crate::type_identifier::ValueError> {
        TypeIdentifier::from_value(identifier).map(Self::builtin)
    }

    pub const fn int() -> Self {
        Self::builtin(TypeIdentifier::Int)
    }

    pub const fn float() -> Self {
        Self::builtin(TypeIdentifier::Float)
    }

    pub const fn string() -> Self {
        Self::builtin(TypeIdentifier::String)
    }

    pub const fn bool() -> Self {
        Self::builtin(TypeIdentifier::Bool)
    }

    pub const fn resource() -> Self {
        Self::builtin(TypeIdentifier::Resource)
    }

    /// `false()`.
    pub const fn false_type() -> Self {
        Self::builtin(TypeIdentifier::False)
    }

    /// `true()`.
    pub const fn true_type() -> Self {
        Self::builtin(TypeIdentifier::True)
    }

    pub const fn callable() -> Self {
        Self::builtin(TypeIdentifier::Callable)
    }

    pub const fn mixed() -> Self {
        Self::builtin(TypeIdentifier::Mixed)
    }

    pub const fn null() -> Self {
        Self::builtin(TypeIdentifier::Null)
    }

    pub const fn void() -> Self {
        Self::builtin(TypeIdentifier::Void)
    }

    pub const fn never() -> Self {
        Self::builtin(TypeIdentifier::Never)
    }

    /// `collection($type, $value, $key, $asList)`.
    pub fn collection(
        ty: Self,
        value: Option<Self>,
        key: Option<Self>,
        as_list: IsList,
    ) -> Result<Self, Exception> {
        let ty = if !matches!(ty, Self::Generic(_)) && (value.is_some() || key.is_some()) {
            Self::generic(
                ty,
                vec![
                    key.unwrap_or_else(Self::array_key),
                    value.unwrap_or_else(Self::mixed),
                ],
            )?
        } else {
            ty
        };
        CollectionType::new(ty, as_list).map(Self::Collection)
    }

    /// `array($value, $key, $asList)`.
    pub fn array(
        value: Option<Self>,
        key: Option<Self>,
        as_list: IsList,
    ) -> Result<Self, Exception> {
        Self::collection(Self::builtin(TypeIdentifier::Array), value, key, as_list)
    }

    /// `iterable($value, $key)`.
    pub fn iterable(value: Option<Self>, key: Option<Self>) -> Result<Self, Exception> {
        Self::collection(
            Self::builtin(TypeIdentifier::Iterable),
            value,
            key,
            IsList::No,
        )
    }

    /// `list($value)`.
    pub fn list(value: Option<Self>) -> Result<Self, Exception> {
        Self::array(value, Some(Self::int()), IsList::Yes)
    }

    /// `dict($value)`.
    pub fn dict(value: Option<Self>) -> Result<Self, Exception> {
        Self::array(value, Some(Self::string()), IsList::No)
    }

    /// `arrayShape($shape, $sealed, $extraKeyType, $extraValueType)`.
    pub fn array_shape(
        shape: Vec<(Key, ShapeItem)>,
        sealed: bool,
        extra_key_type: Option<Self>,
        extra_value_type: Option<Self>,
    ) -> Result<Self, Exception> {
        let sealed = sealed && extra_key_type.is_none() && extra_value_type.is_none();
        let extra_key_type = extra_key_type.or_else(|| (!sealed).then(Self::array_key));
        let extra_value_type = extra_value_type.or_else(|| (!sealed).then(Self::mixed));
        ArrayShapeType::new(shape, extra_key_type, extra_value_type).map(Self::ArrayShape)
    }

    /// `arrayKey()`: `int|string`.
    pub fn array_key() -> Self {
        Self::Union(
            UnionType::new(vec![Self::int(), Self::string()])
                .unwrap_or_else(|_| unreachable!("int|string is a valid union")),
        )
    }

    /// `object()`: the builtin `object` type.
    pub const fn object() -> Self {
        Self::builtin(TypeIdentifier::Object)
    }

    /// `object($className)`.
    pub fn object_of(class_name: &str) -> Self {
        Self::Object(ObjectType::new(class_name))
    }

    /// `objectShape($shape)`.
    pub fn object_shape(shape: Vec<(Key, ShapeItem)>) -> Self {
        Self::ObjectShape(ObjectShapeType::new(shape))
    }

    /// `enum($className, $backingType)`: the backing type of a backed
    /// enum comes from its declaration when not given.
    pub fn enum_of(class_name: &str, backing_type: Option<BuiltinType>) -> Result<Self, Exception> {
        if class_table::is_subclass_of(class_name, "BackedEnum") {
            let backing_type = backing_type.unwrap_or_else(|| {
                BuiltinType::new(
                    if class_table::enum_backing_type(class_name) == Some(TypeIdentifier::Int) {
                        TypeIdentifier::Int
                    } else {
                        TypeIdentifier::String
                    },
                )
            });
            return BackedEnumType::new(class_name, backing_type).map(Self::BackedEnum);
        }
        Ok(Self::Enum(EnumType::new(class_name)))
    }

    /// `generic($mainType, ...$variableTypes)`.
    pub fn generic(main_type: Self, variable_types: Vec<Self>) -> Result<Self, Exception> {
        GenericType::new(main_type, variable_types).map(Self::Generic)
    }

    /// `template($name, $bound)`: the bound is `mixed` when not given.
    pub fn template(name: &str, bound: Option<Self>) -> Self {
        Self::Template(TemplateType::new(name, bound.unwrap_or_else(Self::mixed)))
    }

    /// `union(...$types)`: nested unions are flattened, and a `null` part
    /// makes the union nullable.
    pub fn union(types: Vec<Self>) -> Result<Self, Exception> {
        let mut union_types = Vec::new();
        let mut nullable_union = false;
        let is_null = |t: &Self| matches!(t, Self::Builtin(b) if b.get_type_identifier() == TypeIdentifier::Null);
        for ty in types {
            let ty = match ty {
                Self::Nullable(nullable) => {
                    nullable_union = true;
                    nullable.into_wrapped_type()
                }
                other => other,
            };
            if let Self::Union(union) = &ty {
                for union_type in union.get_types() {
                    if is_null(union_type) {
                        nullable_union = true;
                        continue;
                    }
                    union_types.push(union_type.clone());
                }
                continue;
            }
            if is_null(&ty) {
                nullable_union = true;
                continue;
            }
            union_types.push(ty);
        }
        if union_types.len() == 1 {
            if let Self::Builtin(builtin) = &union_types[0]
                && builtin.get_type_identifier().is_standalone()
            {
                return Err(Exception::invalid_argument(format!(
                    "Cannot create union with \"{builtin}\" standalone type."
                )));
            }
            return Self::nullable(union_types.remove(0));
        }
        let union_type = Self::Union(UnionType::new(union_types)?);
        if nullable_union {
            Self::nullable(union_type)
        } else {
            Ok(union_type)
        }
    }

    /// `intersection(...$types)`: nested intersections are flattened.
    pub fn intersection(types: Vec<Self>) -> Result<Self, Exception> {
        let mut intersection_types = Vec::new();
        for ty in types {
            match ty {
                Self::Intersection(intersection) => {
                    intersection_types.extend(intersection.get_types().iter().cloned());
                }
                other => intersection_types.push(other),
            }
        }
        IntersectionType::new(intersection_types).map(Self::Intersection)
    }

    /// `nullable($type)`: the type itself when it is nullable already.
    pub fn nullable(ty: Self) -> Result<Self, Exception> {
        if ty.is_nullable() {
            return Ok(ty);
        }
        NullableType::new(ty).map(Self::Nullable)
    }

    /// `fromValue($value)`: the type of a value; for an iterable value,
    /// with the types of its keys and values.
    ///
    /// # Errors
    ///
    /// The value is nested more than 512 levels deep.
    pub fn from_value(value: &Value) -> Result<Self, Exception> {
        let mut types = Vec::with_capacity(1);
        Self::push_type_of(value, 0, &mut types)?;
        Ok(types.pop().unwrap_or_else(Self::mixed))
    }

    /// Adds the type of `value` to `types`. This function calls itself for
    /// each level of `value`, so it keeps no [`Type`] on the stack: 512
    /// levels must fit in the 2 MiB of a thread.
    fn push_type_of(value: &Value, depth: u16, types: &mut Vec<Self>) -> Result<(), Exception> {
        types.push(Self::type_without_entries(value)?);
        let Some(entries) = Self::entries_of(value, depth)? else {
            return Ok(());
        };
        let mut key_types = Vec::new();
        let mut value_types = Vec::new();
        for (k, v) in &entries {
            if matches!(k, Value::String(_)) {
                Self::push_string(&mut key_types);
            } else {
                Self::push_type_of(k, depth + 1, &mut key_types)?;
            }
            Self::push_type_of(v, depth + 1, &mut value_types)?;
        }
        Self::make_collection(value, types, &key_types, &value_types)
    }

    fn push_string(types: &mut Vec<Self>) {
        types.push(Self::string());
    }

    /// The keys and values of a value whose type has them; `None` for the
    /// others.
    fn entries_of(value: &Value, depth: u16) -> Result<Option<Vec<(Value, Value)>>, Exception> {
        if !matches!(value, Value::Array(_) | Value::Object(_))
            || php::is_callable(value)
            || !php::is_iterable(value)
        {
            return Ok(None);
        }
        if depth >= 512 {
            return Err(Exception::invalid_argument(
                "Cannot create a type from a value nested more than 512 levels deep, it may contain a reference cycle.",
            ));
        }
        Ok(Some(php::iterate(value)?))
    }

    /// Makes the last of `types`, the type of the iterable `value` itself,
    /// a collection of the types of its keys and values.
    fn make_collection(
        value: &Value,
        types: &mut Vec<Self>,
        key_types: &[Self],
        value_types: &[Self],
    ) -> Result<(), Exception> {
        let Some(ty) = types.pop() else {
            return Ok(());
        };
        let key_type = if key_types.is_empty() {
            Self::array_key()
        } else {
            CollectionType::merge_collection_value_types(key_types)?
        };
        let value_type = if value_types.is_empty() {
            Self::mixed()
        } else {
            CollectionType::merge_collection_value_types(value_types)?
        };
        let is_list = matches!(value, Value::Array(a) if !a.is_empty() && a.is_list());
        types.push(Self::collection(
            ty,
            Some(value_type),
            Some(key_type),
            is_list.into(),
        )?);
        Ok(())
    }

    /// The type of `value`, without the types of what an iterable value has.
    fn type_without_entries(value: &Value) -> Result<Self, Exception> {
        match value {
            Value::Null => return Ok(Self::null()),
            Value::Bool(true) => return Ok(Self::true_type()),
            Value::Bool(false) => return Ok(Self::false_type()),
            _ => {}
        }
        if php::is_callable(value) {
            return Ok(Self::callable());
        }
        let ty = match value {
            Value::Resource(_) if stream::is_resource(value) => return Ok(Self::resource()),
            Value::Int(_) => return Ok(Self::int()),
            Value::Float(_) => return Ok(Self::float()),
            Value::String(_) => return Ok(Self::string()),
            Value::Object(object) if php::instance_of(&**object, "UnitEnum") => {
                enum_from_case(object.class(), object.downcast_ref::<EnumCase>())?
            }
            Value::Object(object) if object.class() == "stdClass" => Self::object(),
            Value::Object(object) => Self::object_of(object.class()),
            Value::Array(_) => Self::builtin(TypeIdentifier::Array),
            _ => return Ok(Self::mixed()),
        };
        if let Value::Object(object) = value
            && php::instance_of(&**object, "ArrayAccess")
            && !php::is_iterable(value)
        {
            return Self::collection(ty, None, None, IsList::No);
        }
        Ok(ty)
    }
}

/// `Type::enum($value::class)` for an enum case: a case of an enum the
/// class table does not know is backed when it has a value.
fn enum_from_case(class: &str, case: Option<&EnumCase>) -> Result<Type, Exception> {
    if class_table::get(class).is_none()
        && let Some(value) = case.and_then(EnumCase::value)
    {
        let backing = if matches!(value, Value::Int(_)) {
            TypeIdentifier::Int
        } else {
            TypeIdentifier::String
        };
        return BackedEnumType::new(class, BuiltinType::new(backing)).map(Type::BackedEnum);
    }
    Type::enum_of(class, None)
}

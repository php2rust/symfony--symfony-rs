//! `Type::map()`: the type and its parts, replaced bottom-up.
//!
//! PHP keeps the instance of a type whose parts the mapper leaves as they
//! are; types are values here, so a type with equal parts stays itself.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type.php Type/UnionType.php

use php2rs_compatibility_tools::value::Key;

use super::{
    ArrayShapeType, CollectionType, GenericType, IntersectionType, NullableType, ObjectShapeType,
    ShapeItem, TemplateType, UnionType, without_equal,
};
use crate::{Exception, Type, TypeIdentifier};

type Mapper<'a> = &'a mut dyn FnMut(Type) -> Type;

impl Type {
    /// `map($mapper)`: gives the wrapped and composed parts of the type to
    /// `callback`, then the type made of what it returned.
    ///
    /// # Errors
    ///
    /// The mapped parts do not make a valid type (a union with `void`).
    pub fn map(&self, callback: &mut dyn FnMut(Self) -> Self) -> Result<Self, Exception> {
        let mapped = match self {
            Self::Builtin(_) | Self::Object(_) | Self::Enum(_) | Self::BackedEnum(_) => {
                self.clone()
            }
            Self::ObjectShape(t) => {
                Self::ObjectShape(ObjectShapeType::new(map_shape(t.get_shape(), callback)?))
            }
            Self::Generic(t) => {
                let ty = t.get_wrapped_type().map(callback)?;
                let variable_types = map_all(t.get_variable_types(), callback)?;
                Self::Generic(GenericType::new(ty, variable_types)?)
            }
            Self::Collection(t) => {
                let ty = t.get_wrapped_type().map(callback)?;
                Self::Collection(CollectionType::new(ty, t.is_list().into())?)
            }
            Self::ArrayShape(t) => {
                let shape = map_shape(t.get_shape(), callback)?;
                let extra_key_type = map_optional(t.get_extra_key_type(), callback)?;
                let extra_value_type = map_optional(t.get_extra_value_type(), callback)?;
                Self::ArrayShape(ArrayShapeType::with_list(
                    shape,
                    extra_key_type,
                    extra_value_type,
                    t.as_collection().is_list().into(),
                )?)
            }
            Self::Template(t) => Self::Template(TemplateType::new(
                t.get_name(),
                t.get_bound().map(callback)?,
            )),
            Self::Union(t) => map_union(t, callback)?,
            Self::Nullable(t) => map_nullable(t, callback)?,
            Self::Intersection(t) => map_intersection(t, callback)?,
        };
        Ok(callback(mapped))
    }
}

fn map_all(types: &[Type], mapper: Mapper<'_>) -> Result<Vec<Type>, Exception> {
    types.iter().map(|t| t.map(mapper)).collect()
}

fn map_optional(ty: Option<&Type>, mapper: Mapper<'_>) -> Result<Option<Type>, Exception> {
    ty.map(|t| t.map(mapper)).transpose()
}

fn map_shape(
    shape: &[(Key, ShapeItem)],
    mapper: Mapper<'_>,
) -> Result<Vec<(Key, ShapeItem)>, Exception> {
    shape
        .iter()
        .map(|(key, item)| {
            Ok((
                key.clone(),
                ShapeItem::new(item.ty.map(mapper)?, item.optional),
            ))
        })
        .collect()
}

fn single_or(
    mut types: Vec<Type>,
    composite: impl FnOnce(Vec<Type>) -> Result<Type, Exception>,
) -> Result<Type, Exception> {
    if types.len() == 1 {
        return Ok(types.remove(0));
    }
    composite(types)
}

fn map_nullable(nullable: &NullableType, mapper: Mapper<'_>) -> Result<Type, Exception> {
    let ty = nullable.get_wrapped_type().map(mapper)?;
    if ty == *nullable.get_wrapped_type() {
        return Ok(Type::Nullable(nullable.clone()));
    }
    if is_builtin(&ty, TypeIdentifier::Never) {
        return Ok(Type::null());
    }
    Type::nullable(ty)
}

fn map_intersection(
    intersection: &IntersectionType,
    mapper: Mapper<'_>,
) -> Result<Type, Exception> {
    let types = map_all(intersection.get_types(), mapper)?;
    if types == intersection.get_types() {
        return Ok(Type::Intersection(intersection.clone()));
    }
    single_or(without_equal(types), Type::intersection)
}

fn map_union(union: &UnionType, mapper: Mapper<'_>) -> Result<Type, Exception> {
    let types = map_all(union.get_types(), mapper)?;
    if types == union.get_types() {
        return Ok(Type::Union(union.clone()));
    }

    // flatten mapped unions first, so that duplicates inside them are
    // removed as well (e.g. "?int|int" must become "?int")
    let mut flat = Vec::with_capacity(types.len());
    for ty in types {
        match ty.as_union() {
            Some(_) => flat.extend(ty.get_types().unwrap_or_default().iter().cloned()),
            None => flat.push(ty),
        }
    }
    let types = without_equal(flat);

    if types.iter().any(|t| is_builtin(t, TypeIdentifier::Mixed)) {
        return Ok(Type::mixed());
    }

    // "never" adds nothing to a union, "bool" includes "true" and "false",
    // and "object" includes all classes
    let has = |identifier| types.iter().any(|t| is_builtin(t, identifier));
    let has_bool =
        has(TypeIdentifier::Bool) || (has(TypeIdentifier::True) && has(TypeIdentifier::False));
    let has_object = has(TypeIdentifier::Object);
    let only = types.len() == 1;

    let mut types: Vec<Type> = types
        .into_iter()
        .filter(|t| match t {
            t if t.is_object_type() => !has_object,
            Type::Builtin(b) => match b.get_type_identifier() {
                TypeIdentifier::Never => only,
                identifier => !has_bool || !identifier.is_bool(),
            },
            _ => true,
        })
        .collect();
    if has_bool {
        types.push(Type::bool());
    }

    single_or(types, Type::union)
}

fn is_builtin(ty: &Type, identifier: TypeIdentifier) -> bool {
    matches!(ty, Type::Builtin(b) if b.get_type_identifier() == identifier)
}

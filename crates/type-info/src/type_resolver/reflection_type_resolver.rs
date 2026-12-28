//! Port of Symfony\Component\TypeInfo\TypeResolver\ReflectionTypeResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/ReflectionTypeResolver.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Type as ReflectionType;

use crate::reflection::{Subject, named};
use crate::ty::without_equal;
use crate::type_context::TypeContext;
use crate::type_resolver::TypeResolverInterface;
use crate::{Exception, IsList, Type, TypeIdentifier, class_table};

/// The subject for a declared type: the `ReflectionType`, or `null`
/// for a property, parameter or function without one.
pub(crate) fn type_subject(ty: Option<&ReflectionType>) -> Subject<'_> {
    ty.map_or(Subject::Value(&Value::Null), Subject::Type)
}

/// Resolves the type of a type reflection.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReflectionTypeResolver;

impl ReflectionTypeResolver {
    /// `resolve($subject)` for a declared type, or `null` (a property,
    /// parameter or function without one) when `subject` is `None`.
    fn resolve_type(
        subject: Option<&ReflectionType>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let Some(subject) = subject else {
            return Err(unsupported("null"));
        };
        let Some((identifier, nullable)) = named(subject) else {
            if let ReflectionType::Intersection(members) = subject {
                return Type::intersection(
                    members
                        .iter()
                        .map(|t| Self::resolve_type(Some(t), type_context))
                        .collect::<Result<_, _>>()?,
                );
            }
            let types = subject
                .union_members()
                .into_iter()
                .map(|t| Self::resolve_type(Some(t), type_context))
                .collect::<Result<_, _>>()?;
            // "self|static" means "self" when the called class is the
            // declaring class
            let mut types = without_equal(types);
            return if types.len() == 1 {
                Ok(types.remove(0))
            } else {
                Type::union(types)
            };
        };
        let nullable_if = |ty: Type| if nullable { Type::nullable(ty) } else { Ok(ty) };

        if identifier == TypeIdentifier::Array.value() {
            return nullable_if(Type::array(None, None, IsList::No)?);
        }
        if identifier == TypeIdentifier::Iterable.value() {
            return nullable_if(Type::iterable(None, None)?);
        }
        if identifier == TypeIdentifier::Null.value() || identifier == TypeIdentifier::Mixed.value()
        {
            return Type::builtin_named(identifier).map_err(|e| {
                Exception::Thrown(php2rs_compatibility_tools::value::Thrown::new(
                    "ValueError",
                    e.0,
                    0,
                ))
            });
        }
        if let Some(builtin) = TypeIdentifier::try_from_value(identifier)
            && identifier != "static"
        {
            return nullable_if(Type::builtin(builtin));
        }
        let lower = identifier.to_ascii_lowercase();
        let keyword = matches!(lower.as_str(), "self" | "static" | "parent");
        let class_name = match (keyword, type_context) {
            (true, None) => {
                return Err(Exception::invalid_argument(format!(
                    "A \"Symfony\\Component\\TypeInfo\\TypeContext\\TypeContext\" must be provided to resolve \"{lower}\"."
                )));
            }
            (true, Some(context)) => match lower.as_str() {
                "self" => context.get_declaring_class().to_owned(),
                "static" => context.get_called_class().to_owned(),
                _ => context.get_parent_class()?,
            },
            (false, _) => identifier.to_owned(),
        };
        let ty = if class_table::is_subclass_of(&class_name, "UnitEnum")
            && !class_table::interface_exists(&class_name)
        {
            Type::enum_of(&class_name, None)?
        } else {
            Type::object_of(&class_name)
        };
        nullable_if(ty)
    }
}

fn unsupported(given: &str) -> Exception {
    Exception::unsupported(
        format!(
            "Expected subject to be a \"ReflectionNamedType\", a \"ReflectionUnionType\" or a \"ReflectionIntersectionType\", \"{given}\" given."
        ),
        given,
        None,
    )
}

impl TypeResolverInterface for ReflectionTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        match subject {
            Subject::Type(ty) => Self::resolve_type(Some(ty), type_context),
            other => Err(unsupported(&other.debug_type())),
        }
    }
}

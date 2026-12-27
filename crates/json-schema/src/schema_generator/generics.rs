//! The arguments of generic types.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema SchemaGenerator.php

use symfony_type_info::{Exception, Traversal, Type};

use crate::exception::{Error, Result};

const MAX_GENERIC_DEPTH: usize = 64;
const MAX_GENERIC_SIZE: usize = 1024;

/// The type with its templates replaced by the type arguments.
pub(super) fn substitute(
    ty: &Type,
    bindings: &[(String, Type)],
    class: &str,
    property: &str,
) -> Result<Type> {
    ty.map(&mut |ty| match &ty {
        Type::Template(template) => bindings
            .iter()
            .find(|(name, _)| name == template.get_name())
            .map_or_else(|| ty.clone(), |(_, argument)| argument.clone()),
        _ => ty,
    })
    .map_err(|exception| match exception {
        Exception::InvalidArgument(message) => Error::InvalidArgument {
            message: format!(
                "Cannot substitute template arguments for \"{class}::${property}\": {message}"
            ),
            previous: Some(Exception::InvalidArgument(message)),
        },
        exception => exception.into(),
    })
}

/// `requiresRawDefinition($type)`: detects arguments that require the raw
/// class because they contain templates or exceed the nesting limit.
pub(super) fn requires_raw_definition(ty: &Type) -> bool {
    let mut pending = vec![(ty, 0)];
    while let Some((ty, depth)) = pending.pop() {
        if depth > MAX_GENERIC_DEPTH || matches!(ty, Type::Template(_)) {
            return true;
        }
        pending.extend(parts(ty).into_iter().map(|part| (part, depth + 1)));
    }

    false
}

/// The parts that a type is directly made of.
fn parts(ty: &Type) -> Vec<&Type> {
    match ty {
        Type::ArrayShape(shape) => shape
            .get_shape()
            .iter()
            .map(|(_, item)| &item.ty)
            .chain(shape.get_extra_key_type())
            .chain(shape.get_extra_value_type())
            .collect(),
        Type::ObjectShape(shape) => shape.get_shape().iter().map(|(_, item)| &item.ty).collect(),
        Type::Generic(generic) => std::iter::once(generic.get_wrapped_type())
            .chain(generic.get_variable_types())
            .collect(),
        ty => ty.get_types().map_or_else(
            || ty.get_wrapped_type().into_iter().collect(),
            |types| types.iter().collect(),
        ),
    }
}

/// Whether the arguments together exceed the size limit.
pub(super) fn is_too_large(arguments: &[Type]) -> bool {
    let mut size = 0;
    arguments.iter().any(|argument| {
        size += type_size(argument);
        size > MAX_GENERIC_SIZE
    })
}

/// `getTypeSize($type)`: counts each occurrence of an argument type. The
/// count stops above the limit.
fn type_size(ty: &Type) -> usize {
    let mut size = 1;
    let mut add = |child: &Type| {
        size += type_size(child);
        size > MAX_GENERIC_SIZE
    };
    match ty {
        Type::ArrayShape(_) | Type::ObjectShape(_) | Type::Generic(_) => {
            parts(ty).into_iter().any(&mut add);
        }
        // PHP counts all the types that traverse() gives.
        ty => {
            ty.traverse(Traversal::All).iter().skip(1).any(&mut add);
        }
    }

    size
}

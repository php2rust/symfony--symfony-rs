//! Port of Symfony\Component\TypeInfo\Type\UnionType.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type/UnionType.php

use std::fmt;

use crate::ty::sort_unique;
use crate::{Exception, Type, TypeIdentifier};

const UNION_TYPE: &str = "Symfony\\Component\\TypeInfo\\Type\\UnionType";
const NULLABLE_TYPE: &str = "Symfony\\Component\\TypeInfo\\Type\\NullableType";

/// A union of types, such as `int|string`, sorted by their string form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnionType {
    types: Vec<Type>,
}

impl UnionType {
    /// `new UnionType(...$types)`.
    pub fn new(types: Vec<Type>) -> Result<Self, Exception> {
        Self::construct(types, false)
    }

    /// The constructor; `for_nullable` is `is_a(static::class,
    /// NullableType::class)`, which allows a `null` part.
    pub(crate) fn construct(types: Vec<Type>, for_nullable: bool) -> Result<Self, Exception> {
        if types.len() < 2 {
            return Err(Exception::invalid_argument(format!(
                "\"{UNION_TYPE}\" expects at least 2 types."
            )));
        }
        for ty in &types {
            if matches!(ty, Type::Union(_) | Type::Nullable(_)) {
                return Err(Exception::invalid_argument(format!(
                    "Cannot set \"{UNION_TYPE}\" as a \"{UNION_TYPE}\" part."
                )));
            }
            if let Type::Builtin(builtin) = ty {
                if builtin.get_type_identifier() == TypeIdentifier::Null && !for_nullable {
                    return Err(Exception::invalid_argument(format!(
                        "Cannot create union with \"null\", please use \"{NULLABLE_TYPE}\" instead."
                    )));
                }
                if builtin.get_type_identifier().is_standalone() {
                    return Err(Exception::invalid_argument(format!(
                        "Cannot create union with \"{builtin}\" standalone type."
                    )));
                }
            }
        }
        let types = sort_unique(types);
        let builtin: Vec<TypeIdentifier> = types
            .iter()
            .filter_map(|t| match t {
                Type::Builtin(b) => Some(b.get_type_identifier()),
                _ => None,
            })
            .collect();
        let has = |id| builtin.contains(&id);
        if (has(TypeIdentifier::True) || has(TypeIdentifier::False)) && has(TypeIdentifier::Bool) {
            return Err(Exception::invalid_argument(
                "Cannot create union with redundant boolean type.",
            ));
        }
        if has(TypeIdentifier::True) && has(TypeIdentifier::False) {
            return Err(Exception::invalid_argument(
                "Cannot create union with both \"true\" and \"false\", \"bool\" should be used instead.",
            ));
        }
        if has(TypeIdentifier::Object) && types.iter().any(Type::is_object_type) {
            return Err(Exception::invalid_argument(
                "Cannot create union with both \"object\" and class type.",
            ));
        }
        Ok(Self { types })
    }

    pub fn get_types(&self) -> &[Type] {
        &self.types
    }
}

/// The parts joined with `glue`, a composite part in parentheses.
pub(crate) fn join(f: &mut fmt::Formatter<'_>, types: &[Type], glue: &str) -> fmt::Result {
    let mut separator = "";
    for t in types {
        if t.is_composite() {
            write!(f, "{separator}({t})")?;
        } else {
            write!(f, "{separator}{t}")?;
        }
        separator = glue;
    }
    Ok(())
}

impl fmt::Display for UnionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        join(f, &self.types, "|")
    }
}

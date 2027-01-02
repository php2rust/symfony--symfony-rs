//! Port of Symfony\Component\PropertyInfo\Util\PhpDocTypeHelper.php:
//! phpDocumentor's types (`type_resolver::Type`) as symfony/type-info
//! types.
//!
//! phpdocumentor/type-resolver 2.x has no `Types\Collection` and no
//! legacy `Types\Scalar`, so upstream's branches for them never run and
//! are not ported; neither is the workaround for type-resolver < 1.6.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Util/PhpDocTypeHelper.php

use symfony_type_info::{Exception, IsList, Type, TypeIdentifier, class_table};
use type_resolver::Type as DocType;

/// `PhpDocTypeHelper`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PhpDocTypeHelper;

/// `is_a($class, \Traversable::class, true) || is_a($class,
/// \ArrayAccess::class, true)`.
fn is_collection(class: Option<&str>) -> bool {
    class.is_some_and(|class| {
        class_table::is_a(class, "Traversable") || class_table::is_a(class, "ArrayAccess")
    })
}

/// `class_exists($class, false) || interface_exists($class, false)`.
fn class_or_interface_exists(class: Option<&str>) -> bool {
    class.is_some_and(|class| {
        class_table::class_exists(class) || class_table::interface_exists(class)
    })
}

/// `getPhpTypeAndClass($docType)`: the builtin type name, and the class
/// (`None` for a builtin type).
fn php_type_and_class(doc_type: &str) -> (String, Option<String>) {
    if TypeIdentifier::values().contains(&doc_type) {
        return (doc_type.to_owned(), None);
    }
    if matches!(doc_type, "parent" | "self" | "static") {
        return ("object".to_owned(), Some(doc_type.to_owned()));
    }
    (
        "object".to_owned(),
        Some(doc_type.trim_start_matches('\\').to_owned()),
    )
}

/// `hasNoExplicitKeyType($type)`: the list type was written without a key
/// type.
fn has_no_explicit_key_type(ty: &DocType) -> bool {
    ty.get_original_key_type().is_none()
}

/// The object type of `class`, or the builtin type `php_type`.
fn object_or_builtin(php_type: &str, class: Option<&str>) -> Result<Type, Exception> {
    match class {
        Some(class) => Ok(Type::object_of(class)),
        None => Type::builtin_named(php_type).map_err(|e| Exception::Thrown(value_error(&e.0))),
    }
}

/// `isIntersection($type)`: also between parentheses.
fn is_intersection(ty: &DocType) -> bool {
    match ty {
        DocType::Intersection(_) => true,
        DocType::Expression(ty) => matches!(**ty, DocType::Intersection(_)),
        _ => false,
    }
}

fn value_error(message: &str) -> php2rs_compatibility_tools::value::Thrown {
    php2rs_compatibility_tools::value::Thrown::new("ValueError", message, 0)
}

impl PhpDocTypeHelper {
    /// `new PhpDocTypeHelper()`.
    pub const fn new() -> Self {
        Self
    }

    /// `getType($varType)`: `None` when the type cannot be told safely
    /// (a const expression, a too abstract generic, most pseudo types).
    ///
    /// # Errors
    ///
    /// The errors of the type factories.
    pub fn get_type(self, var_type: &DocType) -> Result<Option<Type>, Exception> {
        if var_type.instance_of("ConstExpression") {
            // It's safer to fall back to other extractors here, as
            // resolving const types correctly is not easy at the moment
            return Ok(None);
        }

        let mut is_nullable = false;
        let mut var_type = var_type;

        if let DocType::Nullable(actual_type) = var_type {
            is_nullable = true;
            var_type = actual_type;
        }

        if is_intersection(var_type) {
            // It's safer to fall back to other extractors here, as
            // resolving intersection types correctly is not easy at the
            // moment
            return Ok(None);
        }

        let DocType::Compound(compound) = var_type else {
            if matches!(var_type, DocType::Null) {
                is_nullable = true;
            }

            let Some(ty) = self.create_type(var_type)? else {
                return Ok(None);
            };

            return if is_nullable {
                Type::nullable(ty).map(Some)
            } else {
                Ok(Some(ty))
            };
        };

        let mut var_types = Vec::new();
        for ty in compound.types() {
            if ty.instance_of("ConstExpression") {
                // It's safer to fall back to other extractors here, as
                // resolving const types correctly is not easy at the moment
                return Ok(None);
            }

            // If null is present, all types are nullable
            if matches!(ty, DocType::Null) {
                is_nullable = true;
                continue;
            }

            let ty = if let DocType::Nullable(actual_type) = ty {
                is_nullable = true;
                actual_type.as_ref()
            } else {
                ty
            };

            if is_intersection(ty) {
                return Ok(None);
            }

            var_types.push(ty);
        }

        let mut union_types = Vec::new();
        for var_type in var_types {
            let t = match var_type {
                DocType::Expression(value_type) => self.get_type(value_type)?,
                _ => self.create_type(var_type)?,
            };
            let Some(t) = t else {
                // It's safer to fall back to other extractors here, as a
                // union without this type would be wrong
                return Ok(None);
            };

            if matches!(&t, Type::Builtin(builtin) if builtin.get_type_identifier() == TypeIdentifier::Mixed)
            {
                return Ok(Some(Type::mixed()));
            }

            union_types.push(t);
        }

        if union_types.is_empty() {
            return Ok(None);
        }

        let ty = if union_types.len() == 1 {
            union_types.swap_remove(0)
        } else {
            Type::union(union_types)?
        };

        if is_nullable {
            Type::nullable(ty).map(Some)
        } else {
            Ok(Some(ty))
        }
    }

    /// `getType()` of an optional type: `null` stays `null`.
    fn get_optional_type(self, ty: Option<&DocType>) -> Result<Option<Type>, Exception> {
        ty.map_or(Ok(None), |ty| self.get_type(ty))
    }

    /// `createType($docType)`.
    fn create_type(self, doc_type: &DocType) -> Result<Option<Type>, Exception> {
        let mut doc_type_string = doc_type.to_string();

        if doc_type_string == "mixed[]" {
            "array".clone_into(&mut doc_type_string);
        }

        if let DocType::Generic { fqsen, types } = doc_type {
            let fqsen = fqsen.as_ref().map_or_else(String::new, ToString::to_string);
            let (php_type, class) = php_type_and_class(&fqsen);
            let class = class.as_deref();

            let collection = is_collection(class);

            // it's safer to fall back to other extractors if the generic
            // type is too abstract
            if !collection && !class_or_interface_exists(class) {
                return Ok(None);
            }

            let generic_types = types;
            let ty = object_or_builtin(&php_type, class)?;

            if collection {
                let (key_type, value_type) = match generic_types.get(1) {
                    None => (None, generic_types.first()),
                    Some(value_type) => (generic_types.first(), Some(value_type)),
                };

                let value = self.get_optional_type(value_type)?;
                let key = self.get_optional_type(key_type)?;

                return Type::collection(ty, value, key, IsList::No).map(Some);
            }

            let mut variable_types = Vec::new();
            for generic_type in generic_types {
                if let Some(variable_type) = self.get_type(generic_type)? {
                    variable_types.push(variable_type);
                }
            }

            return Type::generic(ty, variable_types).map(Some);
        }

        if matches!(doc_type, DocType::Iterable(_)) {
            if doc_type_string == "iterable" {
                return Type::iterable(None, None).map(Some);
            }

            return Type::iterable(
                self.get_optional_type(doc_type.get_value_type().as_ref())?,
                self.get_optional_type(doc_type.get_key_type().as_ref())?,
            )
            .map(Some);
        }

        if doc_type_string.is_empty() {
            return Ok(None);
        }

        if doc_type.instance_of("Callable_") {
            return Ok(Some(Type::callable()));
        }

        let is_array = doc_type.instance_of("Array_");
        let value_type = || self.get_optional_type(doc_type.get_value_type().as_ref());

        if is_array && has_no_explicit_key_type(doc_type) && doc_type_string.starts_with("array<") {
            return Type::array(value_type()?, None, IsList::No).map(Some);
        }

        if doc_type_string.ends_with("[]") && is_array {
            return Type::array(value_type()?, None, IsList::No).map(Some);
        }

        if doc_type_string.starts_with("list<") && is_array {
            let collection_value_type = value_type()?;

            return Type::list(collection_value_type).map(Some);
        }

        if doc_type_string.starts_with("array<") && is_array {
            // array<value> is handled above
            // so it's only necessary to handle array<key, value> here
            let collection_key_type = self.get_optional_type(doc_type.get_key_type().as_ref())?;
            let collection_value_type = value_type()?;

            return Type::array(collection_value_type, collection_key_type, IsList::No).map(Some);
        }

        let doc_type_string = match doc_type_string.as_str() {
            "integer" => "int",
            "boolean" => "bool",
            // real is not part of the PHPDoc standard, so we ignore it
            "double" => "float",
            "callback" => "callable",
            "void" => "null",
            other => other,
        };

        let (php_type, class) = php_type_and_class(doc_type_string);

        if doc_type_string == "array" {
            return Type::array(None, None, IsList::No).map(Some);
        }
        let Some(class) = class else {
            return object_or_builtin(&php_type, None).map(Some);
        };
        if doc_type.instance_of("Scalar") {
            return Type::union(vec![
                Type::int(),
                Type::float(),
                Type::string(),
                Type::bool(),
            ])
            .map(Some);
        }
        if doc_type.is_pseudo_type() {
            return Ok(match doc_type.underlying_type() {
                Some(underlying) if underlying.instance_of("Integer") => Some(Type::int()),
                Some(underlying) if underlying.instance_of("String_") => Some(Type::string()),
                // It's safer to fall back to other extractors here, as
                // resolving pseudo types correctly is not easy at the moment
                _ => None,
            });
        }
        Ok(Some(Type::object_of(&class)))
    }
}

//! Port of Symfony\Bridge\Doctrine\Validator\Constraints\EntityExistsValidator.php:
//! checks that a value references an existing entity.
//!
//! A custom repository method runs through the ORM repository's
//! [`EntityRepository::call`], which dispatches the methods registered for
//! the repository class. It also runs the magic finders (`findByName`),
//! which `method_exists()` does not see in PHP.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/Constraints/EntityExistsValidator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
#[cfg(doc)]
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::mapping::ClassMetadata;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager, php_reflection};
use symfony_validator::constraint::Constraint;
use symfony_validator::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use symfony_validator::constraints::expect_constraint;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::exception::Error;

use super::EntityExists;
use super::unique_entity_validator::{
    MAPPING_EXCEPTIONS, caused_by, definition, is_truthy, object_manager,
};
use crate::argument_resolver::entity_value_resolver::{
    is_conversion_exception, is_invalid_value, repository_object,
};

/// What the ORM repository throws for a method it does not have.
const UNDEFINED_METHOD_EXCEPTIONS: [&str; 2] = [
    "BadMethodCallException",
    "Doctrine\\ORM\\Repository\\Exception\\InvalidMagicMethodCall",
];

/// `class EntityExistsValidator extends ConstraintValidator`.
pub struct EntityExistsValidator {
    registry: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for EntityExistsValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::CLASS)
    }
}

impl EntityExistsValidator {
    /// `EntityExistsValidator::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Validator\\Constraints\\EntityExistsValidator";

    /// `new EntityExistsValidator($registry)`.
    #[must_use]
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self { registry }
    }
}

impl ConstraintValidatorInterface for EntityExistsValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<EntityExists>(constraint)?;

        if value.is_null() || matches!(value, Value::String(text) if text.is_empty()) {
            return Ok(());
        }

        let entity_class = constraint.entity_class.as_str();
        let em = object_manager(&*self.registry, constraint.em.as_deref(), entity_class)?;

        let class_metadata = em.get_class_metadata(entity_class).map_err(|e| {
            if php_reflection::thrown_is_a(&e, MAPPING_EXCEPTIONS[1]) {
                caused_by(format!("Unable to load class \"{entity_class}\"."), e)
            } else {
                Error::php(e)
            }
        })?;

        let repository_method = constraint
            .repository_method
            .as_deref()
            .filter(|method| is_truthy(method));
        let exists = if let Some(method) = repository_method {
            call_repository_method(&em, entity_class, method, value)?.is_truthy()
        } else {
            let field = resolve_field(constraint, &*class_metadata)?;

            // the manager converts the value to the field's type itself, against its
            // own connection; a value it cannot convert can reference no entity, which
            // is a problem with the value rather than with the constraint
            let data = if is_comparable(value, &field, class_metadata, &*em)? {
                let mut criteria = PhpArray::new();
                criteria.insert(field.as_str(), value.clone());
                match em
                    .get_repository(entity_class)
                    .and_then(|repository| repository.find_one_by(&criteria))
                {
                    Ok(entity) => Some(entity),
                    Err(e) if is_conversion_exception(&e) || is_invalid_value(&e) => None,
                    Err(e) => return Err(Error::php(e)),
                }
            } else {
                None
            };

            let Some(entity) = data else {
                return add_violation(
                    context,
                    &constraint.invalid_message,
                    value,
                    EntityExists::INVALID_VALUE_ERROR,
                );
            };
            entity.is_some()
        };

        if exists {
            return Ok(());
        }
        add_violation(
            context,
            &constraint.message,
            value,
            EntityExists::ENTITY_NOT_FOUND_ERROR,
        )
    }
}

fn add_violation(
    context: &mut ExecutionContext,
    message: &str,
    value: &Value,
    code: &str,
) -> Result<(), Error> {
    context
        .build_violation(message)?
        .set_parameter(
            "{{ value }}",
            Value::String(format_value(value, Format::NONE)),
        )
        .set_invalid_value(value.clone())
        .set_code(code)
        .add_violation()
}

/// `$repository->{$constraint->repositoryMethod}($value)`.
fn call_repository_method(
    em: &Arc<dyn ObjectManager>,
    class: &str,
    method: &str,
    value: &Value,
) -> Result<Value, Error> {
    if let Some(orm) = entity_manager_of(Arc::clone(em)) {
        let repository = orm.get_repository(class).map_err(Error::php)?;
        match run_now(repository.call(method, vec![value.clone()])) {
            Err(e)
                if UNDEFINED_METHOD_EXCEPTIONS
                    .iter()
                    .any(|undefined| e.class.eq_ignore_ascii_case(undefined)) => {}
            result => return result.map_err(Error::php),
        }
    }

    repository_object(em, class)
        .map_err(Error::php)?
        .as_object()
        .and_then(|repository| repository.call_method(method, std::slice::from_ref(value)))
        .ok_or_else(|| {
            definition(format!(
                "Repository for class \"{class}\" does not have method \"{method}\"."
            ))
        })?
        .map_err(Error::php)
}

/// `resolveField($constraint, $classMetadata)`.
fn resolve_field(
    constraint: &EntityExists,
    class_metadata: &dyn ClassMetadata,
) -> Result<String, Error> {
    let entity_class = &constraint.entity_class;
    let Some(field) = constraint
        .identifier_field
        .as_deref()
        .filter(|field| is_truthy(field))
    else {
        return match class_metadata.get_identifier_field_names().as_slice() {
            [field] => Ok(field.clone()),
            _ => Err(definition(format!(
                "Entity \"{entity_class}\" has multiple identifier fields. Use the \"identifierField\" option to specify which one to use."
            ))),
        };
    };

    if !class_metadata.has_field(field) && !class_metadata.has_association(field) {
        return Err(definition(format!(
            "Entity \"{entity_class}\" does not have a field named \"{field}\"."
        )));
    }

    Ok(field.to_owned())
}

/// `isComparable($value, $field, $classMetadata, $em)`.
fn is_comparable(
    value: &Value,
    field: &str,
    mut class_metadata: Arc<dyn ClassMetadata>,
    em: &dyn ObjectManager,
) -> Result<bool, Error> {
    match value {
        // findOneBy() turns an array into an IN() clause
        Value::Array(_) => return Ok(false),
        Value::Int(_) | Value::Object(_) => return Ok(true),
        _ => {}
    }

    let mut field = field.to_owned();
    while class_metadata.has_association(&field) {
        let target = class_metadata
            .get_association_target_class(&field)
            .map_err(Error::php)?
            .unwrap_or_default();
        class_metadata = em.get_class_metadata(&target).map_err(Error::php)?;

        let [identifier] = <[String; 1]>::try_from(class_metadata.get_identifier_field_names())
            .unwrap_or_default();
        if identifier.is_empty() {
            return Ok(true);
        }
        field = identifier;
    }

    if !matches!(
        class_metadata
            .get_type_of_field(&field)
            .map_err(Error::php)?
            .as_deref(),
        Some("integer" | "smallint" | "bigint")
    ) {
        return Ok(true);
    }

    // integer types don't check their values, and some drivers cast a string like "1abc" to 1
    Ok(match value {
        Value::String(text) => {
            text.as_bytes().iter().all(u8::is_ascii_digit)
                || text.as_bytes()
                    == php2rs_compatibility_tools::value::ops::to_int(value)
                        .to_string()
                        .as_bytes()
        }
        _ => false,
    })
}

//! Port of Symfony\Bridge\Doctrine\Validator\Constraints\UniqueEntityValidator.php:
//! checks that one field or a set of fields hold values no other entity
//! holds.
//!
//! The repository method `findBy` runs through the persistence
//! repository. Another method (a custom repository's) runs through the ORM
//! repository's [`EntityRepository::call`], which dispatches the methods
//! registered for the repository class and the magic finders. Properties
//! are read as `ReflectionProperty::getValue()` reads them
//! ([`reflection::raw_property`]); a lazy entity is initialized first, as
//! reading a property of a PHP lazy ghost does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/Constraints/UniqueEntityValidator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_collections::reflection;
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::mapping::ClassMetadata;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager, php_reflection};
use symfony_validator::constraint::Constraint;
use symfony_validator::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use symfony_validator::constraints::expect_constraint;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::exception::{Class, Error};

use super::UniqueEntity;

/// The classes `getRepository()` throws for a class that is no entity.
pub(super) const MAPPING_EXCEPTIONS: [&str; 2] = [
    "Doctrine\\ORM\\Mapping\\MappingException",
    "Doctrine\\Persistence\\Mapping\\MappingException",
];

/// `class UniqueEntityValidator extends ConstraintValidator`.
pub struct UniqueEntityValidator {
    registry: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for UniqueEntityValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::CLASS)
    }
}

impl UniqueEntityValidator {
    /// `UniqueEntityValidator::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Validator\\Constraints\\UniqueEntityValidator";

    /// `new UniqueEntityValidator($registry)`.
    #[must_use]
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self { registry }
    }
}

/// The object manager of a constraint: its `em`, or the manager of the
/// entity class.
pub(super) fn object_manager(
    registry: &dyn ManagerRegistry,
    em: Option<&str>,
    entity_class: &str,
) -> Result<Arc<dyn ObjectManager>, Error> {
    match em.filter(|em| is_truthy(em)) {
        Some(name) => registry.get_manager(Some(name)).map_err(|e| {
            if php_reflection::thrown_is_a(&e, "InvalidArgumentException") {
                caused_by(format!("Object manager \"{name}\" does not exist."), e)
            } else {
                Error::php(e)
            }
        }),
        None => registry
            .get_manager_for_class(entity_class)
            .map_err(Error::php)?
            .ok_or_else(|| {
                definition(format!(
                    "Unable to find the object manager associated with an entity of class \"{entity_class}\"."
                ))
            }),
    }
}

/// `new ConstraintDefinitionException($message, 0, $e)`.
pub(super) fn caused_by(message: impl Into<String>, e: Thrown) -> Error {
    let mut error = definition(message);
    error.previous = Some(Box::new(Error::php(e)));
    error
}

impl ConstraintValidatorInterface for UniqueEntityValidator {
    #[expect(
        clippy::too_many_lines,
        reason = "one method upstream, kept in its order"
    )]
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<UniqueEntity>(constraint)?;

        let fields = match &constraint.fields {
            Value::Array(fields) => fields.clone(),
            Value::String(field) => PhpArray::list([Value::String(field.clone())]),
            other => return Err(Error::unexpected_type(other, "array")),
        };

        if fields.is_empty() {
            return Err(definition("At least one field has to be specified."));
        }

        if value.is_null() {
            return Ok(());
        }

        let Some(object) = value.as_object() else {
            return Err(Error::unexpected_value(value, "object"));
        };
        let value_class = object.class().to_owned();

        let entity_class = constraint
            .entity_class
            .clone()
            .unwrap_or_else(|| value_class.clone());

        let em = object_manager(&*self.registry, constraint.em.as_deref(), &entity_class)?;

        let is_value_entity = match em.get_repository(&value_class) {
            Ok(_) => true,
            Err(e)
                if MAPPING_EXCEPTIONS
                    .iter()
                    .any(|class| php_reflection::thrown_is_a(&e, class)) =>
            {
                false
            }
            Err(e) => return Err(Error::php(e)),
        };

        let class = em.get_class_metadata(&entity_class).map_err(Error::php)?;

        let mut criteria = PhpArray::new();
        let mut has_ignorable_null_value = false;

        let field_values = get_field_values(&*em, object, &*class, &fields, is_value_entity)?;

        for (field_name, field_value) in field_values.iter() {
            let field_name = key_string(field_name);
            if field_value.is_null() && ignore_null_for_field(constraint, &field_name) {
                has_ignorable_null_value = true;

                continue;
            }

            criteria.insert(field_name.as_str(), field_value.clone());

            if let Some(associated) = field_value.as_object()
                && class.has_association(&field_name)
            {
                if class.is_collection_valued_association(&field_name) {
                    if constraint.repository_method == UniqueEntity::REPOSITORY_METHOD {
                        return Err(definition(format!(
                            "The field \"{field_name}\" is a to-many association, which the default \"findBy\" repository method cannot query. Use the \"repositoryMethod\" option to provide a method that can."
                        )));
                    }

                    continue;
                }

                // Ensure the Proxy is initialized before using reflection to
                // read its identifiers. This is necessary because the wrapped
                // getter methods in the Proxy are being bypassed.
                em.initialize_object(associated).map_err(Error::php)?;
            }
        }

        // validation doesn't fail if one of the fields is null and if null values should be ignored
        if has_ignorable_null_value {
            return Ok(());
        }

        // skip validation if there are no criteria (this can happen when the
        // "ignoreNull" option is enabled and fields to be checked are null
        if criteria.is_empty() {
            return Ok(());
        }

        let repository_class = if let Some(constraint_class) = &constraint.entity_class {
            // Retrieve repository from given entity name.
            // We ensure the retrieved repository can handle the entity
            // by checking the entity is the same, or subclass of the supported entity.
            let repository = em.get_repository(constraint_class).map_err(Error::php)?;
            let supported_class = repository.get_class_name();

            if is_value_entity && !object.instance_of(&supported_class) {
                let class = em.get_class_metadata(&value_class).map_err(Error::php)?;
                return Err(definition(format!(
                    "The \"{constraint_class}\" entity repository does not support the \"{}\" entity. The entity should be an instance of or extend \"{supported_class}\".",
                    class.get_name()
                )));
            }
            constraint_class.clone()
        } else {
            value_class
        };

        // If the default repository method is used, it is always enough to retrieve at most two entities because:
        // - No entity returned, the current entity is definitely unique.
        // - More than one entity returned, the current entity cannot be unique.
        // - One entity returned the uniqueness depends on the current entity.
        let result = if constraint.repository_method == UniqueEntity::REPOSITORY_METHOD {
            if let Some((field_name, _)) = criteria
                .iter()
                .find(|(_, value)| matches!(value, Value::Array(_)))
            {
                return Err(definition(format!(
                    "The field \"{}\" holds an array, which the default \"findBy\" repository method turns into an \"IN\" clause instead of an equality check. Use the \"repositoryMethod\" option to provide a method that can query it.",
                    key_string(field_name)
                )));
            }

            let found = em
                .get_repository(&repository_class)
                .and_then(|repository| repository.find_by(&criteria, None, Some(2), None))
                .map_err(Error::php)?;
            Value::Array(PhpArray::list(found.into_iter().map(Value::Object)))
        } else {
            let repository = orm_repository(&em, &repository_class)?;
            run_now(repository.call(
                &constraint.repository_method,
                vec![Value::Array(criteria.clone())],
            ))
            .map_err(Error::php)?
        };

        let result = result_list(result)?;

        // If no entity matched the query criteria or a single entity matched,
        // which is the same as the entity being validated, the criteria is
        // unique.
        if result.is_empty() || (1 == result.len() && result[0].identical(value)) {
            return Ok(());
        }

        // If a single entity matched the query criteria, which is the same as
        // the entity being updated by validated object, the criteria is unique.
        if !is_value_entity && !constraint.identifier_field_names.is_empty() && 1 == result.len() {
            let identifier_field_names = &constraint.identifier_field_names;
            let field_values =
                get_field_values(&*em, object, &*class, identifier_field_names, false)?;
            let expected: Vec<String> = identifier_field_names.values().map(string_of).collect();
            if class.get_identifier_field_names() != expected {
                return Err(definition(format!(
                    "The \"{entity_class}\" entity identifier field names should be \"{}\", not \"{}\".",
                    class.get_identifier_field_names().join(", "),
                    expected.join(", ")
                )));
            }

            let mut entity_matched = true;

            for identifier_field_name in &expected {
                let property_value = property_value(&result[0], identifier_field_name)?;
                let field_value = field_values
                    .get(&Key::from(identifier_field_name.as_str()))
                    .cloned()
                    .unwrap_or_default();
                if !stringable(field_value).identical(&stringable(property_value)) {
                    entity_matched = false;
                    break;
                }
            }

            if entity_matched {
                return Ok(());
            }
        }

        let first_field = fields.values().next().map_or_else(String::new, string_of);
        let error_path =
            constraint
                .error_path
                .clone()
                .unwrap_or_else(|| match fields.iter().next() {
                    Some((Key::Str(name), _)) => name.to_string_lossy().into_owned(),
                    _ => first_field.clone(),
                });
        let error_field = fields
            .get(&Key::from(error_path.as_str()))
            .filter(|field| !field.is_null())
            .map_or_else(|| error_path.clone(), string_of);
        let invalid_value = criteria
            .get(&Key::from(error_field.as_str()))
            .filter(|value| !value.is_null())
            .or_else(|| criteria.get(&Key::from(first_field.as_str())))
            .cloned()
            .unwrap_or_default();

        context
            .build_violation(constraint.message.as_str())?
            .at_path(&error_path)
            .set_parameter(
                "{{ value }}",
                Value::String(format_with_identifiers(&*em, &*class, &invalid_value)?),
            )
            .set_invalid_value(invalid_value)
            .set_code(UniqueEntity::NOT_UNIQUE_ERROR)
            .set_cause(Value::Array(PhpArray::list(result)))
            .add_violation()
    }
}

/// `if ($constraint->em)`: a string other than `''` and `'0'`.
pub(super) fn is_truthy(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

/// `new ConstraintDefinitionException($message)`.
pub(super) fn definition(message: impl Into<String>) -> Error {
    Error::new(Class::ConstraintDefinition, message)
}

/// An array key as the field name it is.
fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `(string) $value` of a field name.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `$value instanceof \Stringable ? (string) $value : $value`.
fn stringable(value: Value) -> Value {
    match value.as_object().and_then(|object| object.to_php_string()) {
        Some(string) => Value::String(string),
        None => value,
    }
}

/// The ORM repository of `class`, for a repository method other than
/// `findBy`.
fn orm_repository(
    em: &Arc<dyn ObjectManager>,
    class: &str,
) -> Result<Arc<EntityRepository>, Error> {
    let orm = entity_manager_of(Arc::clone(em)).ok_or_else(|| {
        Error::php(Thrown::new(
            "Error",
            format!("Call to undefined method of the repository of \"{class}\""),
            0,
        ))
    })?;
    orm.get_repository(class).map_err(Error::php)
}

/// The result of the repository method as a list: an iterator is
/// rewound and gives its first value (twice when it counts more than
/// one), an array is kept, `null` is none and another value is one.
fn result_list(result: Value) -> Result<Vec<Value>, Error> {
    match result {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Null => Ok(Vec::new()),
        Value::Object(object) => {
            // $result instanceof \IteratorAggregate: getIterator();
            // $result instanceof \Iterator: rewind()
            let Some(iterator) = object.iterator() else {
                // A `\Traversable` that only lists its pairs.
                return match object.traverse() {
                    Some(pairs) => {
                        let first = pairs.map_err(Error::php)?.into_iter().next();
                        let count = object.php_count().transpose().map_err(Error::php)?;
                        Ok(match first {
                            Some((_, current)) if count.is_some_and(|count| 1 < count) => {
                                vec![current.clone(), current]
                            }
                            Some((_, current)) if !current.is_null() => vec![current],
                            _ => Vec::new(),
                        })
                    }
                    None => Ok(vec![Value::Object(object)]),
                };
            };
            let mut iterator = iterator.map_err(Error::php)?;
            iterator.rewind().map_err(Error::php)?;
            let count = object.php_count().transpose().map_err(Error::php)?;
            if count.is_some_and(|count| 1 < count) {
                let current = iterator.current().map_err(Error::php)?;
                return Ok(vec![current.clone(), current]);
            }
            if iterator.valid().map_err(Error::php)? {
                let current = iterator.current().map_err(Error::php)?;
                if !current.is_null() {
                    return Ok(vec![current]);
                }
            }
            Ok(Vec::new())
        }
        other => Ok(vec![other]),
    }
}

/// `ignoreNullForField($constraint, $fieldName)`.
fn ignore_null_for_field(constraint: &UniqueEntity, field_name: &str) -> bool {
    match &constraint.ignore_null {
        Value::Bool(ignore) => *ignore,
        Value::Array(fields) => fields.values().any(
            |field| matches!(field, Value::String(s) if s.as_bytes() == field_name.as_bytes()),
        ),
        Value::String(field) => field.as_bytes() == field_name.as_bytes(),
        _ => false,
    }
}

/// `formatWithIdentifiers($em, $class, $value)`.
fn format_with_identifiers(
    em: &dyn ObjectManager,
    class: &dyn ClassMetadata,
    value: &Value,
) -> Result<PhpString, Error> {
    let Some(object) = value
        .as_object()
        .filter(|object| !object.instance_of("DateTimeInterface"))
    else {
        return Ok(format_value(value, Format::PRETTY_DATE));
    };

    if let Some(string) = object.to_php_string() {
        return Ok(string);
    }

    let id_class = object.class().to_owned();
    let identifiers = if class.get_name() == id_class {
        class.get_identifier_values(object).map_err(Error::php)?
    } else if em.get_metadata_factory().has_metadata_for(&id_class) {
        // non-unique value might be a composite PK that consists of other entity objects
        em.get_class_metadata(&id_class)
            .and_then(|metadata| metadata.get_identifier_values(object))
            .map_err(Error::php)?
    } else {
        // this case might happen if the non-unique column has a custom doctrine type and its value is an object
        // in which case we cannot get any identifiers for it
        PhpArray::new()
    };

    if identifiers.is_empty() {
        return Ok(PhpString::from(format!("object(\"{id_class}\")")));
    }

    let identifiers: Vec<String> = identifiers
        .iter()
        .map(|(field, id)| {
            let id_as_string = match id.as_object() {
                Some(id) if !id.instance_of("DateTimeInterface") => {
                    format!("object(\"{}\")", id.class())
                }
                _ => format_value(id, Format::PRETTY_DATE)
                    .to_string_lossy()
                    .into_owned(),
            };
            format!("{} => {id_as_string}", key_string(field))
        })
        .collect();

    Ok(PhpString::from(format!(
        "object(\"{id_class}\") identified by ({})",
        identifiers.join(", ")
    )))
}

/// `getFieldValues($object, $class, $fields, $isValueEntity)`: the values
/// by entity field name.
fn get_field_values(
    em: &dyn ObjectManager,
    object: &Object,
    class: &dyn ClassMetadata,
    fields: &PhpArray,
    is_value_entity: bool,
) -> Result<PhpArray, Error> {
    let mut field_values = PhpArray::new();
    let object_class = object.class().to_owned();

    if is_value_entity && object.instance_of(&class.get_name()) {
        em.initialize_object(object).map_err(Error::php)?;
    }

    for (object_field_name, entity_field_name) in fields.iter() {
        let entity_field_name = string_of(entity_field_name);
        if !class.has_field(&entity_field_name) && !class.has_association(&entity_field_name) {
            return Err(definition(format!(
                "The field \"{entity_field_name}\" is not mapped by Doctrine, so it cannot be validated for uniqueness."
            )));
        }

        let field_name = match object_field_name {
            Key::Int(_) => entity_field_name.clone(),
            Key::Str(name) => name.to_string_lossy().into_owned(),
        };
        let value = reflection::raw_property(&**object, &field_name);
        if !is_value_entity && value.is_none() {
            return Err(definition(format!(
                "The field \"{field_name}\" is not a property of class \"{object_class}\"."
            )));
        }

        let value = value
            .ok_or_else(|| no_property(&object_class, &field_name))?
            .map_err(Error::php)?;
        field_values.insert(entity_field_name.as_str(), value);
    }

    Ok(field_values)
}

/// `getPropertyValue($class, $name, $object)`.
fn property_value(object: &Value, name: &str) -> Result<Value, Error> {
    let Some(object) = object.as_object() else {
        return Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "ReflectionProperty::getValue(): Argument #1 ($object) must be provided for instance properties, {} given",
                object.debug_type()
            ),
            0,
        )));
    };
    reflection::raw_property(&**object, name)
        .ok_or_else(|| no_property(object.class(), name))?
        .map_err(Error::php)
}

/// `new \ReflectionProperty($class, $name)` for a property the class does
/// not declare.
fn no_property(class: &str, name: &str) -> Error {
    Error::php(Thrown::new(
        "ReflectionException",
        format!("Property {class}::${name} does not exist"),
        0,
    ))
}

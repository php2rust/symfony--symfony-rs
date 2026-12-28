//! Port of Symfony\Bridge\Doctrine\Validator\Constraints\EntityExists.php:
//! the constraint that a value references an existing entity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/Constraints/EntityExists.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_validator::constraint::{ConstraintBase, ConstraintRef};
use symfony_validator::constraints::arguments::{self, Bound, Signature};
use symfony_validator::constraints::{ClassName, Common};
use symfony_validator::exception::{Class, Error};

use super::unique_entity_validator::is_truthy;

/// `#[EntityExists]`: a property or method attribute, repeatable.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityExists {
    pub base: ConstraintBase,
    pub message: String,
    /// The message when the value cannot be converted to the field's type.
    pub invalid_message: String,
    /// The entity class to look the value up in.
    pub entity_class: String,
    /// The object manager to use, or `None` to resolve it from the entity
    /// class.
    pub em: Option<String>,
    /// Look the value up by this field instead of the identifier.
    pub identifier_field: Option<String>,
    /// Call this repository method with the value instead of
    /// `findOneBy()`; a truthy return means the entity exists.
    pub repository_method: Option<String>,
}

/// The options of [`EntityExists::new`]: `None` keeps the default.
#[derive(Debug, Clone, Default)]
pub struct EntityExistsOptions {
    pub message: Option<String>,
    pub em: Option<String>,
    pub identifier_field: Option<String>,
    pub repository_method: Option<String>,
    pub common: Common,
    pub invalid_message: Option<String>,
}

impl EntityExists {
    /// `EntityExists::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Validator\\Constraints\\EntityExists";
    /// `ENTITY_NOT_FOUND_ERROR`.
    pub const ENTITY_NOT_FOUND_ERROR: &'static str = "f7ef7fa8-4ef7-48d2-a264-b57447e1f2ad";
    /// `INVALID_VALUE_ERROR`.
    pub const INVALID_VALUE_ERROR: &'static str = "24f19c7f-eff5-4a5a-9d4c-163c4ce7ba6b";
    /// `ERROR_NAMES`.
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::ENTITY_NOT_FOUND_ERROR, "ENTITY_NOT_FOUND_ERROR"),
        (Self::INVALID_VALUE_ERROR, "INVALID_VALUE_ERROR"),
    ];
    /// The default `$message`.
    pub const MESSAGE: &'static str = "The referenced entity does not exist.";
    /// The default `$invalidMessage`.
    pub const INVALID_MESSAGE: &'static str = "This value is not valid.";

    /// `new EntityExists($entityClass, ...$options)`.
    ///
    /// # Errors
    ///
    /// `ConstraintDefinitionException` for both an identifier field and a
    /// repository method.
    pub fn new(
        entity_class: impl Into<String>,
        options: EntityExistsOptions,
    ) -> Result<Self, Error> {
        let set = |option: &Option<String>| option.as_deref().is_some_and(is_truthy);
        if set(&options.identifier_field) && set(&options.repository_method) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                "The \"identifierField\" and \"repositoryMethod\" options cannot be used together.",
            ));
        }

        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options.message.unwrap_or_else(|| Self::MESSAGE.to_owned()),
            invalid_message: options
                .invalid_message
                .unwrap_or_else(|| Self::INVALID_MESSAGE.to_owned()),
            entity_class: entity_class.into(),
            em: options.em,
            identifier_field: options.identifier_field,
            repository_method: options.repository_method,
        })
    }

    /// `(array) $constraint`.
    #[must_use]
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        let optional = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("invalidMessage", Value::from(self.invalid_message.as_str()));
        properties.insert("entityClass", Value::from(self.entity_class.as_str()));
        properties.insert("em", optional(&self.em));
        properties.insert("identifierField", optional(&self.identifier_field));
        properties.insert("repositoryMethod", optional(&self.repository_method));
        properties
    }

    /// The constructor's signature (with `#[HasNamedArguments]`).
    pub const SIGNATURE: Signature = Signature {
        class: Self::CLASS,
        parameters: &[
            "entityClass",
            "message",
            "em",
            "identifierField",
            "repositoryMethod",
            "groups",
            "payload",
            "invalidMessage",
        ],
        required: 1,
    };

    /// `new EntityExists(...)` from bound arguments.
    ///
    /// # Errors
    ///
    /// Upstream's errors for arguments of the wrong type, and what
    /// [`Self::new`] throws.
    pub fn from_arguments(bound: &mut Bound) -> Result<ConstraintRef, Error> {
        let entity_class = bound.string("entityClass")?.unwrap_or_default();
        let options = EntityExistsOptions {
            message: bound.string("message")?,
            em: bound.string("em")?,
            identifier_field: bound.string("identifierField")?,
            repository_method: bound.string("repositoryMethod")?,
            invalid_message: bound.string("invalidMessage")?,
            common: bound.common()?,
        };
        Ok(Arc::new(Self::new(entity_class, options)?))
    }

    /// Lets the validator build the constraint from attributes and
    /// arguments, as PHP's autoloader finds the class.
    pub fn register() {
        arguments::register(Self::SIGNATURE, Self::from_arguments);
    }
}

impl ClassName for EntityExists {
    const NAME: &'static str = Self::CLASS;
}

symfony_validator::constraint!(EntityExists {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

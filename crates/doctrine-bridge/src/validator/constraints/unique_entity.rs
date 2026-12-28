//! Port of Symfony\Bridge\Doctrine\Validator\Constraints\UniqueEntity.php:
//! the constraint that one field or a set of fields of an object hold
//! values no other entity holds.
//!
//! `$fields` (`array|string`) and `$ignoreNull` (`bool|array|string`) keep
//! their PHP values; the validator checks their types, as upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/Constraints/UniqueEntity.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_validator::constraint::{ConstraintBase, ConstraintRef, Target, Targets};
use symfony_validator::constraints::arguments::{self, Bound, Signature};
use symfony_validator::constraints::{ClassName, Common};
use symfony_validator::exception::Error;

/// `#[UniqueEntity]`: a class attribute, repeatable.
#[derive(Debug, Clone, PartialEq)]
pub struct UniqueEntity {
    pub base: ConstraintBase,
    pub message: String,
    pub service: String,
    pub em: Option<String>,
    pub entity_class: Option<String>,
    pub repository_method: String,
    /// `array|string $fields`.
    pub fields: Value,
    pub error_path: Option<String>,
    /// `bool|array|string $ignoreNull`.
    pub ignore_null: Value,
    pub identifier_field_names: PhpArray,
}

impl UniqueEntity {
    /// `UniqueEntity::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Validator\\Constraints\\UniqueEntity";
    /// `NOT_UNIQUE_ERROR`.
    pub const NOT_UNIQUE_ERROR: &'static str = "23bd9dbf-6b9b-41cd-a99e-4844bcf3077f";
    /// `ERROR_NAMES`.
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::NOT_UNIQUE_ERROR, "NOT_UNIQUE_ERROR")];
    /// The default `$message`.
    pub const MESSAGE: &'static str = "This value is already used.";
    /// The default `$service`.
    pub const SERVICE: &'static str = "doctrine.orm.validator.unique";
    /// The default `$repositoryMethod`.
    pub const REPOSITORY_METHOD: &'static str = "findBy";

    /// `new UniqueEntity($fields)`: the other options keep their defaults
    /// (set the public fields to change them, as named arguments do).
    #[must_use]
    pub fn new(fields: impl Into<Value>) -> Self {
        Self::with_common(fields.into(), Common::default())
    }

    /// `new UniqueEntity($fields, groups: $groups, payload: $payload)`.
    #[must_use]
    pub fn with_common(fields: Value, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            message: Self::MESSAGE.to_owned(),
            service: Self::SERVICE.to_owned(),
            em: None,
            entity_class: None,
            repository_method: Self::REPOSITORY_METHOD.to_owned(),
            fields,
            error_path: None,
            ignore_null: Value::Bool(true),
            identifier_field_names: PhpArray::new(),
        }
    }

    /// `(array) $constraint`.
    #[must_use]
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        let optional = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("service", Value::from(self.service.as_str()));
        properties.insert("em", optional(&self.em));
        properties.insert("entityClass", optional(&self.entity_class));
        properties.insert(
            "repositoryMethod",
            Value::from(self.repository_method.as_str()),
        );
        properties.insert("fields", self.fields.clone());
        properties.insert("errorPath", optional(&self.error_path));
        properties.insert("ignoreNull", self.ignore_null.clone());
        properties.insert(
            "identifierFieldNames",
            Value::Array(self.identifier_field_names.clone()),
        );
        properties
    }

    /// The constructor's signature (with `#[HasNamedArguments]`).
    pub const SIGNATURE: Signature = Signature {
        class: Self::CLASS,
        parameters: &[
            "fields",
            "message",
            "service",
            "em",
            "entityClass",
            "repositoryMethod",
            "errorPath",
            "ignoreNull",
            "identifierFieldNames",
            "groups",
            "payload",
        ],
        required: 1,
    };

    /// `new UniqueEntity(...)` from bound arguments.
    ///
    /// # Errors
    ///
    /// Upstream's errors for arguments of the wrong type.
    pub fn from_arguments(bound: &mut Bound) -> Result<ConstraintRef, Error> {
        let fields = bound.take("fields");
        let message = bound.string("message")?;
        let service = bound.string("service")?;
        let em = bound.string("em")?;
        let entity_class = bound.string("entityClass")?;
        let repository_method = bound.string("repositoryMethod")?;
        let error_path = bound.string("errorPath")?;
        let ignore_null = bound.take("ignoreNull");
        let identifier_field_names = bound.array("identifierFieldNames")?;
        let mut constraint = Self::with_common(fields, bound.common()?);
        if let Some(message) = message {
            constraint.message = message;
        }
        if let Some(service) = service {
            constraint.service = service;
        }
        constraint.em = em;
        constraint.entity_class = entity_class;
        if let Some(repository_method) = repository_method {
            constraint.repository_method = repository_method;
        }
        constraint.error_path = error_path;
        if !ignore_null.is_null() {
            constraint.ignore_null = ignore_null;
        }
        if let Some(identifier_field_names) = identifier_field_names {
            constraint.identifier_field_names = identifier_field_names;
        }
        Ok(Arc::new(constraint))
    }

    /// Lets the validator build the constraint from attributes and
    /// arguments, as PHP's autoloader finds the class.
    pub fn register() {
        arguments::register(Self::SIGNATURE, Self::from_arguments);
    }
}

impl ClassName for UniqueEntity {
    const NAME: &'static str = Self::CLASS;
}

symfony_validator::constraint!(UniqueEntity {
    fn validated_by(&self) -> String {
        self.service.clone()
    }

    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }

    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

//! Port of Symfony\Component\Validator\Validator\RecursiveValidator.php:
//! validates values, objects and properties by walking the metadata
//! graph, in a new context for each call.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Validator/RecursiveValidator.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{Object, Value};

use crate::constraint_validator_factory::ConstraintValidatorFactoryInterface;
use crate::constraint_violation_list::ConstraintViolationList;
use crate::context::execution_context::{ExecutionContext, ValidatorRef};
use crate::context::execution_context_factory::ExecutionContextFactoryInterface;
use crate::exception::{Class, Error};
use crate::groups::Groups;
use crate::mapping::MetadataRef;
use crate::mapping::factory::MetadataFactoryInterface;
use crate::object_initializer_interface::ObjectInitializerInterface;
use crate::validator::recursive_contextual_validator::{
    ContextHolder, GroupProviderLocator, RecursiveContextualValidator,
};
use crate::validator::{Constraints, ContextualValidatorInterface, ValidatorInterface};

/// `RecursiveValidator`.
pub struct RecursiveValidator {
    me: Weak<Self>,
    context_factory: Arc<dyn ExecutionContextFactoryInterface>,
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
    validator_factory: Arc<dyn ConstraintValidatorFactoryInterface>,
    object_initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
    group_provider_locator: Option<Arc<dyn GroupProviderLocator>>,
    property_metadata_existence_check: bool,
}

impl std::fmt::Debug for RecursiveValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecursiveValidator").finish_non_exhaustive()
    }
}

impl RecursiveValidator {
    /// `new RecursiveValidator($contextFactory, $metadataFactory,
    /// $validatorFactory, $objectInitializers, $groupProviderLocator,
    /// $propertyMetadataExistenceCheck)`.
    pub fn new(
        context_factory: Arc<dyn ExecutionContextFactoryInterface>,
        metadata_factory: Arc<dyn MetadataFactoryInterface>,
        validator_factory: Arc<dyn ConstraintValidatorFactoryInterface>,
        object_initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
        group_provider_locator: Option<Arc<dyn GroupProviderLocator>>,
        property_metadata_existence_check: bool,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            context_factory,
            metadata_factory,
            validator_factory,
            object_initializers,
            group_provider_locator,
            property_metadata_existence_check,
        })
    }

    fn me(&self) -> Result<ValidatorRef, Error> {
        self.me
            .upgrade()
            .map(|me| me as ValidatorRef)
            .ok_or_else(|| Error::new(Class::Logic, "The validator is gone."))
    }

    fn contextual<'a>(&self, context: ContextHolder<'a>) -> RecursiveContextualValidator<'a> {
        RecursiveContextualValidator::new(
            context,
            self.metadata_factory.clone(),
            self.validator_factory.clone(),
            self.object_initializers.clone(),
            self.group_provider_locator.clone(),
            self.property_metadata_existence_check,
        )
    }

    /// `startContext($root)` as the concrete validator.
    pub fn start_recursive_context(
        &self,
        root: Value,
    ) -> Result<RecursiveContextualValidator<'static>, Error> {
        let context = self.context_factory.create_context(self.me()?, root);
        Ok(self.contextual(ContextHolder::Owned(Box::new(context))))
    }
}

impl MetadataFactoryInterface for RecursiveValidator {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        self.metadata_factory.get_metadata_for(value)
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        self.metadata_factory.has_metadata_for(value)
    }
}

impl ValidatorInterface for RecursiveValidator {
    fn validate(
        &self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        let mut validator = self.start_recursive_context(value.clone())?;
        validator.validate(value, constraints, groups)?;
        Ok(validator.get_violations())
    }

    fn validate_property(
        &self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        let mut validator = self.start_recursive_context(Value::Object(object.clone()))?;
        validator.validate_property(object, property_name, groups)?;
        Ok(validator.get_violations())
    }

    fn validate_property_value(
        &self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        // If a class name is passed, take $value as root
        let root = if matches!(object_or_class, Value::Object(_)) {
            object_or_class.clone()
        } else {
            value.clone()
        };
        let mut validator = self.start_recursive_context(root)?;
        validator.validate_property_value(object_or_class, property_name, value, groups)?;
        Ok(validator.get_violations())
    }

    fn start_context(&self, root: Value) -> Box<dyn ContextualValidatorInterface> {
        match self.start_recursive_context(root) {
            Ok(validator) => Box::new(validator),
            // Only reached while the validator is being dropped.
            Err(error) => Box::new(FailedContext(error)),
        }
    }

    fn in_context<'a>(
        &self,
        context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        Box::new(self.contextual(ContextHolder::Borrowed(context)))
    }
}

/// A contextual validator whose context could not be made: every call
/// fails with the error.
struct FailedContext(Error);

impl ContextualValidatorInterface for FailedContext {
    fn at_path(&mut self, _path: &str) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn validate(
        &mut self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn validate_property(
        &mut self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn validate_property_value(
        &mut self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn get_violations(&self) -> ConstraintViolationList {
        ConstraintViolationList::new()
    }
}

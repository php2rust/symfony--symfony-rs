//! Port of TraceableValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Validator/TraceableValidatorTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Value};
use php2rs_rustfony_validator::Error;
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraint_violation_list::{ConstraintViolationList, ViolationRef};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::factory::MetadataFactoryInterface;
use php2rs_rustfony_validator::mapping::generic_metadata::GenericMetadata;
use php2rs_rustfony_validator::test::EchoTranslator;
use php2rs_rustfony_validator::validator::traceable_validator::{Caller, TraceableValidator};
use php2rs_rustfony_validator::validator::{
    Constraints, ContextualValidatorInterface, ValidatorInterface,
};
use php2rs_rustfony_validator::violation::constraint_violation_builder::TranslationDomain;

use crate::common::shared;

/// `createStub(ConstraintViolation::class)`.
pub(crate) fn violation_stub() -> ViolationRef {
    Arc::new(ConstraintViolation::new(
        "",
        None::<PhpString>,
        PhpArray::new(),
        Value::Null,
        None,
        Value::Null,
    ))
}

/// A contextual validator that the mock returns, known by its marker
/// violation.
struct MarkedContext(ViolationRef);

impl ContextualValidatorInterface for MarkedContext {
    fn at_path(&mut self, _path: &str) -> Result<(), Error> {
        Ok(())
    }

    fn validate(
        &mut self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn validate_property(
        &mut self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn validate_property_value(
        &mut self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn get_violations(&self) -> ConstraintViolationList {
        ConstraintViolationList::from_violations([Arc::clone(&self.0)])
    }
}

/// `createMock(ValidatorInterface::class)`: each method returns its
/// configured answer and counts its calls.
#[derive(Default)]
pub(crate) struct MockValidator {
    pub(crate) violations: ConstraintViolationList,
    pub(crate) metadata: Option<MetadataRef>,
    pub(crate) marker: Option<ViolationRef>,
    pub(crate) calls: Mutex<Vec<&'static str>>,
}

impl MockValidator {
    fn called(&self, method: &'static str) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(method);
    }

    fn count(&self, method: &str) -> usize {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|m| **m == method)
            .count()
    }

    fn context(&self) -> MarkedContext {
        MarkedContext(self.marker.clone().unwrap_or_else(violation_stub))
    }
}

impl MetadataFactoryInterface for MockValidator {
    fn get_metadata_for(&self, _value: &Value) -> Result<MetadataRef, Error> {
        self.called("getMetadataFor");
        Ok(self
            .metadata
            .clone()
            .unwrap_or_else(|| Arc::new(GenericMetadata::new())))
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        self.called("hasMetadataFor");
        false
    }
}

impl ValidatorInterface for MockValidator {
    fn validate(
        &self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.called("validate");
        Ok(self.violations.clone())
    }

    fn validate_property(
        &self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.called("validateProperty");
        Ok(self.violations.clone())
    }

    fn validate_property_value(
        &self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.called("validatePropertyValue");
        Ok(self.violations.clone())
    }

    fn start_context(&self, _root: Value) -> Box<dyn ContextualValidatorInterface> {
        self.called("startContext");
        Box::new(self.context())
    }

    fn in_context<'a>(
        &self,
        _context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        self.called("inContext");
        Box::new(self.context())
    }
}

fn same_violations(a: &ConstraintViolationList, b: &ConstraintViolationList) -> bool {
    a.count() == b.count() && a.iter().zip(b.iter()).all(|(x, y)| Arc::ptr_eq(x, y))
}

#[test]
fn testValidate() -> Result<(), Error> {
    let violations = ConstraintViolationList::from_violations([violation_stub(), violation_stub()]);
    let original = Arc::new(MockValidator {
        violations: violations.clone(),
        ..MockValidator::default()
    });

    let validator = TraceableValidator::new(original.clone(), None);

    let object = StdClass::object(PhpArray::new());
    let constraint = shared(NotNull::new(None, Common::default()));
    let constraints = Constraints::List(vec![Arc::clone(&constraint)]);
    let groups = Groups::from(["Default", "Create"]);

    validator.validate(&object, Some(constraints.clone()), Some(groups.clone()))?;
    let line = line!() - 1;

    let collected_data = validator.get_collected_data();

    assert_eq!(collected_data.len(), 1);

    let call_data = &collected_data[0];

    assert!(same_violations(
        &ConstraintViolationList::from_violations(call_data.violations.iter().cloned()),
        &violations
    ));

    assert!(call_data.value.identical(&object));
    assert_eq!(call_data.constraints, Some(constraints.clone()));
    assert!(matches!(
        &call_data.constraints,
        Some(Constraints::List(list)) if Arc::ptr_eq(&list[0], &constraint)
    ));
    assert_eq!(call_data.groups, Some(groups.clone()));

    assert_eq!(
        call_data.caller,
        Caller {
            name: "traceable_validator_test.rs".to_owned(),
            file: file!().to_owned(),
            line,
        }
    );

    validator.validate(&object, Some(constraints), Some(groups))?;
    let collected_data = validator.get_collected_data();

    assert_eq!(collected_data.len(), 2);
    assert_eq!(original.count("validate"), 2);
    Ok(())
}

#[test]
fn testForwardsToOriginalValidator() -> Result<(), Error> {
    let expected_metadata: MetadataRef = Arc::new(GenericMetadata::new());
    let marker = violation_stub();
    let expected_violations = ConstraintViolationList::from_violations([violation_stub()]);
    let original = Arc::new(MockValidator {
        violations: expected_violations.clone(),
        metadata: Some(Arc::clone(&expected_metadata)),
        marker: Some(Arc::clone(&marker)),
        ..MockValidator::default()
    });
    let validator = TraceableValidator::new(original.clone(), None);

    let metadata = validator.get_metadata_for(&Value::from("value"))?;
    assert!(
        Arc::ptr_eq(&metadata, &expected_metadata),
        "returns original validator getMetadataFor() result"
    );
    assert_eq!(original.count("getMetadataFor"), 1);

    assert!(
        !validator.has_metadata_for(&Value::from("value")),
        "returns original validator hasMetadataFor() result"
    );
    assert_eq!(original.count("hasMetadataFor"), 1);

    let mut context = ExecutionContext::new(
        original.clone(),
        Value::Null,
        Arc::new(EchoTranslator),
        TranslationDomain::Default,
    );
    let contextual = validator.in_context(&mut context);
    assert!(
        Arc::ptr_eq(
            &contextual
                .get_violations()
                .iter()
                .next()
                .cloned()
                .unwrap_or_else(violation_stub),
            &marker
        ),
        "returns original validator inContext() result"
    );
    drop(contextual);
    assert_eq!(original.count("inContext"), 1);

    let contextual = validator.start_context(Value::Null);
    assert!(
        Arc::ptr_eq(
            &contextual
                .get_violations()
                .iter()
                .next()
                .cloned()
                .unwrap_or_else(violation_stub),
            &marker
        ),
        "returns original validator startContext() result"
    );
    assert_eq!(original.count("startContext"), 1);

    let Value::Object(object) = StdClass::object(PhpArray::new()) else {
        unreachable!("StdClass::object() is an object");
    };

    assert!(
        same_violations(
            &validator.validate(&Value::from("value"), None, None)?,
            &expected_violations
        ),
        "returns original validator validate() result"
    );
    assert_eq!(original.count("validate"), 1);

    assert!(
        same_violations(
            &validator.validate_property(&object, "property", None)?,
            &expected_violations
        ),
        "returns original validator validateProperty() result"
    );
    assert_eq!(original.count("validateProperty"), 1);

    assert!(
        same_violations(
            &validator.validate_property_value(
                &Value::Object(object.clone()),
                "property",
                &Value::from("value"),
                None
            )?,
            &expected_violations
        ),
        "returns original validator validatePropertyValue() result"
    );
    assert_eq!(original.count("validatePropertyValue"), 1);
    Ok(())
}

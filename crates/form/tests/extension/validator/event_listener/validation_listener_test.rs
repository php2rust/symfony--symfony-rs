//! Port of Extension/Validator/EventListener/ValidationListenerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/EventListener/ValidationListenerTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::validator::constraints::Form as FormConstraint;
use php2rs_rustfony_form::extension::validator::event_listener::validation_listener::ValidationListener;
use php2rs_rustfony_form::extension::validator::violation_mapper::ViolationMapper;
use php2rs_rustfony_form::form_config_interface::{FormConfigBuilderInterface, FormConfigRef};
use php2rs_rustfony_form::form_error_iterator::FormErrorIterator;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_interface::{Child, FormInterface, FormRef, form_object, form_of};
use php2rs_rustfony_form::{Form, FormBuilder, FormConfigBuilder, FormErrorRef, FormViewRef};
use symfony_event_dispatcher::EventDispatcher;
use symfony_property_access::PropertyPath;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};
use symfony_validator::constraint_violation_list::{ConstraintViolationList, ViolationRef};
use symfony_validator::constraints::Common;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::groups::Groups;
use symfony_validator::mapping::MetadataRef;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::validation;
use symfony_validator::validator::recursive_validator::RecursiveValidator;
use symfony_validator::validator::{Constraints, ContextualValidatorInterface, ValidatorInterface};

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

const MESSAGE: &str = "Message";
const MESSAGE_TEMPLATE: &str = "Message template";

/// `$this->params`.
fn params() -> PhpArray {
    arr! { "foo" => "bar" }
}

/// `setUp()`: `$this->listener`.
fn listener() -> ValidationListener {
    ValidationListener::new(
        validation::create_validator(),
        Arc::new(ViolationMapper::default()),
    )
}

/// `new FormConfigBuilder($name, null, new EventDispatcher())`.
fn config(name: &str) -> Result<Arc<FormConfigBuilder>> {
    Ok(Arc::new(FormConfigBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        PhpArray::new(),
    )?))
}

/// `createForm($name, $compound)`.
fn create_form(name: &str, compound: bool) -> Result<FormRef> {
    let factory = FormFactoryBuilder::new(false).get_form_factory();
    let config = FormBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        factory,
        PhpArray::new(),
    )?;
    config.set_compound(compound)?;

    if compound {
        config.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    }

    Ok(Form::new(config as FormConfigRef)?)
}

/// `new ConstraintViolation($this->message, $this->messageTemplate,
/// $this->params, null, 'data', null, null, $code, new FormConstraint())`.
fn violation(code: Option<&str>) -> ViolationRef {
    let constraint: ConstraintRef = Arc::new(FormConstraint::new(Common::default()));
    Arc::new(
        ConstraintViolation::new(
            MESSAGE,
            Some(PhpString::from(MESSAGE_TEMPLATE)),
            params(),
            Value::Null,
            Some("data".to_owned()),
            Value::Null,
        )
        .with_code(code.map(str::to_owned))
        .with_constraint(Some(constraint)),
    )
}

/// `assertSame($violation, $form->getErrors()[0]->getCause())`.
fn assert_cause(form: &FormRef, violation: &ViolationRef) -> Result {
    let errors = form.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    let cause = errors
        .offset_get(0)?
        .error()
        .and_then(|error| ViolationObject::of(error.get_cause()));
    assert!(cause.is_some_and(|cause| Arc::ptr_eq(&cause, violation)));
    Ok(())
}

// More specific mapping tests can be found in ViolationMapperTest
#[test]
fn testMapViolation() -> Result {
    let violation = violation(None);
    let form: FormRef = Form::new(config("street")? as FormConfigRef)?;
    form.submit(Value::Null, true)?;

    let validator = Arc::new(DummyValidator::new(violation.clone()));
    let listener = ValidationListener::new(validator, Arc::new(ViolationMapper::default()));
    listener.validate_form(&FormEvent::new(Kind::Form, form.clone(), Value::Null))?;

    assert_cause(&form, &violation)
}

/// Not upstream: the error of a form has a violation with the form as its
/// root. PHP's garbage collector frees this cycle; here the violation in the
/// error does not keep the form alive.
#[test]
fn an_error_does_not_keep_its_form_alive() -> Result {
    let form: FormRef = Form::new(config("street")? as FormConfigRef)?;
    form.submit(Value::Null, true)?;
    let violation = ConstraintViolation::new(
        MESSAGE,
        None,
        params(),
        form_object(&form),
        Some("data".to_owned()),
        form_object(&form),
    );
    let validator = Arc::new(DummyValidator::new(Arc::new(violation)));
    let listener = ValidationListener::new(validator, Arc::new(ViolationMapper::default()));
    listener.validate_form(&FormEvent::new(Kind::Form, form.clone(), Value::Null))?;
    drop(listener);

    let errors = form.get_errors(false, true)?;
    let error = errors.offset_get(0)?.error().cloned();
    let cause = error.and_then(|error| ViolationObject::of(error.get_cause()));
    let root = cause.and_then(|cause| form_of(cause.get_root()));
    assert!(root.is_some_and(|root| Arc::ptr_eq(&root, &form)));

    drop(errors);
    let form = {
        let kept = Arc::downgrade(&form);
        drop(form);
        kept
    };
    assert!(form.upgrade().is_none());
    Ok(())
}

#[test]
fn testMapViolationAllowsNonSyncIfInvalid() -> Result {
    let violation = violation(Some(FormConstraint::NOT_SYNCHRONIZED_ERROR));
    let form: FormRef = Arc::new(SubmittedNotSynchronizedForm {
        inner: Form::new(config("street")? as FormConfigRef)?,
    });

    let validator = Arc::new(DummyValidator::new(violation.clone()));
    let listener = ValidationListener::new(validator, Arc::new(ViolationMapper::default()));
    listener.validate_form(&FormEvent::new(Kind::Form, form.clone(), Value::Null))?;

    assert_cause(&form, &violation)
}

#[test]
fn testValidateIgnoresNonRoot() -> Result {
    let child_form = create_form("child", false)?;

    let form = create_form("", true)?;
    form.add(Child::Form(child_form.clone()), None, &PhpArray::new())?;

    form.submit(Value::Array(arr! { "child" => Value::Null }), true)?;

    listener().validate_form(&FormEvent::new(Kind::Form, child_form.clone(), Value::Null))?;

    assert!(child_form.is_valid()?);
    Ok(())
}

#[test]
fn testValidateWithEmptyViolationList() -> Result {
    let form = create_form("", false)?;
    form.submit(Value::Null, true)?;

    listener().validate_form(&FormEvent::new(Kind::Form, form.clone(), Value::Null))?;

    assert!(form.is_valid()?);
    Ok(())
}

/// `SubmittedNotSynchronizedForm`: a form that says it is submitted and
/// not synchronized.
struct SubmittedNotSynchronizedForm {
    inner: FormRef,
}

impl FormInterface for SubmittedNotSynchronizedForm {
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error> {
        self.inner.set_parent(parent)
    }

    fn get_parent(&self) -> Option<FormRef> {
        self.inner.get_parent()
    }

    fn add(&self, child: Child, type_: Option<&str>, options: &PhpArray) -> Result<(), Error> {
        self.inner.add(child, type_, options)
    }

    fn get(&self, name: &str) -> Result<FormRef, Error> {
        self.inner.get(name)
    }

    fn has(&self, name: &str) -> bool {
        self.inner.has(name)
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.inner.remove(name)
    }

    fn all(&self) -> Vec<(String, FormRef)> {
        self.inner.all()
    }

    fn php_clone(&self) -> FormRef {
        Arc::new(Self {
            inner: self.inner.php_clone(),
        })
    }

    fn get_errors(&self, deep: bool, flatten: bool) -> Result<FormErrorIterator, Error> {
        self.inner.get_errors(deep, flatten)
    }

    fn set_data(&self, model_data: Value) -> Result<(), Error> {
        self.inner.set_data(model_data)
    }

    fn get_data(&self) -> Result<Value, Error> {
        self.inner.get_data()
    }

    fn get_norm_data(&self) -> Result<Value, Error> {
        self.inner.get_norm_data()
    }

    fn get_view_data(&self) -> Result<Value, Error> {
        self.inner.get_view_data()
    }

    fn get_extra_data(&self) -> PhpArray {
        self.inner.get_extra_data()
    }

    fn get_config(&self) -> FormConfigRef {
        self.inner.get_config()
    }

    fn is_submitted(&self) -> bool {
        true
    }

    fn get_name(&self) -> String {
        self.inner.get_name()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        self.inner.get_property_path()
    }

    fn add_error(&self, error: FormErrorRef) -> Result<(), Error> {
        self.inner.add_error(error)
    }

    fn is_valid(&self) -> Result<bool, Error> {
        self.inner.is_valid()
    }

    fn is_required(&self) -> bool {
        self.inner.is_required()
    }

    fn is_disabled(&self) -> bool {
        self.inner.is_disabled()
    }

    fn is_empty(&self) -> Result<bool, Error> {
        self.inner.is_empty()
    }

    fn is_synchronized(&self) -> bool {
        false
    }

    fn get_transformation_failure(&self) -> Option<Error> {
        self.inner.get_transformation_failure()
    }

    fn initialize(&self) -> Result<(), Error> {
        self.inner.initialize()
    }

    fn handle_request(&self, request: &Value) -> Result<(), Error> {
        self.inner.handle_request(request)
    }

    fn submit(&self, submitted_data: Value, clear_missing: bool) -> Result<(), Error> {
        self.inner.submit(submitted_data, clear_missing)
    }

    fn get_root(&self) -> FormRef {
        self.inner.get_root()
    }

    fn is_root(&self) -> bool {
        self.inner.is_root()
    }

    fn create_view(&self, parent: Option<&FormViewRef>) -> Result<FormViewRef, Error> {
        self.inner.create_view(parent)
    }

    fn clear_errors(&self, deep: bool) -> bool {
        self.inner.clear_errors(deep)
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Extension\\Validator\\EventListener\\SubmittedNotSynchronizedForm"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `DummyValidator`: `validate()` returns the one violation. PHP's other
/// methods return nothing (a `TypeError` if called); here they use a real
/// validator.
struct DummyValidator {
    violation: ViolationRef,
    validator: Arc<RecursiveValidator>,
}

impl DummyValidator {
    fn new(violation: ViolationRef) -> Self {
        Self {
            violation,
            validator: validation::create_validator(),
        }
    }
}

impl MetadataFactoryInterface for DummyValidator {
    fn get_metadata_for(
        &self,
        value: &Value,
    ) -> std::result::Result<MetadataRef, symfony_validator::Error> {
        self.validator.get_metadata_for(value)
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        self.validator.has_metadata_for(value)
    }
}

impl ValidatorInterface for DummyValidator {
    fn validate(
        &self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, symfony_validator::Error> {
        Ok(ConstraintViolationList::from_violations([self
            .violation
            .clone()]))
    }

    fn validate_property(
        &self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, symfony_validator::Error> {
        self.validator
            .validate_property(object, property_name, groups)
    }

    fn validate_property_value(
        &self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, symfony_validator::Error> {
        self.validator
            .validate_property_value(object_or_class, property_name, value, groups)
    }

    fn start_context(&self, root: Value) -> Box<dyn ContextualValidatorInterface> {
        self.validator.start_context(root)
    }

    fn in_context<'a>(
        &self,
        context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        self.validator.in_context(context)
    }
}

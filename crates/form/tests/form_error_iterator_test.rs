//! Port of FormErrorIteratorTest.php.
//!
//! Upstream: symfony/form Tests/FormErrorIteratorTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_event_dispatcher::EventDispatcher;
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_error::FormError;
use symfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use symfony_form::{FormBuilder, FormFactory, FormRegistry};
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};

/// `new FormError($message, null, [], null, new ConstraintViolation($message,
/// null, [], null, '', null, null, $code))`.
fn error(message: &str, code: &str) -> symfony_form::form_error::FormErrorRef {
    let cause = ConstraintViolation::new(
        message,
        None,
        PhpArray::new(),
        Value::Null,
        Some(String::new()),
        Value::Null,
    )
    .with_code(Some(code.to_owned()));
    FormError::new(
        message,
        None,
        PhpArray::new(),
        None,
        ViolationObject::value(Arc::new(cause)),
    )
}

#[test]
fn testFindByCodes() -> Result<(), Error> {
    // `findByCodesProvider()`.
    let find_by_codes_provider: [(&[&str], usize); 3] =
        [(&["code1"], 2), (&["code1", "code2"], 3), (&["code3"], 0)];
    for (code, violations_count) in find_by_codes_provider {
        let form_builder = FormBuilder::new(
            Some("form"),
            None,
            Arc::new(EventDispatcher::new()),
            FormFactory::new(Arc::new(FormRegistry::new(
                Vec::new(),
                Arc::new(ResolvedFormTypeFactory),
            ))),
            PhpArray::new(),
        )?;

        let form = form_builder.get_form()?;

        form.add_error(error("Error 1!", "code1"))?;
        form.add_error(error("Error 2!", "code1"))?;
        form.add_error(error("Error 3!", "code2"))?;
        let form_errors = form.get_errors(false, true)?;

        let specific_form_errors = form_errors.find_by_codes(code);
        assert_eq!(violations_count, specific_form_errors.count(), "{code:?}");
    }
    Ok(())
}

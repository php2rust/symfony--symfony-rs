//! Port of FormErrorIteratorTest.php.
//!
//! Upstream: symfony/form Tests/FormErrorIteratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{form_type, text_type};
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_error::FormError;
use php2rs_rustfony_form::form_error_iterator::ErrorItem;
use php2rs_rustfony_form::form_interface::Child;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{FormBuilder, FormFactory, FormRegistry, forms};
use symfony_event_dispatcher::EventDispatcher;
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};

/// `new FormError($message, null, [], null, new ConstraintViolation($message,
/// null, [], null, '', null, null, $code))`.
fn error(message: &str, code: &str) -> php2rs_rustfony_form::form_error::FormErrorRef {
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

#[test]
fn testFindByCodesInNestedErrors() -> Result<(), Error> {
    let form =
        forms::create_form_factory().create(form_type::CLASS, Value::Null, PhpArray::new())?;
    for name in ["foo", "bar"] {
        let options = PhpArray::new();
        form.add(
            Child::Name(name.to_owned()),
            Some(text_type::CLASS),
            &options,
        )?;
    }
    let bar = form.get("bar")?;
    let error1 = error("Error 1!", "code1");
    let error4 = error("Error 4!", "code1");
    form.add_error(Arc::clone(&error1))?;
    form.get("foo")?.add_error(error("Error 2!", "code2"))?;
    bar.add_error(error("Error 3!", "code2"))?;
    bar.add_error(Arc::clone(&error4))?;

    let found = form.get_errors(true, false)?.find_by_codes(&["code1"]);

    assert_eq!(2, found.into_iter().count());
    assert!(matches!(found.offset_get(0)?, ErrorItem::Error(error) if Arc::ptr_eq(error, &error1)));
    let ErrorItem::Iterator(nested) = found.offset_get(1)? else {
        panic!("not a nested iterator");
    };
    assert!(Arc::ptr_eq(&bar, nested.get_form()));
    assert_eq!(1, nested.into_iter().count());
    assert!(
        matches!(nested.offset_get(0)?, ErrorItem::Error(error) if Arc::ptr_eq(error, &error4))
    );
    Ok(())
}

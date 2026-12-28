//! Port of Extension/Core/Type/ButtonTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ButtonTypeTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::Button;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::button_type;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_view::FormViewRef;

use super::base_type_test_case::{self as base, Case, FORM_TYPE, assert_identical};
use crate::common::assert_exception;

const CASE: Case = Case::new(button_type::CLASS);

/// `$view->vars['attr']`.
fn attr(view: &FormViewRef) -> PhpArray {
    match base::var(view, "attr") {
        Value::Array(attr) => attr,
        other => panic!("attr is not an array: {other:?}"),
    }
}

/// `$view->vars['attr']['form']`, if it is set.
fn attr_form(view: &FormViewRef) -> Option<Value> {
    attr(view).get(&Key::from("form")).cloned()
}

/// `$this->factory->createNamedBuilder($name, FormType::class, null, $options)`
/// with the two children `child1` and `child2` of the tested type: the view.
fn view_with_children(
    case: &Case,
    name: &str,
    options: PhpArray,
    child1_options: PhpArray,
) -> Result<FormViewRef, Error> {
    let factory: FormFactoryRef = base::factory();
    let builder = factory.create_named_builder(name, FORM_TYPE, Value::Null, options)?;
    base::add(&builder, "child1", case.tested_type, child1_options)?;
    base::add(&builder, "child2", case.tested_type, PhpArray::new())?;
    builder.get_form()?.create_view(None)
}

pub(super) fn test_create_button_instances(case: &Case) -> Result<(), Error> {
    let form = base::factory().create(case.tested_type, Value::Null, PhpArray::new())?;

    assert!(form.as_any().downcast_ref::<Button>().is_some());
    Ok(())
}

pub(super) fn test_submit_null_uses_default_empty_data(case: &Case) {
    let result =
        base::test_submit_null_uses_default_empty_data(case, Value::from("empty"), Value::Null);

    if let Err(error) = &result {
        assert_eq!("Buttons do not support empty data.", error.message);
    }
    assert_exception("BadMethodCallException", result);
}

pub(super) fn test_form_attr_on_root(case: &Case) -> Result<(), Error> {
    let view = view_with_children(case, "parent", arr!["form_attr" => true], PhpArray::new())?;

    assert!(attr_form(&view).is_none());
    let id = base::var(&view, "form_id");
    assert_identical(
        &id,
        &attr_form(&base::child(&view, "child1")).unwrap_or(Value::Null),
    );
    assert_identical(
        &id,
        &attr_form(&base::child(&view, "child2")).unwrap_or(Value::Null),
    );
    Ok(())
}

pub(super) fn test_form_attr_on_child(case: &Case) -> Result<(), Error> {
    let view = view_with_children(case, "parent", PhpArray::new(), arr!["form_attr" => true])?;

    assert!(attr_form(&view).is_none());
    let id = base::var(&view, "form_id");
    assert_identical(
        &id,
        &attr_form(&base::child(&view, "child1")).unwrap_or(Value::Null),
    );
    assert!(attr_form(&base::child(&view, "child2")).is_none());
    Ok(())
}

pub(super) fn test_form_attr_as_bool_with_no_id(case: &Case) {
    let result = view_with_children(case, "", arr!["form_attr" => true], PhpArray::new());

    match result {
        Err(error) => {
            assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
            assert!(error.message.contains("form_attr"));
        }
        Ok(_) => panic!("expected a LogicException"),
    }
}

pub(super) fn test_form_attr_as_string_with_no_id(case: &Case) -> Result<(), Error> {
    let string_id = "custom-identifier";
    let view = view_with_children(case, "", arr!["form_attr" => string_id], PhpArray::new())?;

    assert!(attr_form(&view).is_none());
    assert_identical(&Value::from(string_id), &base::var(&view, "id"));
    let id = base::var(&view, "form_id");
    assert_identical(
        &id,
        &attr_form(&base::child(&view, "child1")).unwrap_or(Value::Null),
    );
    assert_identical(
        &id,
        &attr_form(&base::child(&view, "child2")).unwrap_or(Value::Null),
    );
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    base::test_pass_multipart_false_to_view(&CASE)
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::Null)
}

// The tests of `ButtonTypeTest`.

#[test]
fn testCreateButtonInstances() -> Result<(), Error> {
    test_create_button_instances(&CASE)
}

#[test]
fn testFormAttrOnRoot() -> Result<(), Error> {
    test_form_attr_on_root(&CASE)
}

#[test]
fn testFormAttrOnChild() -> Result<(), Error> {
    test_form_attr_on_child(&CASE)
}

#[test]
fn testFormAttrAsBoolWithNoId() {
    test_form_attr_as_bool_with_no_id(&CASE);
}

#[test]
fn testFormAttrAsStringWithNoId() -> Result<(), Error> {
    test_form_attr_as_string_with_no_id(&CASE)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() {
    test_submit_null_uses_default_empty_data(&CASE);
}

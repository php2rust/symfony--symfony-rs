//! Port of Extension/Validator/ConstructorMappingValidationTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/ConstructorMappingValidationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::extension::core::types::{date_type, form_type, text_type};
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::{FormRef, forms};
use symfony_validator::validator_builder::ValidatorBuilder;

use crate::common::{date_immutable, error_messages, with_defaults};
use crate::fixtures::classes::{self, READONLY_SIGN_UP};

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `setUp()`: `$this->factory`.
fn factory() -> Result<FormFactoryRef> {
    classes::load();
    let mut validator = ValidatorBuilder::new();
    validator.enable_attribute_mapping()?;
    let extension = validator_extension(validator.get_validator(), None, None, None)?;
    let factory: FormFactoryRef = forms::create_form_factory_builder()
        .add_extension(Arc::new(extension))
        .get_form_factory();
    Ok(factory)
}

fn add_email(builder: &FormBuilderRef) -> Result {
    builder.add(
        BuilderChild::from("email"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    Ok(())
}

fn add_birth_date(builder: &FormBuilderRef) -> Result {
    builder.add(
        BuilderChild::from("birthDate"),
        Some(date_type::CLASS),
        arr!["widget" => "single_text", "input" => "datetime_immutable"],
    )?;
    Ok(())
}

/// `$builder->create($name, FormType::class, ['inherit_data' => true])`.
fn create_inheriting(builder: &FormBuilderRef, name: &str) -> Result<FormBuilderRef> {
    Ok(builder.create(name, Some(form_type::CLASS), arr!["inherit_data" => true])?)
}

fn add_builder(builder: &FormBuilderRef, child: FormBuilderRef) -> Result {
    builder.add(BuilderChild::Builder(child), None, PhpArray::new())?;
    Ok(())
}

/// `createSignUpFormWithIdentity($name)`.
fn create_sign_up_form_with_identity(name: &str) -> Result<FormBuilderRef> {
    let builder = factory()?.create_named_builder(
        name,
        form_type::CLASS,
        Value::Null,
        arr!["data_class" => READONLY_SIGN_UP, "auto_initialize" => false],
    )?;
    add_email(&builder)?;
    let identity = create_inheriting(&builder, "identity")?;
    add_birth_date(&identity)?;
    add_builder(&builder, identity)?;
    Ok(builder)
}

/// `createSignUpFormWithNestedIdentity()`.
fn create_sign_up_form_with_nested_identity() -> Result<FormRef> {
    let builder = factory()?.create_builder(
        form_type::CLASS,
        Value::Null,
        arr!["data_class" => READONLY_SIGN_UP],
    )?;
    add_email(&builder)?;
    let identity = create_inheriting(&builder, "identity")?;
    let dates = create_inheriting(&identity, "dates")?;
    add_birth_date(&dates)?;
    add_builder(&identity, dates)?;
    add_builder(&builder, identity)?;
    Ok(builder.get_form()?)
}

/// `createSignUpForm($data, $options)`.
fn create_sign_up_form(data: Value, options: &PhpArray) -> Result<FormRef> {
    let builder = factory()?.create_builder(
        form_type::CLASS,
        data,
        with_defaults(arr!["data_class" => READONLY_SIGN_UP], options),
    )?;
    add_email(&builder)?;
    add_birth_date(&builder)?;
    Ok(builder.get_form()?)
}

/// `createSignUpForm()`, submitted.
fn submit_sign_up(email: &str, birth_date: &str) -> Result<FormRef> {
    let form = create_sign_up_form(Value::Null, &PhpArray::new())?;
    submit(&form, arr!["email" => email, "birthDate" => birth_date])?;
    Ok(form)
}

fn submit(form: &FormRef, data: PhpArray) -> Result {
    form.submit(Value::from(data), true)?;
    Ok(())
}

/// `assertSame($expected, $this->getMessages($form->get($name)...))`.
#[track_caller]
fn assert_messages(expected: &[&str], form: &FormRef, path: &[&str]) -> Result {
    let mut form = Arc::clone(form);
    for name in path {
        form = form.get(name)?;
    }
    assert_eq!(expected, error_messages(&form)?);
    Ok(())
}

const BLANK: &str = "This value should not be blank.";
const INVALID: &str = "This value is not valid.";
const INVALID_DATE: &str = "Please enter a valid date.";

#[test]
fn testConstraintsOfTheArgumentAreReportedOnItsEmptyField() -> Result {
    let form = submit_sign_up("", "2000-01-02")?;

    assert!(!form.is_valid()?);
    assert_messages(&[], &form, &[])?;
    assert_messages(&[BLANK], &form, &["email"])
}

#[test]
fn testInvalidMessageOfAnEmptyFieldIsReportedWhenTheConstraintsOfTheArgumentPass() -> Result {
    let form = submit_sign_up("fabien@example.com", "")?;

    assert!(!form.is_valid()?);
    assert_messages(&[], &form, &[])?;
    assert_messages(&[INVALID_DATE], &form, &["birthDate"])
}

#[test]
fn testAllEmptyFieldsAreReported() -> Result {
    let form = submit_sign_up("", "")?;

    assert_messages(&[], &form, &[])?;
    assert_messages(&[BLANK], &form, &["email"])?;
    assert_messages(&[INVALID_DATE], &form, &["birthDate"])
}

#[test]
fn testEmptyFieldIsReportedNextToAnUnsynchronizedField() -> Result {
    let form = submit_sign_up("", "tomorrow")?;

    assert_messages(&[], &form, &[])?;
    assert_messages(&[BLANK], &form, &["email"])?;
    assert_messages(&[INVALID_DATE], &form, &["birthDate"])
}

#[test]
fn testEmptyFieldIsReportedWhenTheDataIsReplaced() -> Result {
    let data = classes::new(
        READONLY_SIGN_UP,
        list!["fabien@example.com", date_immutable("2000-01-02")],
    );
    let form = create_sign_up_form(data, &PhpArray::new())?;

    submit(&form, arr!["email" => "", "birthDate" => "2000-01-02"])?;

    assert_messages(&[], &form, &[])?;
    assert_messages(&[BLANK], &form, &["email"])
}

#[test]
fn testConstraintsOfTheArgumentAreValidatedInTheGroupsOfTheForm() -> Result {
    let form = create_sign_up_form(Value::Null, &arr!["validation_groups" => list!["Other"]])?;

    submit(&form, arr!["email" => "", "birthDate" => "2000-01-02"])?;

    assert_messages(&[], &form, &[])?;
    assert_messages(&[INVALID], &form, &["email"])
}

#[test]
fn testUnsynchronizedFieldOfAFormInheritingDataIsReported() -> Result {
    let form = create_sign_up_form_with_identity("form")?.get_form()?;

    submit(
        &form,
        arr!["email" => "fabien@example.com", "identity" => arr!["birthDate" => "tomorrow"]],
    )?;

    assert!(!form.is_valid()?);
    assert_messages(&[], &form, &[])?;
    assert_messages(&[INVALID_DATE], &form, &["identity", "birthDate"])
}

#[test]
fn testUnsynchronizedFormInheritingDataIsReported() -> Result {
    let form = create_sign_up_form_with_identity("form")?.get_form()?;

    submit(
        &form,
        arr!["email" => "fabien@example.com", "identity" => "tomorrow"],
    )?;

    assert!(!form.is_valid()?);
    assert_messages(&[INVALID], &form, &["identity"])
}

#[test]
fn testParentIsInvalidWhenAFieldOfAFormInheritingDataIsUnsynchronized() -> Result {
    let builder = factory()?.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    add_builder(&builder, create_sign_up_form_with_identity("signUp")?)?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["signUp" => arr![
            "email" => "fabien@example.com",
            "identity" => arr!["birthDate" => "tomorrow"],
        ]],
    )?;

    assert!(!form.is_valid()?);
    assert_messages(&[INVALID_DATE], &form, &["signUp", "identity", "birthDate"])
}

#[test]
fn testUnsynchronizedFieldTwoLevelsOfInheritedDataBelowIsReported() -> Result {
    let form = create_sign_up_form_with_nested_identity()?;

    submit(
        &form,
        arr![
            "email" => "fabien@example.com",
            "identity" => arr!["dates" => arr!["birthDate" => "tomorrow"]],
        ],
    )?;

    assert!(!form.is_valid()?);
    assert_messages(&[], &form, &[])?;
    assert_messages(&[], &form, &["identity"])?;
    assert_messages(&[], &form, &["identity", "dates"])?;
    assert_messages(&[INVALID_DATE], &form, &["identity", "dates", "birthDate"])
}

#[test]
fn testUnsynchronizedFormInheritingTheDataOfAFormInheritingDataIsReported() -> Result {
    let form = create_sign_up_form_with_nested_identity()?;

    submit(
        &form,
        arr!["email" => "fabien@example.com", "identity" => arr!["dates" => "tomorrow"]],
    )?;

    assert!(!form.is_valid()?);
    assert_messages(&[], &form, &[])?;
    assert_messages(&[INVALID], &form, &["identity", "dates"])
}

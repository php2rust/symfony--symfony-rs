//! Port of Extension/Core/Type/BaseTypeTestCase.php and
//! Test/TypeTestCase.php: the tests that every type's test class runs.
//!
//! Each test class calls these functions from its own `#[test]`s, with
//! its [`Case`] (`TESTED_TYPE` and `getTestOptions()`).
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/BaseTypeTestCase.php Test/TypeTestCase.php Test/FormIntegrationTestCase.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::{FormRef, FormViewRef, forms};

use crate::common::assert_equals;

/// `FormTypeTest::TESTED_TYPE`.
pub const FORM_TYPE: &str = form_type::CLASS;

/// A type's test class: `TESTED_TYPE` and `getTestOptions()`.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub tested_type: &'static str,
    pub test_options: fn() -> PhpArray,
}

impl Case {
    /// A test class without test options.
    pub const fn new(tested_type: &'static str) -> Self {
        Self {
            tested_type,
            test_options: PhpArray::new,
        }
    }

    /// `array_merge($this->getTestOptions(), $options)`.
    pub fn options(&self, options: &PhpArray) -> PhpArray {
        let mut merged = (self.test_options)();
        for (key, value) in options.iter() {
            merged.insert(key.clone(), value.clone());
        }
        merged
    }

    /// `$this->factory->create($this->getTestedType(), null, $options)`.
    pub fn create(&self, options: &PhpArray) -> Result<FormRef, Error> {
        factory().create(self.tested_type, Value::Null, self.options(options))
    }
}

/// `FormIntegrationTestCase::setUp()`: `$this->factory`.
pub fn factory() -> FormFactoryRef {
    forms::create_form_factory()
}

/// `$factory->createNamedBuilder($name, FormTypeTest::TESTED_TYPE, null, $options)`.
pub fn parent_builder(
    factory: &FormFactoryRef,
    options: PhpArray,
) -> Result<FormBuilderRef, Error> {
    factory.create_named_builder("parent", FORM_TYPE, Value::Null, options)
}

/// `$builder->add($name, $type, $options)`.
pub fn add(
    builder: &FormBuilderRef,
    name: &str,
    type_: &str,
    options: PhpArray,
) -> Result<(), Error> {
    builder.add(BuilderChild::Name(name.to_owned()), Some(type_), options)?;
    Ok(())
}

/// `$view[$name]`.
#[track_caller]
pub fn child(view: &FormViewRef, name: &str) -> FormViewRef {
    view.offset_get(name)
        .unwrap_or_else(|| panic!("no child view \"{name}\""))
}

/// `$view->vars[$name]`.
pub fn var(view: &FormViewRef, name: &str) -> Value {
    view.var(name)
}

/// `assertSame($expected, $actual)`.
#[track_caller]
pub fn assert_identical(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `->add('child', $this->getTestedType(), $options)->getForm()->createView()`
/// under a `FormType` parent with `parent_options`: the child's view.
fn child_view(
    case: &Case,
    parent_options: PhpArray,
    options: &PhpArray,
) -> Result<FormViewRef, Error> {
    let builder = parent_builder(&factory(), parent_options)?;
    add(&builder, "child", case.tested_type, case.options(options))?;
    let view = builder.get_form()?.create_view(None)?;
    Ok(child(&view, "child"))
}

pub fn test_pass_disabled_as_option(case: &Case) -> Result<(), Error> {
    let form = case.create(&arr!["disabled" => true])?;

    assert!(form.is_disabled());
    Ok(())
}

pub fn test_pass_id_and_name_to_view(case: &Case) -> Result<(), Error> {
    let view = factory()
        .create_named(
            "name",
            case.tested_type,
            Value::Null,
            case.options(&PhpArray::new()),
        )?
        .create_view(None)?;

    assert_equals(&Value::from("name"), &var(&view, "id"));
    assert_equals(&Value::from("name"), &var(&view, "name"));
    assert_equals(&Value::from("name"), &var(&view, "full_name"));
    Ok(())
}

pub fn test_pass_id_and_name_to_view_with_parent(case: &Case) -> Result<(), Error> {
    let view = child_view(case, PhpArray::new(), &PhpArray::new())?;

    assert_equals(&Value::from("parent_child"), &var(&view, "id"));
    assert_equals(&Value::from("child"), &var(&view, "name"));
    assert_equals(&Value::from("parent[child]"), &var(&view, "full_name"));
    Ok(())
}

pub fn test_pass_id_and_name_to_view_with_grand_parent(case: &Case) -> Result<(), Error> {
    let builder = parent_builder(&factory(), PhpArray::new())?;
    add(&builder, "child", FORM_TYPE, PhpArray::new())?;
    add(
        &builder.get("child")?,
        "grand_child",
        case.tested_type,
        case.options(&PhpArray::new()),
    )?;
    let view = builder.get_form()?.create_view(None)?;
    let view = child(&child(&view, "child"), "grand_child");

    assert_equals(&Value::from("parent_child_grand_child"), &var(&view, "id"));
    assert_equals(&Value::from("grand_child"), &var(&view, "name"));
    assert_equals(
        &Value::from("parent[child][grand_child]"),
        &var(&view, "full_name"),
    );
    Ok(())
}

pub fn test_pass_translation_domain_to_view(case: &Case) -> Result<(), Error> {
    let view = case
        .create(&arr!["translation_domain" => "domain"])?
        .create_view(None)?;

    assert_identical(&Value::from("domain"), &var(&view, "translation_domain"));
    Ok(())
}

pub fn test_inherit_translation_domain_from_parent(case: &Case) -> Result<(), Error> {
    let view = child_view(
        case,
        arr!["translation_domain" => "domain"],
        &PhpArray::new(),
    )?;

    assert_equals(&Value::from("domain"), &var(&view, "translation_domain"));
    Ok(())
}

pub fn test_prefer_own_translation_domain(case: &Case) -> Result<(), Error> {
    let view = child_view(
        case,
        arr!["translation_domain" => "parent_domain"],
        &arr!["translation_domain" => "domain"],
    )?;

    assert_equals(&Value::from("domain"), &var(&view, "translation_domain"));
    Ok(())
}

pub fn test_default_translation_domain(case: &Case) -> Result<(), Error> {
    let view = child_view(case, PhpArray::new(), &PhpArray::new())?;

    assert_identical(&Value::Null, &var(&view, "translation_domain"));
    Ok(())
}

/// `testPass{Label,Attr}TranslationParametersToView`.
fn pass_translation_parameters_to_view(case: &Case, option: &str) -> Result<(), Error> {
    let mut options = PhpArray::new();
    options.insert(Key::from(option), Value::from(arr!["%param%" => "value"]));
    let view = case.create(&options)?.create_view(None)?;

    assert_identical(
        &Value::from(arr!["%param%" => "value"]),
        &var(&view, option),
    );
    Ok(())
}

pub fn test_pass_label_translation_parameters_to_view(case: &Case) -> Result<(), Error> {
    pass_translation_parameters_to_view(case, "label_translation_parameters")
}

pub fn test_pass_attr_translation_parameters_to_view(case: &Case) -> Result<(), Error> {
    pass_translation_parameters_to_view(case, "attr_translation_parameters")
}

/// `testInherit{Label,Attr}TranslationParametersFromParent`.
fn inherit_translation_parameters_from_parent(case: &Case, option: &str) -> Result<(), Error> {
    let mut parent_options = PhpArray::new();
    parent_options.insert(Key::from(option), Value::from(arr!["%param%" => "value"]));
    let view = child_view(case, parent_options, &PhpArray::new())?;

    assert_equals(
        &Value::from(arr!["%param%" => "value"]),
        &var(&view, option),
    );
    Ok(())
}

pub fn test_inherit_label_translation_parameters_from_parent(case: &Case) -> Result<(), Error> {
    inherit_translation_parameters_from_parent(case, "label_translation_parameters")
}

pub fn test_inherit_attr_translation_parameters_from_parent(case: &Case) -> Result<(), Error> {
    inherit_translation_parameters_from_parent(case, "attr_translation_parameters")
}

/// `testPreferOwn{Label,Attr}TranslationParameters`.
fn prefer_own_translation_parameters(case: &Case, option: &str) -> Result<(), Error> {
    let mut parent_options = PhpArray::new();
    parent_options.insert(
        Key::from(option),
        Value::from(arr![
            "%parent_param%" => "parent_value",
            "%override_param%" => "parent_override_value",
        ]),
    );
    let mut options = PhpArray::new();
    options.insert(
        Key::from(option),
        Value::from(arr!["%override_param%" => "child_value"]),
    );
    let view = child_view(case, parent_options, &options)?;

    assert_equals(
        &Value::from(arr![
            "%parent_param%" => "parent_value",
            "%override_param%" => "child_value",
        ]),
        &var(&view, option),
    );
    Ok(())
}

pub fn test_prefer_own_label_translation_parameters(case: &Case) -> Result<(), Error> {
    prefer_own_translation_parameters(case, "label_translation_parameters")
}

pub fn test_prefer_own_attr_translation_parameters(case: &Case) -> Result<(), Error> {
    prefer_own_translation_parameters(case, "attr_translation_parameters")
}

pub fn test_default_label_translation_parameters(case: &Case) -> Result<(), Error> {
    let view = child_view(case, PhpArray::new(), &PhpArray::new())?;

    assert_equals(
        &Value::from(PhpArray::new()),
        &var(&view, "label_translation_parameters"),
    );
    Ok(())
}

pub fn test_default_attr_translation_parameters(case: &Case) -> Result<(), Error> {
    let view = child_view(case, PhpArray::new(), &PhpArray::new())?;

    assert_equals(
        &Value::from(PhpArray::new()),
        &var(&view, "attr_translation_parameters"),
    );
    Ok(())
}

pub fn test_pass_label_to_view(case: &Case) -> Result<(), Error> {
    let view = factory()
        .create_named(
            "__test___field",
            case.tested_type,
            Value::Null,
            case.options(&arr!["label" => "My label"]),
        )?
        .create_view(None)?;

    assert_identical(&Value::from("My label"), &var(&view, "label"));
    Ok(())
}

pub fn test_pass_multipart_false_to_view(case: &Case) -> Result<(), Error> {
    let view = case.create(&PhpArray::new())?.create_view(None)?;

    assert_identical(&Value::from(false), &var(&view, "multipart"));
    Ok(())
}

/// `testSubmitNull($expected, $norm, $view)`.
pub fn test_submit_null(
    case: &Case,
    expected: &Value,
    norm: &Value,
    view: &Value,
) -> Result<(), Error> {
    let form = case.create(&PhpArray::new())?;
    form.submit(Value::Null, true)?;

    assert_identical(expected, &form.get_data()?);
    assert_identical(norm, &form.get_norm_data()?);
    assert_identical(view, &form.get_view_data()?);
    Ok(())
}

/// `testSubmitNullUsesDefaultEmptyData($emptyData, $expectedData)`.
pub fn test_submit_null_uses_default_empty_data(
    case: &Case,
    empty_data: Value,
    expected_data: Value,
) -> Result<(), Error> {
    let builder = factory().create_builder(
        case.tested_type,
        Value::Null,
        case.options(&PhpArray::new()),
    )?;

    let (empty_data, expected_data) = if builder.get_compound() {
        let mut empty_data = PhpArray::new();
        for (name, _field) in builder.all()? {
            // empty children should map null (model data) in the compound view data
            empty_data.insert(Key::from(name.as_str()), Value::Null);
        }
        (Value::from(empty_data), expected_data)
    } else {
        // simple fields share the view and the model format, unless they use a transformer
        (empty_data.clone(), empty_data)
    };

    builder.set_empty_data(empty_data.clone())?;
    let form = builder.get_form()?;
    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

/// `TypeTestCase::assertDateIntervalEquals($expected, $actual)`.
#[track_caller]
pub fn assert_date_interval_equals(
    expected: &php2rs_compatibility_tools::value::date_interval::DateInterval,
    actual: &Value,
) {
    let actual = php2rs_rustfony_form::php::date_interval_of(actual)
        .unwrap_or_else(|| panic!("not a DateInterval: {actual:?}"));
    assert_eq!(
        expected.format("%RP%yY%mM%dDT%hH%iM%sS"),
        actual.format("%RP%yY%mM%dDT%hH%iM%sS")
    );
}

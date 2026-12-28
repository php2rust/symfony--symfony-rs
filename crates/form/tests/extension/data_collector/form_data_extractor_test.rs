//! Port of Symfony\Component\Form\Tests\Extension\DataCollector\FormDataExtractorTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/DataCollector/FormDataExtractorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::data_class_type::DataClassType;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::types::hidden_type::{self, HiddenType};
use php2rs_rustfony_form::extension::data_collector::form_data_extractor::form_id;
use php2rs_rustfony_form::extension::data_collector::{
    FormDataExtractor, FormDataExtractorInterface,
};
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_interface::Child;
use php2rs_rustfony_form::resolved_form_type::ResolvedFormType;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{FormBuilder, FormError, FormFactory, FormRegistry, FormView};
use symfony_event_dispatcher::EventDispatcher;
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

use crate::common::{array, assert_same};
use crate::fixtures::fixed_data_transformer::FixedDataTransformer;

fn data_extractor() -> FormDataExtractor {
    FormDataExtractor::new()
}

/// `createBuilder($name, $options)`.
fn create_builder(name: &str, options: PhpArray) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        FormFactory::new(Arc::new(FormRegistry::new(
            Vec::new(),
            Arc::new(ResolvedFormTypeFactory),
        ))),
        options,
    )
}

/// `new ResolvedFormType(new HiddenType())`.
fn hidden() -> Arc<ResolvedFormType> {
    ResolvedFormType::new(Arc::new(HiddenType), Vec::new(), None)
}

fn as_array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        other => panic!("not an array: {other:?}"),
    }
}

fn configuration(id: &str, passed: Value, resolved: Value) -> PhpArray {
    as_array(array([
        ("id", Value::from(id)),
        ("name", Value::from("name")),
        ("type_class", Value::from(hidden_type::CLASS)),
        ("synchronized", Value::Bool(true)),
        ("passed_options", passed),
        ("resolved_options", resolved),
    ]))
}

fn bca() -> PhpArray {
    as_array(array([
        ("b", Value::from("foo")),
        ("a", Value::from("bar")),
        ("c", Value::from("baz")),
    ]))
}

fn abc() -> Value {
    array([
        ("a", Value::from("bar")),
        ("b", Value::from("foo")),
        ("c", Value::from("baz")),
    ])
}

fn empty() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testExtractConfiguration() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.set_type(hidden())?;
    let form = builder.get_form()?;

    assert_same(
        &configuration("name", empty(), empty()),
        &data_extractor().extract_configuration(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractConfigurationSortsPassedOptions() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.set_type(hidden())?;
    // passed options are stored in an attribute by
    // ResolvedTypeDataCollectorProxy
    builder.set_attribute("data_collector/passed_options", Value::Array(bca()))?;
    let form = builder.get_form()?;

    assert_same(
        &configuration("name", abc(), empty()),
        &data_extractor().extract_configuration(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractConfigurationSortsResolvedOptions() -> Result<(), Error> {
    let builder = create_builder("name", bca())?;
    builder.set_type(hidden())?;
    let form = builder.get_form()?;

    assert_same(
        &configuration("name", empty(), abc()),
        &data_extractor().extract_configuration(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractConfigurationBuildsIdRecursively() -> Result<(), Error> {
    let grand_parent = create_builder("grandParent", PhpArray::new())?;
    grand_parent.set_compound(true)?;
    grand_parent.set_data_mapper(Some(Arc::new(DataMapper::default())))?;
    let grand_parent = grand_parent.get_form()?;
    let parent = create_builder("parent", PhpArray::new())?;
    parent.set_compound(true)?;
    parent.set_data_mapper(Some(Arc::new(DataMapper::default())))?;
    let parent = parent.get_form()?;
    let builder = create_builder("name", PhpArray::new())?;
    builder.set_type(hidden())?;
    let form = builder.get_form()?;

    grand_parent.add(Child::Form(Arc::clone(&parent)), None, &PhpArray::new())?;
    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;

    assert_same(
        &configuration("grandParent_parent_name", empty(), empty()),
        &data_extractor().extract_configuration(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractDefaultData() -> Result<(), Error> {
    let form = create_builder("name", PhpArray::new())?.get_form()?;

    form.set_data(Value::from("Foobar"))?;

    assert_same(
        &as_array(array([
            ("default_data", array([("norm", Value::from("Foobar"))])),
            ("submitted_data", empty()),
        ])),
        &data_extractor().extract_default_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractDefaultDataStoresModelDataIfDifferent() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.add_model_transformer(Arc::new(FixedDataTransformer::new([("Foo", "Bar")])), false)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("Foo"))?;

    assert_same(
        &as_array(array([
            (
                "default_data",
                array([("norm", Value::from("Bar")), ("model", Value::from("Foo"))]),
            ),
            ("submitted_data", empty()),
        ])),
        &data_extractor().extract_default_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractDefaultDataStoresViewDataIfDifferent() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.add_view_transformer(Arc::new(FixedDataTransformer::new([("Foo", "Bar")])), false)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("Foo"))?;

    assert_same(
        &as_array(array([
            (
                "default_data",
                array([("norm", Value::from("Foo")), ("view", Value::from("Bar"))]),
            ),
            ("submitted_data", empty()),
        ])),
        &data_extractor().extract_default_data(&form)?,
    );
    Ok(())
}

fn submitted(submitted_data: Value, errors: Value, synchronized: bool) -> PhpArray {
    as_array(array([
        ("submitted_data", submitted_data),
        ("errors", errors),
        ("synchronized", Value::Bool(synchronized)),
    ]))
}

#[test]
fn testExtractSubmittedData() -> Result<(), Error> {
    let form = create_builder("name", PhpArray::new())?.get_form()?;

    form.submit(Value::from("Foobar"), true)?;

    assert_same(
        &submitted(array([("norm", Value::from("Foobar"))]), empty(), true),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractSubmittedDataStoresModelDataIfDifferent() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.add_model_transformer(
        Arc::new(FixedDataTransformer::new([("Foo", "Bar"), ("", "")])),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("Bar"), true)?;

    assert_same(
        &submitted(
            array([("norm", Value::from("Bar")), ("model", Value::from("Foo"))]),
            empty(),
            true,
        ),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractSubmittedDataStoresViewDataIfDifferent() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.add_view_transformer(
        Arc::new(FixedDataTransformer::new([("Foo", "Bar"), ("", "")])),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("Bar"), true)?;

    assert_same(
        &submitted(
            array([("norm", Value::from("Foo")), ("view", Value::from("Bar"))]),
            empty(),
            true,
        ),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

fn invalid_error(origin: i64) -> Value {
    Value::Array(PhpArray::list([array([
        ("message", Value::from("Invalid!")),
        ("origin", Value::Int(origin)),
        ("trace", empty()),
    ])]))
}

#[test]
fn testExtractSubmittedDataStoresErrors() -> Result<(), Error> {
    let form = create_builder("name", PhpArray::new())?.get_form()?;

    form.submit(Value::from("Foobar"), true)?;
    form.add_error(FormError::message("Invalid!"))?;

    assert_same(
        &submitted(
            array([("norm", Value::from("Foobar"))]),
            invalid_error(form_id(&form)),
            true,
        ),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractSubmittedDataStoresErrorCause() -> Result<(), Error> {
    let form = create_builder("name", PhpArray::new())?.get_form()?;

    let exception = Error::php(Thrown::new("Exception", "", 0)).to_value();
    let violation = ViolationObject::value(Arc::new(
        ConstraintViolation::new(
            "Foo",
            Some(PhpString::from("Foo")),
            PhpArray::new(),
            Value::from("Root"),
            Some("property.path".to_owned()),
            Value::from("Invalid!"),
        )
        .with_cause(exception),
    ));

    form.submit(Value::from("Foobar"), true)?;
    form.add_error(FormError::new(
        "Invalid!",
        None,
        PhpArray::new(),
        None,
        violation,
    ))?;
    let origin = form_id(&form);

    // `class_exists(WordCount::class)`: the validator port has WordCount.
    let expected_format = format!(
        r#"array:3 [
  "submitted_data" => array:1 [
    "norm" => "Foobar"
  ]
  "errors" => array:1 [
    0 => array:3 [
      "message" => "Invalid!"
      "origin" => {origin}
      "trace" => array:2 [
        0 => Symfony\Component\Validator\ConstraintViolation {{
          -message: "Foo"
          -messageTemplate: "Foo"
          -parameters: []
          -root: "Root"
          -propertyPath: "property.path"
          -invalidValue: "Invalid!"
          -plural: null
          -code: null
          -constraint: null
          -cause: Exception {{%A}}
        }}
        1 => Exception {{#1}}
      ]
    ]
  ]
  "synchronized" => true
]"#
    );
    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(expected_format),
        &Value::Array(data_extractor().extract_submitted_data(&form)?),
        0,
        "",
    );
    Ok(())
}

#[test]
fn testExtractSubmittedDataStoresErrorOrigin() -> Result<(), Error> {
    let form = create_builder("name", PhpArray::new())?.get_form()?;

    let error = FormError::message("Invalid!");
    error.set_origin(&form)?;

    form.submit(Value::from("Foobar"), true)?;
    form.add_error(error)?;

    assert_same(
        &submitted(
            array([("norm", Value::from("Foobar"))]),
            invalid_error(form_id(&form)),
            true,
        ),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractSubmittedDataRemembersIfNonSynchronized() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    builder.add_model_transformer(
        Arc::new(CallbackTransformer::new(
            |_| Ok(Value::Null),
            |_| Err(Error::transformation_failed("Fail!")),
        )),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("Foobar"), true)?;

    assert_same(
        &submitted(
            array([("norm", Value::from("Foobar")), ("model", Value::Null)]),
            empty(),
            false,
        ),
        &data_extractor().extract_submitted_data(&form)?,
    );
    Ok(())
}

#[test]
fn testExtractViewVariables() {
    let view = FormView::new(None);

    view.set_vars(as_array(array([
        ("b", Value::from("foo")),
        ("a", Value::from("bar")),
        ("c", Value::from("baz")),
        ("id", Value::from("foo_bar")),
        ("name", Value::from("bar")),
    ])));

    assert_same(
        &as_array(array([
            ("id", Value::from("foo_bar")),
            ("name", Value::from("bar")),
            (
                "view_vars",
                array([
                    ("a", Value::from("bar")),
                    ("b", Value::from("foo")),
                    ("c", Value::from("baz")),
                    ("id", Value::from("foo_bar")),
                    ("name", Value::from("bar")),
                ]),
            ),
        ])),
        &data_extractor().extract_view_variables(&view),
    );
}

#[test]
fn testTypeClassOfDataClassType() -> Result<(), Error> {
    let builder = create_builder("name", PhpArray::new())?;
    let type_ = DataClassType::new(
        "App\\SomeData",
        "App\\ParentType",
        "some_data",
        Vec::new(),
        PhpArray::new(),
    );
    builder.set_type(ResolvedFormType::new(Arc::new(type_), Vec::new(), None))?;
    let form = builder.get_form()?;

    let mut expected = configuration("name", empty(), empty());
    expected.insert("type_class", Value::from("App\\SomeData"));
    assert_same(&expected, &data_extractor().extract_configuration(&form)?);
    Ok(())
}

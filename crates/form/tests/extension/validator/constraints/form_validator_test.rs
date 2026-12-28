//! Port of FormValidatorTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Constraints/FormValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::button_builder::ButtonBuilder;
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::validator::constraints::{Form, FormValidator};
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{Child, FormRef, form_object};
use php2rs_rustfony_form::{Callable, FormBuilder};
use symfony_event_dispatcher::EventDispatcher;
use symfony_translation_contracts::TranslatorTrait;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::constraints::length::{Length, LengthOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::constraints::valid::Valid;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::groups::{Group, Groups};
use symfony_validator::test::ConstraintValidatorTestCase;
use symfony_validator::validation;
use symfony_validator::validator::{ConstraintObject, Constraints};
use symfony_validator::violation::constraint_violation_builder::TranslationDomain;

/// The state of one test (`setUp()`).
struct Test {
    case: ConstraintValidatorTestCase,
    factory: FormFactoryRef,
}

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

fn set_up() -> Result<Test> {
    let extension = validator_extension(validation::create_validator(), None, None, None)?;
    let factory: FormFactoryRef = FormFactoryBuilder::new(false)
        .add_extension(Arc::new(extension))
        .get_form_factory();
    let mut case = ConstraintValidatorTestCase::new(FormValidator::create);
    case.constraint = Arc::new(Form::default());
    Ok(Test { case, factory })
}

impl Test {
    /// `getBuilder($name, $dataClass, $options)`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the options in place, as PHP array literals"
    )]
    fn builder(
        &self,
        name: &str,
        data_class: Option<&str>,
        options: PhpArray,
    ) -> Result<Arc<FormBuilder>> {
        let mut all = PhpArray::new();
        all.insert("constraints", Value::Array(PhpArray::new()));
        all.insert("invalid_message_parameters", Value::Array(PhpArray::new()));
        for (key, value) in options.iter() {
            all.insert(key.clone(), value.clone());
        }
        Ok(FormBuilder::new(
            Some(name),
            data_class,
            Arc::new(EventDispatcher::new()),
            Arc::clone(&self.factory),
            all,
        )?)
    }

    /// `getBuilder($name)->setCompound(true)->setDataMapper(...)`.
    fn compound_builder(&self, name: &str, options: PhpArray) -> Result<Arc<FormBuilder>> {
        let builder = self.builder(name, None, options)?;
        builder.set_compound(true)?;
        builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
        Ok(builder)
    }

    /// `getCompoundForm($data, $options)`.
    fn compound_form(&self, data: &Value, options: PhpArray) -> Result<FormRef> {
        let data_class = data.as_object().map(|object| object.class().to_owned());
        let builder = self.builder("name", data_class.as_deref(), options)?;
        builder.set_data(data.clone())?;
        builder.set_compound(true)?;
        builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
        Ok(builder.get_form()?)
    }

    /// `validate($form, $constraint)`.
    fn validate(&mut self, form: &FormRef, constraint: &Form) -> Result {
        Ok(self.case.validate(&form_object(form), constraint)?)
    }

    /// `validate($form, new Form())`.
    fn validate_form(&mut self, form: &FormRef) -> Result {
        self.validate(form, &Form::default())
    }
}

/// `new \stdClass()`.
fn std_class() -> Value {
    php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())
}

/// The groups `$groups` (an array).
#[expect(
    clippy::unnecessary_wraps,
    reason = "the expected groups of expect_validate_at()"
)]
fn groups(groups: &[&str]) -> Option<Groups> {
    Some(Groups::List(
        groups.iter().map(|group| Group::from(*group)).collect(),
    ))
}

/// The group `$group` (a string).
#[expect(
    clippy::unnecessary_wraps,
    reason = "the expected groups of expect_validate_at()"
)]
fn group(group: &str) -> Option<Groups> {
    Some(Groups::One(Group::from(group)))
}

/// `['validation_groups' => [...]]` and other options.
fn options(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(key, value);
    }
    options
}

/// `['group1', 'group2']` as a value.
fn names(names: &[&str]) -> Value {
    Value::Array(PhpArray::list(names.iter().map(|name| Value::from(*name))))
}

/// `Common` with the groups.
fn in_groups(groups: &[&str]) -> Common {
    Common {
        groups: Some(groups.iter().map(|group| (*group).to_owned()).collect()),
        ..Common::default()
    }
}

/// `$constraints` as an option value.
fn constraints(constraints: &[ConstraintRef]) -> Value {
    ConstraintObject::list(constraints)
}

fn valid() -> ConstraintRef {
    Arc::new(Valid::default())
}

fn not_blank(common: Common) -> ConstraintRef {
    Arc::new(NotBlank::new(NotBlankOptions {
        common,
        ..NotBlankOptions::default()
    }))
}

/// A view transformer whose reverse transformation fails.
fn failing_transformer() -> Arc<CallbackTransformer> {
    Arc::new(CallbackTransformer::new(
        |data| Ok(data.clone()),
        |_| Err(Error::transformation_failed("")),
    ))
}

#[test]
fn testValidate() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(
        &object,
        options(vec![("validation_groups", names(&["group1", "group2"]))]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testValidateConstraints() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let constraint1: ConstraintRef = Arc::new(NotNull::new(None, in_groups(&["group1", "group2"])));
    let constraint2 = not_blank(in_groups(&["group2"]));
    let constraint3: ConstraintRef = Arc::new(Length::new(LengthOptions {
        min: Some(3),
        common: in_groups(&["group2"]),
        ..LengthOptions::default()
    })?);

    let form = t.compound_form(
        &object,
        options(vec![
            ("validation_groups", names(&["group1", "group2"])),
            (
                "constraints",
                constraints(&[
                    constraint1.clone(),
                    constraint2.clone(),
                    constraint3.clone(),
                ]),
            ),
        ]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    // First default constraints
    t.case
        .expect_validate_at(0, "data", object.clone(), groups(&["group1", "group2"]));

    // Then custom constraints
    t.case.expect_validate_value_at(
        1,
        "data",
        object.clone(),
        Constraints::List(vec![constraint1]),
        group("group1"),
    );
    t.case.expect_validate_value_at(
        2,
        "data",
        object,
        Constraints::List(vec![constraint2, constraint3]),
        group("group2"),
    );

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testValidateChildIfValidConstraint() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let parent = t.compound_builder("parent", PhpArray::new())?.get_form()?;
    let form = t.compound_form(
        &object,
        options(vec![
            ("validation_groups", names(&["group1", "group2"])),
            ("constraints", constraints(&[valid()])),
        ]),
    )?;
    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;
    parent.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontValidateIfParentWithoutValidConstraint() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let parent = t.compound_builder("parent", PhpArray::new())?.get_form()?;
    let form = t
        .builder(
            "name",
            Some("\\stdClass"),
            options(vec![("validation_groups", names(&["group1", "group2"]))]),
        )?
        .get_form()?;
    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;

    form.set_data(object)?;
    parent.submit(Value::Array(PhpArray::new()), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testMissingConstraintIndex() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(&object, PhpArray::new())?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["Default"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testValidateConstraintsOptionEvenIfNoValidConstraint() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let constraint1: ConstraintRef = Arc::new(NotNull::new(None, in_groups(&["group1", "group2"])));
    let constraint2 = not_blank(in_groups(&["group2"]));

    let parent = t.compound_builder("parent", PhpArray::new())?.get_form()?;
    let form = t.compound_form(
        &object,
        options(vec![
            ("validation_groups", names(&["group1", "group2"])),
            (
                "constraints",
                constraints(&[constraint1.clone(), constraint2.clone()]),
            ),
        ]),
    )?;
    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;
    parent.submit(Value::Array(PhpArray::new()), true)?;

    t.case.expect_validate_value_at(
        0,
        "data",
        object.clone(),
        Constraints::List(vec![constraint1]),
        group("group1"),
    );
    t.case.expect_validate_value_at(
        1,
        "data",
        object,
        Constraints::List(vec![constraint2]),
        group("group2"),
    );

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontValidateIfNoValidationGroups() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let builder = t.builder(
        "name",
        Some("\\stdClass"),
        options(vec![("validation_groups", names(&[]))]),
    )?;
    builder.set_data(object.clone())?;
    builder.set_compound(true)?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    let form = builder.get_form()?;

    form.set_data(object)?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontValidateConstraintsIfNoValidationGroups() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let builder = t.builder(
        "name",
        Some("\\stdClass"),
        options(vec![
            ("validation_groups", names(&[])),
            (
                "constraints",
                constraints(&[
                    not_blank(Common::default()),
                    Arc::new(NotNull::new(None, Common::default())),
                ]),
            ),
        ]),
    )?;
    builder.set_data(object)?;
    let form = builder.get_form()?;

    // Launch transformer
    form.submit(Value::from("foo"), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontValidateChildConstraintsIfCallableNoValidationGroups() -> Result {
    let mut t = set_up()?;
    let form = t
        .compound_builder(
            "name",
            options(vec![
                ("constraints", constraints(&[valid()])),
                ("validation_groups", names(&[])),
            ]),
        )?
        .get_form()?;
    let child = t.compound_form(
        &std_class(),
        options(vec![(
            "constraints",
            constraints(&[not_blank(Common::default())]),
        )]),
    )?;
    form.add(Child::Form(child), None, &PhpArray::new())?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

/// The `name` form of the not-synchronized tests.
fn not_synchronized_form(t: &Test, options: PhpArray) -> Result<FormRef> {
    let builder = t.builder("name", Some("\\stdClass"), options)?;
    builder.set_data(std_class())?;
    builder.add_view_transformer(failing_transformer(), false)?;
    Ok(builder.get_form()?)
}

/// The invalid message options of the not-synchronized tests.
fn invalid_message_options(parameter: &str) -> Vec<(&'static str, Value)> {
    let mut parameters = PhpArray::new();
    parameters.insert("{{ foo }}", Value::from(parameter));
    vec![
        ("invalid_message", Value::from("invalid_message_key")),
        // Invalid message parameters must be supported, because the
        // invalid message can be a translation key
        // see https://github.com/symfony/symfony/issues/5144
        ("invalid_message_parameters", Value::Array(parameters)),
    ]
}

/// `$form->getTransformationFailure()` as a cause.
fn failure(form: &FormRef) -> Value {
    form.get_transformation_failure()
        .map_or(Value::Null, |failure| failure.to_value())
}

#[test]
fn testDontValidateIfNotSynchronized() -> Result {
    let mut t = set_up()?;
    let form = not_synchronized_form(&t, options(invalid_message_options("bar")))?;

    // Launch transformer
    form.submit(Value::from("foo"), true)?;

    assert!(form.is_submitted());
    assert!(!form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case
        .build_violation("invalid_message_key")
        .set_parameter("{{ value }}", "foo")
        .set_parameter("{{ foo }}", "bar")
        .set_invalid_value("foo")
        .set_code(Form::NOT_SYNCHRONIZED_ERROR)
        .set_cause(failure(&form))
        .assert_raised();
    Ok(())
}

#[test]
fn testAddInvalidErrorEvenIfNoValidationGroups() -> Result {
    let mut t = set_up()?;
    let mut entries = invalid_message_options("bar");
    entries.push(("validation_groups", names(&[])));
    let form = not_synchronized_form(&t, options(entries))?;

    // Launch transformer
    form.submit(Value::from("foo"), true)?;

    assert!(form.is_submitted());
    assert!(!form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case
        .build_violation("invalid_message_key")
        .set_parameter("{{ value }}", "foo")
        .set_parameter("{{ foo }}", "bar")
        .set_invalid_value("foo")
        .set_code(Form::NOT_SYNCHRONIZED_ERROR)
        .set_cause(failure(&form))
        .assert_raised();
    Ok(())
}

#[test]
fn testDontValidateConstraintsIfNotSynchronized() -> Result {
    let mut t = set_up()?;
    let form = not_synchronized_form(
        &t,
        options(vec![
            ("invalid_message", Value::from("invalid_message_key")),
            ("validation_groups", names(&["group1", "group2"])),
            (
                "constraints",
                constraints(&[not_blank(Common::default()), not_blank(Common::default())]),
            ),
        ]),
    )?;

    // Launch transformer
    form.submit(Value::from("foo"), true)?;

    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case
        .build_violation("invalid_message_key")
        .set_parameter("{{ value }}", "foo")
        .set_invalid_value("foo")
        .set_code(Form::NOT_SYNCHRONIZED_ERROR)
        .set_cause(failure(&form))
        .assert_raised();
    Ok(())
}

#[test]
fn testTransformationFailedExceptionInvalidMessageIsUsed() -> Result {
    let mut t = set_up()?;
    let builder = t.builder(
        "name",
        Some("\\stdClass"),
        options(vec![
            ("invalid_message", Value::from("invalid_message_key")),
            (
                "invalid_message_parameters",
                Value::Array(arr! { "{{ foo }}" => "foo" }),
            ),
        ]),
    )?;
    builder.set_data(std_class())?;
    builder.add_view_transformer(
        Arc::new(CallbackTransformer::new(
            |data| Ok(data.clone()),
            |_| {
                let mut failure = Error::transformation_failed("");
                failure.set_invalid_message(
                    Some("safe message to be used".to_owned()),
                    arr! { "{{ bar }}" => "bar" },
                );
                Err(failure)
            },
        )),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("value"), true)?;

    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case
        .build_violation("safe message to be used")
        .set_parameters(arr! {
            "{{ value }}" => "value",
            "{{ foo }}" => "foo",
            "{{ bar }}" => "bar",
        })
        .set_invalid_value("value")
        .set_code(Form::NOT_SYNCHRONIZED_ERROR)
        .set_cause(failure(&form))
        .assert_raised();
    Ok(())
}

#[test]
fn testHandleGroupSequenceValidationGroups() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(
        &object,
        options(vec![(
            "validation_groups",
            Value::new_object(GroupSequence::new(["group1", "group2"])),
        )]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object.clone(), group("group1"));
    t.case
        .expect_validate_at(1, "data", object, group("group2"));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

/// `$this->getValidationGroups(...)`.
fn validation_groups_callback() -> Value {
    Callable::new(|_| Ok(names(&["group1", "group2"]))).to_value()
}

#[test]
fn testHandleCallbackValidationGroups() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(
        &object,
        options(vec![("validation_groups", validation_groups_callback())]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontExecuteFunctionNames() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(
        &object,
        options(vec![("validation_groups", Value::from("header"))]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["header"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testHandleClosureValidationGroups() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(
        &object,
        options(vec![(
            "validation_groups",
            Callable::new(|_| Ok(names(&["group1", "group2"]))).to_value(),
        )]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

/// `getSubmitButton($name, $options)`.
fn submit_button(name: &str, options: PhpArray) -> Result<FormRef> {
    Ok(ButtonBuilder::submit(Some(name), options)?.get_form()?)
}

/// `static fn (FormInterface $form) => false`.
fn no_constraints() -> (&'static str, Value) {
    let callback = Callable::new(|_| Ok(Value::Bool(false)));
    ("validation_groups", callback.to_value())
}

#[test]
fn testDontValidateConstraintsIfValidationGroupsCallbackReturnsFalse() -> Result {
    let mut t = set_up()?;
    let form = t.compound_form(
        &std_class(),
        options(vec![
            no_constraints(),
            ("constraints", constraints(&[not_blank(Common::default())])),
        ]),
    )?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testValidateChildrenAndExtraFieldsIfValidationGroupsCallbackReturnsFalse() -> Result {
    let mut t = set_up()?;
    let form = parent_with_child(
        &t,
        options(vec![
            no_constraints(),
            ("extra_fields_message", Value::from("Extra!|Extras!")),
        ]),
    )?;

    form.submit(Value::Array(arr! { "foo" => "bar" }), true)?;

    t.case.expect_validate_value_at(
        0,
        "children[child]",
        form_object(&form.get("child")?),
        Constraints::One(Arc::new(Form::default())),
        None,
    );

    t.validate_form(&form)?;

    t.case
        .build_violation("Extra!|Extras!")
        .set_parameter("{{ extra_fields }}", "\"foo\"")
        .set_invalid_value(Value::Array(arr! { "foo" => "bar" }))
        .set_plural(1)
        .set_code(Form::NO_SUCH_FIELD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testUseValidationGroupOfClickedButton() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let parent = t.compound_builder("parent", PhpArray::new())?.get_form()?;
    let form = t
        .builder(
            "name",
            Some("\\stdClass"),
            options(vec![
                ("validation_groups", Value::from("form_group")),
                ("constraints", constraints(&[valid()])),
            ]),
        )?
        .get_form()?;

    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;
    parent.add(
        Child::Form(submit_button(
            "submit",
            options(vec![("validation_groups", Value::from("button_group"))]),
        )?),
        None,
        &PhpArray::new(),
    )?;

    parent.submit(
        Value::Array(arr! { "name" => object.clone(), "submit" => "" }),
        true,
    )?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["button_group"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontUseValidationGroupOfUnclickedButton() -> Result {
    let mut t = set_up()?;
    let object = std_class();

    let parent = t.compound_builder("parent", PhpArray::new())?.get_form()?;
    let form = t.compound_form(
        &object,
        options(vec![
            ("validation_groups", Value::from("form_group")),
            ("constraints", constraints(&[valid()])),
        ]),
    )?;

    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;
    parent.add(
        Child::Form(submit_button(
            "submit",
            options(vec![("validation_groups", Value::from("button_group"))]),
        )?),
        None,
        &PhpArray::new(),
    )?;

    parent.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["form_group"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

/// The parent and the form of the inherited validation group tests.
/// Returns `(parent, form)`: the parent is held weakly by the child, so the
/// caller keeps it alive like the PHP local `$parent`.
fn inherited(t: &Test, object: &Value, parent_groups: Value) -> Result<(FormRef, FormRef)> {
    let parent = t
        .compound_builder(
            "parent",
            options(vec![("validation_groups", parent_groups)]),
        )?
        .get_form()?;
    let form = t.compound_form(
        object,
        options(vec![("constraints", constraints(&[valid()]))]),
    )?;
    parent.add(Child::Form(Arc::clone(&form)), None, &PhpArray::new())?;
    parent.submit(Value::Array(PhpArray::new()), true)?;
    Ok((parent, form))
}

#[test]
fn testUseInheritedValidationGroup() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let (_parent, form) = inherited(&t, &object, Value::from("group"))?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testUseInheritedCallbackValidationGroup() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let (_parent, form) = inherited(&t, &object, validation_groups_callback())?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testUseInheritedClosureValidationGroup() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let (_parent, form) = inherited(
        &t,
        &object,
        Callable::new(|_| Ok(names(&["group1", "group2"]))).to_value(),
    )?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["group1", "group2"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testAppendPropertyPath() -> Result {
    let mut t = set_up()?;
    let object = std_class();
    let form = t.compound_form(&object, PhpArray::new())?;
    form.submit(Value::Array(PhpArray::new()), true)?;

    t.case
        .expect_validate_at(0, "data", object, groups(&["Default"]));

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

#[test]
fn testDontWalkScalars() -> Result {
    let mut t = set_up()?;
    let builder = t.builder("name", None, PhpArray::new())?;
    builder.set_data(Value::from("scalar"))?;
    let form = builder.get_form()?;
    form.submit(Value::from("foo"), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    t.case.expect_no_validate();

    t.validate_form(&form)?;

    t.case.assert_no_violation();
    Ok(())
}

/// The parent with a `child` of the extra data tests.
fn parent_with_child(t: &Test, options: PhpArray) -> Result<FormRef> {
    let builder = t.compound_builder("parent", options)?;
    builder.add(
        BuilderChild::Builder(t.builder("child", None, PhpArray::new())?),
        None,
        PhpArray::new(),
    )?;
    Ok(builder.get_form()?)
}

#[test]
fn testViolationIfExtraData() -> Result {
    let mut t = set_up()?;
    let form = parent_with_child(
        &t,
        options(vec![(
            "extra_fields_message",
            Value::from("Extra!|Extras!"),
        )]),
    )?;

    form.submit(Value::Array(arr! { "foo" => "bar" }), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());

    let child = form_object(&form.get("child")?);
    t.case.expect_validate_value_at(
        0,
        "children[child]",
        child,
        Constraints::One(Arc::new(Form::default())),
        None,
    );

    t.validate_form(&form)?;

    t.case
        .build_violation("Extra!|Extras!")
        .set_parameter("{{ extra_fields }}", "\"foo\"")
        .set_invalid_value(Value::Array(arr! { "foo" => "bar" }))
        .set_plural(1)
        .set_code(Form::NO_SUCH_FIELD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testViolationFormatIfMultipleExtraFields() -> Result {
    let mut t = set_up()?;
    let form = parent_with_child(
        &t,
        options(vec![(
            "extra_fields_message",
            Value::from("Extra!|Extras!!"),
        )]),
    )?;

    let submitted = arr! { "foo" => "bar", "baz" => "qux", "quux" => "quuz" };
    form.submit(Value::Array(submitted.clone()), true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());

    let child = form_object(&form.get("child")?);
    t.case.expect_validate_value_at(
        0,
        "children[child]",
        child,
        Constraints::One(Arc::new(Form::default())),
        None,
    );

    t.validate_form(&form)?;

    t.case
        .build_violation("Extra!|Extras!!")
        .set_parameter("{{ extra_fields }}", "\"foo\", \"baz\", \"quux\"")
        .set_invalid_value(Value::Array(submitted))
        .set_plural(3)
        .set_code(Form::NO_SUCH_FIELD_ERROR)
        .assert_raised();
    Ok(())
}

/// `new ExecutionContext(Validation::createValidator(), $form, new
/// IdentityTranslator())`.
fn real_context(form: &FormRef) -> ExecutionContext {
    ExecutionContext::new(
        validation::create_validator(),
        form_object(form),
        Arc::new(TranslatorTrait::default()),
        TranslationDomain::Default,
    )
}

#[test]
fn testNoViolationIfAllowExtraData() -> Result {
    let mut t = set_up()?;
    let form = parent_with_child(&t, options(vec![("allow_extra_fields", Value::Bool(true))]))?;

    t.case.context = real_context(&form);

    form.submit(Value::Array(arr! { "foo" => "bar" }), true)?;

    t.validate_form(&form)?;

    assert_eq!(0, t.case.context.get_violations().count());
    Ok(())
}

#[test]
fn testCauseForNotAllowedExtraFieldsIsTheFormConstraint() -> Result {
    let mut t = set_up()?;
    let form = t
        .compound_builder(
            "form",
            options(vec![(
                "constraints",
                constraints(&[not_blank(in_groups(&["foo"]))]),
            )]),
        )?
        .get_form()?;
    form.submit(Value::Array(arr! { "extra_data" => "foo" }), true)?;

    t.case.context = real_context(&form);
    let constraint = Arc::new(Form::default());
    let constraint_ref: ConstraintRef = constraint.clone();
    // PHP passes the same object to `setConstraint()`; Rust passes a
    // reference, so the context holds the shared object first.
    t.case.context.set_constraint(Arc::clone(&constraint_ref));

    t.validate(&form, &constraint)?;

    let violations = t.case.context.get_violations();
    assert_eq!(1, violations.count());
    let cause = violations.get(0)?.get_constraint().cloned();
    let constraint = constraint_ref;
    assert!(cause.is_some_and(|cause| Arc::ptr_eq(&cause, &constraint)));
    Ok(())
}

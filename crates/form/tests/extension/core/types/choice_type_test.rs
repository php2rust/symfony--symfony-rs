//! Port of Extension/Core/Type/ChoiceTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ChoiceTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::choice_list::loader::CallbackChoiceLoader;
use php2rs_rustfony_form::choice_list::values::choice_loader_value;
use php2rs_rustfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use php2rs_rustfony_form::exception::{Error, error_of};
use php2rs_rustfony_form::extension::core::types::choice_type;
use php2rs_rustfony_form::form_interface::{Child, FormRef};
use php2rs_rustfony_form::form_view::FormViewRef;

use super::base_type_test_case::{self as base, Case, FORM_TYPE, assert_identical};
use crate::common::{assert_equals, assert_exception, object};
use crate::fixtures::choice_sub_type::{self, ChoiceSubType};

const CASE: Case = Case::new(choice_type::CLASS);

/// `$this->choices`.
fn choices() -> PhpArray {
    arr!["Bernhard" => "a", "Fabien" => "b", "Kris" => "c", "Jon" => "d", "Roman" => "e"]
}

/// `$this->scalarChoices`.
fn scalar_choices() -> PhpArray {
    arr!["Yes" => true, "No" => false, "n/a" => ""]
}

/// `$this->booleanChoicesWithNull`.
fn boolean_choices_with_null() -> PhpArray {
    arr!["Yes" => true, "No" => false, "n/a" => Value::Null]
}

/// `$this->numericChoicesFlipped`.
fn numeric_choices_flipped() -> PhpArray {
    list!["Bernhard", "Fabien", "Kris", "Jon", "Roman"]
}

/// `(object) ['id' => $id, 'name' => $name]`.
fn obj(id: i64, name: &str) -> Value {
    object(arr!["id" => id, "name" => name])
}

/// `$this->objectChoices`.
fn object_choices() -> PhpArray {
    PhpArray::list([
        obj(1, "Bernhard"),
        obj(2, "Fabien"),
        obj(3, "Kris"),
        obj(4, "Jon"),
        obj(5, "Roman"),
    ])
}

/// `$this->groupedChoices`.
fn grouped_choices() -> PhpArray {
    arr![
        "Symfony" => arr!["Bernhard" => "a", "Fabien" => "b", "Kris" => "c"],
        "Doctrine" => arr!["Jon" => "d", "Roman" => "e"],
    ]
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, data, options)
}

/// `$this->factory->createNamed($name, static::TESTED_TYPE, $data, $options)`.
fn create_named(name: &str, data: Value, options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create_named(name, CASE.tested_type, data, options)
}

/// `$view->vars['choices'][$index]` (or of another variable).
#[track_caller]
fn choice_at(view: &FormViewRef, var: &str, index: impl Into<Key>) -> ChoiceView {
    let index = index.into();
    let choices = view.var(var);
    let choice = match &choices {
        Value::Array(choices) => choices.get(&index).cloned(),
        _ => None,
    };
    match choice
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<ChoiceView>().cloned())
    {
        Some(choice) => choice,
        None => panic!("no choice view {index:?} in {choices:?}"),
    }
}

/// `$view->vars['choices'][$index]->value`.
#[track_caller]
fn choice_value(view: &FormViewRef, index: impl Into<Key>) -> Value {
    Value::String(choice_at(view, "choices", index).value)
}

/// `$view->vars['is_selected']($choice, $value)`.
#[track_caller]
fn is_selected(view: &FormViewRef, choice: Value, value: Value) -> bool {
    let Some(is_selected) = Callable::from_value(&view.var("is_selected")) else {
        panic!("is_selected is not callable");
    };
    match is_selected.call(&[choice, value]) {
        Ok(selected) => selected.is_truthy(),
        Err(error) => panic!("is_selected: {error:?}"),
    }
}

/// `$view->children[$name]->vars[$var]`.
#[track_caller]
fn child_var(view: &FormViewRef, name: impl Into<Key>, var: &str) -> Value {
    let name = name.into();
    base::child(view, &String::from_utf8_lossy(&name.bytes())).var(var)
}

/// `$form[$name]`, by its name as a key.
fn child(form: &FormRef, name: impl Into<Key>) -> Result<FormRef, Error> {
    let name = name.into();
    form.get(&String::from_utf8_lossy(&name.bytes()))
}

/// `$form->has($name)`, by its name as a key.
fn has(form: &FormRef, name: impl Into<Key>) -> bool {
    form.has(&String::from_utf8_lossy(&name.into().bytes()))
}

/// `"$value"`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `new ChoiceView($data, $value, $label)` as a value.
fn choice_view(data: impl Into<Value>, value: &str, label: impl Into<Value>) -> Value {
    ChoiceView::new(
        data.into(),
        value,
        label.into(),
        PhpArray::new(),
        PhpArray::new(),
    )
    .object()
}

/// `new ChoiceGroupView($label, $choices)` as a value.
fn choice_group_view(label: &str, choices: PhpArray) -> Value {
    ChoiceGroupView::new(label, choices).object()
}

#[test]
fn testChoicesOptionExpectsArrayOrTraversable() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(Value::Null, arr!["choices" => object(PhpArray::new())]).map(drop),
    );
}

#[test]
fn testChoiceLoaderOptionExpectsChoiceLoaderInterface() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(
            Value::Null,
            arr!["choice_loader" => object(PhpArray::new())],
        )
        .map(drop),
    );
}

#[test]
fn testPlaceholderAttrOptionExpectsArray() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(
            Value::Null,
            arr!["placeholder_attr" => object(PhpArray::new())],
        )
        .map(drop),
    );
}

#[test]
fn testChoiceListAndChoicesCanBeEmpty() -> Result<(), Error> {
    create(Value::Null, PhpArray::new())?;
    Ok(())
}

#[test]
fn testExpandedChoicesOptionsTurnIntoChildren() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["expanded" => true, "choices" => choices()],
    )?;

    assert_eq!(
        choices().len(),
        form.count(),
        "Each choice should become a new field"
    );
    Ok(())
}

#[test]
fn testChoiceListWithScalarValues() -> Result<(), Error> {
    let view = create(Value::Null, arr!["choices" => scalar_choices()])?.create_view(None)?;

    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    assert_identical(&Value::from(""), &choice_value(&view, 2_i64));
    let value = view.var("value");
    let choice = |i: i64| choice_at(&view, "choices", i).object();
    assert!(
        !is_selected(&view, choice(0), value.clone()),
        "True value should not be pre selected"
    );
    assert!(
        !is_selected(&view, choice(1), value.clone()),
        "False value should not be pre selected"
    );
    assert!(
        !is_selected(&view, choice(2), value),
        "Empty value should not be pre selected"
    );
    Ok(())
}

#[test]
fn testChoiceListWithScalarValuesAndFalseAsPreSetData() -> Result<(), Error> {
    let view =
        create(Value::Bool(false), arr!["choices" => scalar_choices()])?.create_view(None)?;

    assert!(
        is_selected(&view, choice_value(&view, 1_i64), view.var("value")),
        "False value should be pre selected"
    );
    Ok(())
}

/// The `checked` variables of the first three children.
fn checked(view: &FormViewRef) -> [bool; 3] {
    [0_i64, 1, 2].map(|i| child_var(view, i, "checked").is_truthy())
}

#[test]
fn testExpandedChoiceListWithScalarValues() -> Result<(), Error> {
    let view = create(
        Value::Null,
        arr!["choices" => scalar_choices(), "expanded" => true],
    )?
    .create_view(None)?;

    assert_eq!([false, false, true], checked(&view));
    Ok(())
}

#[test]
fn testExpandedChoiceListWithBooleanAndNullValues() -> Result<(), Error> {
    let view = create(
        Value::Null,
        arr!["choices" => boolean_choices_with_null(), "expanded" => true],
    )?
    .create_view(None)?;

    assert_eq!([false, false, true], checked(&view));
    Ok(())
}

#[test]
fn testExpandedChoiceListWithScalarValuesAndFalseAsPreSetData() -> Result<(), Error> {
    let view = create(
        Value::Bool(false),
        arr!["choices" => scalar_choices(), "expanded" => true],
    )?
    .create_view(None)?;

    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    let [_, false_checked, empty_checked] = checked(&view);
    assert!(false_checked, "False value should be pre selected");
    assert!(!empty_checked, "Empty value should not be pre selected");
    Ok(())
}

#[test]
fn testExpandedChoiceListWithBooleanAndNullValuesAndFalseAsPreSetData() -> Result<(), Error> {
    let view = create(
        Value::Bool(false),
        arr!["choices" => boolean_choices_with_null(), "expanded" => true],
    )?
    .create_view(None)?;

    assert_eq!([false, true, false], checked(&view));
    Ok(())
}

#[test]
fn testPlaceholderPresentOnNonRequiredExpandedSingleChoice() -> Result<(), Error> {
    let placeholder_attr = arr!["attr" => "value"];

    let form = create(
        Value::Null,
        arr![
            "multiple" => false,
            "expanded" => true,
            "required" => false,
            "choices" => choices(),
            "placeholder_attr" => placeholder_attr.clone(),
        ],
    )?;

    assert!(form.has("placeholder"));
    assert_eq!(
        choices().len() + 1,
        form.count(),
        "Each choice should become a new field"
    );
    assert_identical(
        &Value::from(placeholder_attr),
        &child_var(&form.create_view(None)?, "placeholder", "attr"),
    );
    Ok(())
}

/// An expanded field with `$this->choices` and the given options.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn expanded_choices(multiple: bool, required: bool) -> Result<FormRef, Error> {
    create(
        Value::Null,
        arr![
            "multiple" => multiple,
            "expanded" => true,
            "required" => required,
            "choices" => choices(),
        ],
    )
}

#[test]
fn testPlaceholderNotPresentIfRequired() -> Result<(), Error> {
    let form = expanded_choices(false, true)?;

    assert!(!form.has("placeholder"));
    assert_eq!(
        choices().len(),
        form.count(),
        "Each choice should become a new field"
    );
    Ok(())
}

#[test]
fn testPlaceholderNotPresentIfMultiple() -> Result<(), Error> {
    let form = expanded_choices(true, false)?;

    assert!(!form.has("placeholder"));
    assert_eq!(
        choices().len(),
        form.count(),
        "Each choice should become a new field"
    );
    Ok(())
}

#[test]
fn testPlaceholderNotPresentIfEmptyChoice() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "multiple" => false,
            "expanded" => true,
            "required" => false,
            "choices" => arr!["Empty" => "", "Not empty" => 1_i64],
        ],
    )?;

    assert!(!form.has("placeholder"));
    assert_eq!(2, form.count(), "Each choice should become a new field");
    Ok(())
}

/// A field with the boolean choices and a placeholder.
fn boolean_choices_with_placeholder(data: Value, expanded: bool) -> Result<FormRef, Error> {
    create(
        data,
        arr![
            "multiple" => false,
            "expanded" => expanded,
            "required" => false,
            "choices" => arr!["Yes" => true, "No" => false],
            "placeholder" => "Select an option",
        ],
    )
}

#[test]
fn testPlaceholderWithBooleanChoices() -> Result<(), Error> {
    let view = boolean_choices_with_placeholder(Value::Null, false)?.create_view(None)?;

    assert_identical(&Value::from(""), &view.var("value"));
    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    assert!(
        !is_selected(&view, choice_value(&view, 1_i64), view.var("value")),
        "Choice \"false\" should not be selected"
    );
    Ok(())
}

#[test]
fn testPlaceholderWithBooleanChoicesWithFalseAsPreSetData() -> Result<(), Error> {
    let view = boolean_choices_with_placeholder(Value::Bool(false), false)?.create_view(None)?;

    assert_identical(&Value::from("0"), &view.var("value"));
    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    assert!(
        is_selected(&view, choice_value(&view, 1_i64), view.var("value")),
        "Choice \"false\" should be selected"
    );
    Ok(())
}

#[test]
fn testPlaceholderWithExpandedBooleanChoices() -> Result<(), Error> {
    let form = boolean_choices_with_placeholder(Value::Null, true)?;

    assert!(form.has("placeholder"), "Placeholder should be set");
    assert_eq!(
        3,
        form.count(),
        "Each choice should become a new field, placeholder included"
    );

    let view = form.create_view(None)?;

    assert_identical(&Value::from(""), &view.var("value"));
    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    assert!(
        !child_var(&view, 1_i64, "checked").is_truthy(),
        "Choice \"false\" should not be selected"
    );
    Ok(())
}

#[test]
fn testPlaceholderWithExpandedBooleanChoicesAndWithFalseAsPreSetData() -> Result<(), Error> {
    let form = boolean_choices_with_placeholder(Value::Bool(false), true)?;

    assert!(form.has("placeholder"), "Placeholder should be set");
    assert_eq!(
        3,
        form.count(),
        "Each choice should become a new field, placeholder included"
    );

    let view = form.create_view(None)?;

    assert_identical(&Value::from("0"), &view.var("value"));
    assert_identical(&Value::from("1"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("0"), &choice_value(&view, 1_i64));
    assert!(
        child_var(&view, 1_i64, "checked").is_truthy(),
        "Choice \"false\" should be selected"
    );
    Ok(())
}

#[test]
fn testExpandedChoicesOptionsAreFlattened() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["expanded" => true, "choices" => grouped_choices()],
    )?;

    let mut flattened = Vec::new();
    for (_, choices) in grouped_choices().iter() {
        if let Value::Array(choices) = choices {
            flattened.extend(choices.keys().cloned());
        }
    }

    assert_eq!(
        flattened.len(),
        form.count(),
        "Each nested choice should become a new field, not the groups"
    );

    for value in 0..flattened.len() {
        let value = i64::try_from(value).unwrap_or(i64::MAX);
        assert!(
            has(&form, value),
            "Flattened choice is named after it's value"
        );
    }
    Ok(())
}

#[test]
fn testExpandedChoicesOptionsAreFlattenedObjectChoices() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "expanded" => true,
            "choices" => arr![
                "Symfony" => PhpArray::list([obj(1, "Bernhard"), obj(2, "Fabien"), obj(3, "Kris")]),
                "Doctrine" => PhpArray::list([obj(4, "Jon"), obj(5, "Roman")]),
            ],
            "choice_name" => "id",
        ],
    )?;

    assert_eq!(
        5,
        form.count(),
        "Each nested choice should become a new field, not the groups"
    );
    for name in 1_i64..=5 {
        assert!(has(&form, name));
    }
    Ok(())
}

#[test]
fn testExpandedCheckboxesAreNeverRequired() -> Result<(), Error> {
    let form = expanded_choices(true, true)?;

    for (_, child) in form.all() {
        assert!(!child.is_required());
    }
    Ok(())
}

#[test]
fn testExpandedCheckboxesInhertLabelHtmlOption() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "choices" => choices(),
            "expanded" => true,
            "label_html" => true,
            "multiple" => true,
        ],
    )?;

    for (_, child) in form.all() {
        assert!(
            child
                .get_config()
                .get_option("label_html", Value::Null)
                .is_truthy()
        );
    }
    Ok(())
}

#[test]
fn testExpandedRadiosAreRequiredIfChoiceChildIsRequired() -> Result<(), Error> {
    let form = expanded_choices(false, true)?;

    for (_, child) in form.all() {
        assert!(child.is_required());
    }
    Ok(())
}

#[test]
fn testExpandedRadiosAreNotRequiredIfChoiceChildIsNotRequired() -> Result<(), Error> {
    let form = expanded_choices(false, false)?;

    for (_, child) in form.all() {
        assert!(!child.is_required());
    }
    Ok(())
}

#[test]
fn testExpandedRadiosInhertLabelHtmlOption() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "choices" => choices(),
            "expanded" => true,
            "label_html" => true,
            "multiple" => false,
        ],
    )?;

    for (_, child) in form.all() {
        assert!(
            child
                .get_config()
                .get_option("label_html", Value::Null)
                .is_truthy()
        );
    }
    Ok(())
}

/// A field with `choices` and the given `multiple` and `expanded`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn field(multiple: bool, expanded: bool, choices: PhpArray) -> Result<FormRef, Error> {
    field_with(Value::Null, multiple, expanded, choices, PhpArray::new())
}

/// A field with data, `choices`, `multiple`, `expanded` and more options.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn field_with(
    data: Value,
    multiple: bool,
    expanded: bool,
    choices: PhpArray,
    options: PhpArray,
) -> Result<FormRef, Error> {
    // The given options win, as in `[...] + $defaults`.
    let mut all = options;
    all.union(&arr!["multiple" => multiple, "expanded" => expanded, "choices" => choices]);
    create(data, all)
}

/// Checks the data, the view data and the synchronization of a form.
#[track_caller]
fn assert_submitted(
    form: &FormRef,
    data: &Value,
    view_data: &Value,
    synchronized: bool,
) -> Result<(), Error> {
    assert_identical(data, &form.get_data()?);
    assert_identical(view_data, &form.get_view_data()?);
    assert_eq!(synchronized, form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitSingleNonExpanded() -> Result<(), Error> {
    let form = field(false, false, choices())?;

    form.submit(Value::from("b"), true)?;

    assert_submitted(&form, &Value::from("b"), &Value::from("b"), true)
}

#[test]
fn testSubmitSingleNonExpandedInvalidChoice() -> Result<(), Error> {
    let form = field(false, false, choices())?;

    form.submit(Value::from("foobar"), true)?;

    assert_submitted(&form, &Value::Null, &Value::from("foobar"), false)
}

#[test]
fn testSubmitSingleNonExpandedNull() -> Result<(), Error> {
    let form = field(false, false, choices())?;

    form.submit(Value::Null, true)?;

    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitNull() -> Result<(), Error> {
    let form = field(false, false, PhpArray::new())?;

    form.submit(Value::Null, true)?;

    assert_identical(&Value::Null, &form.get_norm_data()?);
    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

#[test]
fn testSubmitSingleNonExpandedEmpty() -> Result<(), Error> {
    let form = field(false, false, choices())?;

    form.submit(Value::from(""), true)?;

    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

#[test]
fn testSubmitSingleNonExpandedEmptyExplicitEmptyChoice() -> Result<(), Error> {
    let form = field_with(
        Value::Null,
        false,
        false,
        arr!["Empty" => "EMPTY_CHOICE"],
        arr!["choice_value" => Callable::new(|_| Ok(Value::from(""))).to_value()],
    )?;

    form.submit(Value::from(""), true)?;

    assert_submitted(&form, &Value::from("EMPTY_CHOICE"), &Value::from(""), true)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitSingleNonExpandedEmptyNoChoices() -> Result<(), Error> {
    let form = field(false, false, PhpArray::new())?;

    form.submit(Value::from(""), true)?;

    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

#[test]
fn testSubmitSingleNonExpandedFalse() -> Result<(), Error> {
    let form = field(false, false, choices())?;

    form.submit(Value::Bool(false), true)?;

    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitSingleNonExpandedFalseNoChoices() -> Result<(), Error> {
    let form = field(false, false, PhpArray::new())?;

    form.submit(Value::Bool(false), true)?;

    assert_submitted(&form, &Value::Null, &Value::from(""), true)
}

#[test]
fn testSubmitSingleNonExpandedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let form = field_with(
        Value::Null,
        false,
        false,
        object_choices.clone(),
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?;

    // "id" value of the second entry
    form.submit(Value::from("2"), true)?;

    assert_equals(
        object_choices.get(&Key::Int(1)).unwrap_or(&Value::Null),
        &form.get_data()?,
    );
    assert_equals(&Value::from("2"), &form.get_view_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let empty_data = "empty";
    let form = field_with(
        Value::Null,
        false,
        false,
        // empty data must match string choice value
        list![empty_data],
        arr!["empty_data" => empty_data],
    )?;

    form.submit(Value::Null, true)?;

    assert_identical(&Value::from(empty_data), &form.get_data()?);
    Ok(())
}

/// Submits `null` to a field with `empty_data` and checks the data.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn assert_empty_data_submitted(
    data: Value,
    multiple: bool,
    expanded: bool,
    choices: PhpArray,
    empty_data: Value,
) -> Result<(), Error> {
    let expected = empty_data.clone();
    let form = field_with(
        data,
        multiple,
        expanded,
        choices,
        arr!["empty_data" => empty_data],
    )?;

    form.submit(Value::Null, true)?;

    assert_identical(&expected, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitSingleChoiceWithEmptyDataAndInitialData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from("initial"),
        false,
        false,
        list!["initial", "test"],
        Value::from("test"),
    )
}

#[test]
fn testSubmitMultipleChoiceWithEmptyData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::Null,
        true,
        false,
        list!["test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testSubmitMultipleChoiceWithEmptyDataAndInitialEmptyArray() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from(PhpArray::new()),
        true,
        false,
        list!["test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testSubmitMultipleChoiceWithEmptyDataAndInitialData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from(list!["initial"]),
        true,
        false,
        list!["initial", "test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testSubmitSingleChoiceExpandedWithEmptyData() -> Result<(), Error> {
    assert_empty_data_submitted(Value::Null, false, true, list!["test"], Value::from("test"))
}

#[test]
fn testSubmitSingleChoiceExpandedWithEmptyDataAndInitialData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from("initial"),
        false,
        true,
        list!["initial", "test"],
        Value::from("test"),
    )
}

#[test]
fn testSubmitMultipleChoiceExpandedWithEmptyData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::Null,
        true,
        true,
        list!["test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testSubmitMultipleChoiceExpandedWithEmptyDataAndInitialEmptyArray() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from(PhpArray::new()),
        true,
        true,
        list!["test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testSubmitMultipleChoiceExpandedWithEmptyDataAndInitialData() -> Result<(), Error> {
    assert_empty_data_submitted(
        Value::from(list!["init"]),
        true,
        true,
        list!["init", "test"],
        Value::from(list!["test"]),
    )
}

#[test]
fn testNullChoices() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["multiple" => false, "expanded" => false, "choices" => Value::Null],
    )?;
    let config = form.get_config();
    assert_identical(
        &Value::Null,
        &config.get_option("choices", Value::Bool(true)),
    );
    assert_identical(
        &Value::Bool(false),
        &config.get_option("multiple", Value::Null),
    );
    assert_identical(
        &Value::Bool(false),
        &config.get_option("expanded", Value::Null),
    );
    Ok(())
}

#[test]
fn testSubmitMultipleNonExpanded() -> Result<(), Error> {
    let form = field(true, false, choices())?;

    form.submit(Value::from(list!["a", "b"]), true)?;

    assert_submitted(
        &form,
        &Value::from(list!["a", "b"]),
        &Value::from(list!["a", "b"]),
        true,
    )
}

#[test]
fn testSubmitMultipleNonExpandedEmpty() -> Result<(), Error> {
    let form = field(true, false, choices())?;

    form.submit(Value::from(PhpArray::new()), true)?;

    let empty = Value::from(PhpArray::new());
    assert_submitted(&form, &empty, &empty, true)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitMultipleNonExpandedEmptyNoChoices() -> Result<(), Error> {
    let form = field(true, false, PhpArray::new())?;

    form.submit(Value::from(PhpArray::new()), true)?;

    let empty = Value::from(PhpArray::new());
    assert_submitted(&form, &empty, &empty, true)
}

#[test]
fn testSubmitMultipleNonExpandedInvalidScalarChoice() -> Result<(), Error> {
    let form = field(true, false, choices())?;

    form.submit(Value::from("foobar"), true)?;

    assert_submitted(&form, &Value::Null, &Value::from("foobar"), false)
}

#[test]
fn testSubmitMultipleNonExpandedInvalidArrayChoice() -> Result<(), Error> {
    let form = field(true, false, choices())?;

    form.submit(Value::from(list!["a", "foobar"]), true)?;

    assert_equals(&Value::from(list!["a"]), &form.get_data()?);
    assert_equals(&Value::from(list!["a"]), &form.get_view_data()?);
    assert!(!form.is_valid()?);
    Ok(())
}

#[rstest::rstest]
fn testSubmitMultipleInvalidScalarChoiceIgnoresUnknownValuesOfOtherForms(
    #[values(false, true)] expanded: bool,
) -> Result<(), Error> {
    let builder = base::factory().create_builder(
        CASE.tested_type,
        Value::Null,
        arr!["multiple" => true, "expanded" => expanded, "choices" => choices()],
    )?;
    let first = builder.get_form()?;
    let second = builder.get_form()?;

    first.submit(Value::from(list!["a", "foobar"]), true)?;
    second.submit(Value::from("b"), true)?;

    let errors = second.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    let cause = errors
        .iter()
        .find_map(|item| item.error().and_then(|error| error_of(error.get_cause())));
    assert_eq!(
        Some("Expected an array."),
        cause.as_ref().map(|cause| cause.message.as_str())
    );
    Ok(())
}

/// `$this->objectChoices[$index]`.
fn object_choice(choices: &PhpArray, index: i64) -> Value {
    choices
        .get(&Key::Int(index))
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn testSubmitMultipleNonExpandedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let form = field_with(
        Value::Null,
        true,
        false,
        object_choices.clone(),
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?;

    form.submit(Value::from(list!["2", "3"]), true)?;

    assert_equals(
        &Value::from(PhpArray::list([
            object_choice(&object_choices, 1),
            object_choice(&object_choices, 2),
        ])),
        &form.get_data()?,
    );
    assert_equals(&Value::from(list!["2", "3"]), &form.get_view_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

/// An expanded single field with `$this->choices` (or no choices).
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn single_expanded(required: bool, with_choices: bool) -> Result<FormRef, Error> {
    let choices = if with_choices {
        choices()
    } else {
        PhpArray::new()
    };
    field_with(
        Value::Null,
        false,
        true,
        choices,
        arr!["required" => required],
    )
}

/// Checks the data, the view data, the extra data and the synchronization of
/// an expanded form.
#[track_caller]
fn assert_expanded_submitted(
    form: &FormRef,
    data: &Value,
    view_data: &Value,
    synchronized: bool,
) -> Result<(), Error> {
    assert_submitted(form, data, view_data, synchronized)?;
    assert_identical(
        &Value::from(PhpArray::new()),
        &Value::from(form.get_extra_data()),
    );
    Ok(())
}

/// Checks `$form[$i]->getData()` (true when a view value is given) and
/// `$form[$i]->getViewData()` of the children.
#[track_caller]
fn assert_children(form: &FormRef, view_data: &[Option<&str>]) -> Result<(), Error> {
    for (index, expected) in (0_i64..).zip(view_data) {
        let child = child(form, index)?;
        assert_identical(&Value::Bool(expected.is_some()), &child.get_data()?);
        assert_identical(
            &expected.map_or(Value::Null, Value::from),
            &child.get_view_data()?,
        );
    }
    Ok(())
}

/// Checks the data and the view data of the `placeholder` child.
#[track_caller]
fn assert_placeholder(form: &FormRef, checked: bool) -> Result<(), Error> {
    let placeholder = form.get("placeholder")?;
    assert_identical(&Value::Bool(checked), &placeholder.get_data()?);
    assert_identical(
        &if checked {
            Value::from("")
        } else {
            Value::Null
        },
        &placeholder.get_view_data()?,
    );
    Ok(())
}

const NONE_SELECTED: [Option<&str>; 5] = [None; 5];

#[test]
fn testSubmitSingleExpandedRequired() -> Result<(), Error> {
    let form = single_expanded(true, true)?;

    form.submit(Value::from("b"), true)?;

    assert_expanded_submitted(&form, &Value::from("b"), &Value::from("b"), true)?;
    assert_children(&form, &[None, Some("b"), None, None, None])
}

#[test]
fn testSubmitSingleExpandedRequiredInvalidChoice() -> Result<(), Error> {
    let form = single_expanded(true, true)?;

    form.submit(Value::from("foobar"), true)?;

    assert_expanded_submitted(&form, &Value::Null, &Value::from("foobar"), false)?;
    assert_children(&form, &NONE_SELECTED)
}

#[test]
fn testSubmitSingleExpandedNonRequired() -> Result<(), Error> {
    let form = single_expanded(false, true)?;

    form.submit(Value::from("b"), true)?;

    assert_expanded_submitted(&form, &Value::from("b"), &Value::from("b"), true)?;
    assert_placeholder(&form, false)?;
    assert_children(&form, &[None, Some("b"), None, None, None])
}

#[test]
fn testSubmitSingleExpandedNonRequiredInvalidChoice() -> Result<(), Error> {
    let form = single_expanded(false, true)?;

    form.submit(Value::from("foobar"), true)?;

    assert_expanded_submitted(&form, &Value::Null, &Value::from("foobar"), false)?;
    assert_children(&form, &NONE_SELECTED)
}

/// Submits an empty value to a single expanded field and checks that
/// nothing is selected.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the boolean options of the field"
)]
fn assert_single_expanded_empty(
    required: bool,
    with_choices: bool,
    submitted: Value,
) -> Result<(), Error> {
    let form = single_expanded(required, with_choices)?;

    form.submit(submitted, true)?;

    assert_expanded_submitted(&form, &Value::Null, &Value::from(""), true)?;
    if with_choices {
        if !required {
            assert_placeholder(&form, true)?;
        }
        assert_children(&form, &NONE_SELECTED)?;
    }
    Ok(())
}

#[test]
fn testSubmitSingleExpandedRequiredNull() -> Result<(), Error> {
    assert_single_expanded_empty(true, true, Value::Null)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitSingleExpandedRequiredNullNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(true, false, Value::Null)
}

#[test]
fn testSubmitSingleExpandedRequiredEmpty() -> Result<(), Error> {
    assert_single_expanded_empty(true, true, Value::from(""))
}

#[test]
fn testSubmitSingleExpandedRequiredEmptyNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(true, false, Value::from(""))
}

#[test]
fn testSubmitSingleExpandedRequiredFalse() -> Result<(), Error> {
    assert_single_expanded_empty(true, true, Value::Bool(false))
}

#[test]
fn testSubmitSingleExpandedRequiredFalseNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(true, false, Value::Bool(false))
}

#[test]
fn testSubmitSingleExpandedNonRequiredNull() -> Result<(), Error> {
    assert_single_expanded_empty(false, true, Value::Null)
}

#[test]
fn testSubmitSingleExpandedNonRequiredNullNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(false, false, Value::Null)
}

#[test]
fn testSubmitSingleExpandedNonRequiredEmpty() -> Result<(), Error> {
    assert_single_expanded_empty(false, true, Value::from(""))
}

#[test]
fn testSubmitSingleExpandedNonRequiredEmptyNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(false, false, Value::from(""))
}

#[test]
fn testSubmitSingleExpandedNonRequiredFalse() -> Result<(), Error> {
    assert_single_expanded_empty(false, true, Value::Bool(false))
}

#[test]
fn testSubmitSingleExpandedNonRequiredFalseNoChoices() -> Result<(), Error> {
    assert_single_expanded_empty(false, false, Value::Bool(false))
}

#[test]
fn testSubmitSingleExpandedWithEmptyChild() -> Result<(), Error> {
    let form = field(false, true, arr!["Empty" => "", "Not empty" => 1_i64])?;

    form.submit(Value::from(""), true)?;

    assert_identical(&Value::from(""), &form.get_data()?);
    assert!(form.is_synchronized());
    assert_identical(&Value::from(""), &child(&form, 0_i64)?.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitSingleExpandedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let form = field_with(
        Value::Null,
        false,
        true,
        object_choices.clone(),
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?;

    form.submit(Value::from("2"), true)?;

    assert_identical(&object_choice(&object_choices, 1), &form.get_data()?);
    assert!(form.is_synchronized());
    assert_children(&form, &[None, Some("2"), None, None, None])
}

#[test]
fn testSubmitSingleExpandedClearMissingFalse() -> Result<(), Error> {
    let form = create(
        Value::from("foo"),
        arr![
            "choices" => arr!["foo label" => "foo", "bar label" => "bar"],
            "expanded" => true,
        ],
    )?;
    form.submit(Value::from("bar"), false)?;

    assert_identical(&Value::from("bar"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitMultipleExpanded() -> Result<(), Error> {
    let form = field(true, true, choices())?;

    form.submit(Value::from(list!["a", "c"]), true)?;

    let selected = Value::from(list!["a", "c"]);
    assert_expanded_submitted(&form, &selected, &selected, true)?;
    assert_children(&form, &[Some("a"), None, Some("c"), None, None])
}

#[test]
fn testSubmitMultipleExpandedInvalidScalarChoice() -> Result<(), Error> {
    let form = field(true, true, choices())?;

    form.submit(Value::from("foobar"), true)?;

    assert_expanded_submitted(&form, &Value::Null, &Value::from("foobar"), false)?;
    assert_children(&form, &NONE_SELECTED)
}

#[test]
fn testSubmitMultipleExpandedInvalidArrayChoice() -> Result<(), Error> {
    let form = field(true, true, choices())?;

    form.submit(Value::from(list!["a", "foobar"]), true)?;

    assert_identical(&Value::from(list!["a"]), &form.get_data()?);
    assert_identical(&Value::from(list!["a"]), &form.get_view_data()?);
    assert_identical(
        &Value::from(PhpArray::new()),
        &Value::from(form.get_extra_data()),
    );
    assert!(!form.is_valid()?);
    assert_children(&form, &[Some("a"), None, None, None, None])
}

#[test]
fn testSubmitMultipleExpandedEmpty() -> Result<(), Error> {
    let form = field(true, true, choices())?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert_identical(&Value::from(PhpArray::new()), &form.get_data()?);
    assert!(form.is_synchronized());
    assert_children(&form, &NONE_SELECTED)
}

// In edge cases (for example, when choices are loaded dynamically by a
// loader), the choices may be empty. Make sure to behave the same as when
// choices are available.
#[test]
fn testSubmitMultipleExpandedEmptyNoChoices() -> Result<(), Error> {
    let form = field(true, true, PhpArray::new())?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert_identical(&Value::from(PhpArray::new()), &form.get_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitMultipleExpandedWithEmptyChild() -> Result<(), Error> {
    let form = field(
        true,
        true,
        arr!["Empty" => "", "Not Empty" => 1_i64, "Not Empty 2" => 2_i64],
    )?;

    form.submit(Value::from(list!["", "2"]), true)?;

    assert_identical(&Value::from(list!["", 2_i64]), &form.get_data()?);
    assert!(form.is_synchronized());
    assert_children(&form, &[Some(""), None, Some("2")])
}

#[test]
fn testSubmitMultipleExpandedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let form = field_with(
        Value::Null,
        true,
        true,
        object_choices.clone(),
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?;

    form.submit(Value::from(list!["1", "2"]), true)?;

    assert_identical(
        &Value::from(PhpArray::list([
            object_choice(&object_choices, 0),
            object_choice(&object_choices, 1),
        ])),
        &form.get_data()?,
    );
    assert!(form.is_synchronized());
    assert_children(&form, &[Some("1"), Some("2"), None, None, None])
}

/// `array_flip($array)`.
fn array_flip(array: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in array.iter() {
        if let Some(value) = Key::from_value(value) {
            flipped.insert(value, Value::from(key.clone()));
        }
    }
    flipped
}

#[test]
fn testSubmitMultipleChoicesInts() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["multiple" => true, "choices" => array_flip(&numeric_choices_flipped())],
    )?;

    form.submit(Value::from(list![1_i64, 2_i64]), true)?;

    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSingleSelectedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let view = field_with(
        object_choice(&object_choices, 3),
        false,
        false,
        object_choices,
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?
    .create_view(None)?;

    assert!(is_selected(
        &view,
        choice_value(&view, 3_i64),
        view.var("value")
    ));
    assert!(!is_selected(
        &view,
        choice_value(&view, 1_i64),
        view.var("value")
    ));
    Ok(())
}

#[test]
fn testMultipleSelectedObjectChoices() -> Result<(), Error> {
    let object_choices = object_choices();
    let view = field_with(
        Value::from(PhpArray::list([object_choice(&object_choices, 3)])),
        true,
        false,
        object_choices,
        arr!["choice_label" => "name", "choice_value" => "id"],
    )?
    .create_view(None)?;

    assert!(is_selected(
        &view,
        choice_value(&view, 3_i64),
        view.var("value")
    ));
    assert!(!is_selected(
        &view,
        choice_value(&view, 1_i64),
        view.var("value")
    ));
    Ok(())
}

/// The view of a field with `$this->choices` and more options.
fn view_with(options: PhpArray) -> Result<FormViewRef, Error> {
    let mut all = options;
    all.union(&arr!["choices" => choices()]);
    create(Value::Null, all)?.create_view(None)
}

#[test]
fn testPassRequiredToView() -> Result<(), Error> {
    let view = view_with(PhpArray::new())?;

    assert!(view.var("required").identical(&Value::Bool(true)));
    Ok(())
}

#[test]
fn testPassNonRequiredToView() -> Result<(), Error> {
    let view = view_with(arr!["required" => false])?;

    assert!(view.var("required").identical(&Value::Bool(false)));
    Ok(())
}

#[test]
fn testPassMultipleToView() -> Result<(), Error> {
    let view = view_with(arr!["multiple" => true])?;

    assert!(view.var("multiple").identical(&Value::Bool(true)));
    Ok(())
}

#[test]
fn testPassExpandedToView() -> Result<(), Error> {
    let view = view_with(arr!["expanded" => true])?;

    assert!(view.var("expanded").identical(&Value::Bool(true)));
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainToView() -> Result<(), Error> {
    let view = view_with(PhpArray::new())?;

    assert_identical(&Value::Null, &view.var("choice_translation_domain"));
    Ok(())
}

#[test]
fn testChoiceTranslationDomainWithTrueValueToView() -> Result<(), Error> {
    let view = view_with(arr!["choice_translation_domain" => true])?;

    assert_identical(&Value::Null, &view.var("choice_translation_domain"));
    Ok(())
}

#[test]
fn testDefaultChoiceTranslationDomainIsSameAsTranslationDomainToView() -> Result<(), Error> {
    let view = view_with(arr!["translation_domain" => "foo"])?;

    assert_equals(&Value::from("foo"), &view.var("choice_translation_domain"));
    Ok(())
}

/// The view of a `child` choice field under a `FormType` parent.
fn child_view(parent_options: PhpArray, options: PhpArray) -> Result<FormViewRef, Error> {
    let builder = base::parent_builder(&base::factory(), parent_options)?;
    base::add(&builder, "child", CASE.tested_type, options)?;
    let view = builder.get_form()?.create_view(None)?;
    Ok(base::child(&view, "child"))
}

#[test]
fn testInheritChoiceTranslationDomainFromParent() -> Result<(), Error> {
    let view = child_view(arr!["translation_domain" => "domain"], PhpArray::new())?;

    assert_equals(
        &Value::from("domain"),
        &view.var("choice_translation_domain"),
    );
    Ok(())
}

#[test]
fn testPlaceholderIsNullByDefaultIfRequired() -> Result<(), Error> {
    let view = view_with(arr!["multiple" => false, "required" => true])?;

    assert_identical(&Value::Null, &view.var("placeholder"));
    Ok(())
}

#[test]
fn testPlaceholderIsEmptyStringByDefaultIfNotRequired() -> Result<(), Error> {
    let view = view_with(arr!["multiple" => false, "required" => false])?;

    assert_identical(&Value::from(""), &view.var("placeholder"));
    Ok(())
}

#[test]
fn testPlaceholderAttrIsEmptyByDefaultIfNotRequired() -> Result<(), Error> {
    let view = view_with(arr!["multiple" => false, "required" => false])?;

    assert_identical(&Value::from(PhpArray::new()), &view.var("placeholder_attr"));
    Ok(())
}

#[test]
fn testPlaceholderAttrIsHiddenByDefaultIfRequired() -> Result<(), Error> {
    let view = view_with(arr![
        "multiple" => false,
        "required" => true,
        "placeholder" => "Select an option",
    ])?;

    assert_identical(
        &Value::from(arr!["hidden" => true]),
        &view.var("placeholder_attr"),
    );
    Ok(())
}

#[test]
fn testPlaceholderAttrIsEmptyByDefaultIfParentIsNotRequired() -> Result<(), Error> {
    let view = child_view(
        arr!["required" => false],
        arr!["placeholder" => "Select an option", "choices" => choices()],
    )?;

    assert!(view.var("required").identical(&Value::Bool(false)));
    assert_identical(&Value::from(PhpArray::new()), &view.var("placeholder_attr"));
    Ok(())
}

#[test]
fn testCustomPlaceholderAttrIsKeptIfParentIsNotRequired() -> Result<(), Error> {
    let view = child_view(
        arr!["required" => false],
        arr![
            "placeholder" => "Select an option",
            "placeholder_attr" => arr!["hidden" => true, "class" => "foo"],
            "choices" => choices(),
        ],
    )?;

    assert_identical(
        &Value::from(arr!["hidden" => true, "class" => "foo"]),
        &view.var("placeholder_attr"),
    );
    Ok(())
}

/// A row of `getOptionsWithPlaceholder()`: `multiple`, `expanded`,
/// `required`, `placeholder`, the `placeholder` view value and whether
/// `placeholder_attr` (`['attr' => 'value']`) reaches the view.
type PlaceholderCase = (bool, bool, bool, Value, Value, bool);

/// `getOptionsWithPlaceholder()`.
fn options_with_placeholder() -> Vec<PlaceholderCase> {
    let s = Value::from;
    let n = || Value::Null;
    let f = || Value::Bool(false);
    vec![
        // single non-expanded
        (false, false, false, s("foobar"), s("foobar"), true),
        (false, false, false, s(""), s(""), true),
        (false, false, false, n(), n(), false),
        (false, false, false, f(), n(), false),
        (false, false, true, s("foobar"), s("foobar"), true),
        (false, false, true, s(""), s(""), true),
        (false, false, true, n(), n(), false),
        (false, false, true, f(), n(), false),
        // single expanded
        (false, true, false, s("foobar"), s("foobar"), true),
        // radios should never have an empty label
        (false, true, false, s(""), s("None"), true),
        (false, true, false, n(), n(), false),
        (false, true, false, f(), n(), false),
        // required radios should never have a placeholder
        (false, true, true, s("foobar"), n(), false),
        (false, true, true, s(""), n(), false),
        (false, true, true, n(), n(), false),
        (false, true, true, f(), n(), false),
        // multiple non-expanded
        (true, false, false, s("foobar"), n(), false),
        (true, false, false, s(""), n(), false),
        (true, false, false, n(), n(), false),
        (true, false, false, f(), n(), false),
        (true, false, true, s("foobar"), n(), false),
        (true, false, true, s(""), n(), false),
        (true, false, true, n(), n(), false),
        (true, false, true, f(), n(), false),
        // multiple expanded
        (true, true, false, s("foobar"), n(), false),
        (true, true, false, s(""), n(), false),
        (true, true, false, n(), n(), false),
        (true, true, false, f(), n(), false),
        (true, true, true, s("foobar"), n(), false),
        (true, true, true, s(""), n(), false),
        (true, true, true, n(), n(), false),
        (true, true, true, f(), n(), false),
    ]
}

/// The view of a field with the options of a placeholder case.
fn placeholder_view(case: &PlaceholderCase, choices: PhpArray) -> Result<FormViewRef, Error> {
    let (multiple, expanded, required, placeholder, _, _) = case;
    create(
        Value::Null,
        arr![
            "multiple" => *multiple,
            "expanded" => *expanded,
            "required" => *required,
            "placeholder" => placeholder.clone(),
            "placeholder_attr" => arr!["attr" => "value"],
            "choices" => choices,
        ],
    )?
    .create_view(None)
}

#[test]
fn testPassPlaceholderToView() -> Result<(), Error> {
    for case in options_with_placeholder() {
        let view = placeholder_view(&case, choices())?;

        let (_, _, _, _, placeholder_view_value, attr_in_view) = &case;
        assert_identical(placeholder_view_value, &view.var("placeholder"));
        let attr = if *attr_in_view {
            arr!["attr" => "value"]
        } else {
            PhpArray::new()
        };
        assert_identical(&Value::from(attr), &view.var("placeholder_attr"));
        assert!(
            view.var("placeholder_in_choices")
                .identical(&Value::Bool(false))
        );
    }
    Ok(())
}

#[test]
fn testDontPassPlaceholderIfContainedInChoices() -> Result<(), Error> {
    for case in options_with_placeholder() {
        let view = placeholder_view(&case, arr!["Empty" => "", "A" => "a"])?;

        assert_identical(&Value::Null, &view.var("placeholder"));
        assert_identical(&Value::from(PhpArray::new()), &view.var("placeholder_attr"));
        assert!(
            view.var("placeholder_in_choices")
                .identical(&Value::Bool(true))
        );
    }
    Ok(())
}

#[test]
fn testPassChoicesToView() -> Result<(), Error> {
    let choices = arr!["A" => "a", "B" => "b", "C" => "c", "D" => "d"];
    let view = create(Value::Null, arr!["choices" => choices])?.create_view(None)?;

    assert_equals(
        &Value::from(PhpArray::list([
            choice_view("a", "a", "A"),
            choice_view("b", "b", "B"),
            choice_view("c", "c", "C"),
            choice_view("d", "d", "D"),
        ])),
        &view.var("choices"),
    );
    Ok(())
}

#[test]
fn testPassPreferredChoicesToView() -> Result<(), Error> {
    let choices = arr!["A" => "a", "B" => "b", "C" => "c", "D" => "d"];
    let view = create(
        Value::Null,
        arr!["choices" => choices, "preferred_choices" => list!["b", "d"]],
    )?
    .create_view(None)?;

    assert_equals(
        &Value::from(PhpArray::list([
            choice_view("a", "a", "A"),
            choice_view("b", "b", "B"),
            choice_view("c", "c", "C"),
            choice_view("d", "d", "D"),
        ])),
        &view.var("choices"),
    );
    assert_equals(
        &Value::from(arr![
            1_i64 => choice_view("b", "b", "B"),
            3_i64 => choice_view("d", "d", "D"),
        ]),
        &view.var("preferred_choices"),
    );
    Ok(())
}

#[test]
fn testPassHierarchicalChoicesToView() -> Result<(), Error> {
    let view = create(
        Value::Null,
        arr!["choices" => grouped_choices(), "preferred_choices" => list!["b", "d"]],
    )?
    .create_view(None)?;

    assert_equals(
        &Value::from(arr![
            "Symfony" => choice_group_view("Symfony", arr![
                0_i64 => choice_view("a", "a", "Bernhard"),
                1_i64 => choice_view("b", "b", "Fabien"),
                2_i64 => choice_view("c", "c", "Kris"),
            ]),
            "Doctrine" => choice_group_view("Doctrine", arr![
                3_i64 => choice_view("d", "d", "Jon"),
                4_i64 => choice_view("e", "e", "Roman"),
            ]),
        ]),
        &view.var("choices"),
    );
    assert_equals(
        &Value::from(arr![
            "Symfony" => choice_group_view("Symfony", arr![
                1_i64 => choice_view("b", "b", "Fabien"),
            ]),
            "Doctrine" => choice_group_view("Doctrine", arr![
                3_i64 => choice_view("d", "d", "Jon"),
            ]),
        ]),
        &view.var("preferred_choices"),
    );
    Ok(())
}

/// `(object) ['value' => $value, 'label' => $label]`.
fn value_label(value: &str, label: &str) -> Value {
    object(arr!["value" => value, "label" => label])
}

#[test]
fn testPassChoiceDataToView() -> Result<(), Error> {
    let obj1 = value_label("a", "A");
    let obj2 = value_label("b", "B");
    let obj3 = value_label("c", "C");
    let obj4 = value_label("d", "D");
    let view = create(
        Value::Null,
        arr![
            "choices" => PhpArray::list([obj1.clone(), obj2.clone(), obj3.clone(), obj4.clone()]),
            "choice_label" => "label",
            "choice_value" => "value",
            "choice_attr" => list![
                arr!["attr1" => "value1"],
                arr!["attr2" => "value2"],
                arr!["attr3" => "value3"],
                arr!["attr4" => "value4"],
            ],
            "choice_translation_parameters" => list![
                arr!["%placeholder1%" => "value1"],
                arr!["%placeholder2%" => "value2"],
                arr!["%placeholder3%" => "value3"],
                arr!["%placeholder4%" => "value4"],
            ],
        ],
    )?
    .create_view(None)?;

    let expected = |data: Value, value: &str, label: &str, n: u8| {
        ChoiceView::new(
            data,
            value,
            Value::from(label),
            arr![format!("attr{n}") => format!("value{n}")],
            arr![format!("%placeholder{n}%") => format!("value{n}")],
        )
        .object()
    };
    assert_equals(
        &Value::from(PhpArray::list([
            expected(obj1, "a", "A", 1),
            expected(obj2, "b", "B", 2),
            expected(obj3, "c", "C", 3),
            expected(obj4, "d", "D", 4),
        ])),
        &view.var("choices"),
    );
    Ok(())
}

#[test]
fn testPassChoiceHelpToView() -> Result<(), Error> {
    let view = create(
        Value::Null,
        arr![
            "choices" => arr!["A" => "a", "B" => "b"],
            "choice_attr" => arr!["A" => arr!["class" => "x"]],
            "choice_help" => arr!["A" => "Help of A"],
        ],
    )?
    .create_view(None)?;

    let a = ChoiceView::new(
        Value::from("a"),
        "a",
        Value::from("A"),
        arr!["class" => "x"],
        PhpArray::new(),
    )
    .with_help(Value::from("Help of A"))
    .object();
    assert_equals(
        &Value::from(list![a, choice_view("b", "b", "B")]),
        &view.var("choices"),
    );
    Ok(())
}

#[test]
fn testChoiceHelpFromACallable() -> Result<(), Error> {
    let help = Callable::new(|arguments| match arguments {
        [_, key, value, ..] => Ok(Value::from(format!("{}/{}", text(key), text(value)))),
        _ => Ok(Value::Null),
    });
    let view = create(
        Value::Null,
        arr!["choices" => arr!["A" => "a"], "choice_help" => help.to_value()],
    )?
    .create_view(None)?;

    assert_identical(
        &Value::from("A/a"),
        &choice_at(&view, "choices", 0_i64).help,
    );
    Ok(())
}

#[test]
fn testChoiceHelpFromAPropertyPath() -> Result<(), Error> {
    let choice = object(arr!["value" => "a", "label" => "A", "description" => "Help of A"]);

    let view = create(
        Value::Null,
        arr![
            "choices" => list![choice],
            "choice_label" => "label",
            "choice_value" => "value",
            "choice_help" => "description",
        ],
    )?
    .create_view(None)?;

    assert_identical(
        &Value::from("Help of A"),
        &choice_at(&view, "choices", 0_i64).help,
    );
    Ok(())
}

#[test]
fn testExpandedChoiceHelpIsPassedToTheChildren() -> Result<(), Error> {
    let view = create(
        Value::Null,
        arr![
            "choices" => arr!["A" => "a", "B" => "b"],
            "choice_help" => arr!["A" => "Help of A"],
            "choice_translation_domain" => "choices",
            "expanded" => true,
        ],
    )?
    .create_view(None)?;

    assert_identical(&Value::from("Help of A"), &child_var(&view, 0_i64, "help"));
    assert_identical(&Value::Null, &child_var(&view, 1_i64, "help"));
    assert_identical(
        &Value::from("choices"),
        &child_var(&view, 0_i64, "translation_domain"),
    );
    Ok(())
}

#[test]
fn testAdjustFullNameForMultipleNonExpanded() -> Result<(), Error> {
    let view = create_named(
        "name",
        Value::Null,
        arr!["multiple" => true, "expanded" => false, "choices" => choices()],
    )?
    .create_view(None)?;

    assert_identical(&Value::from("name[]"), &view.var("full_name"));
    Ok(())
}

/// A multiple field with a custom `invalid_message`.
fn invalid_message_field() -> Result<FormRef, Error> {
    field_with(
        Value::Null,
        true,
        false,
        choices(),
        arr!["invalid_message" => "You are not able to use value \"{{ value }}\""],
    )
}

#[test]
fn testInvalidMessageAwarenessForMultiple() -> Result<(), Error> {
    let form = invalid_message_field()?;

    form.submit(Value::from(list!["My invalid choice"]), true)?;
    assert_eq!(
        "ERROR: You are not able to use value \"My invalid choice\"\n",
        form.get_errors(true, true)?.to_string()
    );
    Ok(())
}

#[test]
fn testInvalidMessageAwarenessForMultipleWithoutScalarOrArrayViewData() -> Result<(), Error> {
    let form = invalid_message_field()?;

    form.submit(object(PhpArray::new()), true)?;
    assert_eq!(
        "ERROR: You are not able to use value \"stdClass\"\n",
        form.get_errors(true, true)?.to_string()
    );
    Ok(())
}

// https://github.com/symfony/symfony/issues/3298
#[test]
fn testInitializeWithEmptyChoices() -> Result<(), Error> {
    create_named("name", Value::Null, arr!["choices" => PhpArray::new()])?;
    Ok(())
}

#[test]
fn testInitializeWithDefaultObjectChoice() -> Result<(), Error> {
    let obj1 = value_label("a", "A");
    let obj2 = value_label("b", "B");
    let obj3 = value_label("c", "C");
    let obj4 = value_label("d", "D");

    let form = create(
        Value::Null,
        arr![
            "choices" => PhpArray::list([obj1, obj2, obj3.clone(), obj4]),
            "choice_label" => "label",
            "choice_value" => "value",
            // Used to break because "data_class" was inferred, which needs to
            // remain null in every case (because it refers to the view format)
            "data" => obj3,
        ],
    )?;

    // Trigger data initialization
    assert_identical(&Value::from("c"), &form.get_view_data()?);
    Ok(())
}

/// This covers the case when:
///  - Custom choice type added after a choice type.
///  - Custom type is expanded.
///  - Custom type replaces 'choices' normalizer with a custom one.
///
/// In this case, custom type should not inherit labels from the first added
/// choice type.
#[test]
fn testCustomChoiceTypeDoesNotInheritChoiceLabels() -> Result<(), Error> {
    choice_sub_type::register();
    let builder = base::factory().create_builder(FORM_TYPE, Value::Null, PhpArray::new())?;
    base::add(
        &builder,
        "choice",
        CASE.tested_type,
        arr!["choices" => arr!["1" => "1", "2" => "2"]],
    )?;
    base::add(&builder, "subChoice", ChoiceSubType::CLASS, PhpArray::new())?;
    let form = builder.get_form()?;

    // The default 'choices' normalizer would fill the $choiceLabels, but it
    // has been replaced in the custom choice type, so $choiceLabels->labels
    // remains empty array. In this case the 'choice_label' closure returns
    // null and not the closure from the first choice type.
    assert_identical(
        &Value::Null,
        &form
            .get("subChoice")?
            .get_config()
            .get_option("choice_label", Value::Bool(true)),
    );
    Ok(())
}

#[test]
fn testSubmitInvalidNestedValue() -> Result<(), Error> {
    // invalidNestedValueTestMatrix()
    for (multiple, expanded) in [(false, false), (false, true), (true, false), (true, true)] {
        let form = field(multiple, expanded, choices())?;

        form.submit(Value::from(list![PhpArray::new()]), true)?;
        assert!(!form.is_synchronized());
        let Some(failure) = form.get_transformation_failure() else {
            panic!("no transformation failure");
        };
        assert!(failure.is_a("Symfony\\Component\\Form\\Exception\\TransformationFailedException"));
        if !multiple && !expanded {
            assert_eq!(
                "Submitted data was expected to be text or number, array given.",
                failure.message
            );
        } else {
            assert_eq!(
                "All choices submitted must be NULL, strings or ints.",
                failure.message
            );
        }
    }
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
fn testStripLeadingUnderscoresAndDigitsFromId() -> Result<(), Error> {
    let view = create_named("_09name", Value::Null, PhpArray::new())?.create_view(None)?;

    assert_equals(&Value::from("name"), &view.var("id"));
    assert_equals(&Value::from("_09name"), &view.var("name"));
    assert_equals(&Value::from("_09name"), &view.var("full_name"));
    Ok(())
}

/// The view of an expanded field with translation domains.
fn translated_view(choices: PhpArray, options: PhpArray) -> Result<FormViewRef, Error> {
    let mut all = options;
    all.union(&arr![
        "label" => "label",
        "translation_domain" => "label_translation_domain",
        "choices" => choices,
        "choice_translation_domain" => "choice_translation_domain",
        "expanded" => true,
    ]);
    create(Value::Null, all)?.create_view(None)
}

#[test]
fn testSubFormTranslationDomain() -> Result<(), Error> {
    let form = translated_view(arr!["choice1" => true, "choice2" => false], PhpArray::new())?;

    assert_eq!(2, form.count());
    let domain = Value::from("choice_translation_domain");
    assert_identical(&domain, &child_var(&form, 0_i64, "translation_domain"));
    assert_identical(&domain, &child_var(&form, 1_i64, "translation_domain"));
    Ok(())
}

#[test]
fn testPlaceholderSubFormUsesTranslationDomainInsteadOfChoiceTranslationDomain() -> Result<(), Error>
{
    let form = translated_view(
        arr!["choice1" => true, "choice2" => false],
        arr!["placeholder" => "placeholder_label", "required" => false],
    )?;

    assert_eq!(3, form.count());
    assert_identical(
        &Value::from("label_translation_domain"),
        &child_var(&form, "placeholder", "translation_domain"),
    );
    let domain = Value::from("choice_translation_domain");
    assert_identical(&domain, &child_var(&form, 0_i64, "translation_domain"));
    assert_identical(&domain, &child_var(&form, 1_i64, "translation_domain"));
    Ok(())
}

#[test]
fn testPlaceholderSubFormTranslatedWhenChoiceTranslationDomainIsFalse() -> Result<(), Error> {
    let form = translated_view(
        arr!["choice1" => "a", "choice2" => "b"],
        arr![
            "translation_domain" => "messages",
            "choice_translation_domain" => false,
            "placeholder" => "Select an option",
            "required" => false,
        ],
    )?;

    assert_eq!(3, form.count());
    assert_identical(
        &Value::from("messages"),
        &child_var(&form, "placeholder", "translation_domain"),
    );
    assert_identical(
        &Value::Bool(false),
        &child_var(&form, 0_i64, "translation_domain"),
    );
    assert_identical(
        &Value::Bool(false),
        &child_var(&form, 1_i64, "translation_domain"),
    );
    Ok(())
}

/// `provideTrimCases()`: `multiple` and `expanded`.
const TRIM_CASES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// `$multiple ? (array) $value : $value`.
fn maybe_array(multiple: bool, value: &str) -> Value {
    if multiple {
        Value::from(list![value])
    } else {
        Value::from(value)
    }
}

#[test]
fn testTrimIsDisabled() -> Result<(), Error> {
    for (multiple, expanded) in TRIM_CASES {
        let form = field(multiple, expanded, arr!["a" => "1"])?;

        let submitted_data = " 1";

        form.submit(maybe_array(multiple, submitted_data), true)?;

        // When the choice does not exist the transformation fails
        assert!(!form.is_valid()?);

        if multiple {
            assert_identical(&Value::from(PhpArray::new()), &form.get_data()?);
        } else {
            assert_identical(&Value::Null, &form.get_data()?);
        }
    }
    Ok(())
}

#[test]
fn testSubmitValueWithWhiteSpace() -> Result<(), Error> {
    for (multiple, expanded) in TRIM_CASES {
        let value_whit_white_space = "1 ";

        let form = field(multiple, expanded, arr!["a" => value_whit_white_space])?;

        form.submit(maybe_array(multiple, value_whit_white_space), true)?;

        assert!(form.is_synchronized());
        assert_identical(
            &maybe_array(multiple, value_whit_white_space),
            &form.get_data()?,
        );
    }
    Ok(())
}

#[test]
fn testExpandedIsEmptyWhenNoRealChoiceIsSelected() -> Result<(), Error> {
    // expandedIsEmptyWhenNoRealChoiceIsSelectedProvider()
    // Some invalid cases are voluntarily not tested:
    //   - multiple with placeholder
    //   - required with placeholder
    let cases: [(bool, Value, bool, bool, Value); 7] = [
        // Nothing submitted / single / not required / without a placeholder -> should be empty
        (true, Value::Null, false, false, Value::Null),
        // Nothing submitted / single / not required / with a placeholder -> should not be empty
        // It falls back on the placeholder
        (false, Value::Null, false, false, Value::from("ccc")),
        // Nothing submitted / single / required / without a placeholder -> should be empty
        (true, Value::Null, false, true, Value::Null),
        // Nothing submitted / single / required / with a placeholder -> should be empty
        (true, Value::Null, false, true, Value::from("ccc")),
        // Nothing submitted / multiple / not required / without a placeholder -> should be empty
        (true, Value::Null, true, false, Value::Null),
        // Nothing submitted / multiple / required / without a placeholder -> should be empty
        (true, Value::Null, true, true, Value::Null),
        // Placeholder submitted / single / not required / with a placeholder -> should not be empty
        // The placeholder is a selected value
        (false, Value::from(""), false, false, Value::from("ccc")),
    ];
    for (expected, submitted_data, multiple, required, placeholder) in cases {
        let mut options = arr![
            "expanded" => true,
            "choices" => arr!["foo" => "bar"],
            "multiple" => multiple,
            "required" => required,
        ];

        if !multiple {
            options.insert(Key::from("placeholder"), placeholder);
        }

        let form = create(Value::Null, options)?;

        form.submit(submitted_data, true)?;

        assert_eq!(expected, form.is_empty()?);
    }
    Ok(())
}

/// `static fn ($choice) => \in_array($choice, range('a', 'c'), true)`.
fn a_to_c_filter() -> Value {
    Callable::new(|args| {
        let choice = args.first().cloned().unwrap_or(Value::Null);
        Ok(Value::Bool(
            ["a", "b", "c"]
                .iter()
                .any(|c| choice.identical(&Value::from(*c))),
        ))
    })
    .to_value()
}

/// `new CallbackChoiceLoader(static fn () => $choices)` as a value.
fn callback_loader(choices: PhpArray) -> Value {
    choice_loader_value(Arc::new(CallbackChoiceLoader::new(Callable::new(
        move |_| Ok(Value::from(choices.clone())),
    ))))
}

/// The first three choice views of `$this->choices`.
fn a_to_c_views() -> PhpArray {
    PhpArray::list([
        choice_view("a", "a", "Bernhard"),
        choice_view("b", "b", "Fabien"),
        choice_view("c", "c", "Kris"),
    ])
}

#[test]
fn testFilteredChoices() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["choices" => choices(), "choice_filter" => a_to_c_filter()],
    )?;

    assert_equals(
        &Value::from(a_to_c_views()),
        &form.create_view(None)?.var("choices"),
    );
    Ok(())
}

#[test]
fn testFilteredGroupedChoices() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["choices" => grouped_choices(), "choice_filter" => a_to_c_filter()],
    )?;

    assert_equals(
        &Value::from(arr!["Symfony" => choice_group_view("Symfony", a_to_c_views())]),
        &form.create_view(None)?.var("choices"),
    );
    Ok(())
}

#[test]
fn testFilteredChoiceLoader() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "choice_loader" => callback_loader(choices()),
            "choice_filter" => a_to_c_filter(),
        ],
    )?;

    assert_equals(
        &Value::from(a_to_c_views()),
        &form.create_view(None)?.var("choices"),
    );
    Ok(())
}

#[test]
fn testWithSameLoaderAndDifferentChoiceValueCallbacks() -> Result<(), Error> {
    let choice_loader = callback_loader(list![1_i64, 2_i64, 3_i64]);

    let form = base::factory().create(FORM_TYPE, Value::Null, PhpArray::new())?;
    form.add(
        Child::Name("choice_one".to_owned()),
        Some(CASE.tested_type),
        &arr!["choice_loader" => choice_loader.clone()],
    )?;
    form.add(
        Child::Name("choice_two".to_owned()),
        Some(CASE.tested_type),
        &arr![
            "choice_loader" => choice_loader,
            "choice_value" => Callable::new(|args| {
                let choice = args.first().cloned().unwrap_or(Value::Null);
                if !choice.is_truthy() {
                    return Ok(Value::from(""));
                }
                let as_string = Value::from(ops::to_string(&choice).map_err(Error::php)?);
                let times_ten = ops::mul(&as_string, &Value::Int(10)).map_err(Error::php)?;
                Ok(Value::from(ops::to_string(&times_ten).map_err(Error::php)?))
            })
            .to_value(),
        ],
    )?;
    let view = form.create_view(None)?;

    let one = base::child(&view, "choice_one");
    assert_identical(&Value::from("1"), &choice_value(&one, 0_i64));
    assert_identical(&Value::from("2"), &choice_value(&one, 1_i64));
    assert_identical(&Value::from("3"), &choice_value(&one, 2_i64));

    let two = base::child(&view, "choice_two");
    assert_identical(&Value::from("10"), &choice_value(&two, 0_i64));
    assert_identical(&Value::from("20"), &choice_value(&two, 1_i64));
    assert_identical(&Value::from("30"), &choice_value(&two, 2_i64));
    Ok(())
}

#[test]
fn testChoiceLazyThrowsWhenChoiceLoaderIsNotSet() {
    let result = create(Value::Null, arr!["choice_lazy" => true]);

    let Err(error) = result else {
        panic!("expected a LogicException");
    };
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
    assert_eq!(
        "The \"choice_lazy\" option can only be used if the \"choice_loader\" option is set.",
        error.message
    );
}

/// A lazy field over `new CallbackChoiceLoader(static fn () => $choices)`.
fn lazy(data: Value, choices: PhpArray, multiple: bool) -> Result<FormRef, Error> {
    create(
        data,
        arr![
            "choice_loader" => callback_loader(choices),
            "choice_lazy" => true,
            "multiple" => multiple,
        ],
    )
}

/// `$view->vars['choices']`, which must exist, as an array.
#[track_caller]
fn view_choices(view: &FormViewRef) -> PhpArray {
    assert!(view.vars().contains_key(&Key::from("choices")));
    match view.var("choices") {
        Value::Array(choices) => choices,
        choices => panic!("choices is not an array: {choices:?}"),
    }
}

#[test]
fn testChoiceLazyLoadsAndRendersNothingWhenNoDataSet() -> Result<(), Error> {
    let form = lazy(Value::Null, arr!["a" => "A", "b" => "B"], false)?;

    assert_identical(&Value::Null, &form.get_data()?);

    let view = form.create_view(None)?;
    assert_identical(
        &Value::from(PhpArray::new()),
        &Value::from(view_choices(&view)),
    );
    Ok(())
}

#[test]
fn testChoiceLazyLoadsAndRendersOnlyDataSetViaDefault() -> Result<(), Error> {
    let form = lazy(Value::from("A"), arr!["a" => "A", "b" => "B"], false)?;

    assert_identical(&Value::from("A"), &form.get_data()?);

    let view = form.create_view(None)?;
    assert_eq!(1, view_choices(&view).len());
    assert_identical(&Value::from("A"), &choice_value(&view, 0_i64));
    Ok(())
}

#[test]
fn testChoiceLazyLoadsAndRendersOnlyDataSetViaSubmit() -> Result<(), Error> {
    let form = lazy(Value::Null, arr!["a" => "A", "b" => "B"], false)?;

    form.submit(Value::from("B"), true)?;
    assert_identical(&Value::from("B"), &form.get_data()?);

    let view = form.create_view(None)?;
    assert_eq!(1, view_choices(&view).len());
    assert_identical(&Value::from("B"), &choice_value(&view, 0_i64));
    Ok(())
}

#[test]
fn testChoiceLazyErrorWhenInvalidSubmitData() -> Result<(), Error> {
    let form = lazy(Value::Null, arr!["a" => "A", "b" => "B"], false)?;

    form.submit(Value::from("invalid"), true)?;
    assert_identical(&Value::Null, &form.get_data()?);

    let view = form.create_view(None)?;
    assert_eq!(0, view_choices(&view).len());
    assert_eq!(1, form.get_errors(false, true)?.count());
    assert_eq!(
        "ERROR: The selected choice is invalid.",
        form.get_errors(false, true)?.to_string().trim()
    );
    Ok(())
}

#[test]
fn testChoiceLazyMultipleWithDefaultData() -> Result<(), Error> {
    let form = lazy(
        Value::from(list!["A", "B"]),
        arr!["a" => "A", "b" => "B", "c" => "C"],
        true,
    )?;

    assert_identical(&Value::from(list!["A", "B"]), &form.get_data()?);

    let view = form.create_view(None)?;
    assert_eq!(2, view_choices(&view).len());
    assert_identical(&Value::from("A"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("B"), &choice_value(&view, 1_i64));
    Ok(())
}

#[test]
fn testChoiceLazyMultipleWithSubmittedData() -> Result<(), Error> {
    let form = lazy(Value::Null, arr!["a" => "A", "b" => "B", "c" => "C"], true)?;

    form.submit(Value::from(list!["B", "C"]), true)?;
    assert_identical(&Value::from(list!["B", "C"]), &form.get_data()?);

    let view = form.create_view(None)?;
    assert_eq!(2, view_choices(&view).len());
    assert_identical(&Value::from("B"), &choice_value(&view, 0_i64));
    assert_identical(&Value::from("C"), &choice_value(&view, 1_i64));
    Ok(())
}

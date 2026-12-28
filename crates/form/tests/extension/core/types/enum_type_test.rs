//! Port of Extension/Core/Type/EnumTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/EnumTypeTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::enum_type;
use symfony_translation::identity_translator::IdentityTranslator;
use symfony_translation_contracts::translatable_object::TranslatableObject;

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_equals, assert_exception};
use crate::fixtures::enums::{
    self, ANSWER, NUMBER, SUIT, TRANSLATABLE_TEXT_ALIGN, answer_cases, case, number_cases,
    suit_cases,
};

/// `getTestOptions()`: `['class' => Suit::class]`.
fn test_options() -> PhpArray {
    arr!["class" => SUIT]
}

const CASE: Case = Case {
    tested_type: enum_type::CLASS,
    test_options,
};

/// `Suit::$name`.
fn suit(name: &str) -> Value {
    case(suit_cases, name)
}

/// `Answer::$name`.
fn answer(name: &str) -> Value {
    case(answer_cases, name)
}

/// `Number::$name`.
fn number(name: &str) -> Value {
    case(number_cases, name)
}

/// `$this->factory->create($this->getTestedType(), null, $options)`,
/// after PHP has loaded the fixture enums.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    enums::register();
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `assertSame($expected, $actual)` of two lists of enum cases.
#[track_caller]
fn assert_same_list(expected: &[Value], actual: &Value) {
    let Value::Array(actual) = actual else {
        panic!("expected an array, got {actual:?}");
    };
    assert_eq!(expected.len(), actual.len(), "{actual:?}");
    for ((key, value), (i, expected)) in actual.iter().zip(expected.iter().enumerate()) {
        assert_eq!(key, &Key::from(i64::try_from(i).unwrap_or_default()));
        assert_identical(expected, value);
    }
}

/// `$view->vars['label']` of the child `$index` of a view.
fn child_label(form: &FormRef, index: usize) -> Result<Value, Error> {
    let view = form.create_view(None)?;
    Ok(view.children()[index].1.var("label"))
}

/// `$view->vars['choices'][$key]` as a `ChoiceGroupView`.
fn group(form: &FormRef, key: &str) -> Result<ChoiceGroupView, Error> {
    let choices = form.create_view(None)?.var("choices");
    let Value::Array(choices) = choices else {
        panic!("no choices: {choices:?}");
    };
    let group = choices
        .get(&Key::from(key))
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<ChoiceGroupView>().cloned());
    Ok(group.unwrap_or_else(|| panic!("{key} is not a ChoiceGroupView")))
}

/// `$group->choices[$index]->label`.
fn group_label(group: &ChoiceGroupView, index: i64) -> Value {
    choice_view(group.choices.get(&Key::from(index))).label
}

/// A `ChoiceView` value.
fn choice_view(value: Option<&Value>) -> ChoiceView {
    value
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<ChoiceView>().cloned())
        .unwrap_or_else(|| panic!("{value:?} is not a ChoiceView"))
}

#[test]
fn testClassOptionIsRequired() {
    enums::register();
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException",
        base::factory()
            .create_named("name", CASE.tested_type, Value::Null, PhpArray::new())
            .map(drop),
    );
}

#[test]
fn testInvalidClassOption() {
    enums::register();
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        base::factory()
            .create_named(
                "name",
                CASE.tested_type,
                Value::Null,
                arr!["class" => "foo"],
            )
            .map(drop),
    );
}

#[test]
fn testInvalidClassOptionType() {
    enums::register();
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        base::factory()
            .create_named(
                "name",
                CASE.tested_type,
                Value::Null,
                arr!["class" => php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())],
            )
            .map(drop),
    );
}

/// `provideSingleSubmitData()`: `[class, submitted data, expected data]`.
fn provide_single_submit_data() -> [(&'static str, Value, Value); 3] {
    [
        // unbacked
        (ANSWER, Value::from("2"), answer("FourtyTwo")),
        // string backed
        (SUIT, Value::from("S"), suit("Spades")),
        // integer backed
        (NUMBER, Value::from("102"), number("Two")),
    ]
}

/// `testSubmitSingleNonExpanded()` and `testSubmitSingleExpanded()`.
fn submit_single(expanded: bool) -> Result<(), Error> {
    for (class, submitted_data, expected_data) in provide_single_submit_data() {
        let form = create(arr![
            "multiple" => false,
            "expanded" => expanded,
            "class" => class,
        ])?;

        form.submit(submitted_data.clone(), true)?;

        assert_equals(&expected_data, &form.get_data()?);
        assert_equals(&submitted_data, &form.get_view_data()?);
        assert!(form.is_synchronized());
    }
    Ok(())
}

#[test]
fn testSubmitSingleNonExpanded() -> Result<(), Error> {
    submit_single(false)
}

#[test]
fn testSubmitSingleExpanded() -> Result<(), Error> {
    submit_single(true)
}

#[test]
fn testSubmitSingleNonExpandedInvalidChoice() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => false,
        "class" => SUIT,
    ])?;

    form.submit(Value::from("foobar"), true)?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_equals(&Value::from("foobar"), &form.get_view_data()?);
    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    let form = create(test_options())?;

    form.submit(Value::Null, true)?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_identical(&Value::Null, &form.get_norm_data()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let empty_data = Value::from("H");

    let form = create(arr![
        "class" => SUIT,
        "empty_data" => empty_data.clone(),
    ])?;

    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&suit("Hearts"), &form.get_norm_data()?);
    assert_identical(&suit("Hearts"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitMultipleChoiceWithEmptyData() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => true,
        "expanded" => false,
        "class" => SUIT,
        "empty_data" => list!["D"],
    ])?;

    form.submit(Value::Null, true)?;

    assert_same_list(&[suit("Diamonds")], &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitSingleChoiceExpandedWithEmptyData() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => SUIT,
        "empty_data" => "H",
    ])?;

    form.submit(Value::Null, true)?;

    assert_identical(&suit("Hearts"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitMultipleChoiceExpandedWithEmptyData() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => true,
        "expanded" => true,
        "class" => SUIT,
        "empty_data" => list!["S"],
    ])?;

    form.submit(Value::Null, true)?;

    assert_same_list(&[suit("Spades")], &form.get_data()?);
    Ok(())
}

/// `provideMultiSubmitData()`: `[class, submitted values, expected values]`.
fn provide_multi_submit_data() -> [(&'static str, [&'static str; 2], [Value; 2]); 3] {
    [
        // unbacked
        (ANSWER, ["0", "1"], [answer("Yes"), answer("No")]),
        // string backed
        (SUIT, ["H", "S"], [suit("Hearts"), suit("Spades")]),
        // integer backed
        (NUMBER, ["102", "103"], [number("Two"), number("Three")]),
    ]
}

/// `testSubmitMultipleNonExpanded()` and `testSubmitMultipleExpanded()`.
fn submit_multiple(expanded: bool) -> Result<(), Error> {
    for (class, submitted_values, expected_values) in provide_multi_submit_data() {
        let form = create(arr![
            "multiple" => true,
            "expanded" => expanded,
            "class" => class,
        ])?;
        let submitted = Value::from(PhpArray::list(submitted_values.map(Value::from)));

        form.submit(submitted.clone(), true)?;

        assert_same_list(&expected_values, &form.get_data()?);
        assert_identical(&submitted, &form.get_view_data()?);
        assert!(form.is_synchronized());
    }
    Ok(())
}

#[test]
fn testSubmitMultipleNonExpanded() -> Result<(), Error> {
    submit_multiple(false)
}

#[test]
fn testSubmitMultipleExpanded() -> Result<(), Error> {
    submit_multiple(true)
}

#[test]
fn testChoiceLabel() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
    ])?;

    assert_identical(&Value::from("Yes"), &child_label(&form, 0)?);
    Ok(())
}

#[test]
fn testChoiceLabelTranslatable() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => TRANSLATABLE_TEXT_ALIGN,
    ])?;

    let label = child_label(&form, 0)?;

    let translatable = TranslatableObject::of(&label);
    let Some(translatable) = translatable else {
        panic!("{label:?} is not a TranslatableInterface");
    };
    let translated = translatable
        .trans(&IdentityTranslator::new(), None)
        .map_err(Error::php)?;
    assert_equals(&Value::from("Left"), &Value::String(translated));
    Ok(())
}

#[test]
fn testTranslatableChoiceLabelDoesNotInheritLabelTranslationParameters() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => TRANSLATABLE_TEXT_ALIGN,
        "label_translation_parameters" => arr!["%count%" => 12],
    ])?;

    let view = form.create_view(None)?;

    assert_identical(
        &Value::from(arr!["%count%" => 12]),
        &view.var("label_translation_parameters"),
    );
    assert_identical(
        &Value::from(PhpArray::new()),
        &view.children()[0].1.var("label_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testChoices() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => list![answer("Yes"), answer("No")],
    ])?;

    let view = form.create_view(None)?;

    assert_eq!(2, view.children().len());
    assert_identical(&Value::from("Yes"), &view.children()[0].1.var("label"));
    assert_identical(&Value::from("No"), &view.children()[1].1.var("label"));
    Ok(())
}

#[test]
fn testChoicesWithLabels() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => arr!["yes" => answer("Yes"), "no" => answer("No")],
    ])?;

    assert_identical(&Value::from("yes"), &child_label(&form, 0)?);
    assert_identical(&Value::from("no"), &child_label(&form, 1)?);
    Ok(())
}

#[test]
fn testGroupedEnumChoices() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => arr![
            "Group 1" => list![answer("Yes"), answer("No")],
            "Group 2" => list![answer("FourtyTwo")],
        ],
    ])?;
    let group_1 = group(&form, "Group 1")?;
    let group_2 = group(&form, "Group 2")?;
    assert_eq!(2, group_1.choices.len());
    assert_identical(&Value::from("Yes"), &group_label(&group_1, 0));
    assert_identical(&Value::from("No"), &group_label(&group_1, 1));
    assert_eq!(1, group_2.choices.len());
    assert_identical(&Value::from("FourtyTwo"), &group_label(&group_2, 2));
    Ok(())
}

#[test]
fn testGroupedEnumChoicesWithCustomLabels() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => arr![
            "Group 1" => arr![
                "Custom Yes" => answer("Yes"),
                "Custom No" => answer("No"),
            ],
            "Group 2" => arr![
                "Custom 42" => answer("FourtyTwo"),
            ],
        ],
    ])?;

    // Test Group 1
    let group_1 = group(&form, "Group 1")?;
    assert_eq!(2, group_1.choices.len());
    assert_identical(&Value::from("Custom Yes"), &group_label(&group_1, 0));
    assert_identical(&Value::from("Custom No"), &group_label(&group_1, 1));

    // Test Group 2
    let group_2 = group(&form, "Group 2")?;
    assert_eq!(1, group_2.choices.len());
    assert_identical(&Value::from("Custom 42"), &group_label(&group_2, 2));
    Ok(())
}

#[test]
fn testMixedGroupedAndSingleChoices() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => arr![
            "Group 1" => list![answer("Yes"), answer("No")],
            "Custom 42" => answer("FourtyTwo"),
        ],
    ])?;

    // Group 1 (simple list) → enum names
    let group_1 = group(&form, "Group 1")?;
    assert_eq!(2, group_1.choices.len());
    assert_identical(&Value::from("Yes"), &group_label(&group_1, 0));
    assert_identical(&Value::from("No"), &group_label(&group_1, 1));

    // Single custom → custom label (treated as flat choice)
    let Value::Array(choices) = form.create_view(None)?.var("choices") else {
        panic!("no choices");
    };
    let custom_choice = choice_view(choices.get(&Key::from(2)));
    assert_identical(&Value::from("Custom 42"), &custom_choice.label);
    Ok(())
}

#[test]
fn testMixedLabeledAndUnlabeledChoices() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        "choices" => arr![
            0 => answer("Yes"),
            1 => answer("No"),
            "Custom 42" => answer("FourtyTwo"),
        ],
    ])?;
    // Assertions: names for unlabeled, custom for labeled
    let children = form.create_view(None)?.children(); // Numeric access
    assert_identical(&Value::from("Yes"), &children[0].1.var("label"));
    assert_identical(&Value::from("No"), &children[1].1.var("label"));
    assert_identical(&Value::from("Custom 42"), &children[2].1.var("label"));
    Ok(())
}

#[test]
fn testEnumChoicesWithNumericCustomLabels() -> Result<(), Error> {
    let form = create(arr![
        "multiple" => false,
        "expanded" => true,
        "class" => ANSWER,
        // Explicitly override to use keys as labels for numeric customs
        "choice_label" => Value::Null,
        "choices" => arr![
            34 => answer("Yes"),
            2 => answer("No"),
        ],
    ])?;

    assert_identical(&Value::from("34"), &child_label(&form, 0)?);
    assert_identical(&Value::from("2"), &child_label(&form, 1)?);
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    enums::register();
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    enums::register();
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    enums::register();
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    enums::register();
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    enums::register();
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    enums::register();
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    enums::register();
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    enums::register();
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    enums::register();
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    enums::register();
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    enums::register();
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    enums::register();
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    enums::register();
    base::test_pass_multipart_false_to_view(&CASE)
}

//! Port of ArrayChoiceListTest.php, with the tests it inherits from
//! AbstractChoiceListTestCase.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/ArrayChoiceListTest.php Tests/ChoiceList/AbstractChoiceListTestCase.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::{ArrayChoiceList, ChoiceListInterface};
use php2rs_rustfony_form::exception::Error;

use crate::common::{assert_same, object, property};

/// The state `setUp()` builds.
struct Case {
    list: ArrayChoiceList,
    choices: PhpArray,
    values: PhpArray,
    keys: PhpArray,
    choice: [Value; 4],
    value: [Value; 4],
}

/// `getChoices()`.
fn get_choices(object: &Value) -> PhpArray {
    list![
        0,
        1,
        1.5,
        "1",
        "a",
        false,
        true,
        object.clone(),
        Value::Null
    ]
}

/// `setUp()`.
fn set_up() -> Result<Case, Error> {
    let object = object(PhpArray::new());
    // createChoiceList()
    let list = ArrayChoiceList::new(&get_choices(&object), None)?;
    let choices = get_choices(&object);
    // getValues()
    let values = list!["0", "1", "2", "3", "4", "5", "6", "7", "8"];
    let mut by_value = PhpArray::new();
    let mut keys = PhpArray::new();
    for ((key, choice), value) in choices.iter().zip(values.values()) {
        let value_key = Key::from_value(value).unwrap_or(Key::Int(0));
        by_value.insert(value_key.clone(), choice.clone());
        keys.insert(value_key, key.to_value());
    }
    let first = |array: &PhpArray| -> [Value; 4] {
        let mut it = array.values().cloned();
        std::array::from_fn(|_| it.next().unwrap_or(Value::Null))
    };
    Ok(Case {
        list,
        choice: first(&by_value),
        value: first(&values),
        choices: by_value,
        values,
        keys,
    })
}

#[test]
fn testGetChoices() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&case.choices, &case.list.get_choices()?);
    Ok(())
}

#[test]
fn testGetValues() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&case.values, &case.list.get_values()?);
    Ok(())
}

#[test]
fn testGetStructuredValues() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&case.values, &case.list.get_structured_values()?);
    Ok(())
}

#[test]
fn testGetOriginalKeys() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&case.keys, &case.list.get_original_keys()?);
    Ok(())
}

#[test]
fn testGetChoicesForValues() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let values = list![v1, v2];
    assert_same(&list![c1, c2], &case.list.get_choices_for_values(&values)?);
    Ok(())
}

#[test]
fn testGetChoicesForValuesPreservesKeys() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let values = arr![5 => v1, 8 => v2];
    assert_same(
        &arr![5 => c1, 8 => c2],
        &case.list.get_choices_for_values(&values)?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesPreservesOrder() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let values = list![v2, v1];
    assert_same(&list![c2, c1], &case.list.get_choices_for_values(&values)?);
    Ok(())
}

#[test]
fn testGetChoicesForValuesIgnoresNonExistingValues() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let values = list![v1, v2, "foobar"];
    assert_same(&list![c1, c2], &case.list.get_choices_for_values(&values)?);
    Ok(())
}

// https://github.com/symfony/symfony/issues/3446
#[test]
fn testGetChoicesForValuesEmpty() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&arr![], &case.list.get_choices_for_values(&arr![])?);
    Ok(())
}

#[test]
fn testGetValuesForChoices() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let choices = list![c1, c2];
    assert_same(&list![v1, v2], &case.list.get_values_for_choices(&choices)?);
    Ok(())
}

#[test]
fn testGetValuesForChoicesPreservesKeys() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let choices = arr![5 => c1, 8 => c2];
    assert_same(
        &arr![5 => v1, 8 => v2],
        &case.list.get_values_for_choices(&choices)?,
    );
    Ok(())
}

#[test]
fn testGetValuesForChoicesPreservesOrder() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let choices = list![c2, c1];
    assert_same(&list![v2, v1], &case.list.get_values_for_choices(&choices)?);
    Ok(())
}

#[test]
fn testGetValuesForChoicesIgnoresNonExistingChoices() -> Result<(), Error> {
    let case = set_up()?;
    let [c1, c2, ..] = case.choice;
    let [v1, v2, ..] = case.value;
    let choices = list![c1, c2, "foobar"];
    assert_same(&list![v1, v2], &case.list.get_values_for_choices(&choices)?);
    Ok(())
}

#[test]
fn testGetValuesForChoicesEmpty() -> Result<(), Error> {
    let case = set_up()?;
    assert_same(&arr![], &case.list.get_values_for_choices(&arr![])?);
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithNull() -> Result<(), Error> {
    let case = set_up()?;
    let values = case.list.get_values_for_choices(&list![Value::Null])?;
    assert!(!case.list.get_choices_for_values(&values)?.is_empty());
    Ok(())
}

/// `':'.$choice`.
fn colon() -> Callable {
    Callable::new(|arguments| {
        let choice = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        Ok(Value::from(format!(":{}", choice.to_string_lossy())))
    })
}

#[test]
fn testCreateChoiceListWithValueCallback() -> Result<(), Error> {
    let choice_list =
        ArrayChoiceList::new(&arr![2 => "foo", 7 => "bar", 10 => "baz"], Some(colon()))?;

    assert_same(&list![":foo", ":bar", ":baz"], &choice_list.get_values()?);
    assert_same(
        &arr![":foo" => "foo", ":bar" => "bar", ":baz" => "baz"],
        &choice_list.get_choices()?,
    );
    assert_same(
        &arr![":foo" => 2, ":bar" => 7, ":baz" => 10],
        &choice_list.get_original_keys()?,
    );
    assert_same(
        &arr![1 => "foo", 2 => "baz"],
        &choice_list.get_choices_for_values(&arr![1 => ":foo", 2 => ":baz"])?,
    );
    assert_same(
        &arr![1 => ":foo", 2 => ":baz"],
        &choice_list.get_values_for_choices(&arr![1 => "foo", 2 => "baz"])?,
    );
    Ok(())
}

#[test]
fn testCreateChoiceListWithoutValueCallbackAndDuplicateFreeToStringChoices() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(&arr![2 => "foo", 7 => "bar", 10 => 123], None)?;

    assert_same(&list!["foo", "bar", "123"], &choice_list.get_values()?);
    assert_same(
        &arr!["foo" => "foo", "bar" => "bar", "123" => 123],
        &choice_list.get_choices()?,
    );
    assert_same(
        &arr!["foo" => 2, "bar" => 7, "123" => 10],
        &choice_list.get_original_keys()?,
    );
    assert_same(
        &arr![1 => "foo", 2 => 123],
        &choice_list.get_choices_for_values(&arr![1 => "foo", 2 => "123"])?,
    );
    assert_same(
        &arr![1 => "foo", 2 => "123"],
        &choice_list.get_values_for_choices(&arr![1 => "foo", 2 => 123])?,
    );
    Ok(())
}

#[test]
fn testCreateChoiceListWithoutValueCallbackAndToStringDuplicates() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(&arr![2 => "foo", 7 => "123", 10 => 123], None)?;

    assert_same(&list!["0", "1", "2"], &choice_list.get_values()?);
    assert_same(
        &arr!["0" => "foo", "1" => "123", "2" => 123],
        &choice_list.get_choices()?,
    );
    assert_same(
        &arr!["0" => 2, "1" => 7, "2" => 10],
        &choice_list.get_original_keys()?,
    );
    assert_same(
        &arr![1 => "foo", 2 => 123],
        &choice_list.get_choices_for_values(&arr![1 => "0", 2 => "2"])?,
    );
    assert_same(
        &arr![1 => "0", 2 => "2"],
        &choice_list.get_values_for_choices(&arr![1 => "foo", 2 => 123])?,
    );
    Ok(())
}

#[test]
fn testCreateChoiceListWithoutValueCallbackAndMixedChoices() -> Result<(), Error> {
    let object = object(PhpArray::new());
    let choice_list = ArrayChoiceList::new(
        &arr![2 => "foo", 5 => arr![7 => "123"], 10 => object.clone()],
        None,
    )?;

    assert_same(&list!["0", "1", "2"], &choice_list.get_values()?);
    assert_same(
        &arr!["0" => "foo", "1" => "123", "2" => object.clone()],
        &choice_list.get_choices()?,
    );
    assert_same(
        &arr!["0" => 2, "1" => 7, "2" => 10],
        &choice_list.get_original_keys()?,
    );
    assert_same(
        &arr![1 => "foo", 2 => object.clone()],
        &choice_list.get_choices_for_values(&arr![1 => "0", 2 => "2"])?,
    );
    assert_same(
        &arr![1 => "0", 2 => "2"],
        &choice_list.get_values_for_choices(&arr![1 => "foo", 2 => object])?,
    );
    Ok(())
}

#[test]
fn testCreateChoiceListWithGroupedChoices() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(
        &arr![
            "Group 1" => arr!["A" => "a", "B" => "b"],
            "Group 2" => arr!["C" => "c", "D" => "d"],
        ],
        None,
    )?;

    assert_same(&list!["a", "b", "c", "d"], &choice_list.get_values()?);
    assert_same(
        &arr![
            "Group 1" => arr!["A" => "a", "B" => "b"],
            "Group 2" => arr!["C" => "c", "D" => "d"],
        ],
        &choice_list.get_structured_values()?,
    );
    assert_same(
        &arr!["a" => "a", "b" => "b", "c" => "c", "d" => "d"],
        &choice_list.get_choices()?,
    );
    assert_same(
        &arr!["a" => "A", "b" => "B", "c" => "C", "d" => "D"],
        &choice_list.get_original_keys()?,
    );
    assert_same(
        &arr![1 => "a", 2 => "b"],
        &choice_list.get_choices_for_values(&arr![1 => "a", 2 => "b"])?,
    );
    assert_same(
        &arr![1 => "a", 2 => "b"],
        &choice_list.get_values_for_choices(&arr![1 => "a", 2 => "b"])?,
    );
    Ok(())
}

#[test]
fn testCompareChoicesByIdentityByDefault() -> Result<(), Error> {
    let callback =
        Callable::new(|arguments| Ok(property(arguments.first().unwrap_or(&Value::Null), "value")));
    let obj1 = object(arr!["value" => "value1"]);
    let obj2 = object(arr!["value" => "value2"]);
    let choice_list = ArrayChoiceList::new(&list![obj1, obj2.clone()], Some(callback))?;

    assert_same(
        &arr![2 => "value2"],
        &choice_list.get_values_for_choices(&arr![2 => obj2])?,
    );
    assert_same(
        &arr![2 => "value2"],
        &choice_list.get_values_for_choices(&arr![2 => object(arr!["value" => "value2"])])?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithContainingNull() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(&arr!["Null" => Value::Null], None)?;

    assert_same(
        &arr![0 => Value::Null],
        &choice_list.get_choices_for_values(&list!["0"])?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithContainingFalseAndNull() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(&arr!["False" => false, "Null" => Value::Null], None)?;

    assert_same(
        &arr![0 => Value::Null],
        &choice_list.get_choices_for_values(&list!["1"])?,
    );
    assert_same(
        &arr![0 => false],
        &choice_list.get_choices_for_values(&list!["0"])?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithContainingEmptyStringAndNull() -> Result<(), Error> {
    let choice_list =
        ArrayChoiceList::new(&arr!["Empty String" => "", "Null" => Value::Null], None)?;

    assert_same(
        &arr![0 => ""],
        &choice_list.get_choices_for_values(&list!["0"])?,
    );
    assert_same(
        &arr![0 => Value::Null],
        &choice_list.get_choices_for_values(&list!["1"])?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithContainingEmptyStringAndBooleans() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(
        &arr!["Empty String" => "", "True" => true, "False" => false],
        None,
    )?;

    assert_same(
        &arr![0 => ""],
        &choice_list.get_choices_for_values(&list![""])?,
    );
    assert_same(
        &arr![0 => true],
        &choice_list.get_choices_for_values(&list!["1"])?,
    );
    assert_same(
        &arr![0 => false],
        &choice_list.get_choices_for_values(&list!["0"])?,
    );
    Ok(())
}

#[test]
fn testGetChoicesForValuesWithContainingEmptyStringAndFloats() -> Result<(), Error> {
    let choice_list = ArrayChoiceList::new(
        &arr!["Empty String" => "", "1/3" => 0.3, "1/2" => 0.5],
        None,
    )?;

    assert_same(
        &arr![0 => ""],
        &choice_list.get_choices_for_values(&list![""])?,
    );
    assert_same(
        &arr![0 => 0.3],
        &choice_list.get_choices_for_values(&list!["0.3"])?,
    );
    assert_same(
        &arr![0 => 0.5],
        &choice_list.get_choices_for_values(&list!["0.5"])?,
    );
    Ok(())
}

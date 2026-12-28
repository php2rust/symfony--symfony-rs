//! Port of FilterChoiceLoaderDecoratorTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/Loader/FilterChoiceLoaderDecoratorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::ArrayChoiceList;
use php2rs_rustfony_form::choice_list::loader::{
    ChoiceLoaderInterface, FilterChoiceLoaderDecorator,
};
use php2rs_rustfony_form::exception::Error;

use crate::choice_list::assertion::assert_equals_array_choice_list;
use crate::common::{assert_equals, assert_same};
use crate::fixtures::array_choice_loader::array_choice_loader;

/// `range($start, $end, $step)`.
fn range(start: i64, end: i64, step: usize) -> PhpArray {
    PhpArray::list((start..=end).step_by(step).map(Value::Int))
}

/// `0 === $choice % 2` (and `$choice < $below`).
fn even(below: Option<i64>) -> Callable {
    Callable::new(move |arguments| {
        let choice = ops::to_int(arguments.first().unwrap_or(&Value::Null));
        Ok(Value::Bool(
            below.is_none_or(|below| choice < below) && choice % 2 == 0,
        ))
    })
}

#[test]
fn testLoadChoiceList() -> Result<(), Error> {
    let loader = FilterChoiceLoaderDecorator::new(array_choice_loader(range(1, 4, 1)), even(None));

    assert_equals_array_choice_list(
        &ArrayChoiceList::new(&arr![1 => 2, 3 => 4], None)?,
        loader.load_choice_list(None)?.as_ref(),
    )
}

#[test]
fn testLoadChoiceListWithGroupedChoices() -> Result<(), Error> {
    let loader = FilterChoiceLoaderDecorator::new(
        array_choice_loader(arr!["units" => range(1, 9, 1), "tens" => range(10, 90, 10)]),
        even(Some(9)),
    );

    assert_equals_array_choice_list(
        &ArrayChoiceList::new(&arr!["units" => arr![1 => 2, 3 => 4, 5 => 6, 7 => 8]], None)?,
        loader.load_choice_list(None)?.as_ref(),
    )
}

#[test]
fn testLoadChoiceListMixedWithGroupedAndNonGroupedChoices() -> Result<(), Error> {
    // array_merge(range(1, 9), ['grouped' => range(10, 40, 5)])
    let mut choices = range(1, 9, 1);
    choices.insert("grouped", Value::from(range(10, 40, 5)));
    let loader = FilterChoiceLoaderDecorator::new(array_choice_loader(choices), even(None));

    assert_equals_array_choice_list(
        &ArrayChoiceList::new(
            &arr![
                1 => 2,
                3 => 4,
                5 => 6,
                7 => 8,
                "grouped" => arr![0 => 10, 2 => 20, 4 => 30, 6 => 40],
            ],
            None,
        )?,
        loader.load_choice_list(None)?.as_ref(),
    )
}

#[test]
fn testLoadValuesForChoices() -> Result<(), Error> {
    let even_values = arr![1 => "2", 3 => "4"];
    let loader =
        FilterChoiceLoaderDecorator::new(array_choice_loader(list![range(1, 4, 1)]), even(None));

    assert_same(
        &even_values,
        &loader.load_values_for_choices(&range(1, 4, 1), None)?,
    );
    Ok(())
}

#[test]
fn testLoadChoicesForValues() -> Result<(), Error> {
    let even_choices = arr![1 => 2, 3 => 4];
    let values = list!["1", "2", "3", "4"];
    let loader = FilterChoiceLoaderDecorator::new(array_choice_loader(range(1, 4, 1)), even(None));

    assert_equals(
        &Value::from(even_choices),
        &Value::from(loader.load_choices_for_values(&values, None)?),
    );
    Ok(())
}

//! Port of LazyChoiceListTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/LazyChoiceListTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::{ChoiceListInterface, LazyChoiceList};
use php2rs_rustfony_form::exception::Error;

use crate::common::{array_search, assert_same, counting};
use crate::fixtures::array_choice_loader::array_choice_loader;

/// `static fn ($choice) => array_search($choice, $choices)`.
fn search_in(choices: PhpArray) -> impl Fn(&Value) -> Value + Send + Sync + 'static {
    move |choice| array_search(choice, &choices)
}

/// `['a' => 'foo', 'b' => 'bar', 'c' => 'baz']`.
fn abc() -> PhpArray {
    arr!["a" => "foo", "b" => "bar", "c" => "baz"]
}

#[test]
fn testGetChoiceLoadersLoadsLoadedListOnFirstCall() -> Result<(), Error> {
    let choices = list!["RESULT"];
    let calls = Arc::new(AtomicUsize::new(0));
    let list = LazyChoiceList::new(
        array_choice_loader(choices.clone()),
        Some(counting(&calls, search_in(choices))),
    );

    assert_same(&list!["RESULT"], &list.get_choices()?);
    assert_same(&list!["RESULT"], &list.get_choices()?);
    assert_eq!(2, calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testGetValuesLoadsLoadedListOnFirstCall() -> Result<(), Error> {
    let calls = Arc::new(AtomicUsize::new(0));
    let list = LazyChoiceList::new(
        array_choice_loader(list!["RESULT"]),
        Some(counting(&calls, Value::clone)),
    );

    assert_same(&list!["RESULT"], &list.get_values()?);
    assert_same(&list!["RESULT"], &list.get_values()?);
    assert_eq!(2, calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testGetStructuredValuesLoadsLoadedListOnFirstCall() -> Result<(), Error> {
    let calls = Arc::new(AtomicUsize::new(0));
    let list = LazyChoiceList::new(
        array_choice_loader(list!["RESULT"]),
        Some(counting(&calls, Value::clone)),
    );

    assert_same(&list!["RESULT"], &list.get_structured_values()?);
    assert_same(&list!["RESULT"], &list.get_structured_values()?);
    assert_eq!(2, calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testGetOriginalKeysLoadsLoadedListOnFirstCall() -> Result<(), Error> {
    let calls = Arc::new(AtomicUsize::new(0));
    let list = LazyChoiceList::new(
        array_choice_loader(abc()),
        Some(counting(&calls, Value::clone)),
    );

    let expected = arr!["foo" => "a", "bar" => "b", "baz" => "c"];
    assert_same(&expected, &list.get_original_keys()?);
    assert_same(&expected, &list.get_original_keys()?);
    assert_eq!(6, calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testGetChoicesForValuesForwardsCallIfListNotLoaded() -> Result<(), Error> {
    let calls = Arc::new(AtomicUsize::new(0));
    let list = LazyChoiceList::new(
        array_choice_loader(abc()),
        Some(counting(&calls, search_in(abc()))),
    );

    assert_same(
        &list!["foo", "bar"],
        &list.get_choices_for_values(&list!["a", "b"])?,
    );
    assert_same(
        &list!["foo", "bar"],
        &list.get_choices_for_values(&list!["a", "b"])?,
    );
    assert_eq!(6, calls.load(Ordering::SeqCst));
    Ok(())
}

/// `static fn ($choice) => array_search($choice, $choices)`, uncounted.
fn searching() -> Callable {
    let search = search_in(abc());
    Callable::new(move |arguments| Ok(search(arguments.first().unwrap_or(&Value::Null))))
}

#[test]
fn testGetChoicesForValuesUsesLoadedList() -> Result<(), Error> {
    let list = LazyChoiceList::new(array_choice_loader(abc()), Some(searching()));

    // load choice list
    list.get_choices()?;

    assert_same(
        &list!["foo", "bar"],
        &list.get_choices_for_values(&list!["a", "b"])?,
    );
    assert_same(
        &list!["foo", "bar"],
        &list.get_choices_for_values(&list!["a", "b"])?,
    );
    Ok(())
}

#[test]
fn testGetValuesForChoicesUsesLoadedList() -> Result<(), Error> {
    let list = LazyChoiceList::new(array_choice_loader(abc()), Some(searching()));

    // load choice list
    list.get_choices()?;

    assert_same(
        &list!["a", "b"],
        &list.get_values_for_choices(&list!["foo", "bar"])?,
    );
    assert_same(
        &list!["a", "b"],
        &list.get_values_for_choices(&list!["foo", "bar"])?,
    );
    Ok(())
}

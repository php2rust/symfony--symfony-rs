//! Port of IntlCallbackChoiceLoaderTest.php. `setUpBeforeClass()` runs
//! for each test.
//!
//! Upstream: symfony/form Tests/ChoiceList/Loader/IntlCallbackChoiceLoaderTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::loader::{ChoiceLoaderInterface, IntlCallbackChoiceLoader};
use php2rs_rustfony_form::choice_list::{ChoiceListInterface, LazyChoiceList};
use php2rs_rustfony_form::exception::Error;

use super::callback_choice_loader_test::{choices, value_property};
use crate::common::assert_same;

/// The static properties `setUpBeforeClass()` sets.
struct Class {
    loader: Arc<IntlCallbackChoiceLoader>,
    value: Callable,
    choices: PhpArray,
    choice_values: PhpArray,
    lazy_choice_list: LazyChoiceList,
}

/// `setUpBeforeClass()`.
fn set_up_before_class() -> Class {
    let choices = choices();
    let returned = choices.clone();
    let loader = Arc::new(IntlCallbackChoiceLoader::new(Callable::new(move |_| {
        Ok(Value::from(returned.clone()))
    })));
    let value = value_property();
    let lazy_choice_list = LazyChoiceList::new(loader.clone(), Some(value.clone()));
    Class {
        loader,
        value,
        choices,
        choice_values: list!["choice_one", "choice_two"],
        lazy_choice_list,
    }
}

#[test]
fn testLoadChoiceList() -> Result<(), Error> {
    let class = set_up_before_class();
    let list = class.loader.load_choice_list(Some(&class.value))?;
    // assertInstanceOf(ChoiceListInterface::class, ...): the type says so.
    assert_eq!(2, list.get_choices()?.len());
    Ok(())
}

#[test]
fn testLoadChoicesOnlyOnce() -> Result<(), Error> {
    let class = set_up_before_class();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let returned = class.choices.clone();
    let loader = IntlCallbackChoiceLoader::new(Callable::new(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(Value::from(returned.clone()))
    }));

    let loaded_choice_list = loader.load_choice_list(Some(&class.value))?;
    assert!(!Arc::ptr_eq(
        &loaded_choice_list,
        &loader.load_choice_list(Some(&class.value))?
    ));
    assert_eq!(1, calls.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testLoadChoicesForValuesLoadsChoiceListOnFirstCall() -> Result<(), Error> {
    let class = set_up_before_class();
    assert_same(
        &class
            .loader
            .load_choices_for_values(&class.choice_values, Some(&class.value))?,
        &class
            .lazy_choice_list
            .get_choices_for_values(&class.choice_values)?,
    );
    Ok(())
}

#[test]
fn testLoadChoicesForValuesDropsNonExistentChoices() -> Result<(), Error> {
    let class = set_up_before_class();
    assert_same(
        &arr![],
        &class.loader.load_choices_for_values(&list!["foo"], None)?,
    );
    Ok(())
}

#[test]
fn testLoadValuesForChoicesLoadsChoiceListOnFirstCall() -> Result<(), Error> {
    let class = set_up_before_class();
    assert_same(
        &class
            .loader
            .load_values_for_choices(&class.choices, Some(&class.value))?,
        &class
            .lazy_choice_list
            .get_values_for_choices(&class.choices)?,
    );
    Ok(())
}

//! Port of MergeCollectionListenerTestCase.php: the tests as functions
//! over a [`Subject`], which the array, `ArrayObject` and
//! `CustomArrayObject` test classes implement.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/MergeCollectionListenerTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormBuilder;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::event_listener::MergeCollectionListener;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_interface::FormRef;
use symfony_event_dispatcher::EventDispatcher;

use crate::common::{assert_equals, assert_exception};

/// What the three test classes give the shared tests.
pub trait Subject {
    /// `getData($data)`.
    fn get_data(data: PhpArray) -> Value;

    /// The data class of `getBuilder()`.
    fn data_class() -> Option<&'static str>;
}

/// `getBuilder($name)`.
fn builder<S: Subject>(name: &str) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some(name),
        S::data_class(),
        Arc::new(EventDispatcher::new()),
        FormFactoryBuilder::new(false).get_form_factory(),
        PhpArray::new(),
    )
}

/// `setUp()`: `$this->form = $this->getForm('axes')`.
fn form<S: Subject>() -> Result<FormRef, Error> {
    let builder = builder::<S>("axes")?;
    builder.set_attribute("property_path", Value::from("axes"))?;
    builder.get_form()
}

/// `assertSame($expected, $actual)`.
#[track_caller]
fn assert_identical(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `getBooleanMatrix1()`.
const BOOLEAN_MATRIX_1: [bool; 2] = [true, false];

/// `getBooleanMatrix2()`.
const BOOLEAN_MATRIX_2: [(bool, bool); 4] =
    [(true, true), (true, false), (false, true), (false, false)];

/// Submits `new_data` over `original_data` and returns the event data.
fn on_submit<S: Subject>(
    listener: &MergeCollectionListener,
    original_data: &Value,
    new_data: Value,
) -> Result<Value, Error> {
    let form = form::<S>()?;
    form.set_data(original_data.clone())?;

    let mut event = FormEvent::new(Kind::Form, form, new_data);
    listener.on_submit(&mut event)?;
    Ok(event.get_data().clone())
}

pub fn test_add_extra_entries_if_allow_add<S: Subject>() -> Result<(), Error> {
    for allow_delete in BOOLEAN_MATRIX_1 {
        let original_data = S::get_data(arr![1_i64 => "second"]);
        let new_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);

        let listener = MergeCollectionListener::new(true, allow_delete);

        let data = on_submit::<S>(&listener, &original_data, new_data.clone())?;

        // The original object was modified
        if matches!(original_data, Value::Object(_)) {
            assert_identical(&original_data, &data);
        }

        // The original object matches the new object
        assert_equals(&new_data, &data);
    }
    Ok(())
}

pub fn test_add_extra_entries_if_allow_add_dont_overwrite_existing_indices<S: Subject>()
-> Result<(), Error> {
    for allow_delete in BOOLEAN_MATRIX_1 {
        let original_data = S::get_data(arr![1_i64 => "first"]);
        let new_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second"]);

        let listener = MergeCollectionListener::new(true, allow_delete);

        let data = on_submit::<S>(&listener, &original_data, new_data)?;

        // The original object was modified
        if matches!(original_data, Value::Object(_)) {
            assert_identical(&original_data, &data);
        }

        // The original object matches the new object
        assert_equals(
            &S::get_data(arr![1_i64 => "first", 2_i64 => "second"]),
            &data,
        );
    }
    Ok(())
}

pub fn test_do_nothing_if_not_allow_add<S: Subject>() -> Result<(), Error> {
    for allow_delete in BOOLEAN_MATRIX_1 {
        let original_data_array = arr![1_i64 => "second"];
        let original_data = S::get_data(original_data_array.clone());
        let new_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);

        let listener = MergeCollectionListener::new(false, allow_delete);

        let data = on_submit::<S>(&listener, &original_data, new_data)?;

        // We still have the original object
        if matches!(original_data, Value::Object(_)) {
            assert_identical(&original_data, &data);
        }

        // Nothing was removed
        assert_equals(&S::get_data(original_data_array), &data);
    }
    Ok(())
}

pub fn test_remove_missing_entries_if_allow_delete<S: Subject>() -> Result<(), Error> {
    for allow_add in BOOLEAN_MATRIX_1 {
        let original_data =
            S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);
        let new_data = S::get_data(arr![1_i64 => "second"]);

        let listener = MergeCollectionListener::new(allow_add, true);

        let data = on_submit::<S>(&listener, &original_data, new_data.clone())?;

        // The original object was modified
        if matches!(original_data, Value::Object(_)) {
            assert_identical(&original_data, &data);
        }

        // The original object matches the new object
        assert_equals(&new_data, &data);
    }
    Ok(())
}

pub fn test_do_nothing_if_not_allow_delete<S: Subject>() -> Result<(), Error> {
    for allow_add in BOOLEAN_MATRIX_1 {
        let original_data_array = arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"];
        let original_data = S::get_data(original_data_array.clone());
        let new_data = S::get_data(arr![1_i64 => "second"]);

        let listener = MergeCollectionListener::new(allow_add, false);

        let data = on_submit::<S>(&listener, &original_data, new_data)?;

        // We still have the original object
        if matches!(original_data, Value::Object(_)) {
            assert_identical(&original_data, &data);
        }

        // Nothing was removed
        assert_equals(&S::get_data(original_data_array), &data);
    }
    Ok(())
}

pub fn test_require_array_or_traversable<S: Subject>() -> Result<(), Error> {
    for (allow_add, allow_delete) in BOOLEAN_MATRIX_2 {
        let new_data = Value::from("no array or traversable");
        let mut event = FormEvent::new(Kind::Form, form::<S>()?, new_data);
        let listener = MergeCollectionListener::new(allow_add, allow_delete);
        assert_exception("UnexpectedTypeException", listener.on_submit(&mut event));
    }
    Ok(())
}

pub fn test_deal_with_null_data<S: Subject>() -> Result<(), Error> {
    let original_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);

    let listener = MergeCollectionListener::new(false, false);

    let data = on_submit::<S>(&listener, &original_data, Value::Null)?;

    assert_identical(&original_data, &data);
    Ok(())
}

pub fn test_deal_with_null_original_data_if_allow_add<S: Subject>() -> Result<(), Error> {
    for allow_delete in BOOLEAN_MATRIX_1 {
        let new_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);

        let listener = MergeCollectionListener::new(true, allow_delete);

        let data = on_submit::<S>(&listener, &Value::Null, new_data.clone())?;

        assert_identical(&new_data, &data);
    }
    Ok(())
}

pub fn test_dont_deal_with_null_original_data_if_not_allow_add<S: Subject>() -> Result<(), Error> {
    for allow_delete in BOOLEAN_MATRIX_1 {
        let new_data = S::get_data(arr![0_i64 => "first", 1_i64 => "second", 2_i64 => "third"]);

        let listener = MergeCollectionListener::new(false, allow_delete);

        let data = on_submit::<S>(&listener, &Value::Null, new_data)?;

        assert_identical(&Value::Null, &data);
    }
    Ok(())
}

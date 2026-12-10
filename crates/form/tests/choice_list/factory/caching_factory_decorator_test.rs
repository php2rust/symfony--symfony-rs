//! Port of CachingFactoryDecoratorTest.php.
//!
//! The `*UseCache` tests create `new FormType()`: they wait for `FormType`.
//!
//! Upstream: symfony/form Tests/ChoiceList/Factory/CachingFactoryDecoratorTest.php

use std::sync::Arc;

use php_value::object::ArrayIterator;
use php_value::{PhpArray, PhpString, Value};
use symfony_form::Callable;
use symfony_form::choice_list::factory::{
    CachingFactoryDecorator, ChoiceListFactoryInterface, DefaultChoiceListFactory, ViewOptions,
};
use symfony_form::choice_list::loader::{
    CallbackChoiceLoader, ChoiceLoaderRef, FilterChoiceLoaderDecorator,
};
use symfony_form::choice_list::view::{ChoiceListView, ChoiceListViewRef};
use symfony_form::choice_list::{ArrayChoiceList, ChoiceListRef, LazyChoiceList};
use symfony_form::exception::Error;

use crate::choice_list::assertion::{
    assert_equals_array_choice_list, assert_equals_lazy_choice_list,
};
use crate::common::{assert_equals, object};
use crate::fixtures::array_choice_loader::array_choice_loader;

/// `setUp()`.
fn factory() -> CachingFactoryDecorator {
    CachingFactoryDecorator::new(Arc::new(DefaultChoiceListFactory::new()))
}

/// `static function () {}`.
fn closure() -> Callable {
    Callable::new(|_| Ok(Value::Null))
}

/// `new ArrayChoiceLoader()`.
fn loader() -> ChoiceLoaderRef {
    array_choice_loader(PhpArray::new())
}

/// `assertSame()` on choice lists.
#[track_caller]
fn assert_same_list(expected: &ChoiceListRef, actual: &ChoiceListRef) {
    assert!(Arc::ptr_eq(expected, actual), "not the same list");
}

/// `assertNotSame()` on choice lists.
#[track_caller]
fn assert_not_same_list(expected: &ChoiceListRef, actual: &ChoiceListRef) {
    assert!(!Arc::ptr_eq(expected, actual), "the same list");
}

/// `new ArrayChoiceList($choices, $value)`.
fn array_list(choices: &PhpArray, value: Option<Callable>) -> Result<ArrayChoiceList, Error> {
    ArrayChoiceList::new(choices, value)
}

/// `$this->factory->createListFromChoices($choices, $value, $filter)`.
fn from_choices(
    factory: &CachingFactoryDecorator,
    choices: impl Into<Value>,
    value: &Value,
    filter: &Value,
) -> Result<ChoiceListRef, Error> {
    factory.create_list_from_choices(&choices.into(), value, filter)
}

/// `assertNotSame($view1, $view2)` and both equal `new ChoiceListView()`.
#[track_caller]
fn assert_two_empty_views(view1: &ChoiceListViewRef, view2: &ChoiceListViewRef) {
    assert!(!Arc::ptr_eq(view1, view2), "the same view");
    for view in [view1, view2] {
        assert_equals(
            &Value::new_object(ChoiceListView::default()),
            &Value::new_object(ChoiceListView::clone(view)),
        );
    }
}

/// Two views of an empty list with the given options.
fn two_views(options1: &ViewOptions, options2: &ViewOptions) -> Result<(), Error> {
    let factory = factory();
    let list = array_list(&PhpArray::new(), None)?;
    let view1 = factory.create_view(&list, options1)?;
    let view2 = factory.create_view(&list, options2)?;
    assert_two_empty_views(&view1, &view2);
    Ok(())
}

#[test]
fn testCreateFromChoicesEmpty() -> Result<(), Error> {
    let factory = factory();
    let list1 = from_choices(&factory, arr![], &Value::Null, &Value::Null)?;
    let list2 = from_choices(&factory, arr![], &Value::Null, &Value::Null)?;

    assert_same_list(&list1, &list2);
    assert_equals_array_choice_list(&array_list(&arr![], None)?, list1.as_ref())?;
    assert_equals_array_choice_list(&array_list(&arr![], None)?, list2.as_ref())
}

#[test]
fn testCreateFromChoicesComparesTraversableChoicesAsArray() -> Result<(), Error> {
    let factory = factory();
    // The top-most traversable is converted to an array.
    let choices1 = Value::new_object(ArrayIterator::new(arr!["A" => "a"]));
    let choices2 = Value::from(arr!["A" => "a"]);

    let list1 = from_choices(&factory, choices1, &Value::Null, &Value::Null)?;
    let list2 = from_choices(&factory, choices2, &Value::Null, &Value::Null)?;

    assert_same_list(&list1, &list2);
    assert_equals_array_choice_list(&array_list(&arr!["A" => "a"], None)?, list1.as_ref())?;
    assert_equals_array_choice_list(&array_list(&arr!["A" => "a"], None)?, list2.as_ref())
}

#[test]
fn testCreateFromChoicesGroupedChoices() -> Result<(), Error> {
    let factory = factory();
    let choices1 = arr!["key" => arr!["A" => "a"]];
    let choices2 = arr!["A" => "a"];
    let list1 = from_choices(&factory, choices1.clone(), &Value::Null, &Value::Null)?;
    let list2 = from_choices(&factory, choices2.clone(), &Value::Null, &Value::Null)?;

    assert_not_same_list(&list1, &list2);
    assert_equals_array_choice_list(&array_list(&choices1, None)?, list1.as_ref())?;
    assert_equals_array_choice_list(&array_list(&choices2, None)?, list2.as_ref())
}

/// `chr(181).'meter'`: not UTF-8.
fn micro_meter() -> Value {
    Value::from(PhpString::from(&b"\xb5meter"[..]))
}

/// `provideSameChoices()`.
fn provide_same_choices() -> Vec<(Value, Value)> {
    let object = object(arr!["foo" => "bar"]);
    vec![
        (Value::Int(0), Value::Int(0)),
        (Value::from("a"), Value::from("a")),
        // https://github.com/symfony/symfony/issues/10409
        (micro_meter(), micro_meter()),
        (object.clone(), object),
    ]
}

/// `provideDistinguishedChoices()`.
fn provide_distinguished_choices() -> Vec<(Value, Value)> {
    vec![
        (Value::Int(0), Value::Bool(false)),
        (Value::Int(0), Value::Null),
        (Value::Int(0), Value::from("0")),
        (Value::Int(0), Value::from("")),
        (Value::Int(1), Value::Bool(true)),
        (Value::Int(1), Value::from("1")),
        (Value::Int(1), Value::from("a")),
        (Value::from(""), Value::Bool(false)),
        (Value::from(""), Value::Null),
        (Value::Bool(false), Value::Null),
        // Same properties, but not identical.
        (object(arr!["foo" => "bar"]), object(arr!["foo" => "bar"])),
    ]
}

#[test]
fn testCreateFromChoicesSameChoices() -> Result<(), Error> {
    for (choice1, choice2) in provide_same_choices() {
        let factory = factory();
        let list1 = from_choices(&factory, list![choice1.clone()], &Value::Null, &Value::Null)?;
        let list2 = from_choices(&factory, list![choice2.clone()], &Value::Null, &Value::Null)?;

        assert_same_list(&list1, &list2);
        assert_equals_array_choice_list(&array_list(&list![choice1], None)?, list1.as_ref())?;
        assert_equals_array_choice_list(&array_list(&list![choice2], None)?, list2.as_ref())?;
    }
    Ok(())
}

#[test]
fn testCreateFromChoicesDifferentChoices() -> Result<(), Error> {
    for (choice1, choice2) in provide_distinguished_choices() {
        let factory = factory();
        let list1 = from_choices(&factory, list![choice1.clone()], &Value::Null, &Value::Null)?;
        let list2 = from_choices(&factory, list![choice2.clone()], &Value::Null, &Value::Null)?;

        assert_not_same_list(&list1, &list2);
        assert_equals_array_choice_list(&array_list(&list![choice1], None)?, list1.as_ref())?;
        assert_equals_array_choice_list(&array_list(&list![choice2], None)?, list2.as_ref())?;
    }
    Ok(())
}

#[test]
fn testCreateFromChoicesSameValueClosure() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let closure = closure();

    let list1 = from_choices(&factory, choices.clone(), &closure.to_value(), &Value::Null)?;
    let list2 = from_choices(&factory, choices.clone(), &closure.to_value(), &Value::Null)?;

    assert_not_same_list(&list1, &list2);
    assert_equals_array_choice_list(
        &array_list(&choices, Some(closure.clone()))?,
        list1.as_ref(),
    )?;
    assert_equals_array_choice_list(&array_list(&choices, Some(closure))?, list2.as_ref())
}

#[test]
fn testCreateFromChoicesDifferentValueClosure() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let closure1 = closure();
    let closure2 = closure();
    let list1 = from_choices(
        &factory,
        choices.clone(),
        &closure1.to_value(),
        &Value::Null,
    )?;
    let list2 = from_choices(
        &factory,
        choices.clone(),
        &closure2.to_value(),
        &Value::Null,
    )?;

    assert_not_same_list(&list1, &list2);
    assert_equals_array_choice_list(&array_list(&choices, Some(closure1))?, list1.as_ref())?;
    assert_equals_array_choice_list(&array_list(&choices, Some(closure2))?, list2.as_ref())
}

/// `new LazyChoiceList(new FilterChoiceLoaderDecorator(new
/// CallbackChoiceLoader(static fn () => $choices), $filter), null)`.
fn filtered_lazy_list(choices: &PhpArray, filter: Callable) -> LazyChoiceList {
    let choices = Value::from(choices.clone());
    let callback = Callable::new(move |_| Ok(choices.clone()));
    LazyChoiceList::new(
        Arc::new(FilterChoiceLoaderDecorator::new(
            Arc::new(CallbackChoiceLoader::new(callback)),
            filter,
        )),
        None,
    )
}

#[test]
fn testCreateFromChoicesSameFilterClosure() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let filter = closure();
    let list1 = from_choices(&factory, choices.clone(), &Value::Null, &filter.to_value())?;
    let list2 = from_choices(&factory, choices.clone(), &Value::Null, &filter.to_value())?;
    let lazy_choice_list = filtered_lazy_list(&choices, filter);

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&lazy_choice_list, list1.as_ref())?;
    assert_equals_lazy_choice_list(&lazy_choice_list, list2.as_ref())
}

#[test]
fn testCreateFromChoicesDifferentFilterClosure() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let closure1 = closure();
    let closure2 = closure();
    let list1 = from_choices(
        &factory,
        choices.clone(),
        &Value::Null,
        &closure1.to_value(),
    )?;
    let list2 = from_choices(
        &factory,
        choices.clone(),
        &Value::Null,
        &closure2.to_value(),
    )?;
    let lazy_choice_list = filtered_lazy_list(&choices, closure());

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&lazy_choice_list, list1.as_ref())?;
    assert_equals_lazy_choice_list(&lazy_choice_list, list2.as_ref())
}

#[test]
fn testCreateFromLoaderSameLoader() -> Result<(), Error> {
    let factory = factory();
    let loader = loader();
    let list1 = factory.create_list_from_loader(Arc::clone(&loader), &Value::Null, &Value::Null)?;
    let list2 = factory.create_list_from_loader(Arc::clone(&loader), &Value::Null, &Value::Null)?;

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(
        &LazyChoiceList::new(Arc::clone(&loader), None),
        list1.as_ref(),
    )?;
    assert_equals_lazy_choice_list(&LazyChoiceList::new(loader, None), list2.as_ref())
}

#[test]
fn testCreateFromLoaderDifferentLoader() -> Result<(), Error> {
    let factory = factory();
    assert_not_same_list(
        &factory.create_list_from_loader(loader(), &Value::Null, &Value::Null)?,
        &factory.create_list_from_loader(loader(), &Value::Null, &Value::Null)?,
    );
    Ok(())
}

#[test]
fn testCreateFromLoaderSameValueClosure() -> Result<(), Error> {
    let factory = factory();
    let loader = loader();
    let closure = closure();
    let list1 =
        factory.create_list_from_loader(Arc::clone(&loader), &closure.to_value(), &Value::Null)?;
    let list2 =
        factory.create_list_from_loader(Arc::clone(&loader), &closure.to_value(), &Value::Null)?;

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(
        &LazyChoiceList::new(Arc::clone(&loader), Some(closure.clone())),
        list1.as_ref(),
    )?;
    assert_equals_lazy_choice_list(&LazyChoiceList::new(loader, Some(closure)), list2.as_ref())
}

#[test]
fn testCreateFromLoaderDifferentValueClosure() -> Result<(), Error> {
    let factory = factory();
    let loader = loader();
    let closure1 = closure();
    let closure2 = closure();

    assert_not_same_list(
        &factory.create_list_from_loader(
            Arc::clone(&loader),
            &closure1.to_value(),
            &Value::Null,
        )?,
        &factory.create_list_from_loader(loader, &closure2.to_value(), &Value::Null)?,
    );
    Ok(())
}

#[test]
fn testCreateViewSamePreferredChoices() -> Result<(), Error> {
    let options = ViewOptions {
        preferred_choices: list!["a"].into(),
        ..ViewOptions::default()
    };
    two_views(&options, &options)
}

#[test]
fn testCreateViewDifferentPreferredChoices() -> Result<(), Error> {
    two_views(
        &ViewOptions {
            preferred_choices: list!["a"].into(),
            ..ViewOptions::default()
        },
        &ViewOptions {
            preferred_choices: list!["b"].into(),
            ..ViewOptions::default()
        },
    )
}

/// Options with `set` given a closure.
fn with_closure(set: fn(&mut ViewOptions, Value), closure: &Callable) -> ViewOptions {
    let mut options = ViewOptions::default();
    set(&mut options, closure.to_value());
    options
}

/// The `Same*Closure` test: one closure for both views.
fn same_closure(set: fn(&mut ViewOptions, Value)) -> Result<(), Error> {
    let options = with_closure(set, &closure());
    two_views(&options, &options)
}

/// The `Different*Closure` test: one closure for each view.
fn different_closures(set: fn(&mut ViewOptions, Value)) -> Result<(), Error> {
    two_views(
        &with_closure(set, &closure()),
        &with_closure(set, &closure()),
    )
}

#[test]
fn testCreateViewSamePreferredChoicesClosure() -> Result<(), Error> {
    same_closure(|options, value| options.preferred_choices = value)
}

#[test]
fn testCreateViewDifferentPreferredChoicesClosure() -> Result<(), Error> {
    different_closures(|options, value| options.preferred_choices = value)
}

#[test]
fn testCreateViewSameLabelClosure() -> Result<(), Error> {
    same_closure(|options, value| options.label = value)
}

#[test]
fn testCreateViewDifferentLabelClosure() -> Result<(), Error> {
    different_closures(|options, value| options.label = value)
}

#[test]
fn testCreateViewSameIndexClosure() -> Result<(), Error> {
    same_closure(|options, value| options.index = value)
}

#[test]
fn testCreateViewDifferentIndexClosure() -> Result<(), Error> {
    different_closures(|options, value| options.index = value)
}

#[test]
fn testCreateViewSameGroupByClosure() -> Result<(), Error> {
    same_closure(|options, value| options.group_by = value)
}

#[test]
fn testCreateViewDifferentGroupByClosure() -> Result<(), Error> {
    different_closures(|options, value| options.group_by = value)
}

#[test]
fn testCreateViewSameAttributes() -> Result<(), Error> {
    let options = ViewOptions {
        attr: arr!["class" => "foobar"].into(),
        ..ViewOptions::default()
    };
    two_views(&options, &options)
}

#[test]
fn testCreateViewDifferentAttributes() -> Result<(), Error> {
    two_views(
        &ViewOptions {
            attr: arr!["class" => "foobar1"].into(),
            ..ViewOptions::default()
        },
        &ViewOptions {
            attr: arr!["class" => "foobar2"].into(),
            ..ViewOptions::default()
        },
    )
}

#[test]
fn testCreateViewSameAttributesClosure() -> Result<(), Error> {
    same_closure(|options, value| options.attr = value)
}

#[test]
fn testCreateViewDifferentAttributesClosure() -> Result<(), Error> {
    different_closures(|options, value| options.attr = value)
}

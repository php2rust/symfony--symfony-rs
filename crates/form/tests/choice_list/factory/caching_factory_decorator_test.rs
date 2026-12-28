//! Port of CachingFactoryDecoratorTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/Factory/CachingFactoryDecoratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::factory::{
    CachingFactoryDecorator, ChoiceListFactoryInterface, DefaultChoiceListFactory, ViewOptions,
};
use php2rs_rustfony_form::choice_list::loader::{
    CallbackChoiceLoader, ChoiceLoaderRef, FilterChoiceLoaderDecorator,
};
use php2rs_rustfony_form::choice_list::view::{ChoiceListView, ChoiceListViewRef, ChoiceView};
use php2rs_rustfony_form::choice_list::{
    ArrayChoiceList, ChoiceList, ChoiceListRef, LazyChoiceList,
};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::FormType;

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
    let list: ChoiceListRef = Arc::new(array_list(&PhpArray::new(), None)?);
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
fn testCreateFromChoicesDistinguishesDeeplyNestedObjects() -> Result<(), Error> {
    let factory = factory();
    let nested = || {
        (1..=20).fold(
            PhpArray::list([object(PhpArray::new())]),
            |choices, _| arr!["Group" => choices],
        )
    };

    assert_not_same_list(
        &from_choices(&factory, nested(), &Value::Null, &Value::Null)?,
        &from_choices(&factory, nested(), &Value::Null, &Value::Null)?,
    );
    Ok(())
}

/// PHP gives the id of a freed list to the next one; here a new list may
/// get the address of the freed one.
#[test]
fn testCreateViewOfListReusingTheIdOfAFreedList() -> Result<(), Error> {
    let factory = factory();
    let value = Callable::new(|arguments| Ok(arguments.first().cloned().unwrap_or_default()));
    let value = value.to_value();
    let options = ViewOptions::default();

    let list = from_choices(&factory, arr!["A" => "a"], &value, &Value::Null)?;
    drop(factory.create_view(&list, &options)?);
    drop(list);

    let list = from_choices(&factory, arr!["B" => "b"], &value, &Value::Null)?;
    let view = factory.create_view(&list, &options)?;
    let label = view
        .choices
        .get(&0.into())
        .and_then(Value::as_object)
        .and_then(|choice| choice.downcast_ref::<ChoiceView>())
        .map(|choice| choice.label.clone());
    assert_eq!(Some(Value::from("B")), label);
    Ok(())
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
fn testCreateViewSameHelpClosure() -> Result<(), Error> {
    same_closure(|options, value| options.help = value)
}

#[test]
fn testCreateViewDifferentHelpClosure() -> Result<(), Error> {
    different_closures(|options, value| options.help = value)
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

/// `new FormType()`.
fn form_type() -> Arc<FormType> {
    Arc::new(FormType::default())
}

#[test]
fn testCreateFromChoicesSameValueClosureUseCache() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let form_type = form_type();
    let value_callback = closure();

    let list1 = from_choices(
        &factory,
        choices.clone(),
        &ChoiceList::value(&*form_type, value_callback.to_value(), &Value::Null),
        &Value::Null,
    )?;
    let list2 = from_choices(
        &factory,
        choices.clone(),
        &ChoiceList::value(&*form_type, closure().to_value(), &Value::Null),
        &Value::Null,
    )?;

    assert_same_list(&list1, &list2);
    assert_equals_array_choice_list(&array_list(&choices, Some(value_callback))?, list1.as_ref())?;
    assert_equals_array_choice_list(&array_list(&choices, Some(closure()))?, list2.as_ref())
}

#[test]
fn testCreateFromChoicesSameFilterClosureUseCache() -> Result<(), Error> {
    let factory = factory();
    let choices = list![1];
    let form_type = form_type();
    let filter_callback = closure();
    let list1 = from_choices(
        &factory,
        choices.clone(),
        &Value::Null,
        &ChoiceList::filter(&*form_type, filter_callback.to_value(), &Value::Null),
    )?;
    let list2 = from_choices(
        &factory,
        choices.clone(),
        &Value::Null,
        &ChoiceList::filter(&*form_type, closure().to_value(), &Value::Null),
    )?;
    let lazy_choice_list = filtered_lazy_list(&choices, closure());

    assert_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&lazy_choice_list, list1.as_ref())?;
    assert_equals_lazy_choice_list(&lazy_choice_list, list2.as_ref())
}

#[test]
fn testCreateFromLoaderSameLoaderUseCache() -> Result<(), Error> {
    let factory = factory();
    let type_ = form_type();
    let list1 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &Value::Null,
    )?;
    let list2 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &Value::Null,
    )?;

    assert_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&LazyChoiceList::new(loader(), None), list1.as_ref())?;
    assert_equals_lazy_choice_list(&LazyChoiceList::new(loader(), None), list2.as_ref())
}

#[test]
fn testCreateFromLoaderSameValueClosureUseCache() -> Result<(), Error> {
    let factory = factory();
    let type_ = form_type();
    let loader1 = loader();
    let closure1 = closure();
    let list1 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, Arc::clone(&loader1), &Value::Null),
        &ChoiceList::value(&*type_, closure1.to_value(), &Value::Null),
        &Value::Null,
    )?;
    let list2 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &ChoiceList::value(&*type_, closure().to_value(), &Value::Null),
        &Value::Null,
    )?;

    assert_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(
        &LazyChoiceList::new(loader1, Some(closure1)),
        list1.as_ref(),
    )?;
    assert_equals_lazy_choice_list(
        &LazyChoiceList::new(loader(), Some(closure())),
        list2.as_ref(),
    )
}

/// `new LazyChoiceList(new FilterChoiceLoaderDecorator($loader, $filter))`.
fn filtered_loader_list(loader: ChoiceLoaderRef, filter: Callable) -> LazyChoiceList {
    LazyChoiceList::new(
        Arc::new(FilterChoiceLoaderDecorator::new(loader, filter)),
        None,
    )
}

#[test]
fn testCreateFromLoaderSameFilterClosure() -> Result<(), Error> {
    let factory = factory();
    let loader1 = loader();
    let type_ = form_type();
    let closure = closure();

    let list1 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, Arc::clone(&loader1), &Value::Null),
        &Value::Null,
        &closure.to_value(),
    )?;
    let list2 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &closure.to_value(),
    )?;

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(
        &filtered_loader_list(loader1, closure.clone()),
        list1.as_ref(),
    )?;
    assert_equals_lazy_choice_list(&filtered_loader_list(loader(), closure), list2.as_ref())
}

#[test]
fn testCreateFromLoaderSameFilterClosureUseCache() -> Result<(), Error> {
    let factory = factory();
    let type_ = form_type();
    let choice_filter = ChoiceList::filter(&*type_, closure().to_value(), &Value::Null);
    let list1 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &choice_filter,
    )?;
    let list2 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &choice_filter,
    )?;

    assert_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&filtered_loader_list(loader(), closure()), list1.as_ref())?;
    assert_equals_lazy_choice_list(&filtered_loader_list(loader(), closure()), list2.as_ref())
}

#[test]
fn testCreateFromLoaderDifferentFilterClosure() -> Result<(), Error> {
    let factory = factory();
    let type_ = form_type();
    let closure1 = closure();
    let closure2 = closure();
    let list1 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &closure1.to_value(),
    )?;
    let list2 = factory.create_list_from_loader(
        ChoiceList::loader(&*type_, loader(), &Value::Null),
        &Value::Null,
        &closure2.to_value(),
    )?;

    assert_not_same_list(&list1, &list2);
    assert_equals_lazy_choice_list(&filtered_loader_list(loader(), closure1), list1.as_ref())?;
    assert_equals_lazy_choice_list(&filtered_loader_list(loader(), closure2), list2.as_ref())
}

/// The `createView*UseCache` tests: the two views are the same view,
/// equal to `new ChoiceListView()`.
fn two_same_views(options1: &ViewOptions, options2: &ViewOptions) -> Result<(), Error> {
    let factory = factory();
    let list: ChoiceListRef = Arc::new(array_list(&PhpArray::new(), None)?);
    let view1 = factory.create_view(&list, options1)?;
    let view2 = factory.create_view(&list, options2)?;

    assert!(Arc::ptr_eq(&view1, &view2), "not the same view");
    for view in [&view1, &view2] {
        assert_equals(
            &Value::new_object(ChoiceListView::default()),
            &Value::new_object(ChoiceListView::clone(view)),
        );
    }
    Ok(())
}

/// A `ChoiceList::*($type, $option)` facade.
type Facade = fn(&FormType, Value, &Value) -> Value;

/// Two views with the option set through `facade` to `first` and
/// `second`, for one form type.
fn same_views_use_cache(
    set: fn(&mut ViewOptions, Value),
    facade: Facade,
    first: Value,
    second: Value,
) -> Result<(), Error> {
    let type_ = form_type();
    let mut options1 = ViewOptions::default();
    set(&mut options1, facade(&type_, first, &Value::Null));
    let mut options2 = ViewOptions::default();
    set(&mut options2, facade(&type_, second, &Value::Null));
    two_same_views(&options1, &options2)
}

#[test]
fn testCreateViewSamePreferredChoicesUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.preferred_choices = v,
        ChoiceList::preferred,
        list!["a"].into(),
        list!["a"].into(),
    )
}

#[test]
fn testCreateViewSamePreferredChoicesClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.preferred_choices = v,
        ChoiceList::preferred,
        closure().to_value(),
        closure().to_value(),
    )
}

#[test]
fn testCreateViewSameLabelClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.label = v,
        ChoiceList::label,
        closure().to_value(),
        closure().to_value(),
    )
}

#[test]
fn testCreateViewSameHelpClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.help = v,
        ChoiceList::help,
        closure().to_value(),
        closure().to_value(),
    )
}

#[test]
fn testCreateViewSameIndexClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.index = v,
        ChoiceList::field_name,
        closure().to_value(),
        closure().to_value(),
    )
}

#[test]
fn testCreateViewSameGroupByClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.group_by = v,
        ChoiceList::group_by,
        closure().to_value(),
        closure().to_value(),
    )
}

#[test]
fn testCreateViewSameAttributesUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.attr = v,
        ChoiceList::attr,
        arr!["class" => "foobar"].into(),
        arr!["class" => "foobar"].into(),
    )
}

#[test]
fn testCreateViewSameAttributesClosureUseCache() -> Result<(), Error> {
    same_views_use_cache(
        |o, v| o.attr = v,
        ChoiceList::attr,
        closure().to_value(),
        closure().to_value(),
    )
}

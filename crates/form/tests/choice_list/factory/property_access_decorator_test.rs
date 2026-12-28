//! Port of PropertyAccessDecoratorTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/Factory/PropertyAccessDecoratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::choice_list::factory::{
    ChoiceListFactoryInterface, DefaultChoiceListFactory, PropertyAccessDecorator, ViewOptions,
};
use php2rs_rustfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use php2rs_rustfony_form::choice_list::{ArrayChoiceList, ChoiceListRef};
use php2rs_rustfony_form::exception::Error;
use symfony_property_access::PropertyPath;

use crate::common::{assert_equals, assert_same, object};
use crate::fixtures::array_choice_loader::array_choice_loader;

/// `setUp()`.
fn factory() -> PropertyAccessDecorator {
    PropertyAccessDecorator::new(Arc::new(DefaultChoiceListFactory::new()), None)
}

/// `new PropertyPath($path)`.
fn path(path: &str) -> Value {
    PropertyPath::new(path).map_or(Value::Null, PropertyPath::object)
}

/// The two objects with a `filter` property, and the choices of them.
fn filtered() -> (Value, PhpArray) {
    let object1 = object(arr!["property" => "value 1", "filter" => false]);
    let object2 = object(arr!["property" => "value 2", "filter" => true]);
    let choices = arr!["one" => object1, "two" => object2.clone()];
    (object2, choices)
}

#[test]
fn testCreateFromChoicesPropertyPath() -> Result<(), Error> {
    let object = object(arr!["property" => "value"]);
    let list = factory().create_list_from_choices(
        &Value::from(list![object.clone()]),
        &Value::from("property"),
        &Value::Null,
    )?;
    assert_same(&arr!["value" => object], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromChoicesPropertyPathInstance() -> Result<(), Error> {
    let object = object(arr!["property" => "value"]);
    let list = factory().create_list_from_choices(
        &Value::from(list![object.clone()]),
        &path("property"),
        &Value::Null,
    )?;
    assert_same(&arr!["value" => object], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromChoicesFilterPropertyPath() -> Result<(), Error> {
    let (object2, choices) = filtered();
    let list = factory().create_list_from_choices(
        &Value::from(choices),
        &Value::from("property"),
        &Value::from("filter"),
    )?;
    assert_same(&arr!["value 2" => object2], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromChoicesFilterPropertyPathInstance() -> Result<(), Error> {
    let (object2, choices) = filtered();
    let list = factory().create_list_from_choices(
        &Value::from(choices),
        &path("property"),
        &path("filter"),
    )?;
    assert_same(&arr!["value 2" => object2], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromLoaderPropertyPath() -> Result<(), Error> {
    let object = object(arr!["property" => "value"]);
    let loader = array_choice_loader(list![object.clone()]);
    let list = factory().create_list_from_loader(loader, &Value::from("property"), &Value::Null)?;
    assert_same(&arr!["value" => object], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromLoaderFilterPropertyPath() -> Result<(), Error> {
    let (object2, choices) = filtered();
    let loader = array_choice_loader(choices);
    let list = factory().create_list_from_loader(
        loader,
        &Value::from("property"),
        &Value::from("filter"),
    )?;
    assert_same(&arr!["value 2" => object2], &list.get_choices()?);
    Ok(())
}

// https://github.com/symfony/symfony/issues/5494
#[test]
fn testCreateFromChoicesAssumeNullIfValuePropertyPathUnreadable() -> Result<(), Error> {
    let list = factory().create_list_from_choices(
        &Value::from(list![Value::Null]),
        &Value::from("property"),
        &Value::Null,
    )?;
    assert_same(&arr!["" => Value::Null], &list.get_choices()?);
    Ok(())
}

// https://github.com/symfony/symfony/issues/5494
#[test]
fn testCreateFromChoiceLoaderAssumeNullIfValuePropertyPathUnreadable() -> Result<(), Error> {
    let loader = array_choice_loader(list![Value::Null]);
    let list = factory().create_list_from_loader(loader, &Value::from("property"), &Value::Null)?;
    assert_same(&arr!["" => Value::Null], &list.get_choices()?);
    Ok(())
}

#[test]
fn testCreateFromLoaderPropertyPathInstance() -> Result<(), Error> {
    let object = object(arr!["property" => "value"]);
    let loader = array_choice_loader(list![object.clone()]);
    let list = factory().create_list_from_loader(loader, &path("property"), &Value::Null)?;
    assert_same(&arr!["value" => object], &list.get_choices()?);
    Ok(())
}

/// The object of the view tests, and the list of it.
fn view_object() -> Result<(Value, ChoiceListRef), Error> {
    let object = object(arr![
        "preferred_choice" => true,
        "view_label" => "foo",
        "view_index" => "key",
        "view_group" => "bar",
        "view_attribute" => arr!["baz" => "foobar"],
    ]);
    let list: ChoiceListRef = Arc::new(ArrayChoiceList::new(&list![object.clone()], None)?);
    Ok((object, list))
}

/// `new ChoiceView($object, $value, $label, $attr)`.
fn view(object: &Value, value: &str, label: &str, attr: PhpArray) -> Value {
    ChoiceView::new(object.clone(), value, Value::from(label), attr, arr![]).object()
}

#[test]
fn testCreateViewPreferredChoicesAsPropertyPath() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        preferred_choices: Value::from("preferred_choice"),
        ..ViewOptions::default()
    };
    let expected = Value::from(list![view(&object, "0", "0", arr![])]);
    assert_equals(
        &expected,
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    assert_equals(
        &expected,
        &Value::from(
            factory()
                .create_view(&list, &options)?
                .preferred_choices
                .clone(),
        ),
    );
    Ok(())
}

#[test]
fn testCreateViewPreferredChoicesAsPropertyPathInstance() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        preferred_choices: path("preferred_choice"),
        ..ViewOptions::default()
    };
    let expected = Value::from(list![view(&object, "0", "0", arr![])]);
    assert_equals(
        &expected,
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    assert_equals(
        &expected,
        &Value::from(
            factory()
                .create_view(&list, &options)?
                .preferred_choices
                .clone(),
        ),
    );
    Ok(())
}

// https://github.com/symfony/symfony/issues/5494
#[test]
fn testCreateViewAssumeNullIfPreferredChoicesPropertyPathUnreadable() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        preferred_choices: path("preferred_choice.property"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(list![view(&object, "0", "0", arr![])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    assert_equals(
        &Value::from(arr![]),
        &Value::from(
            factory()
                .create_view(&list, &options)?
                .preferred_choices
                .clone(),
        ),
    );
    Ok(())
}

#[test]
fn testCreateViewLabelsAsPropertyPath() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        label: Value::from("view_label"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(list![view(&object, "0", "foo", arr![])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewLabelsAsPropertyPathInstance() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        label: path("view_label"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(list![view(&object, "0", "foo", arr![])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewIndicesAsPropertyPath() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        index: Value::from("view_index"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(arr!["key" => view(&object, "0", "0", arr![])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewIndicesAsPropertyPathInstance() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        index: path("view_index"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(arr!["key" => view(&object, "0", "0", arr![])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewGroupsAsPropertyPath() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        group_by: Value::from("view_group"),
        ..ViewOptions::default()
    };
    let group = ChoiceGroupView::new("bar", list![view(&object, "0", "0", arr![])]).object();
    assert_equals(
        &Value::from(arr!["bar" => group]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewGroupsAsPropertyPathInstance() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        group_by: path("view_group"),
        ..ViewOptions::default()
    };
    let group = ChoiceGroupView::new("bar", list![view(&object, "0", "0", arr![])]).object();
    assert_equals(
        &Value::from(arr!["bar" => group]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

// https://github.com/symfony/symfony/issues/5494
#[test]
fn testCreateViewAssumeNullIfGroupsPropertyPathUnreadable() -> Result<(), Error> {
    let list: ChoiceListRef = Arc::new(ArrayChoiceList::new(&arr![], None)?);
    let options = ViewOptions {
        group_by: Value::from("group.name"),
        ..ViewOptions::default()
    };
    assert_same(
        &arr![],
        &factory().create_view(&list, &options)?.choices.clone(),
    );
    Ok(())
}

#[test]
fn testCreateViewAttrAsPropertyPath() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        attr: Value::from("view_attribute"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(list![view(&object, "0", "0", arr!["baz" => "foobar"])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

#[test]
fn testCreateViewAttrAsPropertyPathInstance() -> Result<(), Error> {
    let (object, list) = view_object()?;
    let options = ViewOptions {
        attr: path("view_attribute"),
        ..ViewOptions::default()
    };
    assert_equals(
        &Value::from(list![view(&object, "0", "0", arr!["baz" => "foobar"])]),
        &Value::from(factory().create_view(&list, &options)?.choices.clone()),
    );
    Ok(())
}

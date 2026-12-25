//! Port of Extension/Core/Type/CollectionTypeTest.php.
//!
//! testNotDeleteEmptyIfInvalid waits for `ChoiceType`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/CollectionTypeTest.php

use std::sync::Arc;

use php_value::object::ArrayObject;
use php_value::{Key, PhpArray, Value};
use symfony_form::callable::Callable;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{
    TextareaType, choice_type, collection_type, file_type, form_type, integer_type, text_type,
};
use symfony_form::extension::csrf::csrf_extension;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::form_interface::{Child, FormRef, form_of};
use symfony_form::form_view::{FormViewRef, view_of};
use symfony_form::{Form, forms};
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfTokenManager, Namespace};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_equals, assert_exception};
use crate::fixtures::array_collection::ArrayCollectionObject;
use crate::fixtures::author::Author;
use crate::fixtures::collection_types::{
    self, AuthorType, BlockPrefixedFooTextType, CollectionWithPreSetDataType,
    CollectionWithRecursiveSetDataType,
};

const CASE: Case = Case::new(collection_type::CLASS);

/// `$this->factory->create($type, $data, $options)`.
fn create_type(type_: &str, data: Value, options: PhpArray) -> Result<FormRef, Error> {
    collection_types::register();
    base::factory().create(type_, data, options)
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    create_type(CASE.tested_type, data, options)
}

/// `$form[$name]`.
fn entry(form: &FormRef, name: &str) -> Result<FormRef, Error> {
    form.offset_get(name)
}

/// `assertInstanceOf(Form::class, $form[$name])`.
#[track_caller]
fn assert_form(form: &FormRef, name: &str) -> Result<(), Error> {
    assert!(entry(form, name)?.as_any().downcast_ref::<Form>().is_some());
    Ok(())
}

/// `$form[$name]->getData()`.
fn entry_data(form: &FormRef, name: &str) -> Result<Value, Error> {
    entry(form, name)?.get_data()
}

/// `$view->vars['prototype']`.
fn prototype_view(view: &FormViewRef) -> FormViewRef {
    view_of(&view.var("prototype")).unwrap_or_else(|| panic!("no prototype view"))
}

/// `new Author($firstName, $lastName)`.
fn author(first_name: &str, last_name: Option<&str>) -> Value {
    let author = Author::object();
    Author::set(&author, "firstName", Value::from(first_name));
    if let Some(last_name) = last_name
        && let Some(object) = author.as_object()
    {
        let _ = object.call_method("setLastName", &[Value::from(last_name)]);
    }
    author
}

/// `['entry_type' => TextTypeTest::TESTED_TYPE]` and `options`.
fn text_entries(options: &PhpArray) -> PhpArray {
    let mut all = arr!["entry_type" => text_type::CLASS];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    all
}

#[test]
fn testContainsNoChildByDefault() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&PhpArray::new()))?;

    assert_eq!(0, form.count());
    Ok(())
}

#[test]
fn testSetDataAdjustsSize() -> Result<(), Error> {
    let form = create(
        Value::Null,
        text_entries(&arr!["entry_options" => arr!["attr" => arr!["maxlength" => 20]]]),
    )?;
    form.set_data(Value::from(list!["foo@foo.com", "foo@bar.com"]))?;

    let maxlength = |name: &str| -> Result<Value, Error> {
        Ok(
            match entry(&form, name)?
                .get_config()
                .get_option("attr", Value::Null)
            {
                Value::Array(attr) => attr
                    .get(&Key::from("maxlength"))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            },
        )
    };

    assert_form(&form, "0")?;
    assert_form(&form, "1")?;
    assert_eq!(2, form.count());
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from("foo@bar.com"), &entry_data(&form, "1")?);
    assert_equals(&Value::Int(20), &maxlength("0")?);
    assert_equals(&Value::Int(20), &maxlength("1")?);

    form.set_data(Value::from(list!["foo@baz.com"]))?;
    assert_form(&form, "0")?;
    assert!(!form.offset_exists("1"));
    assert_eq!(1, form.count());
    assert_equals(&Value::from("foo@baz.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::Int(20), &maxlength("0")?);
    Ok(())
}

#[test]
fn testSetDataPreservesChildrenAddedByPreSetDataListenerInChildType() -> Result<(), Error> {
    let form = create_type(
        CollectionWithPreSetDataType::CLASS,
        Value::Null,
        text_entries(&PhpArray::new()),
    )?;

    form.set_data(Value::from(list!["foo@foo.com"]))?;

    assert!(form.has("0"));
    assert!(form.has("foo"));
    let inner_type = form.get("0")?.get_config().get_type()?.get_inner_type();
    assert!(inner_type.as_any().downcast_ref::<TextareaType>().is_some());
    assert_identical(&Value::from("foo@foo.com"), &form.get("0")?.get_data()?);
    Ok(())
}

#[test]
fn testSetDataPreservesChildrenWhenPreSetDataListenerCallsSetDataRecursively() -> Result<(), Error>
{
    let form = create_type(
        CollectionWithRecursiveSetDataType::CLASS,
        Value::Null,
        text_entries(&PhpArray::new()),
    )?;

    form.set_data(Value::from(list!["foo@foo.com"]))?;

    assert!(form.has("0"));
    assert!(form.has("foo"));
    Ok(())
}

#[test]
fn testThrowsExceptionIfObjectIsNotTraversable() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&PhpArray::new()))?;
    let std_class = symfony_form::php::new_instance("stdClass")?;
    assert_exception("UnexpectedTypeException", form.set_data(std_class));
    Ok(())
}

#[test]
fn testNotResizedIfSubmittedWithMissingData() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&PhpArray::new()))?;
    form.set_data(Value::from(list!["foo@foo.com", "bar@bar.com"]))?;
    form.submit(Value::from(list!["foo@bar.com"]), true)?;

    assert!(form.has("0"));
    assert!(form.has("1"));
    assert_equals(&Value::from("foo@bar.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(""), &entry_data(&form, "1")?);
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithMissingDataAndAllowDelete() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&arr!["allow_delete" => true]))?;
    form.set_data(Value::from(list!["foo@foo.com", "bar@bar.com"]))?;
    form.submit(Value::from(list!["foo@foo.com"]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNotResizedIfSubmittedWithNullDataAndAllowDelete() -> Result<(), Error> {
    let form = create(
        Value::from(list!["foo@foo.com", "bar@bar.com"]),
        text_entries(&arr!["allow_delete" => true]),
    )?;
    form.submit(Value::from(list!["foo@bar.com", Value::Null]), true)?;

    assert!(form.has("1"));
    assert_identical(
        &Value::from(list!["foo@bar.com", Value::Null]),
        &form.get_data()?,
    );
    assert_no_extra_data(&form);
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithNullDataAndDeleteEmpty() -> Result<(), Error> {
    let form = create(
        Value::from(list!["foo@foo.com", "bar@bar.com"]),
        text_entries(&arr!["allow_delete" => true, "delete_empty" => true]),
    )?;
    form.submit(Value::from(list!["foo@foo.com", Value::Null]), true)?;

    assert!(!form.has("1"));
    assert_identical(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    assert_no_extra_data(&form);
    Ok(())
}

#[test]
fn testDeleteEmptyPreservesUnsubmittedEntries() -> Result<(), Error> {
    let form = create(
        Value::from(list!["kept", "", "original"]),
        arr!["delete_empty" => true],
    )?;

    form.submit(Value::from(arr![2 => "updated"]), false)?;

    assert_identical(
        &Value::from(list!["kept", "", "updated"]),
        &form.get_data()?,
    );
    assert!(!form.get("0")?.is_submitted());
    assert!(!form.get("1")?.is_submitted());
    assert!(form.get("2")?.is_submitted());
    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithEmptyDataAndDeleteEmpty() -> Result<(), Error> {
    let form = create(
        Value::Null,
        text_entries(&arr!["allow_delete" => true, "delete_empty" => true]),
    )?;

    form.set_data(Value::from(list!["foo@foo.com", "bar@bar.com"]))?;
    form.submit(Value::from(list!["foo@foo.com", ""]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testResizedDownWithDeleteEmptyCallable() -> Result<(), Error> {
    // static fn (?Author $obj = null) => null === $obj || !$obj->firstName
    let delete_empty = Callable::new(|arguments| {
        let author = arguments.first().cloned().unwrap_or(Value::Null);
        Ok(Value::Bool(
            matches!(author, Value::Null) || !Author::get(&author, "firstName").is_truthy(),
        ))
    });
    let form = create(
        Value::Null,
        arr![
            "entry_type" => AuthorType::CLASS,
            "allow_delete" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;

    form.set_data(Value::from(list![
        author("Bob", None),
        author("Alice", None)
    ]))?;
    form.submit(
        Value::from(list![arr!["firstName" => "Bob"], arr!["firstName" => ""]]),
        true,
    )?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&author("Bob", None), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list![author("Bob", None)]), &form.get_data()?);
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithCompoundEmptyDataDeleteEmptyAndNoDataClass() -> Result<(), Error> {
    // static fn ($author) => empty($author['firstName'])
    let delete_empty = Callable::new(|arguments| {
        let first_name = match arguments.first() {
            Some(Value::Array(author)) => author.get(&Key::from("firstName")).cloned(),
            _ => None,
        };
        Ok(Value::Bool(
            !first_name.is_some_and(|name| name.is_truthy()),
        ))
    });
    let form = create(
        Value::Null,
        arr![
            "entry_type" => AuthorType::CLASS,
            // If the field is not required, no new Author will be created if the
            // form is completely empty
            "entry_options" => arr!["data_class" => Value::Null],
            "allow_add" => true,
            "allow_delete" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;
    form.set_data(Value::from(list![
        arr!["firstName" => "first", "lastName" => "last"]
    ]))?;
    form.submit(
        Value::from(list![
            arr!["firstName" => "s_first", "lastName" => "s_last"],
            arr!["firstName" => "", "lastName" => ""],
        ]),
        true,
    )?;
    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(
        &Value::from(arr!["firstName" => "s_first", "lastName" => "s_last"]),
        &entry_data(&form, "0")?,
    );
    assert_equals(
        &Value::from(list![
            arr!["firstName" => "s_first", "lastName" => "s_last"]
        ]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testDontAddEmptyDataIfDeleteEmpty() -> Result<(), Error> {
    let form = create(
        Value::Null,
        text_entries(&arr!["allow_add" => true, "delete_empty" => true]),
    )?;

    form.set_data(Value::from(list!["foo@foo.com"]))?;
    form.submit(Value::from(list!["foo@foo.com", ""]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNotDeleteEmptyIfInvalid() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "entry_type" => choice_type::CLASS,
            "entry_options" => arr!["choices" => list!["a", "b"]],
            "allow_add" => true,
            "allow_delete" => true,
            "delete_empty" => true,
        ],
    )?;

    form.submit(Value::from(list!["a", "x", ""]), true)?;

    assert_identical(&Value::from(list!["a"]), &form.get_data()?);
    assert_eq!(2, form.count());
    assert!(form.has("1"));
    let entry = form.get("1")?;
    assert!(!entry.is_valid()?);
    assert_identical(&Value::Null, &entry.get_data()?);
    assert_identical(&Value::from("x"), &entry.get_view_data()?);
    Ok(())
}

#[test]
fn testDeleteEmptyKeepsExistingEntriesOfAClonedForm() -> Result<(), Error> {
    let form = create(
        Value::from(list!["foo@foo.com", "bar@bar.com"]),
        text_entries(&arr!["delete_empty" => true]),
    )?
    .php_clone();

    form.submit(Value::from(list!["foo@foo.com", ""]), true)?;

    assert_identical(
        &Value::from(list!["foo@foo.com", Value::Null]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testDeleteEmptyRemovesNullEntriesLeftEmpty() -> Result<(), Error> {
    let form = create(
        Value::from(list![Value::Null, Value::Null]),
        text_entries(&arr!["delete_empty" => true]),
    )?;

    form.submit(Value::from(list!["foo@foo.com", ""]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_identical(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testDontAddEmptyEntriesToAnObjectCollectionIfDeleteEmpty() -> Result<(), Error> {
    let delete_empty = Callable::new(|arguments| {
        let author = arguments.first().cloned().unwrap_or_default();
        Ok(Value::Bool(!Author::get(&author, "firstName").is_truthy()))
    });
    let form = create(
        Value::Null,
        arr![
            "entry_type" => AuthorType::CLASS,
            "allow_add" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;

    let authors = ArrayCollectionObject::object(list![author("first", Some("last"))]);
    form.set_data(authors.clone())?;
    form.submit(
        Value::from(list![
            arr!["firstName" => "s_first", "lastName" => "s_last"],
            arr!["firstName" => "", "lastName" => ""],
        ]),
        true,
    )?;

    assert!(!form.has("1"));
    let entry = |index: i64| {
        authors
            .as_object()
            .and_then(|authors| authors.offset_get(&Value::Int(index)))
            .and_then(Result::ok)
            .unwrap_or_default()
    };
    assert_equals(&author("s_first", Some("s_last")), &entry(0));
    assert_equals(&Value::Null, &entry(1));
    Ok(())
}

#[test]
fn testNoDeleteEmptyIfDeleteNotAllowed() -> Result<(), Error> {
    let form = create(
        Value::Null,
        text_entries(&arr!["allow_delete" => false, "delete_empty" => true]),
    )?;

    form.set_data(Value::from(list!["foo@foo.com"]))?;
    form.submit(Value::from(list![""]), true)?;

    assert!(form.has("0"));
    assert_equals(&Value::from(""), &entry_data(&form, "0")?);
    Ok(())
}

#[test]
fn testNoDeleteEmptyOfAnArrayObjectIfDeleteNotAllowed() -> Result<(), Error> {
    let form = create(
        Value::new_object(ArrayObject::new(list!["foo@foo.com"])),
        text_entries(&arr!["allow_delete" => false, "delete_empty" => true]),
    )?;

    form.submit(Value::from(list![""]), true)?;

    assert!(form.has("0"));
    let data = form.get_data()?;
    assert_equals(
        &Value::new_object(ArrayObject::new(list![Value::Null])),
        &data,
    );
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithCompoundEmptyDataAndDeleteEmpty() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "entry_type" => AuthorType::CLASS,
            // If the field is not required, no new Author will be created if the
            // form is completely empty
            "entry_options" => arr!["required" => false],
            "allow_add" => true,
            "delete_empty" => true,
        ],
    )?;

    form.set_data(Value::from(list![author("first", Some("last"))]))?;
    form.submit(
        Value::from(list![
            arr!["firstName" => "s_first", "lastName" => "s_last"],
            arr!["firstName" => "", "lastName" => ""],
        ]),
        true,
    )?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&author("s_first", Some("s_last")), &entry_data(&form, "0")?);
    assert_equals(
        &Value::from(list![author("s_first", Some("s_last"))]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testNotResizedIfSubmittedWithExtraData() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&PhpArray::new()))?;
    form.set_data(Value::from(list!["foo@bar.com"]))?;
    form.submit(Value::from(list!["foo@foo.com", "bar@bar.com"]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    Ok(())
}

#[test]
fn testResizedUpIfSubmittedWithExtraDataAndAllowAdd() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&arr!["allow_add" => true]))?;
    form.set_data(Value::from(list!["foo@bar.com"]))?;
    form.submit(Value::from(list!["foo@bar.com", "bar@bar.com"]), true)?;

    assert!(form.has("0"));
    assert!(form.has("1"));
    assert_equals(&Value::from("foo@bar.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from("bar@bar.com"), &entry_data(&form, "1")?);
    assert_equals(
        &Value::from(list!["foo@bar.com", "bar@bar.com"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testIgnoresSubmittedEntriesWithInvalidNameWhenAllowAdd() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&arr!["allow_add" => true]))?;
    form.submit(Value::from(arr!["a.b" => "x", 0 => "y"]), true)?;

    assert!(!form.has("a.b"));
    assert!(form.has("0"));
    assert_identical(&Value::from("y"), &entry_data(&form, "0")?);
    assert_identical(
        &Value::from(arr!["a.b" => "x"]),
        &Value::from(form.get_extra_data()),
    );
    Ok(())
}

#[test]
fn testIgnoresSubmittedEntriesWithEmptyNameWhenAllowAdd() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&arr!["allow_add" => true]))?;
    form.submit(Value::from(arr!["" => "x", 0 => "y"]), true)?;

    assert!(!form.has(""));
    assert_identical(&Value::from(list!["y"]), &form.get_data()?);
    assert_identical(
        &Value::from(arr!["" => "x"]),
        &Value::from(form.get_extra_data()),
    );
    Ok(())
}

#[test]
fn testAllowAddButNoPrototype() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["entry_type" => form_type::CLASS, "allow_add" => true, "prototype" => false],
    )?;

    assert!(!form.has("__name__"));
    Ok(())
}

#[test]
fn testPrototypeMultipartPropagation() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["entry_type" => file_type::CLASS, "allow_add" => true, "prototype" => true],
    )?;

    assert_identical(
        &Value::Bool(true),
        &form.create_view(None)?.var("multipart"),
    );
    Ok(())
}

#[test]
fn testGetDataDoesNotContainsPrototypeNameBeforeDataAreSet() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        arr!["entry_type" => file_type::CLASS, "prototype" => true, "allow_add" => true],
    )?;

    let data = form.get_data()?;
    assert!(
        data.as_array()
            .is_some_and(|data| !data.contains_key(&Key::from("__name__")))
    );
    Ok(())
}

#[test]
fn testGetDataDoesNotContainsPrototypeNameAfterDataAreSet() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        arr!["entry_type" => file_type::CLASS, "allow_add" => true, "prototype" => true],
    )?;

    form.set_data(Value::from(list!["foobar.png"]))?;
    let data = form.get_data()?;
    assert!(
        data.as_array()
            .is_some_and(|data| !data.contains_key(&Key::from("__name__")))
    );
    Ok(())
}

/// The options of the `FileType` prototype tests, with `options`.
fn file_prototype_options(options: &PhpArray) -> PhpArray {
    let mut all = arr![
        "entry_type" => file_type::CLASS,
        "allow_add" => true,
        "prototype" => true,
        "prototype_name" => "__test__",
    ];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    all
}

#[test]
fn testPrototypeDefaultLabel() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        file_prototype_options(&PhpArray::new()),
    )?;

    assert_identical(
        &Value::from("__test__label__"),
        &prototype_view(&form.create_view(None)?).var("label"),
    );
    Ok(())
}

#[test]
fn testPrototypeDefaultRequired() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        file_prototype_options(&PhpArray::new()),
    )?;

    assert_identical(
        &Value::Bool(true),
        &prototype_view(&form.create_view(None)?).var("required"),
    );
    Ok(())
}

#[test]
fn testPrototypeSetNotRequired() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        file_prototype_options(&arr!["required" => false]),
    )?;

    assert_identical(
        &Value::Bool(false),
        &form.create_view(None)?.var("required"),
    );
    assert_identical(
        &Value::Bool(false),
        &prototype_view(&form.create_view(None)?).var("required"),
    );
    Ok(())
}

/// The checks of the tests with a parent that is not required.
fn assert_not_required_in_parent(entry_options: PhpArray) -> Result<(), Error> {
    let child = create(
        Value::from(PhpArray::new()),
        file_prototype_options(&arr!["entry_options" => entry_options]),
    )?;

    let parent = create_type(
        form_type::CLASS,
        Value::from(PhpArray::new()),
        arr!["required" => false],
    )?;

    child.set_parent(Some(&parent))?;
    assert_identical(
        &Value::Bool(false),
        &parent.create_view(None)?.var("required"),
    );
    assert_identical(
        &Value::Bool(false),
        &child.create_view(None)?.var("required"),
    );
    assert_identical(
        &Value::Bool(false),
        &prototype_view(&child.create_view(None)?).var("required"),
    );
    Ok(())
}

#[test]
fn testPrototypeSetNotRequiredIfParentNotRequired() -> Result<(), Error> {
    assert_not_required_in_parent(PhpArray::new())
}

#[test]
fn testPrototypeNotOverrideRequiredByEntryOptionsInFavorOfParent() -> Result<(), Error> {
    assert_not_required_in_parent(arr!["required" => true])
}

#[test]
fn testPrototypeNameOption() -> Result<(), Error> {
    let prototype_name = |form: &FormRef| {
        form_of(&form.get_config().get_attribute("prototype", Value::Null))
            .map(|prototype| prototype.get_name())
    };

    let form = create(
        Value::Null,
        arr!["entry_type" => form_type::CLASS, "prototype" => true, "allow_add" => true],
    )?;

    assert_eq!(
        Some("__name__".to_owned()),
        prototype_name(&form),
        "__name__ is the default"
    );

    let form = create(
        Value::Null,
        arr![
            "entry_type" => form_type::CLASS,
            "prototype" => true,
            "allow_add" => true,
            "prototype_name" => "__test__",
        ],
    )?;

    assert_eq!(Some("__test__".to_owned()), prototype_name(&form));
    Ok(())
}

#[test]
fn testPrototypeData() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        arr![
            "allow_add" => true,
            "prototype" => true,
            "prototype_data" => "foo",
            "entry_type" => text_type::CLASS,
            "entry_options" => arr!["data" => "bar", "label" => false],
        ],
    )?;

    assert_identical(
        &Value::from("foo"),
        &prototype_view(&form.create_view(None)?).var("value"),
    );
    assert_identical(
        &Value::Bool(false),
        &prototype_view(&form.create_view(None)?).var("label"),
    );
    Ok(())
}

#[test]
fn testPrototypeOptionsOverrideEntryOptions() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        arr![
            "allow_add" => true,
            "prototype" => true,
            "entry_type" => text_type::CLASS,
            "entry_options" => arr!["help" => Value::Null],
            "prototype_options" => arr!["help" => "foo"],
        ],
    )?;

    assert_identical(
        &Value::from("foo"),
        &prototype_view(&form.create_view(None)?).var("help"),
    );
    Ok(())
}

#[test]
fn testPrototypeOptionsAppliedToNewFields() -> Result<(), Error> {
    let form = create(
        Value::from(list!["first"]),
        arr![
            "allow_add" => true,
            "prototype" => true,
            "entry_type" => text_type::CLASS,
            "entry_options" => arr!["disabled" => true],
            "prototype_options" => arr!["disabled" => false],
        ],
    )?;

    form.submit(Value::from(list!["first_changed", "second"]), true)?;

    assert!(form.has("0"));
    assert!(form.has("1"));
    assert_identical(&Value::from("first"), &entry_data(&form, "0")?);
    assert_identical(&Value::from("second"), &entry_data(&form, "1")?);
    assert_identical(&Value::from(list!["first", "second"]), &form.get_data()?);
    Ok(())
}

/// `$form->getExtraData()` is `[]`.
#[track_caller]
fn assert_no_extra_data(form: &FormRef) {
    assert_identical(
        &Value::from(PhpArray::new()),
        &Value::from(form.get_extra_data()),
    );
}

/// `$form->get($name)->isSubmitted()` for each name.
#[track_caller]
fn assert_submitted(form: &FormRef, names: &[&str]) -> Result<(), Error> {
    for name in names {
        assert!(form.get(name)?.is_submitted(), "{name}");
    }
    Ok(())
}

/// `$view->vars['block_prefixes']`.
#[track_caller]
fn assert_prefixes(expected: &[&str], view: &FormViewRef) {
    let expected = PhpArray::list(expected.iter().map(|p| Value::from(*p)));
    assert_identical(&Value::from(expected), &view.var("block_prefixes"));
}

const ENTRY_PREFIXES: [&str; 4] = ["form", "collection_entry", "text", "_fields_entry"];
const CUSTOM_ENTRY_PREFIXES: [&str; 5] =
    ["form", "collection_entry", "text", "field", "_fields_entry"];

/// The block prefixes of the entry and of the prototype with `options`;
/// the prototype has the same ones without an entry.
fn assert_entry_and_prototype_prefixes(
    options: &PhpArray,
    entry: &[&str],
    prototype: &[&str],
) -> Result<(), Error> {
    let view_of_data = |data: PhpArray| {
        base::factory()
            .create_named("fields", CASE.tested_type, data.into(), options.clone())?
            .create_view(None)
    };
    let view = view_of_data(list![""])?;
    assert_prefixes(entry, &base::child(&view, "0"));
    assert_prefixes(prototype, &prototype_view(&view));

    let view = view_of_data(PhpArray::new())?;
    assert_prefixes(prototype, &prototype_view(&view));
    Ok(())
}

/// `createNamed('fields', TESTED_TYPE, $data, $options)->createView()`,
/// checked against the block prefixes of the first entry (if any) and of
/// the prototype.
fn assert_block_prefixes(
    data: Value,
    options: PhpArray,
    entries: usize,
    expected: &[&str],
) -> Result<(), Error> {
    collection_types::register();
    let collection_view = base::factory()
        .create_named("fields", CASE.tested_type, data, options)?
        .create_view(None)?;

    let expected = Value::from(PhpArray::list(expected.iter().map(|p| Value::from(*p))));
    assert_eq!(entries, collection_view.children().len());
    if entries > 0 {
        assert_identical(
            &expected,
            &base::child(&collection_view, "0").var("block_prefixes"),
        );
    }
    assert_identical(
        &expected,
        &prototype_view(&collection_view).var("block_prefixes"),
    );
    Ok(())
}

#[test]
fn testEntriesBlockPrefixes() -> Result<(), Error> {
    assert_block_prefixes(
        Value::from(list![""]),
        arr!["allow_add" => true],
        1,
        &["form", "collection_entry", "text", "_fields_entry"],
    )
}

#[test]
fn testEntriesBlockPrefixesWithCsrfProtection() -> Result<(), Error> {
    let token_manager = CsrfTokenManager::new(None, None, Namespace::default());
    let factory = forms::create_form_factory_builder()
        .add_extension(Arc::new(csrf_extension(
            token_manager_value(Arc::new(token_manager)),
            None,
            None,
        )))
        .get_form_factory();

    let view = factory
        .create_named(
            "fields",
            CASE.tested_type,
            Value::from(list![""]),
            PhpArray::new(),
        )?
        .create_view(None)?;

    assert_prefixes(&ENTRY_PREFIXES, &base::child(&view, "0"));
    assert_prefixes(
        &["form", "hidden", "csrf_token", "_fields__token"],
        &base::child(&view, "_token"),
    );
    Ok(())
}

#[test]
fn testEntriesBlockPrefixesWithCustomBlockPrefix() -> Result<(), Error> {
    assert_block_prefixes(
        Value::from(list![""]),
        arr!["allow_add" => true, "entry_options" => arr!["block_prefix" => "field"]],
        1,
        &["form", "collection_entry", "text", "field", "_fields_entry"],
    )
}

#[test]
fn testEntriesBlockPrefixesWithCustomBlockPrefixedType() -> Result<(), Error> {
    assert_block_prefixes(
        Value::from(list![""]),
        arr!["allow_add" => true, "entry_type" => BlockPrefixedFooTextType::CLASS],
        1,
        &[
            "form",
            "collection_entry",
            "block_prefixed_foo_text",
            "foo",
            "_fields_entry",
        ],
    )
}

#[test]
fn testPrototypeBlockPrefixesWithoutTheCustomBlockPrefixOfTheEntries() -> Result<(), Error> {
    assert_entry_and_prototype_prefixes(
        &arr![
            "allow_add" => true,
            "entry_options" => arr!["block_prefix" => "field"],
            "prototype_options" => arr!["block_prefix" => Value::Null],
        ],
        &CUSTOM_ENTRY_PREFIXES,
        &ENTRY_PREFIXES,
    )
}

#[test]
fn testPrototypeBlockPrefixesWithACustomBlockPrefixNotSetOnTheEntries() -> Result<(), Error> {
    assert_entry_and_prototype_prefixes(
        &arr![
            "allow_add" => true,
            "prototype_options" => arr!["block_prefix" => "field"],
        ],
        &ENTRY_PREFIXES,
        &CUSTOM_ENTRY_PREFIXES,
    )
}

#[test]
fn testBlockPrefixesOfEntriesAddedOnSubmit() -> Result<(), Error> {
    for (options, first, second) in [
        (
            arr![
                "allow_add" => true,
                "prototype_options" => arr!["block_prefix" => "field"],
            ],
            &ENTRY_PREFIXES[..],
            &CUSTOM_ENTRY_PREFIXES[..],
        ),
        (
            arr![
                "allow_add" => true,
                "entry_options" => arr!["block_prefix" => "field"],
                "prototype_options" => arr!["block_prefix" => Value::Null],
            ],
            &CUSTOM_ENTRY_PREFIXES[..],
            &ENTRY_PREFIXES[..],
        ),
    ] {
        let form = base::factory().create_named(
            "fields",
            CASE.tested_type,
            Value::from(list![""]),
            options,
        )?;
        form.submit(Value::from(list!["", ""]), true)?;
        let view = form.create_view(None)?;

        assert_prefixes(first, &base::child(&view, "0"));
        assert_prefixes(second, &base::child(&view, "1"));
    }
    Ok(())
}

#[test]
fn testPrototypeBlockPrefixesWithCustomBlockPrefix() -> Result<(), Error> {
    assert_block_prefixes(
        Value::from(PhpArray::new()),
        arr!["allow_add" => true, "entry_options" => arr!["block_prefix" => "field"]],
        0,
        &["form", "collection_entry", "text", "field", "_fields_entry"],
    )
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
fn testSubmitNull() -> Result<(), Error> {
    let empty = Value::from(PhpArray::new());
    base::test_submit_null(&CASE, &empty, &empty, &empty)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    // resize form listener always set an empty array
    base::test_submit_null_uses_default_empty_data(
        &CASE,
        Value::from(PhpArray::new()),
        Value::from(PhpArray::new()),
    )
}

/// A collection with `keep_as_list` and `options`.
fn keep_as_list(data: PhpArray, options: &PhpArray) -> Result<FormRef, Error> {
    let mut all = arr!["keep_as_list" => true];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    create(data.into(), all)
}

#[test]
fn testKeepAsListSubmitsTheEntriesOfAList() -> Result<(), Error> {
    let form = keep_as_list(list!["a", "b"], &arr!["allow_add" => true])?;

    form.submit(Value::from(list!["x", "y", "z"]), true)?;

    assert_identical(&Value::from(list!["x", "y", "z"]), &form.get_data()?);
    assert_submitted(&form, &["0", "1", "2"])
}

#[test]
fn testKeepAsListKeepsTheTransformationErrorsOfTheEntries() -> Result<(), Error> {
    let form = keep_as_list(
        PhpArray::new(),
        &arr!["entry_type" => integer_type::CLASS, "allow_add" => true],
    )?;

    form.submit(Value::from(list!["5", "not a number"]), true)?;

    assert_identical(&Value::from(list![5, Value::Null]), &form.get_data()?);
    assert_submitted(&form, &["1"])?;
    assert!(!form.get("1")?.is_synchronized());
    assert_identical(
        &Value::from("not a number"),
        &form.get("1")?.get_view_data()?,
    );
    Ok(())
}

#[test]
fn testKeepAsListRenumbersTheEntriesThatFollowAGap() -> Result<(), Error> {
    let form = keep_as_list(list!["a", "b", "c"], &arr!["allow_delete" => true])?;

    form.submit(Value::from(arr![0 => "x", 2 => "z"]), true)?;

    assert_identical(&Value::from(list!["x", "z"]), &form.get_data()?);
    assert_submitted(&form, &["0"])?;
    assert!(!form.has("2"));
    assert_identical(&Value::from("z"), &entry_data(&form, "1")?);
    let path = form.get("1")?.get_property_path();
    assert_eq!(Some("[1]".to_owned()), path.map(|path| path.to_string()));
    Ok(())
}

#[test]
fn testKeepAsListRenumbersAnEntryAddedUnderTheIndexOfAMovedOne() -> Result<(), Error> {
    let form = keep_as_list(arr![0 => "a", 2 => "c"], &arr!["allow_add" => true])?;

    form.submit(
        Value::from(arr![0 => "a", 2 => "c", 1 => "b", 3 => "d"]),
        true,
    )?;

    assert_identical(&Value::from(list!["a", "c", "b", "d"]), &form.get_data()?);
    let names: Vec<String> = form.all().iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(["0", "1", "2", "3"], names[..]);
    assert_identical(&Value::from("c"), &entry_data(&form, "1")?);
    assert_identical(&Value::from("b"), &entry_data(&form, "2")?);
    Ok(())
}

/// `$form->add($name, TextType::class, ['disabled' => true])`.
fn add_disabled_entry(form: &FormRef, name: &str) -> Result<(), Error> {
    form.add(
        Child::Name(name.to_owned()),
        Some(text_type::CLASS),
        &arr!["disabled" => true],
    )
}

#[test]
fn testKeepAsListKeepsTheOptionsOfAnEntryThatKeepsItsIndex() -> Result<(), Error> {
    let form = keep_as_list(list!["a", "b", "c"], &PhpArray::new())?;
    add_disabled_entry(&form, "1")?;

    form.submit(Value::from(list!["x", "attack", "z"]), true)?;

    assert_identical(&Value::from(list!["x", "b", "z"]), &form.get_data()?);
    assert!(form.get("1")?.is_disabled());
    Ok(())
}

#[test]
fn testKeepAsListDoesNotSubmitADisabledEntryThatIsRenumbered() -> Result<(), Error> {
    let form = keep_as_list(list!["a", "b", "c"], &arr!["allow_delete" => true])?;
    add_disabled_entry(&form, "2")?;

    form.submit(Value::from(arr![0 => "a", 2 => "attack"]), true)?;

    assert_identical(&Value::from(list!["a", "c"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testKeepAsListKeepsTheExtraFieldsNamedLikeTheNewIndexOfAnEntry() -> Result<(), Error> {
    let form = keep_as_list(arr![2 => "old"], &PhpArray::new())?;

    form.submit(Value::from(arr![2 => "new", 0 => "extra"]), true)?;

    assert_identical(&Value::from(list!["new"]), &form.get_data()?);
    assert_identical(
        &Value::from(arr![0 => "extra"]),
        &Value::from(form.get_extra_data()),
    );
    Ok(())
}

#[test]
fn testKeepAsListKeepsTheTransformationErrorsOfTheRenumberedEntries() -> Result<(), Error> {
    let form = keep_as_list(
        PhpArray::new(),
        &arr!["entry_type" => integer_type::CLASS, "allow_add" => true],
    )?;

    form.submit(Value::from(arr![1 => "not a number"]), true)?;

    assert_identical(&Value::from(list![Value::Null]), &form.get_data()?);
    assert_submitted(&form, &["0"])?;
    assert!(!form.get("0")?.is_synchronized());
    Ok(())
}

#[test]
fn testKeepAsListSubmitsTheMissingFieldsOfTheRenumberedEntries() -> Result<(), Error> {
    let form = keep_as_list(
        PhpArray::new(),
        &arr!["entry_type" => AuthorType::CLASS, "allow_add" => true],
    )?;

    form.submit(
        Value::from(arr![1 => arr!["firstName" => "Bernhard", "extra" => "foo"]]),
        true,
    )?;

    assert_equals(
        &Value::from(list![author("Bernhard", None)]),
        &form.get_data()?,
    );
    let entry = form.get("0")?;
    assert_submitted(&entry, &["lastName"])?;
    assert_identical(
        &Value::from(arr!["extra" => "foo"]),
        &Value::from(entry.get_extra_data()),
    );
    Ok(())
}

#[test]
fn testKeepAsListKeepsTheMissingFieldsOfTheRenumberedEntriesWithoutClearingThem()
-> Result<(), Error> {
    let form = keep_as_list(
        list![author("a", Some("b")), author("c", Some("d"))],
        &arr!["entry_type" => AuthorType::CLASS, "allow_delete" => true],
    )?;

    form.submit(
        Value::from(arr![1 => arr!["firstName" => "Bernhard"]]),
        false,
    )?;

    assert_equals(
        &Value::from(list![author("Bernhard", Some("d"))]),
        &form.get_data()?,
    );
    let entry = form.get("0")?;
    assert_submitted(&entry, &["firstName"])?;
    assert!(!entry.get("lastName")?.is_submitted());
    Ok(())
}

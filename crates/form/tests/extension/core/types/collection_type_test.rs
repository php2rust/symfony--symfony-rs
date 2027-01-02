//! Port of Extension/Core/Type/CollectionTypeTest.php.
//!
//! testNotDeleteEmptyIfInvalid waits for `ChoiceType`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/CollectionTypeTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    TextareaType, choice_type, collection_type, file_type, form_type, integer_type, text_type,
};
use php2rs_rustfony_form::extension::csrf::csrf_extension;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::form_interface::{Child, FormRef, form_of};
use php2rs_rustfony_form::form_view::{FormViewRef, view_of};
use php2rs_rustfony_form::{Form, forms};
use symfony_property_access::PropertyPath;
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfTokenManager, Namespace};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_equals, assert_exception, with_defaults};
use crate::fixtures::array_collection::ArrayCollectionObject;
use crate::fixtures::author::Author;
use crate::fixtures::classes;
use crate::fixtures::collection_types::{
    self, AuthorType, BlockPrefixedFooTextType, CollectionWithPreSetDataType,
    CollectionWithRecursiveSetDataType, ProductType, product,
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

/// `new CallbackTransformer($transform, $reverseTransform)` of functions
/// from an array.
fn transformer(
    transform: fn(&Value) -> Value,
    reverse_transform: fn(&Value) -> Value,
) -> DataTransformerRef {
    Arc::new(CallbackTransformer::new(
        move |value| Ok(transform(value)),
        move |value| Ok(reverse_transform(value)),
    ))
}

/// `array_combine($keys, $value)`.
fn with_keys<const N: usize>(keys: [Key; N], value: &Value) -> Value {
    let values = value.as_array().cloned().unwrap_or_default();
    Value::from(
        keys.into_iter()
            .zip(values.values().cloned())
            .collect::<PhpArray>(),
    )
}

/// The array with its keys changed by `rename`.
fn rename_keys(value: &Value, rename: fn(&str) -> String) -> Value {
    let values = value.as_array().cloned().unwrap_or_default();
    Value::from(
        values
            .iter()
            .map(|(key, value)| {
                let name = String::from_utf8_lossy(&key.bytes()).into_owned();
                (Key::from(rename(&name)), value.clone())
            })
            .collect::<PhpArray>(),
    )
}

/// The view transformer that puts `v` before each key.
fn prefix_keys() -> DataTransformerRef {
    transformer(
        |value| rename_keys(value, |key| format!("v{key}")),
        |value| rename_keys(value, |key| key.chars().skip(1).collect()),
    )
}

/// `json_encode($value)`.
fn json_encode(value: &Value) -> Value {
    php2rs_compatibility_tools::value::json::encode(value, 0, 512)
        .map_or(Value::Bool(false), |encoded| {
            encoded.json.map_or(Value::Bool(false), Value::from)
        })
}

/// `json_decode($value, true)`.
fn json_decode(value: &Value) -> Value {
    let json = value.to_php_string().unwrap_or_default();
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
        .unwrap_or_default()
}

/// A collection of texts with a model and a view transformer.
fn transformed(
    data: PhpArray,
    options: &PhpArray,
    model_transformer: Option<DataTransformerRef>,
    view_transformer: DataTransformerRef,
) -> Result<FormRef, Error> {
    collection_types::register();
    let builder = base::factory().create_builder(
        CASE.tested_type,
        Value::from(data),
        text_entries(options),
    )?;
    if let Some(model_transformer) = model_transformer {
        builder.add_model_transformer(model_transformer, false)?;
    }
    builder.add_view_transformer(view_transformer, false)?;
    builder.get_form()
}

/// `array_map(static fn (FormView $entry) => $entry->vars['value'], $view->children)`.
fn entry_values(form: &FormRef) -> Result<Value, Error> {
    let children = form.create_view(None)?.children();
    Ok(Value::from(
        children
            .into_iter()
            .map(|(name, entry)| (Key::from(name), entry.var("value")))
            .collect::<PhpArray>(),
    ))
}

#[test]
fn testEntriesAreCreatedFromTheKeysOfTheViewData() -> Result<(), Error> {
    let data = || arr![5_i64 => "tea", 9_i64 => "milk"];
    let letters = |value: &Value| with_keys(["x".into(), "y".into()], value);
    let numbers = |value: &Value| with_keys([Key::Int(5), Key::Int(9)], value);
    let form = transformed(
        data(),
        &PhpArray::new(),
        Some(transformer(letters, numbers)),
        transformer(numbers, letters),
    )?;

    assert_identical(&Value::from(data()), &entry_values(&form)?);
    Ok(())
}

/// The collection whose norm data is the JSON text of its data.
fn json_collection(data: PhpArray, options: &PhpArray) -> Result<FormRef, Error> {
    transformed(
        data,
        options,
        Some(transformer(json_encode, json_decode)),
        transformer(json_decode, json_encode),
    )
}

#[test]
fn testEntriesAreCreatedFromAnArrayViewDataWhenTheNormDataIsAString() -> Result<(), Error> {
    let form = json_collection(list!["tea", "milk"], &PhpArray::new())?;

    assert_identical(&Value::from(list!["tea", "milk"]), &entry_values(&form)?);
    Ok(())
}

#[test]
fn testSubmittedEntriesAreMatchedWithTheKeysOfTheViewData() -> Result<(), Error> {
    let form = transformed(
        arr!["a" => "A", "b" => "B", "c" => "C"],
        &arr!["allow_add" => true, "allow_delete" => true, "delete_empty" => true],
        None,
        prefix_keys(),
    )?;

    form.submit(
        Value::from(arr!["va" => "A2", "vb" => "", "vd" => "D", "ve" => ""]),
        true,
    )?;

    assert_identical(
        &Value::from(arr!["a" => "A2", "d" => "D"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testDeleteEmptyKeepsExistingEntriesOfTheViewDataIfDeleteNotAllowed() -> Result<(), Error> {
    let form = transformed(
        arr!["a" => "A", "b" => "B", "c" => "C"],
        &arr!["allow_add" => true, "delete_empty" => true],
        None,
        prefix_keys(),
    )?;

    form.submit(
        Value::from(arr!["va" => "A", "vb" => "", "vc" => "C", "vd" => ""]),
        true,
    )?;

    assert_identical(
        &Value::from(arr!["a" => "A", "b" => Value::Null, "c" => "C"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitAnArrayViewDataWhenTheNormDataIsAString() -> Result<(), Error> {
    let form = json_collection(arr!["a" => "A", "b" => "B"], &arr!["allow_delete" => true])?;

    form.submit(Value::from(arr!["a" => "A2"]), true)?;

    assert_identical(&Value::from(arr!["a" => "A2"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testThrowsExceptionIfObjectIsNotTraversable() -> Result<(), Error> {
    let form = create(Value::Null, text_entries(&PhpArray::new()))?;
    let std_class = php2rs_rustfony_form::php::new_instance("stdClass")?;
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
fn testDontAddEmptyEntriesIfDeleteEmptyAndTheModelTransformerReturnsAnObject() -> Result<(), Error>
{
    let delete_empty = Callable::new(|arguments| {
        let author = arguments.first().cloned().unwrap_or_default();
        let is_empty = author.is_null() || !Author::get(&author, "firstName").is_truthy();
        Ok(Value::Bool(is_empty))
    });
    collection_types::register();
    let builder = base::factory().create_builder(
        CASE.tested_type,
        Value::Null,
        arr![
            "entry_type" => AuthorType::CLASS,
            "allow_add" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;
    builder.add_model_transformer(
        transformer(
            |value| ArrayCollectionObject::object(value.as_array().cloned().unwrap_or_default()),
            |value| {
                let elements = value
                    .as_object()
                    .and_then(|collection| collection.call_method("toArray", &[]));
                elements.and_then(Result::ok).unwrap_or_default()
            },
        ),
        false,
    )?;
    let form = builder.get_form()?;

    form.set_data(Value::from(list![author("first", Some("last"))]))?;
    form.submit(
        Value::from(list![
            arr!["firstName" => "s_first", "lastName" => "s_last"],
            arr!["firstName" => "", "lastName" => ""],
        ]),
        true,
    )?;

    assert!(!form.has("1"));
    assert_equals(
        &Value::from(list![author("s_first", Some("s_last"))]),
        &form.get_data()?,
    );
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

/// A collection of products, named by their `id`.
fn products(data: Value, options: &PhpArray) -> Result<FormRef, Error> {
    create(
        data,
        with_defaults(
            options.clone(),
            &arr!["entry_type" => ProductType::CLASS, "entry_name" => "id"],
        ),
    )
}

/// `new Product($id, $name)` for each pair.
fn product_list<const N: usize>(products: [(i64, &str); N]) -> PhpArray {
    PhpArray::list(products.map(|(id, name)| product(Some(id), name)))
}

/// Submits `['name' => $name]` for each key.
fn submit_names<const N: usize>(form: &FormRef, names: [(&str, &str); N]) -> Result<(), Error> {
    let data: PhpArray = names
        .into_iter()
        .map(|(key, name)| (Key::from(key), Value::from(arr!["name" => name])))
        .collect();
    form.submit(Value::from(data), true)?;
    Ok(())
}

/// `assertSame($expected, array_keys(iterator_to_array($form)))`.
#[track_caller]
fn assert_names(expected: &[&str], form: &FormRef) {
    let names: Vec<String> = form.all().into_iter().map(|(name, _)| name).collect();
    assert_eq!(expected, names);
}

/// `assertSame($path, (string) $form[$name]->getPropertyPath())`.
#[track_caller]
fn assert_path(path: &str, form: &FormRef, name: &str) -> Result<(), Error> {
    let actual = entry(form, name)?.get_property_path();
    assert_eq!(
        Some(path.to_owned()),
        actual.map(|property_path| property_path.to_string())
    );
    Ok(())
}

/// The data of the form, with its keys: `None` for a new product, the
/// product itself for a product that existed, and the name.
#[track_caller]
fn assert_products(expected: &[(i64, Option<&Value>, &str)], form: &FormRef) -> Result<(), Error> {
    let data = form.get_data()?;
    let data = data.as_array().expect("an array");
    assert_eq!(expected.len(), data.len());
    for ((key, existing, name), (actual_key, actual)) in expected.iter().zip(data.iter()) {
        assert_eq!(&Key::Int(*key), actual_key);
        if let Some(existing) = existing {
            assert_identical(existing, actual);
        }
        assert_identical(&Value::from(*name), &classes::get(actual, "name"));
    }
    Ok(())
}

/// `$data[$index]`.
fn at(data: &PhpArray, index: i64) -> Value {
    data.get(&Key::Int(index)).cloned().unwrap_or_default()
}

#[test]
fn testEntryNameMapsTheSubmittedDataByNameInsteadOfIndex() -> Result<(), Error> {
    let form = products(Value::Null, &PhpArray::new())?;
    let data = product_list([(2, "Coffee"), (1, "Tea")]);
    let (coffee, tea) = (at(&data, 0), at(&data, 1));
    form.set_data(Value::from(data))?;

    assert_names(&["2", "1"], &form);
    assert_path("[0]", &form, "2")?;
    assert_path("[1]", &form, "1")?;
    assert_identical(&coffee, &entry_data(&form, "2")?);
    assert_identical(&tea, &entry_data(&form, "1")?);

    // submitted from a page that was rendered when the entries were in the other order
    submit_names(&form, [("1", "Green tea"), ("2", "Coffee")])?;

    assert_products(
        &[(0, Some(&coffee), "Coffee"), (1, Some(&tea), "Green tea")],
        &form,
    )
}

#[test]
fn testEntryNameAcceptsAPropertyPathObjectOrACallable() -> Result<(), Error> {
    let path = PropertyPath::new("id").map_err(|e| Error::php(e.to_thrown()))?;
    let form = products(
        Value::from(product_list([(7, "Tea")])),
        &arr!["entry_name" => Value::new_object(path)],
    )?;

    assert_names(&["7"], &form);

    let entry_name = Callable::new(|arguments| match arguments {
        [product, Value::Int(key), ..] => Ok(match classes::get(product, "id") {
            Value::Null => Value::from(format!("new_{key}")),
            id => id,
        }),
        _ => Ok(Value::Null),
    });
    let form = products(
        Value::from(list![product(Some(7), "Tea"), product(None, "Coffee")]),
        &arr!["entry_name" => entry_name.to_value()],
    )?;

    assert_names(&["7", "new_1"], &form);
    assert_path("[1]", &form, "new_1")
}

#[test]
fn testEntryNameRemovesTheEntriesMissingFromTheSubmissionIfAllowDelete() -> Result<(), Error> {
    let form = products(Value::Null, &arr!["allow_delete" => true])?;
    let data = product_list([(1, "Tea"), (2, "Coffee"), (3, "Milk")]);
    let (tea, milk) = (at(&data, 0), at(&data, 2));
    form.set_data(Value::from(data))?;
    submit_names(&form, [("3", "Milk"), ("1", "Tea")])?;

    assert_names(&["1", "3"], &form);
    assert_products(&[(0, Some(&tea), "Tea"), (2, Some(&milk), "Milk")], &form)
}

#[test]
fn testEntryNameAppendsNewEntriesAfterTheExistingOnesIfAllowAdd() -> Result<(), Error> {
    let form = products(Value::Null, &arr!["allow_add" => true])?;
    let data = product_list([(1, "Tea"), (2, "Coffee")]);
    let (tea, coffee) = (at(&data, 0), at(&data, 1));
    form.set_data(Value::from(data))?;

    // "0" is what a client-side counter names a new entry; it must not overwrite the entry at
    // index 0
    submit_names(
        &form,
        [
            ("1", "Tea"),
            ("2", "Coffee"),
            ("0", "Milk"),
            ("new_1", "Sugar"),
        ],
    )?;

    assert_names(&["1", "2", "0", "new_1"], &form);
    assert_path("[2]", &form, "0")?;
    assert_path("[3]", &form, "new_1")?;
    assert_products(
        &[
            (0, Some(&tea), "Tea"),
            (1, Some(&coffee), "Coffee"),
            (2, None, "Milk"),
            (3, None, "Sugar"),
        ],
        &form,
    )
}

#[test]
fn testEntryNameWithDeleteEmpty() -> Result<(), Error> {
    let delete_empty = Callable::new(|arguments| {
        let product = arguments.first().cloned().unwrap_or_default();
        let is_empty = product.is_null() || !classes::get(&product, "name").is_truthy();
        Ok(Value::Bool(is_empty))
    });
    let form = products(
        Value::Null,
        &arr![
            "allow_add" => true,
            "allow_delete" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;
    let data = product_list([(1, "Tea"), (2, "Coffee")]);
    let coffee = at(&data, 1);
    form.set_data(Value::from(data))?;
    submit_names(
        &form,
        [("1", ""), ("2", "Coffee"), ("new_1", ""), ("new_2", "Milk")],
    )?;

    assert_names(&["2", "new_2"], &form);
    assert_path("[3]", &form, "new_2")?;
    assert_products(&[(1, Some(&coffee), "Coffee"), (3, None, "Milk")], &form)
}

#[test]
fn testEntryNameWithKeepAsList() -> Result<(), Error> {
    let form = products(
        Value::Null,
        &arr!["allow_add" => true, "allow_delete" => true, "keep_as_list" => true],
    )?;
    let data = product_list([(1, "Tea"), (2, "Coffee"), (3, "Milk")]);
    let (coffee, milk) = (at(&data, 1), at(&data, 2));
    form.set_data(Value::from(data))?;
    submit_names(&form, [("2", "Coffee"), ("3", "Milk"), ("new_1", "Sugar")])?;

    assert_names(&["2", "3", "new_1"], &form);
    assert_path("[0]", &form, "2")?;
    assert_path("[1]", &form, "3")?;
    assert_path("[2]", &form, "new_1")?;
    assert_products(
        &[
            (0, Some(&coffee), "Coffee"),
            (1, Some(&milk), "Milk"),
            (2, None, "Sugar"),
        ],
        &form,
    )
}

#[test]
fn testEntryNameIgnoresThePropertyPathOfTheEntryOptions() -> Result<(), Error> {
    // provideKeepAsList()
    for keep_as_list in [false, true] {
        let coffee = product(Some(2), "Coffee");
        let form = products(
            Value::from(list![coffee.clone()]),
            &arr![
                "entry_options" => arr!["property_path" => Value::Null],
                "allow_add" => true,
                "keep_as_list" => keep_as_list,
            ],
        )?;

        assert_identical(&coffee, &entry_data(&form, "2")?);

        submit_names(&form, [("2", "Espresso"), ("new_1", "Tea")])?;

        assert_path("[0]", &form, "2")?;
        assert_path("[1]", &form, "new_1")?;
        assert_products(&[(0, Some(&coffee), "Espresso"), (1, None, "Tea")], &form)?;
    }
    Ok(())
}

#[test]
fn testEntryNameWithAModelTransformer() -> Result<(), Error> {
    let entry_name = Callable::new(|arguments| Ok(arguments.first().cloned().unwrap_or_default()));
    let builder = base::factory().create_builder(
        CASE.tested_type,
        Value::Null,
        arr!["entry_name" => entry_name.to_value(), "allow_add" => true],
    )?;
    builder.add_model_transformer(
        transformer(
            |value| {
                let values = value.as_array().cloned().unwrap_or_default();
                Value::from(PhpArray::list(values.values().cloned()))
            },
            Value::clone,
        ),
        false,
    )?;
    let form = builder.get_form()?;

    form.set_data(Value::from(arr![5_i64 => "tea", 9_i64 => "milk"]))?;
    form.submit(
        Value::from(arr!["tea" => "tea", "milk" => "milk", "new_1" => "coffee"]),
        true,
    )?;

    assert_identical(
        &Value::from(list!["tea", "milk", "coffee"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testEntryNameDoesNotRenameThePrototype() -> Result<(), Error> {
    let form = products(
        Value::from(product_list([(1, "Tea")])),
        &arr!["allow_add" => true],
    )?;

    assert_identical(
        &Value::from("__name__"),
        &prototype_view(&form.create_view(None)?).var("name"),
    );
    Ok(())
}

/// `setData($data)` throws a `RuntimeException` with the message.
#[track_caller]
fn assert_entry_name_fails(message: &str, data: PhpArray) -> Result<(), Error> {
    let form = products(Value::Null, &PhpArray::new())?;

    let result = form.set_data(Value::from(data));

    assert_eq!(
        Some(message),
        result.as_ref().err().map(|e| e.message.as_str())
    );
    assert_exception("RuntimeException", result);
    Ok(())
}

#[test]
fn testEntryNameMustGiveEachEntryAName() -> Result<(), Error> {
    assert_entry_name_fails(
        "The \"entry_name\" option must return an int or a string for each entry, but it returned \"null\" for the entry at key \"1\".",
        list![product(Some(1), "Tea"), product(None, "Coffee")],
    )
}

#[test]
fn testEntryNameMustBeUnique() -> Result<(), Error> {
    assert_entry_name_fails(
        "The \"entry_name\" option must return a distinct name for each entry, but it returned \"1\" for the entries at keys \"0\" and \"2\".",
        product_list([(1, "Tea"), (2, "Coffee"), (1, "Milk")]),
    )
}

#[test]
fn testEntryNameKeepAsListKeepsTheRenumberedEntriesSubmitted() -> Result<(), Error> {
    let form = products(
        Value::Null,
        &arr!["allow_delete" => true, "keep_as_list" => true],
    )?;
    let data = product_list([(1, "Tea"), (2, "Coffee")]);
    let coffee = at(&data, 1);
    form.set_data(Value::from(data))?;

    submit_names(&form, [("2", "Espresso")])?;

    assert_products(&[(0, Some(&coffee), "Espresso")], &form)?;
    assert_path("[0]", &form, "2")?;
    assert!(entry(&form, "2")?.is_submitted());
    Ok(())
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

/// The view of a form named `parent` with a `children` collection.
fn parent_view(parent_options: PhpArray, options: PhpArray) -> Result<FormViewRef, Error> {
    collection_types::register();
    let builder = base::factory().create_named_builder(
        "parent",
        form_type::CLASS,
        Value::Null,
        parent_options,
    )?;
    base::add(&builder, "children", CASE.tested_type, options)?;
    builder.get_form()?.create_view(None)
}

/// `$view->vars['attr']['form']`.
#[track_caller]
fn assert_references_parent(view: &FormViewRef) {
    let attr = view.var("attr");
    let form = attr
        .as_array()
        .and_then(|attr| attr.get(&Key::from("form")));
    assert_eq!(Some(&Value::from("form_parent")), form);
}

#[test]
fn testPrototypeReferencesTheForm() -> Result<(), Error> {
    let view = parent_view(
        arr!["form_attr" => true],
        arr!["entry_type" => AuthorType::CLASS, "allow_add" => true],
    )?;

    let prototype = view_of(&base::child(&view, "children").var("prototype")).expect("a prototype");

    assert_references_parent(&prototype);
    assert_references_parent(&base::child(&prototype, "firstName"));
    Ok(())
}

#[test]
fn testFormIdIsSetWhenOnlyThePrototypeReferencesIt() -> Result<(), Error> {
    let view = parent_view(
        PhpArray::new(),
        arr!["entry_options" => arr!["form_attr" => true], "allow_add" => true],
    )?;

    assert_identical(&Value::from("form_parent"), &view.var("form_id"));
    let prototype = view_of(&base::child(&view, "children").var("prototype")).expect("a prototype");
    assert_references_parent(&prototype);
    Ok(())
}

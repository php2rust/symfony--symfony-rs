//! Port of Extension/Core/Type/PolymorphicCollectionTypeTest.php, with the
//! tests it inherits from `BaseTypeTestCase`, and of the fixtures
//! AuthorEntryTypeProvider.php and NumericEntryTypeProvider.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/PolymorphicCollectionTypeTest.php Tests/Fixtures/AuthorEntryTypeProvider.php Tests/Fixtures/NumericEntryTypeProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, numeric};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::entry_type_provider_interface::{
    EntryTypeProviderInterface, entry_type_provider_value,
};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    file_type, number_type, polymorphic_collection_type, text_type,
};
use php2rs_rustfony_form::extension::csrf::csrf_extension;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::form_interface::{FormRef, form_of};
use php2rs_rustfony_form::form_view::{FormViewRef, view_of};
use php2rs_rustfony_form::{Form, forms};
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfTokenManager, Namespace};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_equals, property, with_defaults};
use crate::fixtures::author::{AUTHOR, Author};
use crate::fixtures::collection_types::{self, AuthorType, BlockPrefixedFooTextType};

const CASE: Case = Case {
    tested_type: polymorphic_collection_type::CLASS,
    test_options,
};

/// A provider whose methods are functions.
struct Provider {
    class: &'static str,
    for_model_data: fn(&Value) -> &'static str,
    for_submitted_data: fn(&Value) -> &'static str,
}

impl Provider {
    /// `new class implements EntryTypeProviderInterface { ... }`.
    const fn new(
        for_model_data: fn(&Value) -> &'static str,
        for_submitted_data: fn(&Value) -> &'static str,
    ) -> Self {
        Self {
            class: "Symfony\\Component\\Form\\EntryTypeProviderInterface@anonymous",
            for_model_data,
            for_submitted_data,
        }
    }

    fn value(self) -> Value {
        entry_type_provider_value(Arc::new(self))
    }
}

impl EntryTypeProviderInterface for Provider {
    fn class(&self) -> &str {
        self.class
    }

    fn for_model_data(&self, data: &Value) -> Result<Key, Error> {
        Ok(Key::from((self.for_model_data)(data)))
    }

    fn for_submitted_data(&self, data: &Value) -> Result<Key, Error> {
        Ok(Key::from((self.for_submitted_data)(data)))
    }
}

/// `$data instanceof Author`.
fn is_author(data: &Value) -> bool {
    data.as_object()
        .is_some_and(|object| object.class() == AUTHOR)
}

/// `is_numeric($data)`.
fn is_numeric(data: &Value) -> bool {
    match data {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(text) => numeric::is_numeric(text.as_bytes()),
        _ => false,
    }
}

fn number_or_text(data: &Value) -> &'static str {
    if is_numeric(data) { "number" } else { "text" }
}

/// `\is_array($data) ? 'author' : 'text'`.
fn author_if_array(data: &Value) -> &'static str {
    if data.as_array().is_some() {
        "author"
    } else {
        "text"
    }
}

/// `new NumericEntryTypeProvider()`.
fn numeric_provider() -> Value {
    Provider {
        class: "Symfony\\Component\\Form\\Tests\\Fixtures\\NumericEntryTypeProvider",
        for_model_data: number_or_text,
        for_submitted_data: number_or_text,
    }
    .value()
}

/// `new AuthorEntryTypeProvider()`.
fn author_provider() -> Value {
    Provider {
        class: "Symfony\\Component\\Form\\Tests\\Fixtures\\AuthorEntryTypeProvider",
        for_model_data: |data| if is_author(data) { "author" } else { "text" },
        for_submitted_data: author_if_array,
    }
    .value()
}

/// The `text` and `number` entry types.
fn text_and_number() -> PhpArray {
    arr!["text" => text_type::CLASS, "number" => number_type::CLASS]
}

/// The `text` and `author` entry types.
fn text_and_author() -> PhpArray {
    arr!["text" => text_type::CLASS, "author" => AuthorType::CLASS]
}

/// `getTestOptions()`.
fn test_options() -> PhpArray {
    arr!["entry_types" => text_and_number(), "entry_type_provider" => numeric_provider()]
}

/// `getTestOptions()` and `options`.
fn numeric_entries(options: &PhpArray) -> PhpArray {
    with_defaults(test_options(), options)
}

/// The `text` and `author` types with an `AuthorEntryTypeProvider`, and
/// `options`.
fn author_entries(options: PhpArray) -> PhpArray {
    with_defaults(
        options,
        &arr!["entry_types" => text_and_author(), "entry_type_provider" => author_provider()],
    )
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    collection_types::register();
    base::factory().create(CASE.tested_type, data, options)
}

/// `$this->factory->createNamed('fields', static::TESTED_TYPE, $data, $options)->createView()`.
fn create_fields_view(data: PhpArray, options: PhpArray) -> Result<FormViewRef, Error> {
    collection_types::register();
    base::factory()
        .create_named("fields", CASE.tested_type, Value::from(data), options)?
        .create_view(None)
}

/// `new Author($firstName, $lastName)`.
fn author(first_name: &str) -> Value {
    let author = Author::object();
    Author::set(&author, "firstName", Value::from(first_name));
    author
}

/// `$form[$name]->getData()`.
fn entry_data(form: &FormRef, name: &str) -> Result<Value, Error> {
    form.offset_get(name)?.get_data()
}

/// `$form[$name]->getConfig()->getOption('attr')[$attribute]`.
fn entry_attr(form: &FormRef, name: &str, attribute: &str) -> Result<Value, Error> {
    let attr = form
        .offset_get(name)?
        .get_config()
        .get_option("attr", Value::Null);
    Ok(attr
        .as_array()
        .and_then(|attr| attr.get(&Key::from(attribute)).cloned())
        .unwrap_or_default())
}

#[track_caller]
fn assert_form(form: &FormRef, name: &str) -> Result<(), Error> {
    let entry = form.offset_get(name)?;
    assert!(entry.as_any().downcast_ref::<Form>().is_some());
    Ok(())
}

/// `assertSame($expected, [$form->has('0'), $form->has('1'), ...])`.
#[track_caller]
fn assert_has(expected: &[bool], form: &FormRef) {
    let entries: Vec<bool> = (0..expected.len())
        .map(|index| form.has(&index.to_string()))
        .collect();
    assert_eq!(expected, entries);
}

fn submit(form: &FormRef, data: PhpArray) -> Result<(), Error> {
    form.submit(Value::from(data), true)?;
    Ok(())
}

fn set_data(form: &FormRef, data: PhpArray) -> Result<(), Error> {
    form.set_data(Value::from(data))?;
    Ok(())
}

/// `$view->vars['prototypes'][$name]`.
fn prototype(view: &FormViewRef, name: &str) -> FormViewRef {
    let prototypes = view.var("prototypes");
    let prototype = prototypes
        .as_array()
        .and_then(|prototypes| prototypes.get(&Key::from(name)));
    prototype
        .and_then(view_of)
        .unwrap_or_else(|| panic!("no prototype {name}"))
}

/// `assertSame($text, $view->vars['prototypes']['text']->vars[$name])`,
/// and for `author`.
#[track_caller]
fn assert_prototypes(
    view: &FormViewRef,
    name: &str,
    text: impl Into<Value>,
    author: impl Into<Value>,
) {
    assert_identical(&text.into(), &prototype(view, "text").var(name));
    assert_identical(&author.into(), &prototype(view, "author").var(name));
}

/// `assertSame($expected, $view->vars['block_prefixes'])`.
#[track_caller]
fn assert_prefixes(expected: &[&str], view: &FormViewRef) {
    let expected = PhpArray::list(expected.iter().map(|prefix| Value::from(*prefix)));
    assert_identical(&Value::from(expected), &view.var("block_prefixes"));
}

const TEXT_PREFIXES: [&str; 4] = ["form", "collection_entry", "text", "_fields_entry"];
const NUMBER_PREFIXES: [&str; 4] = ["form", "collection_entry", "number", "_fields_entry"];
const AUTHOR_PREFIXES: [&str; 4] = ["form", "collection_entry", "author", "_fields_entry"];

/// `create()` throws `$class` with `$message`.
#[track_caller]
fn assert_create_fails(class: &str, message: &str, options: PhpArray) {
    match create(Value::Null, options) {
        Err(error) => {
            assert!(
                error.is_a(&format!(
                    "Symfony\\Component\\OptionsResolver\\Exception\\{class}"
                )),
                "{}",
                error.class_name()
            );
            assert!(error.message.contains(message), "{}", error.message);
        }
        Ok(_) => panic!("expected a {class}"),
    }
}

#[test]
fn testEntryTypeProviderIsRequired() {
    assert_create_fails(
        "MissingOptionsException",
        "The required option \"entry_type_provider\" is missing.",
        arr!["entry_types" => text_and_number()],
    );
}

#[test]
fn testEntryTypesIsRequired() {
    assert_create_fails(
        "MissingOptionsException",
        "The required option \"entry_types\" is missing.",
        arr!["entry_type_provider" => numeric_provider()],
    );
}

/// An option with keys that `entry_types` does not have.
#[track_caller]
fn assert_unknown_keys(option: &str, keys: &str, value: PhpArray) {
    assert_create_fails(
        "InvalidOptionsException",
        &format!(
            "The \"{option}\" option can only use keys of the \"entry_types\" option. Allowed keys are \"text\", \"number\", but got {keys}."
        ),
        numeric_entries(&arr![option => value]),
    );
}

#[test]
fn testWithDifferentArrayKeysInEntriesOptions() {
    let options = || arr!["attr" => arr!["maxlength" => 20_i64]];
    assert_unknown_keys(
        "entry_options",
        "\"foo\", \"1\"",
        arr!["foo" => options(), 1_i64 => options()],
    );
}

#[test]
fn testWithDifferentArrayKeysInPrototypesOptions() {
    assert_unknown_keys(
        "prototype_options",
        "\"0\", \"bar\"",
        arr![0_i64 => arr!["help" => "text help"], "bar" => arr!["help" => "author help"]],
    );
}

#[test]
fn testWithDifferentArrayKeysInPrototypesData() {
    assert_unknown_keys("prototype_data", "\"foo\"", arr!["foo" => "foo"]);
}

#[test]
fn testSetDataAdjustsSize() -> Result<(), Error> {
    let form = create(
        Value::Null,
        numeric_entries(&arr!["entry_options" => arr![
            "text" => arr!["attr" => arr!["maxlength" => 20_i64]],
            "number" => arr!["attr" => arr!["max" => 5_i64]],
        ]]),
    )?;
    set_data(&form, list![123_i64, "foo"])?;

    assert_form(&form, "0")?;
    assert_form(&form, "1")?;
    assert_eq!(2, form.count());
    assert_equals(&Value::Int(123), &entry_data(&form, "0")?);
    assert_equals(&Value::from("foo"), &entry_data(&form, "1")?);
    assert_equals(&Value::Int(5), &entry_attr(&form, "0", "max")?);
    assert_equals(&Value::Int(20), &entry_attr(&form, "1", "maxlength")?);

    set_data(&form, list![345_i64])?;
    assert_form(&form, "0")?;
    assert!(!form.offset_exists("1"));
    assert_eq!(1, form.count());
    assert_equals(&Value::Int(345), &entry_data(&form, "0")?);
    assert_equals(&Value::Int(5), &entry_attr(&form, "0", "max")?);
    Ok(())
}

#[test]
fn testNotResizedIfSubmittedWithMissingData() -> Result<(), Error> {
    let form = create(Value::Null, test_options())?;
    set_data(&form, list!["foo@foo.com", "bar@bar.com"])?;
    submit(&form, list!["foo@bar.com"])?;

    assert_has(&[true, true], &form);
    assert_equals(&Value::from("foo@bar.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(""), &entry_data(&form, "1")?);
    Ok(())
}

/// A collection of two texts resized to `foo@foo.com`.
#[track_caller]
fn assert_resized_down(options: &PhpArray, submitted: PhpArray) -> Result<(), Error> {
    let form = create(Value::Null, numeric_entries(options))?;
    set_data(&form, list!["foo@foo.com", "bar@bar.com"])?;
    submit(&form, submitted)?;

    assert_has(&[true, false], &form);
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testResizedDownIfSubmittedWithMissingDataAndAllowDelete() -> Result<(), Error> {
    assert_resized_down(&arr!["allow_delete" => true], list!["foo@foo.com"])
}

#[test]
fn testResizedDownIfSubmittedWithEmptyDataAndDeleteEmpty() -> Result<(), Error> {
    assert_resized_down(
        &arr!["allow_delete" => true, "delete_empty" => true],
        list!["foo@foo.com", ""],
    )
}

#[test]
fn testResizedDownWithDeleteEmptyCallable() -> Result<(), Error> {
    // static fn (string|Author|null $data): bool => !$data || ($data instanceof Author && !$data->firstName)
    let delete_empty = Callable::new(|arguments| {
        let data = arguments.first().cloned().unwrap_or_default();
        Ok(Value::Bool(
            !data.is_truthy() || (is_author(&data) && !Author::get(&data, "firstName").is_truthy()),
        ))
    });
    let form = create(
        Value::Null,
        author_entries(arr!["allow_delete" => true, "delete_empty" => delete_empty.to_value()]),
    )?;
    set_data(&form, list![author("Bob"), author("Alice"), "John", "Jane"])?;
    submit(
        &form,
        list![
            arr!["firstName" => "Bob"],
            arr!["firstName" => ""],
            "John",
            ""
        ],
    )?;

    assert_has(&[true, false, true, false], &form);
    assert_equals(&author("Bob"), &entry_data(&form, "0")?);
    assert_equals(&Value::from("John"), &entry_data(&form, "2")?);
    assert_equals(
        &Value::from(arr![0_i64 => author("Bob"), 2_i64 => "John"]),
        &form.get_data()?,
    );
    Ok(())
}

/// `array_keys(iterator_to_array($form))`.
fn names(form: &FormRef) -> Vec<String> {
    form.all().into_iter().map(|(name, _)| name).collect()
}

#[test]
fn testEntryNameMapsTheSubmittedDataByNameInsteadOfIndex() -> Result<(), Error> {
    let entry_name = Callable::new(|arguments| {
        let entry = arguments.first().cloned().unwrap_or_default();
        Ok(if is_author(&entry) {
            property(&entry, "firstName")
        } else {
            entry
        })
    });
    let form = create(
        Value::Null,
        author_entries(arr![
            "entry_name" => entry_name.to_value(),
            "allow_add" => true,
            "allow_delete" => true,
        ]),
    )?;
    let (bob, alice) = (author("Bob"), author("Alice"));
    set_data(&form, list![bob.clone(), "John", alice.clone()])?;

    assert_eq!(vec!["Bob", "John", "Alice"], names(&form));
    let path = form.offset_get("Alice")?.get_property_path();
    assert_eq!(Some("[2]".to_owned()), path.map(|path| path.to_string()));

    submit(
        &form,
        arr![
            "Alice" => arr!["firstName" => "Alice", "lastName" => "Smith"],
            "Bob" => arr!["firstName" => "Bob"],
            "new_1" => "Jane",
        ],
    )?;

    assert_eq!(vec!["Bob", "Alice", "new_1"], names(&form));
    let last_name = alice
        .as_object()
        .and_then(|alice| alice.call_method("getLastName", &[]));
    assert_identical(
        &Value::from("Smith"),
        &last_name.expect("getLastName()").map_err(Error::php)?,
    );
    assert_identical(
        &Value::from(arr![0_i64 => bob, 2_i64 => alice, 3_i64 => "Jane"]),
        &form.get_data()?,
    );
    Ok(())
}

/// `['firstName' => $first, 'lastName' => $last]`.
fn name(first: &str, last: &str) -> PhpArray {
    arr!["firstName" => first, "lastName" => last]
}

#[test]
fn testResizedDownIfSubmittedWithCompoundEmptyDataDeleteEmptyAndNoDataClass() -> Result<(), Error> {
    let provider = Provider::new(
        |data| {
            if is_author(data) {
                "author"
            } else {
                author_if_array(data)
            }
        },
        author_if_array,
    );
    let delete_empty = Callable::new(|arguments| {
        let data = arguments.first().cloned().unwrap_or_default();
        let value = match &data {
            Value::Array(data) => data
                .get(&Key::from("firstName"))
                .cloned()
                .unwrap_or_default(),
            _ => data,
        };
        Ok(Value::Bool(!value.is_truthy()))
    });
    let form = create(
        Value::Null,
        arr![
            "entry_types" => text_and_author(),
            "entry_type_provider" => provider.value(),
            "entry_options" => arr!["author" => arr!["data_class" => Value::Null]],
            "allow_add" => true,
            "allow_delete" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;
    set_data(&form, list![name("first", "last"), "foo"])?;
    submit(
        &form,
        list![name("s_first", "s_last"), "s_foo", name("", ""), ""],
    )?;

    assert_has(&[true, true, false, false], &form);
    assert_equals(
        &Value::from(name("s_first", "s_last")),
        &entry_data(&form, "0")?,
    );
    assert_equals(&Value::from("s_foo"), &entry_data(&form, "1")?);
    assert_equals(
        &Value::from(list![name("s_first", "s_last"), "s_foo"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testDontAddEmptyDataIfDeleteEmpty() -> Result<(), Error> {
    let form = create(
        Value::Null,
        author_entries(arr!["allow_add" => true, "delete_empty" => true]),
    )?;
    set_data(&form, list!["foo@foo.com"])?;
    submit(&form, list!["foo@foo.com", ""])?;

    assert_has(&[true, false], &form);
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from(list!["foo@foo.com"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNoDeleteEmptyIfDeleteNotAllowed() -> Result<(), Error> {
    let form = create(
        Value::Null,
        author_entries(arr!["allow_delete" => false, "delete_empty" => true]),
    )?;
    set_data(&form, list!["foo@foo.com", author("Bob")])?;
    submit(&form, list!["", arr!["firstName" => ""]])?;

    assert_has(&[true, true], &form);
    assert_equals(&Value::from(""), &entry_data(&form, "0")?);
    // assertEquals() compares the properties with ==: null equals ""
    let first_name = Author::get(&entry_data(&form, "1")?, "firstName");
    assert_equals(&Value::from(""), &first_name);
    Ok(())
}

#[test]
fn testNotResizedIfSubmittedWithExtraData() -> Result<(), Error> {
    let form = create(Value::Null, author_entries(PhpArray::new()))?;
    set_data(&form, list!["foo@bar.com", author("Bob")])?;
    submit(
        &form,
        list![
            "foo@foo.com",
            arr!["firstName" => "Alice"],
            "bar@bar.com",
            arr!["firstName" => "John"]
        ],
    )?;

    assert_has(&[true, true, false, false], &form);
    assert_equals(&Value::from("foo@foo.com"), &entry_data(&form, "0")?);
    assert_equals(&author("Alice"), &entry_data(&form, "1")?);
    Ok(())
}

#[test]
fn testResizedUpIfSubmittedWithExtraDataAndAllowAdd() -> Result<(), Error> {
    let form = create(
        Value::Null,
        author_entries(arr!["allow_add" => true, "keep_as_list" => true]),
    )?;
    set_data(&form, list!["foo@bar.com", author("John")])?;
    submit(
        &form,
        list![
            "foo@bar.com",
            arr!["firstName" => "Bob"],
            "bar@bar.com",
            arr!["firstName" => "Alice"]
        ],
    )?;

    assert_has(&[true, true, true, true], &form);
    assert_equals(&Value::from("foo@bar.com"), &entry_data(&form, "0")?);
    assert_equals(&Value::from("bar@bar.com"), &entry_data(&form, "2")?);
    assert_equals(
        &Value::from(list![
            "foo@bar.com",
            author("Bob"),
            "bar@bar.com",
            author("Alice")
        ]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testPrototypeMultipartPropagation() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "entry_types" => arr!["text" => text_type::CLASS, "file" => file_type::CLASS],
            "entry_type_provider" => Provider::new(|_| "text", |_| "text").value(),
            "allow_add" => true,
            "prototype" => true,
        ],
    )?;

    assert_identical(
        &Value::Bool(true),
        &form.create_view(None)?.var("multipart"),
    );
    Ok(())
}

/// A collection with prototypes, without entries.
fn with_prototypes(options: PhpArray) -> PhpArray {
    author_entries(with_defaults(
        options,
        &arr!["prototype" => true, "allow_add" => true],
    ))
}

#[test]
fn testPrototypeNameOption() -> Result<(), Error> {
    let assert_names = |expected: &str, options: PhpArray| -> Result<(), Error> {
        let form = create(Value::Null, with_prototypes(options))?;
        let prototypes = form.get_config().get_attribute("prototypes", Value::Null);
        for name in ["text", "author"] {
            let prototype = prototypes
                .as_array()
                .and_then(|prototypes| prototypes.get(&Key::from(name)))
                .and_then(form_of);
            assert_eq!(expected, prototype.expect("a prototype").get_name());
        }
        Ok(())
    };

    assert_names("__name__", PhpArray::new())?;
    assert_names("__test__", arr!["prototype_name" => "__test__"])
}

/// The view of `createForm([], $options)` with the prototype name
/// `__test__`.
fn test_prototypes_view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(
        Value::from(PhpArray::new()),
        with_prototypes(with_defaults(
            options,
            &arr!["prototype_name" => "__test__"],
        )),
    )?
    .create_view(None)
}

#[test]
fn testPrototypeDefaultLabel() -> Result<(), Error> {
    let view = test_prototypes_view(PhpArray::new())?;

    assert_prototypes(&view, "label", "__test__label__", "__test__label__");
    Ok(())
}

#[test]
fn testPrototypeData() -> Result<(), Error> {
    let view = create(
        Value::from(PhpArray::new()),
        with_prototypes(arr![
            "prototype_data" => arr!["text" => "foo", "author" => author("Bob")],
            "entry_options" => arr![
                "text" => arr!["data" => "bar", "label" => false],
                "author" => arr!["data" => author("Alice"), "label" => false],
            ],
        ]),
    )?
    .create_view(None)?;

    assert_identical(&Value::from("foo"), &prototype(&view, "text").var("value"));
    assert_equals(&author("Bob"), &prototype(&view, "author").var("value"));
    assert_prototypes(&view, "label", false, false);
    Ok(())
}

#[test]
fn testPrototypeDefaultRequired() -> Result<(), Error> {
    let view = test_prototypes_view(PhpArray::new())?;

    assert_prototypes(&view, "required", true, true);
    Ok(())
}

#[test]
fn testPrototypeSetNotRequired() -> Result<(), Error> {
    let view = test_prototypes_view(arr!["required" => false])?;

    assert_identical(&Value::Bool(false), &view.var("required"));
    assert_prototypes(&view, "required", false, false);
    Ok(())
}

#[test]
fn testPrototypeSetNotRequiredIfParentNotRequired() -> Result<(), Error> {
    let child = create(
        Value::from(PhpArray::new()),
        with_prototypes(arr!["prototype_name" => "__test__"]),
    )?;
    let parent = base::factory().create(
        base::FORM_TYPE,
        Value::from(PhpArray::new()),
        arr!["required" => false],
    )?;
    child.set_parent(Some(&parent))?;

    let parent_view = parent.create_view(None)?;
    assert_identical(&Value::Bool(false), &parent_view.var("required"));
    let view = child.create_view(None)?;
    assert_identical(&Value::Bool(false), &view.var("required"));
    assert_prototypes(&view, "required", false, false);
    Ok(())
}

#[test]
fn testPrototypeOptionsOverrideEntryOptions() -> Result<(), Error> {
    let view = create(
        Value::from(PhpArray::new()),
        with_prototypes(arr![
            "entry_options" => arr![
                "text" => arr!["help" => Value::Null],
                "author" => arr!["help" => "foo"],
            ],
            "prototype_options" => arr![
                "text" => arr!["help" => "foo"],
                "author" => arr!["help" => "bar"],
            ],
        ]),
    )?
    .create_view(None)?;

    assert_prototypes(&view, "help", "foo", "bar");
    Ok(())
}

#[test]
fn testPrototypeOptionsAppliedToNewFields() -> Result<(), Error> {
    let form = create(
        Value::from(list!["first"]),
        with_prototypes(arr![
            "entry_options" => arr!["text" => arr!["disabled" => true]],
            "prototype_options" => arr!["text" => arr!["disabled" => false]],
        ]),
    )?;
    submit(&form, list!["first_changed", "second"])?;

    assert_has(&[true, true], &form);
    assert_identical(&Value::from("first"), &entry_data(&form, "0")?);
    assert_identical(&Value::from("second"), &entry_data(&form, "1")?);
    assert_identical(&Value::from(list!["first", "second"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testEntriesBlockPrefixes() -> Result<(), Error> {
    let view = create_fields_view(
        list!["foo", author("Bob")],
        author_entries(arr!["allow_add" => true]),
    )?;

    assert_eq!(2, view.count());
    assert_prefixes(&TEXT_PREFIXES, &base::child(&view, "0"));
    assert_prefixes(&AUTHOR_PREFIXES, &base::child(&view, "1"));
    assert_prefixes(&TEXT_PREFIXES, &prototype(&view, "text"));
    assert_prefixes(&AUTHOR_PREFIXES, &prototype(&view, "author"));
    Ok(())
}

#[test]
fn testEntriesBlockPrefixesWithCustomBlockPrefix() -> Result<(), Error> {
    let provider = Provider::new(
        |data| {
            if is_author(data) {
                "author"
            } else {
                number_or_text(data)
            }
        },
        |data| {
            if data.as_array().is_some() {
                "author"
            } else {
                number_or_text(data)
            }
        },
    );
    let view = create_fields_view(
        list!["foo", 123.4, author("Bob")],
        arr![
            "entry_types" => arr![
                "text" => text_type::CLASS,
                "number" => number_type::CLASS,
                "author" => AuthorType::CLASS,
            ],
            "entry_type_provider" => provider.value(),
            "allow_add" => true,
            "entry_options" => arr![
                "text" => arr!["block_prefix" => "foo"],
                "author" => arr!["block_prefix" => "bar"],
            ],
        ],
    )?;

    assert_eq!(3, view.count());
    let text = ["form", "collection_entry", "text", "foo", "_fields_entry"];
    let author = ["form", "collection_entry", "author", "bar", "_fields_entry"];
    for (index, type_, expected) in [
        ("0", "text", text.as_slice()),
        ("1", "number", &NUMBER_PREFIXES),
        ("2", "author", &author),
    ] {
        assert_prefixes(expected, &base::child(&view, index));
        assert_prefixes(expected, &prototype(&view, type_));
    }
    Ok(())
}

#[test]
fn testEntriesBlockPrefixesWithCustomBlockPrefixedType() -> Result<(), Error> {
    let key = |data: &Value| {
        if is_numeric(data) {
            "number"
        } else {
            "block_prefixed_foo_text"
        }
    };
    let view = create_fields_view(
        list![""],
        arr![
            "entry_types" => arr![
                "number" => number_type::CLASS,
                "block_prefixed_foo_text" => BlockPrefixedFooTextType::CLASS,
            ],
            "entry_type_provider" => Provider::new(key, key).value(),
            "allow_add" => true,
        ],
    )?;

    let foo_text = [
        "form",
        "collection_entry",
        "block_prefixed_foo_text",
        "foo",
        "_fields_entry",
    ];
    assert_eq!(1, view.count());
    assert_prefixes(&foo_text, &base::child(&view, "0"));
    assert_prefixes(&NUMBER_PREFIXES, &prototype(&view, "number"));
    assert_prefixes(&foo_text, &prototype(&view, "block_prefixed_foo_text"));
    Ok(())
}

#[test]
fn testPrototypeBlockPrefixesWithCustomBlockPrefix() -> Result<(), Error> {
    let view = create_fields_view(
        PhpArray::new(),
        author_entries(arr![
            "allow_add" => true,
            "entry_options" => arr!["author" => arr!["block_prefix" => "field"]],
        ]),
    )?;

    assert_eq!(0, view.count());
    assert_prefixes(&TEXT_PREFIXES, &prototype(&view, "text"));
    assert_prefixes(
        &[
            "form",
            "collection_entry",
            "author",
            "field",
            "_fields_entry",
        ],
        &prototype(&view, "author"),
    );
    Ok(())
}

#[test]
fn testEntriesBlockPrefixesWithCsrfProtection() -> Result<(), Error> {
    let token_manager = Arc::new(CsrfTokenManager::new(None, None, Namespace::default()));
    let factory = forms::create_form_factory_builder()
        .add_extension(Arc::new(csrf_extension(
            token_manager_value(token_manager),
            None,
            None,
        )))
        .get_form_factory();

    let view = factory
        .create_named(
            "fields",
            CASE.tested_type,
            Value::from(list!["foo", 1_i64]),
            test_options(),
        )?
        .create_view(None)?;

    assert_prefixes(&TEXT_PREFIXES, &base::child(&view, "0"));
    assert_prefixes(&NUMBER_PREFIXES, &base::child(&view, "1"));
    let token = base::child(&view, "_token");
    assert!(token.var("value").is_truthy());
    assert_prefixes(&["form", "hidden", "csrf_token", "_fields__token"], &token);
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    let empty = Value::from(PhpArray::new());
    base::test_submit_null(&CASE, &empty, &empty, &empty)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    // the resize listener always sets an empty array
    let empty = Value::from(PhpArray::new());
    base::test_submit_null_uses_default_empty_data(&CASE, empty.clone(), empty)
}

#[test]
fn testKeepAsListKeepsTheRenumberedEntriesSubmitted() -> Result<(), Error> {
    let form = create(
        Value::from(PhpArray::new()),
        numeric_entries(&arr!["allow_add" => true, "keep_as_list" => true]),
    )?;
    submit(&form, arr![1_i64 => "foo", 2_i64 => "bar"])?;

    assert_identical(&Value::from(list!["foo", "bar"]), &form.get_data()?);
    assert!(form.get("0")?.is_submitted());
    assert!(form.get("1")?.is_submitted());
    Ok(())
}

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
fn testPrototypesReferenceTheForm() -> Result<(), Error> {
    collection_types::register();
    let builder = base::factory().create_named_builder(
        "parent",
        base::FORM_TYPE,
        Value::Null,
        arr!["form_attr" => true],
    )?;
    base::add(
        &builder,
        "children",
        CASE.tested_type,
        CASE.options(&arr!["allow_add" => true]),
    )?;
    let view = builder.get_form()?.create_view(None)?;

    let prototypes = base::child(&view, "children").var("prototypes");
    for name in ["text", "number"] {
        let prototype = prototypes
            .as_array()
            .and_then(|prototypes| prototypes.get(&Key::from(name)))
            .and_then(view_of)
            .expect("a prototype");
        let attr = prototype.var("attr");
        let form = attr
            .as_array()
            .and_then(|attr| attr.get(&Key::from("form")));
        assert_eq!(Some(&Value::from("form_parent")), form, "{name}");
    }
    Ok(())
}

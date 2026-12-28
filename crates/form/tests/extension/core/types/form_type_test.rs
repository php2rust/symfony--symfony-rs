//! Port of Extension/Core/Type/FormTypeTest.php.
//!
//! `testUploadMaxSizeMessageDoesNotCaptureOptions` checks the message;
//! the closure's static variables have no Rust form (the closure holds
//! only the message).
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/FormTypeTest.php

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::data_mapper_interface::DataMapperInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    currency_type, file_type, form_type, text_type,
};
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use php2rs_rustfony_form::form_error_iterator::ErrorItem;
use php2rs_rustfony_form::{Callable, Form, FormError, FormRef};
use symfony_options_resolver::php::is_numeric_value;
use symfony_property_access::property_path::PropertyPath;
use symfony_translation::translatable_message::TranslatableMessage;

use super::base_type_test_case::{self as base, Case, add, assert_identical, child};
use crate::common::{EXCEPTION, assert_equals, assert_exception};
use crate::fixtures::author::{ABSTRACT_AUTHOR, AUTHOR, AUTHOR_INTERFACE, Author};
use crate::fixtures::fixed_data_transformer::FixedDataTransformer;

const CASE: Case = Case::new(form_type::CLASS);

/// `TextTypeTest::TESTED_TYPE`.
const TEXT_TYPE: &str = text_type::CLASS;

/// `FormTest_AuthorWithoutRefSetter`: `getReference()` without a setter,
/// and `getReferenceCopy()` that returns a copy.
#[derive(Debug)]
struct AuthorWithoutRefSetter {
    reference: Value,
    reference_copy: Mutex<Value>,
}

impl AuthorWithoutRefSetter {
    const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Extension\\Core\\Type\\FormTest_AuthorWithoutRefSetter";

    /// `new FormTest_AuthorWithoutRefSetter($reference)`.
    fn object(reference: Value) -> Value {
        php2rs_rustfony_form::php::declare_class(Self::CLASS);
        Value::new_object(Self {
            reference_copy: Mutex::new(reference.clone()),
            reference,
        })
    }

    /// `$author->$method()`.
    fn call(author: &Value, method: &str) -> Value {
        author
            .as_object()
            .and_then(|a| a.call_method(method, &[]))
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    }
}

/// The class of `FormTest_AuthorWithoutRefSetter`.
static AUTHOR_WITHOUT_REF_SETTER: LazyLock<ClassInfo> = LazyLock::new(|| {
    let protected = |name| PropertyInfo::new(name).visibility(Visibility::Protected);
    ClassInfo::new(AuthorWithoutRefSetter::CLASS)
        .property(protected("reference"))
        .property(protected("referenceCopy"))
        .method(MethodInfo::new("__construct").parameter(ParameterInfo::new("reference")))
        .method(MethodInfo::new("getReference"))
        .method(MethodInfo::new("getReferenceCopy"))
        .method(MethodInfo::new("setReferenceCopy").parameter(ParameterInfo::new("reference")))
});

impl PhpObject for AuthorWithoutRefSetter {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&AUTHOR_WITHOUT_REF_SETTER)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getReference",
            "getReferenceCopy",
            "setReferenceCopy",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut copy = self
            .reference_copy
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getreference" => self.reference.clone(),
            "getreferencecopy" => match &*copy {
                Value::Object(_) => {
                    php2rs_compatibility_tools::value::deep_clone::deep_clone(&copy).ok()?
                }
                other => other.clone(),
            },
            "setreferencecopy" => {
                *copy = arguments.first().cloned().unwrap_or(Value::Null);
                Value::Null
            }
            _ => return None,
        }))
    }
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `$this->factory->createBuilder(static::TESTED_TYPE, $data, $options)`.
fn builder(data: Value, options: PhpArray) -> Result<FormBuilderRef, Error> {
    base::factory().create_builder(CASE.tested_type, data, options)
}

/// `$this->factory->createNamedBuilder('parent', static::TESTED_TYPE, null, $options)`.
fn parent(options: PhpArray) -> Result<FormBuilderRef, Error> {
    base::parent_builder(&base::factory(), options)
}

/// `$array[$key]`.
fn element(array: &Value, key: &str) -> Value {
    match array {
        Value::Array(array) => array
            .get(&php2rs_compatibility_tools::value::Key::from(key))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `$view->vars['attr']`.
fn attr(view: &php2rs_rustfony_form::FormViewRef) -> Value {
    view.var("attr")
}

/// `array_key_exists($key, $array)`.
fn has_key(array: &Value, key: &str) -> bool {
    matches!(array, Value::Array(array) if array.contains_key(&php2rs_compatibility_tools::value::Key::from(key)))
}

/// The `FormError`s of an error iterator.
fn errors(form: &FormRef) -> Result<Vec<php2rs_rustfony_form::FormErrorRef>, Error> {
    Ok(form
        .get_errors(false, true)?
        .iter()
        .filter_map(|item| match item {
            ErrorItem::Error(error) => Some(Arc::clone(error)),
            ErrorItem::Iterator(_) => None,
        })
        .collect())
}

#[test]
fn testCreateFormInstances() -> Result<(), Error> {
    assert!(create(PhpArray::new())?.as_any().is::<Form>());
    Ok(())
}

#[test]
fn testPassRequiredAsOption() -> Result<(), Error> {
    let form = create(arr!["required" => false])?;

    assert!(!form.is_required());

    let form = create(arr!["required" => true])?;

    assert!(form.is_required());
    Ok(())
}

#[test]
fn testSubmittedDataIsTrimmedBeforeTransforming() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    builder.add_view_transformer(
        Arc::new(FixedDataTransformer::new([("", ""), ("reverse[a]", "a")])),
        false,
    )?;
    builder.set_compound(false)?;
    let form = builder.get_form()?;

    form.submit(Value::from(" a "), true)?;

    assert_equals(&Value::from("a"), &form.get_view_data()?);
    assert_equals(&Value::from("reverse[a]"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmittedDataIsNotTrimmedBeforeTransformingIfNoTrimming() -> Result<(), Error> {
    let builder = builder(Value::Null, arr!["trim" => false])?;
    builder.add_view_transformer(
        Arc::new(FixedDataTransformer::new([
            ("", ""),
            ("reverse[ a ]", " a "),
        ])),
        false,
    )?;
    builder.set_compound(false)?;
    let form = builder.get_form()?;

    form.submit(Value::from(" a "), true)?;

    assert_equals(&Value::from(" a "), &form.get_view_data()?);
    assert_equals(&Value::from("reverse[ a ]"), &form.get_data()?);
    Ok(())
}

#[test]
fn testNonReadOnlyFormWithReadOnlyParentIsReadOnly() -> Result<(), Error> {
    let builder = parent(arr!["attr" => arr!["readonly" => true]])?;
    add(&builder, "child", CASE.tested_type, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(
        &Value::from(true),
        &element(&attr(&child(&view, "child")), "readonly"),
    );
    Ok(())
}

#[test]
fn testReadOnlyFormWithNonReadOnlyParentIsReadOnly() -> Result<(), Error> {
    let builder = parent(PhpArray::new())?;
    add(
        &builder,
        "child",
        CASE.tested_type,
        arr!["attr" => arr!["readonly" => true]],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(
        &Value::from(true),
        &element(&attr(&child(&view, "child")), "readonly"),
    );
    Ok(())
}

#[test]
fn testNonReadOnlyFormWithNonReadOnlyParentIsNotReadOnly() -> Result<(), Error> {
    let builder = parent(PhpArray::new())?;
    add(&builder, "child", CASE.tested_type, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert!(!has_key(&attr(&child(&view, "child")), "readonly"));
    Ok(())
}

#[test]
fn testPassMaxLengthToView() -> Result<(), Error> {
    let view = create(arr!["attr" => arr!["maxlength" => 10]])?.create_view(None)?;

    assert_identical(&Value::from(10), &element(&attr(&view), "maxlength"));
    Ok(())
}

#[test]
fn testDataClassMayBeNull() -> Result<(), Error> {
    builder(Value::Null, arr!["data_class" => Value::Null])?;
    Ok(())
}

#[test]
fn testDataClassMayBeAbstractClass() -> Result<(), Error> {
    Author::register();
    builder(Value::Null, arr!["data_class" => ABSTRACT_AUTHOR])?;
    Ok(())
}

#[test]
fn testDataClassMayBeInterface() -> Result<(), Error> {
    Author::register();
    builder(Value::Null, arr!["data_class" => AUTHOR_INTERFACE])?;
    Ok(())
}

#[test]
fn testDataClassMustBeValidClassOrInterface() {
    assert_exception(
        "InvalidArgumentException",
        builder(Value::Null, arr!["data_class" => "foobar"]).map(drop),
    );
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    base::test_submit_null_uses_default_empty_data(
        &CASE,
        Value::from(PhpArray::new()),
        Value::from(PhpArray::new()),
    )
}

/// `->add('firstName', TextType)->add('lastName', TextType)->getForm()`.
fn author_form(options: PhpArray) -> Result<FormRef, Error> {
    Author::register();
    let builder = builder(Value::Null, options)?;
    add(&builder, "firstName", TEXT_TYPE, PhpArray::new())?;
    add(&builder, "lastName", TEXT_TYPE, PhpArray::new())?;
    builder.get_form()
}

/// `new Author()` with `firstName` and `setLastName()`.
fn author(first_name: &str, last_name: &str) -> Value {
    let author = Author::object();
    Author::set(&author, "firstName", Value::from(first_name));
    Author::set(&author, "lastName", Value::from(last_name));
    author
}

#[test]
fn testSubmitWithEmptyDataCreatesObjectIfClassAvailable() -> Result<(), Error> {
    let form = author_form(arr!["data_class" => AUTHOR, "required" => false])?;

    assert_identical(&Value::Null, &form.get_data()?);

    // partially empty, still an object is created
    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => ""]),
        true,
    )?;

    assert_equals(&author("Bernhard", ""), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitWithDefaultDataDontCreateObject() -> Result<(), Error> {
    Author::register();
    let default_author = Author::object();
    // data class is inferred from the passed object
    let form = author_form(arr!["data" => default_author.clone(), "required" => false])?;

    // partially empty
    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => ""]),
        true,
    )?;

    assert_equals(&author("Bernhard", ""), &form.get_data()?);
    assert_identical(&default_author, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitWithEmptyDataCreatesArrayIfDataClassIsNull() -> Result<(), Error> {
    let builder = builder(
        Value::Null,
        arr!["data_class" => Value::Null, "required" => false],
    )?;
    add(&builder, "firstName", TEXT_TYPE, PhpArray::new())?;
    let form = builder.get_form()?;

    assert_identical(&Value::Null, &form.get_data()?);

    form.submit(Value::from(arr!["firstName" => "Bernhard"]), true)?;

    assert_identical(
        &Value::from(arr!["firstName" => "Bernhard"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitEmptyWithEmptyDataDontCreateObjectIfNotRequired() -> Result<(), Error> {
    let form = author_form(arr!["data_class" => AUTHOR, "required" => false])?;

    assert_identical(&Value::Null, &form.get_data()?);

    form.submit(Value::from(arr!["firstName" => "", "lastName" => ""]), true)?;

    assert_identical(&Value::Null, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitEmptyWithEmptyDataCreatesObjectIfRequired() -> Result<(), Error> {
    let form = author_form(arr!["data_class" => AUTHOR, "required" => true])?;

    assert_identical(&Value::Null, &form.get_data()?);

    form.submit(Value::from(arr!["firstName" => "", "lastName" => ""]), true)?;

    assert_equals(&Author::object(), &form.get_data()?);
    Ok(())
}

/*
 * We need something to write the field values into
 */
#[test]
fn testSubmitWithEmptyDataStoresArrayIfNoClassAvailable() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    add(&builder, "firstName", TEXT_TYPE, PhpArray::new())?;
    let form = builder.get_form()?;

    assert_identical(&Value::Null, &form.get_data()?);

    form.submit(Value::from(arr!["firstName" => "Bernhard"]), true)?;

    assert_identical(
        &Value::from(arr!["firstName" => "Bernhard"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitWithEmptyDataPassesEmptyStringToTransformerIfNotCompound() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    builder.add_view_transformer(
        Arc::new(FixedDataTransformer::new([
            // required for the initial, internal setData(null)
            ("", "null"),
            // required to test that submit(null) is converted to ''
            ("empty", ""),
        ])),
        false,
    )?;
    builder.set_compound(false)?;
    let form = builder.get_form()?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_identical(&Value::Null, &form.get_norm_data()?);
    assert_identical(&Value::from("null"), &form.get_view_data()?);

    form.submit(Value::Null, true)?;

    assert_identical(&Value::from("empty"), &form.get_data()?);
    assert_identical(&Value::from("empty"), &form.get_norm_data()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitWithEmptyDataUsesEmptyDataOption() -> Result<(), Error> {
    Author::register();
    let author = Author::object();

    let builder = builder(
        Value::Null,
        arr!["data_class" => AUTHOR, "empty_data" => author.clone()],
    )?;
    add(&builder, "firstName", TEXT_TYPE, PhpArray::new())?;
    let form = builder.get_form()?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_identical(&Value::Null, &form.get_view_data()?);

    form.submit(Value::from(arr!["firstName" => "Bernhard"]), true)?;

    assert_identical(&author, &form.get_data()?);
    assert_equals(&Value::from("Bernhard"), &Author::get(&author, "firstName"));
    Ok(())
}

#[test]
fn testAttributesException() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(arr!["attr" => ""]).map(drop),
    );
}

#[test]
fn testActionCannotBeNull() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(arr!["action" => Value::Null]).map(drop),
    );
}

#[test]
fn testNameCanBeEmptyString() -> Result<(), Error> {
    let form = base::factory().create_named("", CASE.tested_type, Value::Null, PhpArray::new())?;

    assert_eq!("", form.get_name());
    Ok(())
}

/// `$builder->get($name)->add('firstName', TextType)`.
fn add_first_name(builder: &FormBuilderRef, name: &str) -> Result<(), Error> {
    add(&builder.get(name)?, "firstName", TEXT_TYPE, PhpArray::new())
}

#[test]
fn testSubformDoesntCallSettersForReferences() -> Result<(), Error> {
    Author::register();
    let author = AuthorWithoutRefSetter::object(Author::object());

    let builder = builder(author.clone(), PhpArray::new())?;
    add(
        &builder,
        "reference",
        CASE.tested_type,
        arr!["data_class" => AUTHOR],
    )?;
    add_first_name(&builder, "reference")?;
    let form = builder.get_form()?;

    form.submit(
        // reference has a getter, but no setter
        Value::from(arr!["reference" => arr!["firstName" => "Foo"]]),
        true,
    )?;

    assert_equals(
        &Value::from("Foo"),
        &Author::get(
            &AuthorWithoutRefSetter::call(&author, "getReference"),
            "firstName",
        ),
    );
    Ok(())
}

#[test]
fn testSubformCallsSettersIfTheObjectChanged() -> Result<(), Error> {
    Author::register();
    // no reference
    let author = AuthorWithoutRefSetter::object(Value::Null);
    let new_reference = Author::object();

    let builder = builder(author.clone(), PhpArray::new())?;
    add(
        &builder,
        "referenceCopy",
        CASE.tested_type,
        arr!["data_class" => AUTHOR],
    )?;
    add_first_name(&builder, "referenceCopy")?;
    let form = builder.get_form()?;

    form.get("referenceCopy")?.set_data(new_reference)?; // new author object

    form.submit(
        // referenceCopy has a getter that returns a copy
        Value::from(arr!["referenceCopy" => arr!["firstName" => "Foo"]]),
        true,
    )?;

    assert_equals(
        &Value::from("Foo"),
        &Author::get(
            &AuthorWithoutRefSetter::call(&author, "getReferenceCopy"),
            "firstName",
        ),
    );
    Ok(())
}

#[test]
fn testSubformCallsSettersIfByReferenceIsFalse() -> Result<(), Error> {
    Author::register();
    let author = AuthorWithoutRefSetter::object(Author::object());

    let builder = builder(author.clone(), PhpArray::new())?;
    add(
        &builder,
        "referenceCopy",
        CASE.tested_type,
        arr!["data_class" => AUTHOR, "by_reference" => false],
    )?;
    add_first_name(&builder, "referenceCopy")?;
    let form = builder.get_form()?;

    form.submit(
        // referenceCopy has a getter that returns a copy
        Value::from(arr!["referenceCopy" => arr!["firstName" => "Foo"]]),
        true,
    )?;

    // firstName can only be updated if setReferenceCopy() was called
    assert_equals(
        &Value::from("Foo"),
        &Author::get(
            &AuthorWithoutRefSetter::call(&author, "getReferenceCopy"),
            "firstName",
        ),
    );
    Ok(())
}

#[test]
fn testSubformCallsSettersIfReferenceIsScalar() -> Result<(), Error> {
    let author = AuthorWithoutRefSetter::object(Value::from("scalar"));

    let builder = builder(author.clone(), PhpArray::new())?;
    add(&builder, "referenceCopy", CASE.tested_type, PhpArray::new())?;
    builder.get("referenceCopy")?.add_view_transformer(
        Arc::new(CallbackTransformer::new(
            |_| Ok(Value::Null),
            // reverseTransform
            |_| Ok(Value::from("foobar")),
        )),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::from(arr!["referenceCopy" => PhpArray::new()]), // doesn't matter actually
        true,
    )?;

    // firstName can only be updated if setReferenceCopy() was called
    assert_equals(
        &Value::from("foobar"),
        &AuthorWithoutRefSetter::call(&author, "getReferenceCopy"),
    );
    Ok(())
}

#[test]
fn testSubformAlwaysInsertsIntoArrays() -> Result<(), Error> {
    Author::register();
    let ref1 = Author::object();
    let ref2 = Author::object();
    let author = arr!["referenceCopy" => ref1];

    let builder = builder(Value::Null, PhpArray::new())?;
    builder.set_data(Value::from(author))?;
    add(&builder, "referenceCopy", CASE.tested_type, PhpArray::new())?;
    let reverse = ref2.clone();
    builder.get("referenceCopy")?.add_view_transformer(
        Arc::new(CallbackTransformer::new(
            |_| Ok(Value::Null),
            // reverseTransform
            move |_| Ok(reverse.clone()),
        )),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::from(arr!["referenceCopy" => PhpArray::new()]), // doesn't matter actually
        true,
    )?;

    // the new reference was inserted into the array
    let author = form.get_data()?;
    assert_identical(&ref2, &element(&author, "referenceCopy"));
    Ok(())
}

#[test]
fn testPassMultipartTrueIfAnyChildIsMultipartToView() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    add(&builder, "foo", text_type::CLASS, PhpArray::new())?;
    add(&builder, "bar", file_type::CLASS, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(&Value::Bool(true), &view.var("multipart"));
    Ok(())
}

#[test]
fn testViewIsNotRenderedByDefault() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    add(&builder, "foo", CASE.tested_type, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert!(!view.is_rendered());
    Ok(())
}

#[test]
fn testErrorBubblingIfCompound() -> Result<(), Error> {
    let form = create(PhpArray::new())?;

    assert!(form.get_config().get_error_bubbling());
    Ok(())
}

#[test]
fn testNoErrorBubblingIfNotCompound() -> Result<(), Error> {
    let form = create(arr!["compound" => false])?;

    assert!(!form.get_config().get_error_bubbling());
    Ok(())
}

#[test]
fn testOverrideErrorBubbling() -> Result<(), Error> {
    let form = create(arr!["compound" => false, "error_bubbling" => true])?;

    assert!(form.get_config().get_error_bubbling());
    Ok(())
}

#[test]
fn testErrorBubblingForCompoundFieldsIsDisabledByDefaultIfInheritDataIsEnabled() -> Result<(), Error>
{
    let form = create(arr!["compound" => true, "inherit_data" => true])?;

    assert!(!form.get_config().get_error_bubbling());
    Ok(())
}

#[test]
fn testPropertyPath() -> Result<(), Error> {
    let form = create(arr!["property_path" => "foo"])?;

    assert_eq!(
        Some(PropertyPath::new("foo").expect("a property path")),
        form.get_property_path()
    );
    assert!(form.get_config().get_mapped());
    Ok(())
}

#[test]
fn testPropertyPathNullImpliesDefault() -> Result<(), Error> {
    let form = base::factory().create_named(
        "name",
        CASE.tested_type,
        Value::Null,
        arr!["property_path" => Value::Null],
    )?;

    assert_eq!(
        Some(PropertyPath::new("name").expect("a property path")),
        form.get_property_path()
    );
    assert!(form.get_config().get_mapped());
    Ok(())
}

#[test]
fn testNotMapped() -> Result<(), Error> {
    let form = create(arr!["property_path" => "foo", "mapped" => false])?;

    assert_eq!(
        Some(PropertyPath::new("foo").expect("a property path")),
        form.get_property_path()
    );
    assert!(!form.get_config().get_mapped());
    Ok(())
}

#[test]
fn testViewValidNotSubmitted() -> Result<(), Error> {
    let view = create(PhpArray::new())?.create_view(None)?;

    assert_identical(&Value::from(true), &view.var("valid"));
    Ok(())
}

#[test]
fn testViewNotValidSubmitted() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    form.submit(Value::from(PhpArray::new()), true)?;
    form.add_error(FormError::message("An error"))?;

    assert_identical(&Value::from(false), &form.create_view(None)?.var("valid"));
    Ok(())
}

#[test]
fn testViewSubmittedNotSubmitted() -> Result<(), Error> {
    let view = create(PhpArray::new())?.create_view(None)?;

    assert_identical(&Value::from(false), &view.var("submitted"));
    Ok(())
}

#[test]
fn testViewSubmittedSubmitted() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    form.submit(Value::from(PhpArray::new()), true)?;

    assert_identical(
        &Value::from(true),
        &form.create_view(None)?.var("submitted"),
    );
    Ok(())
}

#[test]
fn testDataOptionSupersedesSetDataCalls() -> Result<(), Error> {
    let form = create(arr!["data" => "default", "compound" => false])?;

    form.set_data(Value::from("foobar"))?;

    assert_identical(&Value::from("default"), &form.get_data()?);
    Ok(())
}

#[test]
fn testPassedDataSupersedesSetDataCalls() -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        Value::from("default"),
        arr!["compound" => false],
    )?;

    form.set_data(Value::from("foobar"))?;

    assert_identical(&Value::from("default"), &form.get_data()?);
    Ok(())
}

#[test]
fn testDataOptionSupersedesSetDataCallsIfNull() -> Result<(), Error> {
    let form = create(arr!["data" => Value::Null, "compound" => false])?;

    form.set_data(Value::from("foobar"))?;

    assert_identical(&Value::Null, &form.get_data()?);
    Ok(())
}

#[test]
fn testNormDataIsPassedToView() -> Result<(), Error> {
    let builder = builder(Value::Null, PhpArray::new())?;
    builder.add_model_transformer(Arc::new(FixedDataTransformer::new([("foo", "bar")])), false)?;
    builder.add_view_transformer(Arc::new(FixedDataTransformer::new([("bar", "baz")])), false)?;
    builder.set_data(Value::from("foo"))?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(&Value::from("bar"), &view.var("data"));
    assert_identical(&Value::from("baz"), &view.var("value"));
    Ok(())
}

/// `Money` (the class of FormTypeTest.php): an amount and a currency.
#[derive(Debug)]
struct Money {
    amount: Value,
    currency: Value,
}

impl Money {
    const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Extension\\Core\\Type\\Money";

    /// `new Money($amount, $currency)`.
    fn object(amount: Value, currency: Value) -> Value {
        php2rs_rustfony_form::php::declare_class(Self::CLASS);
        Value::new_object(Self { amount, currency })
    }
}

impl PhpObject for Money {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "getAmount", "getCurrency"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getamount" => self.amount.clone(),
            "getcurrency" => self.currency.clone(),
            _ => return None,
        }))
    }
}

/// `MoneyDataMapper` (the class of FormTypeTest.php).
#[derive(Debug)]
struct MoneyDataMapper;

/// `iterator_to_array($forms)[$name]`.
fn named_form<'a>(forms: &'a [FormRef], name: &str) -> Result<&'a FormRef, Error> {
    forms
        .iter()
        .find(|form| form.get_name() == name)
        .ok_or_else(|| Error::new(php2rs_rustfony_form::exception::Class::OutOfBounds, name))
}

impl DataMapperInterface for MoneyDataMapper {
    fn map_data_to_forms(&self, view_data: &Value, forms: &[FormRef]) -> Result<(), Error> {
        let money = view_data.as_object().filter(|_| view_data.is_truthy());
        let get = |method: &str| -> Result<Option<Value>, Error> {
            money
                .and_then(|money| money.call_method(method, &[]))
                .transpose()
                .map_err(Error::php)
        };
        named_form(forms, "amount")?
            .set_data(get("getAmount")?.unwrap_or_else(|| Value::from(0)))?;
        named_form(forms, "currency")?
            .set_data(get("getCurrency")?.unwrap_or_else(|| Value::from("EUR")))?;
        Ok(())
    }

    fn map_forms_to_data(&self, forms: &[FormRef], view_data: &mut Value) -> Result<(), Error> {
        let amount = named_form(forms, "amount")?.get_data()?;
        if !is_numeric_value(&amount) {
            let mut failure = Error::transformation_failed("Expected numeric value");
            let encoded = format!(
                "\"{}\"",
                php2rs_rustfony_form::php::string_cast(&amount)?.to_string_lossy()
            );
            failure.set_invalid_message(
                Some("Money amount should be numeric. {{ amount }} is invalid.".to_owned()),
                arr!["{{ amount }}" => encoded],
            );

            return Err(failure);
        }

        *view_data = Money::object(
            named_form(forms, "amount")?.get_data()?,
            named_form(forms, "currency")?.get_data()?,
        );
        Ok(())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[test]
fn testDataMapperTransformationFailedExceptionInvalidMessageIsUsed() -> Result<(), Error> {
    let money = Money::object(Value::from(20.5), Value::from("EUR"));
    let validator = symfony_validator::validation::create_validator();
    let mut factory = php2rs_rustfony_form::forms::create_form_factory_builder();
    factory.add_extension(Arc::new(validator_extension(validator, None, None, None)?));
    let factory: php2rs_rustfony_form::form_factory_interface::FormFactoryRef =
        factory.get_form_factory();

    let builder = factory.create_builder(
        form_type::CLASS,
        money,
        arr!["invalid_message" => "not the one to display"],
    )?;
    builder.add(
        BuilderChild::from("amount"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("currency"),
        Some(currency_type::CLASS),
        PhpArray::new(),
    )?;
    builder.set_data_mapper(Some(Arc::new(MoneyDataMapper)))?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(arr!["amount" => "invalid_amount", "currency" => "USD"]),
        true,
    )?;

    assert!(!form.is_valid()?);
    assert_identical(&Value::Null, &form.get_data()?);
    let errors = form.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    assert_eq!(
        Some("Expected numeric value".to_owned()),
        form.get_transformation_failure()
            .map(|failure| failure.message)
    );
    let error = errors.offset_get(0)?.error().cloned().ok_or_else(|| {
        Error::new(
            php2rs_rustfony_form::exception::Class::Logic,
            "not an error",
        )
    })?;
    assert_eq!(
        "Money amount should be numeric. \"invalid_amount\" is invalid.",
        error.get_message()
    );
    Ok(())
}

// https://github.com/symfony/symfony/issues/6862
#[test]
fn testPassZeroLabelToView() -> Result<(), Error> {
    let view = create(arr!["label" => "0"])?.create_view(None)?;

    assert_identical(&Value::from("0"), &view.var("label"));
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    let empty = Value::from(PhpArray::new());
    base::test_submit_null(&CASE, &empty, &empty, &empty)
}

#[test]
fn testPassBlockPrefixToViewWithParent() -> Result<(), Error> {
    let builder = parent(PhpArray::new())?;
    add(
        &builder,
        "child",
        CASE.tested_type,
        arr!["block_prefix" => "child"],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(
        &Value::from(list!["form", "child", "_parent_child"]),
        &child(&view, "child").var("block_prefixes"),
    );
    Ok(())
}

#[test]
fn testDefaultHelpTranslationParameters() -> Result<(), Error> {
    let builder = parent(PhpArray::new())?;
    add(&builder, "child", CASE.tested_type, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert_equals(
        &Value::from(PhpArray::new()),
        &child(&view, "child").var("help_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testPassHelpTranslationParametersToView() -> Result<(), Error> {
    let view = create(arr!["help_translation_parameters" => arr!["%param%" => "value"]])?
        .create_view(None)?;

    assert_identical(
        &Value::from(arr!["%param%" => "value"]),
        &view.var("help_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testInheritHelpTranslationParametersFromParent() -> Result<(), Error> {
    let builder = parent(arr!["help_translation_parameters" => arr!["%param%" => "value"]])?;
    add(&builder, "child", CASE.tested_type, PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    assert_equals(
        &Value::from(arr!["%param%" => "value"]),
        &child(&view, "child").var("help_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testPreferOwnHelpTranslationParameters() -> Result<(), Error> {
    let builder = parent(arr!["help_translation_parameters" => arr![
        "%parent_param%" => "parent_value",
        "%override_param%" => "parent_override_value",
    ]])?;
    add(
        &builder,
        "child",
        CASE.tested_type,
        arr!["help_translation_parameters" => arr!["%override_param%" => "child_value"]],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_equals(
        &Value::from(arr![
            "%parent_param%" => "parent_value",
            "%override_param%" => "child_value",
        ]),
        &child(&view, "child").var("help_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testTranslatableLabelDoesNotInheritLabelTranslationParameters() -> Result<(), Error> {
    let builder = parent(arr!["label_translation_parameters" => arr!["%param%" => "value"]])?;
    add(
        &builder,
        "child",
        CASE.tested_type,
        arr!["label" => TranslatableMessage::new("child.label", PhpArray::new(), None).value()],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(
        &Value::from(PhpArray::new()),
        &child(&view, "child").var("label_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testTranslatableHelpDoesNotInheritHelpTranslationParameters() -> Result<(), Error> {
    let builder = parent(arr!["help_translation_parameters" => arr!["%param%" => "value"]])?;
    add(
        &builder,
        "child",
        CASE.tested_type,
        arr!["help" => TranslatableMessage::new("child.help", PhpArray::new(), None).value()],
    )?;
    let view = builder.get_form()?.create_view(None)?;

    assert_identical(
        &Value::from(PhpArray::new()),
        &child(&view, "child").var("help_translation_parameters"),
    );
    Ok(())
}

#[test]
fn testErrorBubblingDoesNotSkipCompoundFieldsWithInheritDataConfigured() -> Result<(), Error> {
    let factory = base::factory();
    let inherit_data_type = factory.create_named_builder(
        "inherit_data_type",
        CASE.tested_type,
        Value::Null,
        arr!["inherit_data" => true],
    )?;
    add(
        &inherit_data_type,
        "child",
        CASE.tested_type,
        arr!["compound" => false, "error_bubbling" => true],
    )?;
    let builder =
        factory.create_named_builder("form", CASE.tested_type, Value::Null, PhpArray::new())?;
    builder.add(
        BuilderChild::Builder(inherit_data_type),
        None,
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;
    let error = FormError::message("error message");
    form.get("inherit_data_type")?
        .get("child")?
        .add_error(Arc::clone(&error))?;

    assert_eq!(0, form.get_errors(false, true)?.count());
    let inherit_data_type = form.get("inherit_data_type")?;
    assert_eq!(1, inherit_data_type.get_errors(false, true)?.count());
    assert!(Arc::ptr_eq(&error, &errors(&inherit_data_type)?[0]));
    assert_eq!(
        0,
        inherit_data_type
            .get("child")?
            .get_errors(false, true)?
            .count()
    );
    Ok(())
}

/// `->add('child1', ...)->add('child2', ...)->getForm()->createView()`.
fn two_children_view(
    builder: &FormBuilderRef,
    child1_options: PhpArray,
) -> Result<php2rs_rustfony_form::FormViewRef, Error> {
    add(builder, "child1", CASE.tested_type, child1_options)?;
    add(builder, "child2", CASE.tested_type, PhpArray::new())?;
    builder.get_form()?.create_view(None)
}

#[test]
fn testFormAttrOnRoot() -> Result<(), Error> {
    let view = two_children_view(&parent(arr!["form_attr" => true])?, PhpArray::new())?;
    assert!(!has_key(&attr(&view), "form"));
    assert_identical(
        &view.var("form_id"),
        &element(&attr(&child(&view, "child1")), "form"),
    );
    assert_identical(
        &view.var("form_id"),
        &element(&attr(&child(&view, "child2")), "form"),
    );
    Ok(())
}

#[test]
fn testFormAttrOnChild() -> Result<(), Error> {
    let view = two_children_view(&parent(PhpArray::new())?, arr!["form_attr" => true])?;
    assert!(!has_key(&attr(&view), "form"));
    assert_identical(
        &view.var("form_id"),
        &element(&attr(&child(&view, "child1")), "form"),
    );
    assert!(!has_key(&attr(&child(&view, "child2")), "form"));
    Ok(())
}

#[test]
fn testFormAttrAsBoolWithNoId() -> Result<(), Error> {
    let builder = base::factory().create_named_builder(
        "",
        CASE.tested_type,
        Value::Null,
        arr!["form_attr" => true],
    )?;
    let result = two_children_view(&builder, PhpArray::new());

    assert!(
        result
            .as_ref()
            .err()
            .is_some_and(|e| e.message.contains("form_attr"))
    );
    assert_exception(&format!("{EXCEPTION}LogicException"), result.map(drop));
    Ok(())
}

#[test]
fn testFormAttrAsStringWithNoId() -> Result<(), Error> {
    let string_id = "custom-identifier";
    let builder = base::factory().create_named_builder(
        "",
        CASE.tested_type,
        Value::Null,
        arr!["form_attr" => string_id],
    )?;
    let view = two_children_view(&builder, PhpArray::new())?;
    assert!(!has_key(&attr(&view), "form"));
    assert_identical(&Value::from(string_id), &view.var("id"));
    assert_identical(
        &view.var("form_id"),
        &element(&attr(&child(&view, "child1")), "form"),
    );
    assert_identical(
        &view.var("form_id"),
        &element(&attr(&child(&view, "child2")), "form"),
    );
    Ok(())
}

/// The view of a form with one child `child1`.
fn one_child_view(
    name: &str,
    options: PhpArray,
    child1_options: PhpArray,
) -> Result<php2rs_rustfony_form::FormViewRef, Error> {
    let builder =
        base::factory().create_named_builder(name, CASE.tested_type, Value::Null, options)?;
    add(&builder, "child1", CASE.tested_type, child1_options)?;
    builder.get_form()?.create_view(None)
}

/// The view of a form `parent` whose child `child1` has a child
/// `grandchild` with `options`.
fn grandchild_view(options: PhpArray) -> Result<php2rs_rustfony_form::FormViewRef, Error> {
    let builder = parent(PhpArray::new())?;
    let child1 = base::factory().create_named_builder(
        "child1",
        CASE.tested_type,
        Value::Null,
        PhpArray::new(),
    )?;
    add(&child1, "grandchild", CASE.tested_type, options)?;
    builder.add(BuilderChild::Builder(child1), None, PhpArray::new())?;
    builder.get_form()?.create_view(None)
}

/// `$view->vars['attr']['form']`.
fn attr_form(view: &php2rs_rustfony_form::FormViewRef) -> Value {
    element(&attr(view), "form")
}

/// The `form_id` of the view, and the `form` attribute of its `child1`.
#[track_caller]
fn assert_form_id(expected: &str, view: &php2rs_rustfony_form::FormViewRef) {
    assert_identical(&Value::from(expected), &view.var("form_id"));
    assert_identical(&Value::from(expected), &attr_form(&child(view, "child1")));
}

#[test]
fn testFormAttrAsStringIsUsedAsIs() -> Result<(), Error> {
    let view = one_child_view(
        "parent",
        arr!["form_attr" => "custom-identifier"],
        PhpArray::new(),
    )?;

    assert_identical(&Value::from("custom-identifier"), &view.var("id"));
    assert_identical(
        &Value::from("custom-identifier_child1"),
        &child(&view, "child1").var("id"),
    );
    assert_form_id("custom-identifier", &view);
    Ok(())
}

#[test]
fn testFormAttrAsStringOnADescendantIsUsedAsIs() -> Result<(), Error> {
    let view = grandchild_view(arr!["form_attr" => "custom-identifier"])?;

    assert_identical(&Value::from("parent"), &view.var("id"));
    assert_identical(&Value::from("custom-identifier"), &view.var("form_id"));
    assert_identical(
        &Value::from("custom-identifier"),
        &attr_form(&child(&child(&view, "child1"), "grandchild")),
    );
    Ok(())
}

#[test]
fn testFormAttrAsStringOnTheRootWinsOverTheOneOfADescendant() -> Result<(), Error> {
    let view = one_child_view(
        "parent",
        arr!["form_attr" => "chosen-by-the-root"],
        arr!["form_attr" => "chosen-by-the-child"],
    )?;

    assert_form_id("chosen-by-the-root", &view);
    Ok(())
}

/// The form attribute of the child is the `form_id` of the form `name`.
fn assert_form_id_matches(name: &str) -> Result<(), Error> {
    let view = one_child_view(name, arr!["form_attr" => true], PhpArray::new())?;

    assert_identical(&view.var("form_id"), &attr_form(&child(&view, "child1")));
    Ok(())
}

#[test]
fn testFormIdMatchesTheReferenceWhenTheNameStartsWithAnUnderscore() -> Result<(), Error> {
    assert_form_id_matches("_parent")
}

#[test]
fn testFormIdMatchesTheReferenceWhenTheNameStartsWithADigit() -> Result<(), Error> {
    assert_form_id_matches("2parent")
}

#[test]
fn testFormIdIsTheExplicitIdFromAttr() -> Result<(), Error> {
    let view = one_child_view(
        "parent",
        arr!["form_attr" => true, "attr" => arr!["id" => "chosen-by-the-app"]],
        PhpArray::new(),
    )?;

    assert_form_id("chosen-by-the-app", &view);
    Ok(())
}

#[test]
fn testFormIdIsNotSetWhenNothingReferencesIt() -> Result<(), Error> {
    let view = one_child_view("parent", PhpArray::new(), PhpArray::new())?;

    assert_identical(&Value::Null, &view.var("form_id"));
    Ok(())
}

#[test]
fn testFormIdIsNotSetWhenAChildPointsAtAnotherForm() -> Result<(), Error> {
    let view = one_child_view(
        "parent",
        PhpArray::new(),
        arr!["attr" => arr!["form" => "another-form"]],
    )?;

    assert_identical(&Value::Null, &view.var("form_id"));
    Ok(())
}

#[test]
fn testFormIdIsSetWhenADescendantReferencesIt() -> Result<(), Error> {
    let view = grandchild_view(arr!["form_attr" => true])?;

    assert_identical(&Value::from("form_parent"), &view.var("form_id"));
    assert_identical(
        &Value::from("form_parent"),
        &attr_form(&child(&child(&view, "child1"), "grandchild")),
    );
    Ok(())
}

#[test]
fn testSortingViewChildrenBasedOnPriorityOption() -> Result<(), Error> {
    let builder = parent(PhpArray::new())?;
    let add_child = |name: &str, options: PhpArray| {
        builder.add(BuilderChild::Name(name.to_owned()), None, options)
    };
    add_child("child1", arr!["priority" => -1])?;
    add_child("child2", PhpArray::new())?;
    add_child("child3", arr!["priority" => -1])?;
    add_child("child4", PhpArray::new())?;
    add_child("child5", arr!["priority" => 1])?;
    add_child("child6", PhpArray::new())?;
    let view = builder.get_form()?.create_view(None)?;

    let expected = ["child5", "child2", "child4", "child6", "child1", "child3"];
    assert_eq!(
        expected.to_vec(),
        view.children()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn testUploadMaxSizeMessageDoesNotCaptureOptions() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    let upload_max_size_message = Callable::from_value(
        &form
            .get_config()
            .get_option("upload_max_size_message", Value::Null),
    )
    .expect("a closure");

    assert_identical(
        &Value::from("The uploaded file was too large. Please try to upload a smaller file."),
        &upload_max_size_message.call(&[])?,
    );
    Ok(())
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

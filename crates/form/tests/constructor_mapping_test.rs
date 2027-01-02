//! Port of ConstructorMappingTest.php.
//!
//! Upstream: symfony/form Tests/ConstructorMappingTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    collection_type, date_type, form_type, text_type,
};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use php2rs_rustfony_form::{FormRef, forms};
use rstest::rstest;

use crate::common::{assert_exception, date_immutable, error_messages, with_defaults};
use crate::fixtures::classes::{
    self, ACCOUNT, OPTIONAL_ARGUMENTS, READONLY_ADDRESS, READONLY_CHILD, READONLY_ENTITY,
    READONLY_PERSON, READONLY_WITH_OPTIONAL_ARGUMENTS, READONLY_WITH_WRITE_ONLY_VIRTUAL,
    assert_object_equals,
};

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// `$this->factory->createBuilder(FormType::class, $data, ['data_class' => $class])`.
fn builder(class: &str, data: Value) -> Result<FormBuilderRef> {
    classes::load();
    forms::create_form_factory().create_builder(form_type::CLASS, data, arr!["data_class" => class])
}

/// `$builder->add($name, $type, $options)`.
fn add(builder: &FormBuilderRef, name: &str, type_: &str, options: PhpArray) -> Result {
    builder.add(BuilderChild::from(name), Some(type_), options)?;
    Ok(())
}

/// `$builder->add($builder->create($name, FormType::class, $options)->add($child, TextType::class))`.
fn add_nested(builder: &FormBuilderRef, name: &str, options: PhpArray, child: &str) -> Result {
    let nested = builder.create(name, Some(form_type::CLASS), options)?;
    add(&nested, child, text_type::CLASS, PhpArray::new())?;
    builder.add(BuilderChild::Builder(nested), None, PhpArray::new())?;
    Ok(())
}

/// `createPersonBuilder($data)`.
fn create_person_builder(data: Value) -> Result<FormBuilderRef> {
    let builder = builder(READONLY_PERSON, data)?;
    add(&builder, "name", text_type::CLASS, PhpArray::new())?;
    Ok(builder)
}

/// `createAddressForm($data)`.
fn create_address_form(data: Value) -> Result<FormRef> {
    let builder = builder(READONLY_ADDRESS, data)?;
    add(&builder, "city", text_type::CLASS, PhpArray::new())?;
    add(&builder, "zipCode", text_type::CLASS, PhpArray::new())?;
    builder.get_form()
}

/// A form with a `name` text field.
fn create_name_form(class: &str, data: Value, options: PhpArray) -> Result<FormRef> {
    let builder = builder(class, data)?;
    add(&builder, "name", text_type::CLASS, options)?;
    builder.get_form()
}

/// `['entry_type' => TextType::class] + $options`.
fn text_entries(options: &PhpArray) -> PhpArray {
    with_defaults(arr!["entry_type" => text_type::CLASS], options)
}

/// `['widget' => 'single_text', 'input' => 'datetime_immutable']`.
fn date_options() -> PhpArray {
    arr!["widget" => "single_text", "input" => "datetime_immutable"]
}

/// `new ReadonlyPerson(...$arguments)`.
fn person(arguments: PhpArray) -> Value {
    classes::new(READONLY_PERSON, arguments)
}

/// `new ReadonlyAddress(...$arguments)`.
fn address(arguments: PhpArray) -> Value {
    classes::new(READONLY_ADDRESS, arguments)
}

fn submit(form: &FormRef, data: PhpArray) -> Result {
    form.submit(Value::from(data), true)?;
    Ok(())
}

/// `$form->submit($data, false)`.
fn submit_partially(form: &FormRef, data: PhpArray) -> Result {
    form.submit(Value::from(data), false)?;
    Ok(())
}

/// `assertSame($message, $form->getTransformationFailure()->getMessage())`.
#[track_caller]
fn assert_transformation_failure(message: &str, form: &FormRef) {
    let failure = form.get_transformation_failure().expect("a failure");
    assert_eq!(message, failure.message);
}

const NO_NAME: &str = "No value was submitted for the \"$name\" argument of \"Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyPerson::__construct()\".";

#[test]
fn testSubmitCreatesTheDataThroughTheConstructor() -> Result {
    let builder = create_person_builder(Value::Null)?;
    add(&builder, "birthDate", date_type::CLASS, date_options())?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&arr!["allow_add" => true]),
    )?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["name" => "Bernhard", "birthDate" => "2020-01-02", "tags" => list!["a", "b"]],
    )?;

    assert!(form.is_synchronized());
    assert_object_equals(
        &person(list![
            "Bernhard",
            date_immutable("2020-01-02"),
            list!["a", "b"]
        ]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testArgumentsWithoutAFieldGetTheirDefaultValue() -> Result {
    let form = create_person_builder(Value::Null)?.get_form()?;

    submit(&form, arr!["name" => "Bernhard"])?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testFieldsAreMatchedToArgumentsByPropertyPath() -> Result {
    let builder = builder(READONLY_PERSON, Value::Null)?;
    add(
        &builder,
        "fullName",
        text_type::CLASS,
        arr!["property_path" => "name"],
    )?;
    let form = builder.get_form()?;

    submit(&form, arr!["fullName" => "Bernhard"])?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

/// The data provider `provideIgnoredFieldOptions`.
#[rstest]
#[case::unmapped(arr!["mapped" => false])]
#[case::disabled(arr!["disabled" => true])]
fn testIgnoredFieldsAreNotPassedToTheConstructor(#[case] mut options: PhpArray) -> Result {
    options.insert("allow_add", Value::Bool(true));
    let builder = create_person_builder(Value::Null)?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&options),
    )?;
    let form = builder.get_form()?;

    submit(&form, arr!["name" => "Bernhard", "tags" => list!["a"]])?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testUnsubmittedFieldsAreNotPassedToTheConstructor() -> Result {
    let builder = create_person_builder(Value::Null)?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&arr!["data" => list!["a"]]),
    )?;
    let form = builder.get_form()?;

    submit_partially(&form, arr!["name" => "Bernhard"])?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testFieldsNotWrittenByReferenceAreNotWrittenAgainAfterTheConstructor() -> Result {
    let builder = create_person_builder(Value::Null)?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&arr!["allow_add" => true, "by_reference" => false]),
    )?;
    let form = builder.get_form()?;

    submit(&form, arr!["name" => "Bernhard", "tags" => list!["a"]])?;

    assert_object_equals(
        &person(list!["Bernhard", Value::Null, list!["a"]]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testFieldsOfAFormInheritingDataArePassedToTheConstructor() -> Result {
    let builder = builder(READONLY_PERSON, Value::Null)?;
    add_nested(&builder, "identity", arr!["inherit_data" => true], "name")?;
    let form = builder.get_form()?;

    submit(&form, arr!["identity" => arr!["name" => "Bernhard"]])?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNestedDataIsCreatedThroughTheConstructor() -> Result {
    let builder = create_person_builder(Value::Null)?;
    add_nested(
        &builder,
        "address",
        arr!["data_class" => READONLY_ADDRESS],
        "city",
    )?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["name" => "Bernhard", "address" => arr!["city" => "Vienna"]],
    )?;

    assert_object_equals(
        &person(list![
            "Bernhard",
            Value::Null,
            PhpArray::new(),
            address(list!["Vienna"])
        ]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testEmptyNestedDataIsNullWhenNotRequired() -> Result {
    let builder = create_person_builder(Value::Null)?;
    add_nested(
        &builder,
        "address",
        arr!["data_class" => READONLY_ADDRESS, "required" => false],
        "city",
    )?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["name" => "Bernhard", "address" => arr!["city" => ""]],
    )?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNonPromotedArgumentsArePassedToTheConstructor() -> Result {
    let builder = builder(ACCOUNT, Value::Null)?;
    add(&builder, "username", text_type::CLASS, PhpArray::new())?;
    let form = builder.get_form()?;

    submit(&form, arr!["username" => "bernhard"])?;

    assert_object_equals(&classes::new(ACCOUNT, list!["bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testSettersAreCalledWhenNoArgumentIsRequiredOrReadonly() -> Result {
    let form = create_name_form(OPTIONAL_ARGUMENTS, Value::Null, PhpArray::new())?;

    submit(&form, arr!["name" => "bernhard"])?;

    assert_eq!(
        Value::from("BERNHARD"),
        classes::call(&form.get_data()?, "getName")
    );
    Ok(())
}

/// The data provider `provideFieldsWithoutSubmittedData`.
#[rstest]
#[case::disabled(arr!["disabled" => true], true)]
#[case::unsubmitted(arr![], false)]
fn testFieldWithoutSubmittedDataProvidesItsDataToARequiredArgument(
    #[case] mut options: PhpArray,
    #[case] clear_missing: bool,
) -> Result {
    options.insert("data", Value::from("Bernhard"));
    let form = create_name_form(READONLY_PERSON, Value::Null, options)?;

    form.submit(Value::from(PhpArray::new()), clear_missing)?;

    assert_object_equals(&person(list!["Bernhard"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testRequiredArgumentWithoutAFieldThrows() -> Result {
    let builder = builder(READONLY_ADDRESS, Value::Null)?;
    add(&builder, "zipCode", text_type::CLASS, PhpArray::new())?;
    let form = builder.get_form()?;

    let error = submit(&form, arr!["zipCode" => "1010"]).expect_err("a LogicException");
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
    assert_eq!(
        "Cannot create \"Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyAddress\": no mapped field matches the \"$city\" argument of its constructor. Add such a field or set the \"empty_data\" option.",
        error.message
    );
    Ok(())
}

#[test]
fn testRequiredArgumentOfAnUnsubmittedFieldFailsTheTransformation() -> Result {
    let form = create_person_builder(Value::Null)?.get_form()?;

    submit_partially(&form, PhpArray::new())?;

    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    assert_transformation_failure(NO_NAME, &form);
    Ok(())
}

#[test]
fn testRequiredArgumentOfAnUnsynchronizedFieldFailsTheTransformation() -> Result {
    let builder = builder(READONLY_PERSON, Value::Null)?;
    let name = builder.create("name", Some(text_type::CLASS), PhpArray::new())?;
    name.add_view_transformer(
        Arc::new(CallbackTransformer::new(
            |value| Ok(value.clone()),
            |_| Err(Error::transformation_failed("")),
        )),
        false,
    )?;
    builder.add(BuilderChild::Builder(name), None, PhpArray::new())?;
    let form = builder.get_form()?;

    submit(&form, arr!["name" => "Bernhard"])?;

    assert!(!form.get("name")?.is_synchronized());
    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    Ok(())
}

#[test]
fn testNullForANonNullableArgumentFailsTheTransformation() -> Result {
    let form = create_person_builder(Value::Null)?.get_form()?;

    submit(&form, arr!["name" => ""])?;

    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    assert_transformation_failure(NO_NAME, &form);
    Ok(())
}

#[test]
fn testEmptyFieldOfARequiredArgumentGetsTheError() -> Result {
    let form = create_person_builder(Value::Null)?.get_form()?;

    submit(&form, arr!["name" => ""])?;

    assert!(!form.is_valid()?);
    assert_eq!(Vec::<String>::new(), error_messages(&form)?);
    assert_eq!(
        vec!["This value is not valid."],
        error_messages(&form.get("name")?)?
    );
    Ok(())
}

#[test]
fn testNullForANonNullableArgumentGetsItsDefaultValue() -> Result {
    let form = create_address_form(Value::Null)?;

    submit(&form, arr!["city" => "Vienna", "zipCode" => ""])?;

    assert_object_equals(&address(list!["Vienna"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitReplacesTheDataWhenAReadonlyPropertyChanges() -> Result {
    let data = || person(list!["Bernhard", date_immutable("2020-01-02"), list!["a"]]);
    let original = data();
    let builder = create_person_builder(original.clone())?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&arr!["allow_add" => true, "allow_delete" => true]),
    )?;
    let form = builder.get_form()?;

    submit(&form, arr!["name" => "Fabien", "tags" => list!["b"]])?;

    assert!(form.is_synchronized());
    assert_object_equals(
        &person(list!["Fabien", date_immutable("2020-01-02"), list!["b"]]),
        &form.get_data()?,
    );
    assert_object_equals(&data(), &original);
    Ok(())
}

#[test]
fn testSubmitKeepsTheDataWhenNothingChanges() -> Result {
    let original = person(list!["Bernhard", date_immutable("2020-01-02"), list!["a"]]);
    let builder = create_person_builder(original.clone())?;
    add(&builder, "birthDate", date_type::CLASS, date_options())?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&arr!["by_reference" => false]),
    )?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["name" => "Bernhard", "birthDate" => "2020-01-02", "tags" => list!["a"]],
    )?;

    assert!(original.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testUnsubmittedFieldsKeepTheirValueWhenTheDataIsReplaced() -> Result {
    let builder = create_person_builder(person(list!["Bernhard", Value::Null, list!["a"]]))?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        text_entries(&PhpArray::new()),
    )?;
    let form = builder.get_form()?;

    submit_partially(&form, arr!["name" => "Fabien"])?;

    assert_object_equals(
        &person(list!["Fabien", Value::Null, list!["a"]]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testNestedDataIsReplacedWhenItChanges() -> Result {
    let with_address = |city: &str| {
        person(list![
            "Bernhard",
            Value::Null,
            PhpArray::new(),
            address(list![city, "1010"])
        ])
    };
    let builder = create_person_builder(with_address("Vienna"))?;
    add_nested(
        &builder,
        "address",
        arr!["data_class" => READONLY_ADDRESS],
        "city",
    )?;
    let form = builder.get_form()?;

    submit(
        &form,
        arr!["name" => "Bernhard", "address" => arr!["city" => "Paris"]],
    )?;

    assert_object_equals(&with_address("Paris"), &form.get_data()?);
    Ok(())
}

#[test]
fn testNullForANonNullableArgumentFailsTheTransformationWhenTheDataIsReplaced() -> Result {
    let form = create_person_builder(person(list!["Bernhard"]))?.get_form()?;

    submit(&form, arr!["name" => ""])?;

    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    Ok(())
}

#[test]
fn testNullForANonNullableArgumentGetsItsDefaultValueWhenTheDataIsReplaced() -> Result {
    let form = create_address_form(address(list!["Vienna", "1010"]))?;

    submit(&form, arr!["city" => "Vienna", "zipCode" => ""])?;

    assert_object_equals(&address(list!["Vienna"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testNullForANonNullableArgumentWithItsDefaultValueKeepsTheData() -> Result {
    let original = address(list!["Vienna"]);
    let form = create_address_form(original.clone())?;

    submit(&form, arr!["city" => "Vienna", "zipCode" => ""])?;

    assert!(original.identical(&form.get_data()?));
    Ok(())
}

/// Submits a new name to a form whose data cannot be created again.
fn assert_name_is_not_replaced(class: &str, arguments: PhpArray) -> Result {
    let form = create_name_form(class, classes::new(class, arguments), PhpArray::new())?;

    assert_exception(
        "Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException",
        submit(&form, arr!["name" => "Fabien"]),
    );
    Ok(())
}

#[test]
fn testDataWithStateOutsideTheConstructorIsNotReplaced() -> Result {
    assert_name_is_not_replaced(READONLY_ENTITY, list!["Bernhard"])
}

#[test]
fn testDataWithStatePromotedByAParentConstructorIsNotReplaced() -> Result {
    assert_name_is_not_replaced(READONLY_CHILD, list!["Bernhard", "abc"])
}

#[test]
fn testDataWithStateOutsideTheConstructorIsCreatedThroughTheConstructor() -> Result {
    let form = create_name_form(READONLY_ENTITY, Value::Null, arr!["by_reference" => false])?;

    submit(&form, arr!["name" => "Bernhard"])?;

    assert_object_equals(
        &classes::new(READONLY_ENTITY, list!["Bernhard"]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testReplacingDataWithWriteOnlyVirtualPromotedPropertyUsesDefaultValue() -> Result {
    let class = READONLY_WITH_WRITE_ONLY_VIRTUAL;
    let form = create_name_form(
        class,
        classes::new(class, list!["Bernhard", "initial"]),
        PhpArray::new(),
    )?;

    submit(&form, arr!["name" => "Fabien"])?;

    assert!(form.is_synchronized());
    assert_object_equals(&classes::new(class, list!["Fabien"]), &form.get_data()?);
    Ok(())
}

/// `createReadonlyWithOptionalArgumentsForm($data)`.
fn create_optional_arguments_form(data: Value) -> Result<FormRef> {
    let builder = builder(READONLY_WITH_OPTIONAL_ARGUMENTS, data)?;
    add(&builder, "reference", text_type::CLASS, PhpArray::new())?;
    add(
        &builder,
        "tags",
        collection_type::CLASS,
        arr!["allow_add" => true],
    )?;
    add(&builder, "name", text_type::CLASS, PhpArray::new())?;
    builder.get_form()
}

/// `new ReadonlyWithOptionalArguments($reference, new \ArrayObject($tags), $name)`.
fn with_optional_arguments(reference: &str, tags: PhpArray, name: &str) -> Value {
    classes::new(
        READONLY_WITH_OPTIONAL_ARGUMENTS,
        list![reference, tags, name],
    )
}

#[test]
fn testMutatorsOfOptionalArgumentsAreCalled() -> Result {
    let form = create_optional_arguments_form(Value::Null)?;

    submit(
        &form,
        arr!["reference" => "A1", "tags" => list!["a", "b"], "name" => "bernhard"],
    )?;

    assert_object_equals(
        &with_optional_arguments("A1", list!["a", "b"], "BERNHARD"),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testMutatorsOfOptionalArgumentsAreCalledWhenTheDataIsReplaced() -> Result {
    let data = with_optional_arguments("A1", list!["a"], "BERNHARD");
    let form = create_optional_arguments_form(data.clone())?;

    submit(
        &form,
        arr!["reference" => "A2", "tags" => list!["a", "b"], "name" => "fabien"],
    )?;

    assert!(!data.identical(&form.get_data()?));
    assert_object_equals(
        &with_optional_arguments("A2", list!["a", "b"], "FABIEN"),
        &form.get_data()?,
    );
    Ok(())
}

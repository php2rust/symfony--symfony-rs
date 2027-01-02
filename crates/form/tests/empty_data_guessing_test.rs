//! Port of EmptyDataGuessingTest.php.
//!
//! Upstream: symfony/form Tests/EmptyDataGuessingTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    checkbox_type, collection_type, form_type, integer_type, text_type,
};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use php2rs_rustfony_form::guess::{HIGH_CONFIDENCE, TypeGuess, ValueGuess};
use php2rs_rustfony_form::{FormRef, form_events, forms};
use rstest::rstest;
use symfony_options_resolver::OptionsResolver;
use symfony_property_access::PropertyPath;

use crate::common::assert_exception;
use crate::fixtures::classes::{
    self, PRIVATE_READONLY_CHILD, READONLY_PERSON, TYPED_PROPERTIES, WRITE_TARGET_TYPED_PROPERTIES,
    assert_object_equals,
};

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// The guesser of the test, with `$typeGuesses`.
#[derive(Default)]
struct TestGuesser {
    type_guesses: Mutex<Vec<(String, Arc<TypeGuess>)>>,
}

impl FormTypeGuesserInterface for TestGuesser {
    fn guess_type(&self, _: &str, property: &str) -> Result<Option<Arc<TypeGuess>>> {
        let guesses = self
            .type_guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(guesses
            .iter()
            .find(|(name, _)| name == property)
            .map(|(_, guess)| Arc::clone(guess)))
    }

    fn guess_required(&self, _: &str, _: &str) -> Result<Option<Arc<ValueGuess>>> {
        Ok(None)
    }

    fn guess_max_length(&self, _: &str, _: &str) -> Result<Option<Arc<ValueGuess>>> {
        Ok(None)
    }

    fn guess_pattern(&self, _: &str, _: &str) -> Result<Option<Arc<ValueGuess>>> {
        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The state of a test: `$this->factory` and the guesser it uses.
struct Test {
    factory: FormFactoryRef,
    guesser: Arc<TestGuesser>,
}

fn set_up() -> Test {
    let guesser = Arc::new(TestGuesser::default());
    let factory = forms::create_form_factory_builder()
        .add_type_guesser(Arc::clone(&guesser) as _)
        .get_form_factory();
    Test { factory, guesser }
}

impl Test {
    /// `createForm($data, $property, $type, $options)`.
    fn create_form(
        &self,
        data: &Value,
        property: &str,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormRef> {
        let class = data.as_object().expect("an object").class().to_owned();
        let builder = self.factory.create_builder(
            form_type::CLASS,
            Value::Null,
            arr!["data_class" => class, "data" => data.clone()],
        )?;
        builder.add(BuilderChild::from(property), type_, options)?;
        builder.get_form()
    }

    /// `createForm($data, $property)`.
    fn create(&self, data: &Value, property: &str) -> Result<FormRef> {
        self.create_form(data, property, None, PhpArray::new())
    }

    /// `$this->typeGuesses[$property] = new TypeGuess($type, [], Guess::HIGH_CONFIDENCE)`.
    fn guess(&self, property: &str, type_: &str) -> Result {
        let guess = TypeGuess::new(type_, PhpArray::new(), HIGH_CONFIDENCE)?;
        self.guesser
            .type_guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((property.to_owned(), Arc::new(guess)));
        Ok(())
    }

    /// `createBuilder(FormType::class, null, ['data_class' => $class])->add($property)->getForm()`.
    fn create_empty(&self, class: &str, property: &str) -> Result<FormRef> {
        classes::load();
        let builder = self.factory.create_builder(
            form_type::CLASS,
            Value::Null,
            arr!["data_class" => class],
        )?;
        builder.add(BuilderChild::from(property), None, PhpArray::new())?;
        builder.get_form()
    }
}

/// `new TypedProperties()`.
fn typed_properties() -> Value {
    classes::new(TYPED_PROPERTIES, PhpArray::new())
}

/// `new WriteTargetTypedProperties()`.
fn write_targets() -> Value {
    classes::new(WRITE_TARGET_TYPED_PROPERTIES, PhpArray::new())
}

/// `$form->get($name)->getConfig()->getEmptyData()`.
fn empty_data(form: &FormRef, name: &str) -> Result<Value> {
    Ok(form.get(name)?.get_config().get_empty_data())
}

/// `assertSame($expected, $form->get($name)->getConfig()->getEmptyData())`.
#[track_caller]
fn assert_guessed(expected: &Value, form: &FormRef, name: &str) -> Result {
    let empty_data = empty_data(form, name)?;
    assert!(
        expected.identical(&empty_data),
        "expected {expected:?}, got {empty_data:?}"
    );
    Ok(())
}

/// `assertInstanceOf(\Closure::class, $form->get($name)->getConfig()->getEmptyData())`.
#[track_caller]
fn assert_not_guessed(form: &FormRef, name: &str) -> Result {
    let empty_data = empty_data(form, name)?;
    assert!(
        Callable::from_value(&empty_data).is_some(),
        "{empty_data:?} is not a closure"
    );
    Ok(())
}

fn submit(form: &FormRef, data: PhpArray) -> Result {
    form.submit(Value::from(data), true)?;
    Ok(())
}

fn empty() -> Value {
    Value::from("")
}

#[test]
fn testSubmitEmptyStringOnNonNullableProperty() -> Result {
    let data = typed_properties();
    let form = set_up().create(&data, "name")?;

    submit(&form, arr!["name" => ""])?;

    assert_eq!(empty(), classes::get(&data, "name"));
    Ok(())
}

#[test]
fn testSubmitMissingFieldOnNonNullableProperty() -> Result {
    let data = typed_properties();
    let form = set_up().create(&data, "name")?;

    submit(&form, PhpArray::new())?;

    assert_eq!(empty(), classes::get(&data, "name"));
    Ok(())
}

/// The data provider `provideGuessedEmptyData`.
fn guessed_empty_data() -> [(&'static str, Value); 4] {
    [
        ("name", Value::from("")),
        ("age", Value::from("0")),
        ("height", Value::from("0")),
        ("active", Value::Bool(false)),
    ]
}

#[test]
fn testGuessedEmptyData() -> Result {
    for (property, expected) in guessed_empty_data() {
        let form = set_up().create(&typed_properties(), property)?;

        assert_guessed(&expected, &form, property)?;
    }
    Ok(())
}

/// The data provider `provideNotGuessedEmptyData`: a nullable property, a
/// nullable mutator, an array, `mixed` and a union.
const NOT_GUESSED: [&str; 5] = ["nickname", "slug", "tags", "extra", "identifier"];

#[test]
fn testNotGuessedEmptyData() -> Result {
    for property in NOT_GUESSED {
        let form = set_up().create(&typed_properties(), property)?;

        assert_not_guessed(&form, property)?;
    }
    Ok(())
}

#[test]
fn testExplicitEmptyDataWins() -> Result {
    let data = typed_properties();
    let form = set_up().create_form(&data, "name", None, arr!["empty_data" => "default"])?;

    submit(&form, arr!["name" => ""])?;

    assert_eq!(Value::from("default"), classes::get(&data, "name"));
    Ok(())
}

#[test]
fn testUnmappedFieldsAreNotGuessed() -> Result {
    let form = set_up().create_form(&typed_properties(), "name", None, arr!["mapped" => false])?;

    assert_not_guessed(&form, "name")
}

#[test]
fn testFieldsWithASimplePropertyPathAreGuessed() -> Result {
    let data = typed_properties();
    let form = set_up().create_form(&data, "publicName", None, arr!["property_path" => "name"])?;

    assert_guessed(&empty(), &form, "publicName")?;

    submit(&form, arr!["publicName" => ""])?;

    assert_eq!(empty(), classes::get(&data, "name"));
    Ok(())
}

/// `new PropertyPath($path)`.
fn property_path(path: &str) -> Value {
    match PropertyPath::new(path) {
        Ok(path) => Value::new_object(path),
        Err(error) => panic!("{path}: {error:?}"),
    }
}

#[test]
fn testAPropertyPathInstanceIsResolved() -> Result {
    let form = set_up().create_form(
        &typed_properties(),
        "publicName",
        None,
        arr!["property_path" => property_path("name")],
    )?;

    assert_guessed(&empty(), &form, "publicName")
}

#[test]
fn testFieldsWithAPropertyPathToANullablePropertyAreNotGuessed() -> Result {
    let form = set_up().create_form(
        &typed_properties(),
        "name",
        None,
        arr!["property_path" => "nickname"],
    )?;

    assert_not_guessed(&form, "name")
}

/// The data provider `provideCompositePropertyPaths`.
#[rstest]
#[case::nested(Value::from("name.length"))]
#[case::indexed(Value::from("name[length]"))]
#[case::index(Value::from("[name]"))]
#[case::nested_instance(property_path("name.length"))]
#[case::index_instance(property_path("[name]"))]
fn testFieldsWithACompositePropertyPathAreNotGuessed(#[case] path: Value) -> Result {
    classes::load();
    let builder = set_up().factory.create_builder(
        form_type::CLASS,
        Value::Null,
        arr!["data_class" => TYPED_PROPERTIES],
    )?;
    builder.add(
        BuilderChild::from("name"),
        None,
        arr!["property_path" => path],
    )?;

    assert_not_guessed(&builder.get_form()?, "name")
}

#[test]
fn testAnEmptyPropertyPathIsRejectedByThePropertyPathItself() {
    assert_exception(
        "Symfony\\Component\\PropertyAccess\\Exception\\InvalidPropertyPathException",
        set_up()
            .create_form(
                &typed_properties(),
                "name",
                None,
                arr!["property_path" => ""],
            )
            .map(|_| ()),
    );
}

#[test]
fn testUnmappedFieldsWithAPropertyPathAreNotGuessed() -> Result {
    let form = set_up().create_form(
        &typed_properties(),
        "publicName",
        None,
        arr!["mapped" => false, "property_path" => "name"],
    )?;

    assert_not_guessed(&form, "publicName")
}

#[test]
fn testExplicitlyTypedFieldsAreNotGuessed() -> Result {
    let form = set_up().create_form(
        &typed_properties(),
        "name",
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;

    assert_not_guessed(&form, "name")
}

#[test]
fn testGuessedIntegerTypeIsSubmittedAsZero() -> Result {
    let test = set_up();
    test.guess("age", integer_type::CLASS)?;
    let data = typed_properties();
    let form = test.create(&data, "age")?;

    submit(&form, arr!["age" => ""])?;

    assert!(form.is_synchronized());
    assert_eq!(Value::Int(0), classes::get(&data, "age"));
    Ok(())
}

#[test]
fn testUncheckedCheckboxKeepsReturningFalse() -> Result {
    let test = set_up();
    test.guess("active", checkbox_type::CLASS)?;
    let data = typed_properties();
    classes::set(&data, "active", true);
    let form = test.create(&data, "active")?;

    submit(&form, PhpArray::new())?;

    assert!(form.is_synchronized());
    assert_eq!(Value::Bool(false), classes::get(&data, "active"));
    Ok(())
}

#[test]
fn testConstructorArgumentIsNotAWriteTarget() -> Result {
    let data = write_targets();
    let form = set_up().create(&data, "qty")?;

    submit(&form, arr!["qty" => ""])?;

    assert!(form.is_synchronized());
    assert!(classes::get(&data, "qty").is_null());
    Ok(())
}

#[test]
fn testPromotedReadonlyPropertyIsWrittenThroughTheConstructor() -> Result {
    let form = set_up().create_empty(READONLY_PERSON, "name")?;

    assert_guessed(&empty(), &form, "name")?;

    submit(&form, arr!["name" => ""])?;

    assert_object_equals(&classes::new(READONLY_PERSON, list![""]), &form.get_data()?);
    Ok(())
}

#[test]
fn testPrivatePromotedReadonlyPropertyOfAParentClassIsWrittenThroughTheConstructor() -> Result {
    let form = set_up().create_empty(PRIVATE_READONLY_CHILD, "code")?;

    assert_guessed(&empty(), &form, "code")?;

    submit(&form, arr!["code" => ""])?;

    assert_object_equals(
        &classes::new(PRIVATE_READONLY_CHILD, list![""]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testAccessorIsNotAWriteTarget() -> Result {
    let data = write_targets();
    classes::set(&data, "name", "foo");
    let form = set_up().create(&data, "name")?;

    submit(&form, arr!["name" => ""])?;

    assert!(classes::get(&data, "name").is_null());
    Ok(())
}

#[test]
fn testMutatorWinsOverProperty() -> Result {
    let data = write_targets();
    let form = set_up().create(&data, "label")?;

    assert_not_guessed(&form, "label")?;

    classes::set(&data, "label", "foo");
    submit(&form, arr!["label" => ""])?;

    assert_eq!(empty(), classes::get(&data, "label"));
    Ok(())
}

#[test]
fn testMutatorOfANullablePropertyIsGuessed() -> Result {
    let data = write_targets();
    let form = set_up().create(&data, "title")?;

    assert_guessed(&empty(), &form, "title")?;

    submit(&form, arr!["title" => ""])?;

    assert_eq!(empty(), classes::call(&data, "getTitle"));
    Ok(())
}

#[test]
fn testSetHookIsTheWriteTarget() -> Result {
    let data = write_targets();
    let form = set_up().create(&data, "comment")?;

    assert_not_guessed(&form, "comment")?;

    submit(&form, arr!["comment" => ""])?;

    assert_eq!(Value::from("none"), classes::get(&data, "comment"));
    Ok(())
}

/// The data provider `provideNonPublicWriteTargets`.
#[rstest]
#[case::private_set_property("slug")]
#[case::protected_set_property("tone")]
#[case::readonly_property("ref")]
#[case::virtual_property_without_a_set_hook("alias")]
#[case::non_public_mutator("thing")]
fn testNonPublicWriteTargetsAreNotGuessed(#[case] property: &str) -> Result {
    let form = set_up().create(&write_targets(), property)?;

    assert_not_guessed(&form, property)
}

#[test]
fn testPublicWriteTargetIsStillGuessed() -> Result {
    let data = write_targets();
    let form = set_up().create(&data, "heading")?;

    assert_guessed(&empty(), &form, "heading")?;

    submit(&form, arr!["heading" => ""])?;

    assert_eq!(empty(), classes::get(&data, "heading"));
    Ok(())
}

#[test]
fn testTheGuessIsTheSameOnEveryBuild() -> Result {
    for (property, expected) in guessed_empty_data() {
        let test = set_up();
        let first = test.create(&typed_properties(), property)?;
        let second = test.create(&typed_properties(), property)?;

        assert_guessed(&expected, &first, property)?;
        assert_guessed(&expected, &second, property)?;
    }
    Ok(())
}

#[test]
fn testTheAbsenceOfAGuessIsTheSameOnEveryBuild() -> Result {
    for property in NOT_GUESSED {
        let test = set_up();
        let first = test.create(&typed_properties(), property)?;
        let second = test.create(&typed_properties(), property)?;

        assert_not_guessed(&first, property)?;
        assert_not_guessed(&second, property)?;
    }
    Ok(())
}

#[test]
fn testTheGuessOfOneClassIsNotReusedForAnother() -> Result {
    let test = set_up();
    let guessed = test.create(&typed_properties(), "name")?;
    let not_guessed = test.create(&write_targets(), "name")?;

    assert_guessed(&empty(), &guessed, "name")?;
    assert_not_guessed(&not_guessed, "name")
}

#[test]
fn testTheAbsenceOfAGuessInOneClassIsNotReusedForAnother() -> Result {
    let test = set_up();
    let not_guessed = test.create(&write_targets(), "name")?;
    let guessed = test.create(&typed_properties(), "name")?;

    assert_not_guessed(&not_guessed, "name")?;
    assert_guessed(&empty(), &guessed, "name")
}

#[rstest]
#[case::empty_fields(arr!["name" => "", "age" => ""], Value::Null)]
#[case::missing_fields(PhpArray::new(), Value::Null)]
#[case::zero(arr!["name" => "", "age" => "0"], Value::Int(0))]
#[case::another_field(arr!["name" => "foo", "age" => ""], Value::Int(0))]
fn testOptionalFormLeftEmptyHasNoData(
    #[case] submitted_data: PhpArray,
    #[case] expected_age: Value,
) -> Result {
    classes::load();
    let test = set_up();
    test.guess("age", integer_type::CLASS)?;

    let builder = test
        .factory
        .create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    let person = builder.create(
        "person",
        Some(form_type::CLASS),
        arr!["data_class" => TYPED_PROPERTIES, "required" => false],
    )?;
    person.add(BuilderChild::from("name"), None, PhpArray::new())?;
    person.add(BuilderChild::from("age"), None, PhpArray::new())?;
    builder.add(BuilderChild::Builder(person), None, PhpArray::new())?;
    let form = builder.get_form()?;

    submit(&form, arr!["person" => submitted_data])?;

    let data = form.get("person")?.get_data()?;
    let age = if data.is_null() {
        Value::Null
    } else {
        classes::get(&data, "age")
    };
    assert_eq!(expected_age, age);
    Ok(())
}

/// `TypedPropertiesType`.
struct TypedPropertiesType;

impl TypedPropertiesType {
    const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\TypedPropertiesType";
}

impl FormTypeInterface for TypedPropertiesType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(BuilderChild::from("name"), None, PhpArray::new())?;
        builder.add(BuilderChild::from("age"), None, PhpArray::new())?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([("data_class", Value::from(TYPED_PROPERTIES))])
            .expect("a default");
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testCollectionEntriesLeftEmptyAreDeleted() -> Result {
    classes::load();
    register_type(TypedPropertiesType::CLASS, || Arc::new(TypedPropertiesType));
    let test = set_up();
    test.guess("age", integer_type::CLASS)?;

    let form = test.factory.create(
        collection_type::CLASS,
        Value::Null,
        arr![
            "entry_type" => TypedPropertiesType::CLASS,
            "entry_options" => arr!["required" => false],
            "allow_add" => true,
            "delete_empty" => true,
        ],
    )?;

    submit(
        &form,
        list![
            arr!["name" => "foo", "age" => "1"],
            arr!["name" => "", "age" => ""],
        ],
    )?;

    assert_eq!(Some(1), form.get_data()?.as_array().map(PhpArray::len));
    Ok(())
}

#[test]
fn testDataSetByAListenerIsNotEmpty() -> Result {
    classes::load();
    let builder = set_up().factory.create_builder(
        form_type::CLASS,
        Value::Null,
        arr!["data_class" => TYPED_PROPERTIES],
    )?;
    builder.add(BuilderChild::from("age"), None, PhpArray::new())?;
    builder.get("age")?.add_event_listener(
        form_events::SUBMIT,
        listener(|event| event.set_data(Value::Int(18))),
        0,
    )?;

    let form = builder.get_form()?;
    submit(&form, arr!["age" => ""])?;

    assert!(!form.get("age")?.is_empty()?);
    Ok(())
}

#[test]
fn testEmptyNumberKeepsTheNullOfANullableProperty() -> Result {
    let test = set_up();
    test.guess("stock", integer_type::CLASS)?;

    let data = write_targets();
    let form = test.create(&data, "stock")?;

    submit(&form, arr!["stock" => ""])?;

    assert!(form.is_synchronized());
    assert!(form.get("stock")?.get_data()?.is_null());
    assert!(classes::call(&data, "getStock").is_null());
    Ok(())
}

#[test]
fn testEmptyNumberKeepsTheNullOfANullablePropertyOfANewObject() -> Result {
    let test = set_up();
    test.guess("stock", integer_type::CLASS)?;

    let form = test.create_empty(WRITE_TARGET_TYPED_PROPERTIES, "stock")?;

    submit(&form, arr!["stock" => ""])?;

    assert!(form.is_synchronized());
    assert!(classes::call(&form.get_data()?, "getStock").is_null());
    Ok(())
}

#[test]
fn testEmptyNumberReplacesTheValueOfANullablePropertyWithZero() -> Result {
    let test = set_up();
    test.guess("stock", integer_type::CLASS)?;

    let data = write_targets();
    data.as_object()
        .and_then(|object| object.call_method("setStock", &[Value::Int(5)]))
        .expect("setStock()")
        .map_err(Error::php)?;
    let form = test.create(&data, "stock")?;

    submit(&form, arr!["stock" => ""])?;

    assert!(form.is_synchronized());
    assert_eq!(Value::Int(0), classes::call(&data, "getStock"));
    Ok(())
}

//! Port of Extension/Validator/Constraints/FormValidatorFunctionalTest.php
//! and the classes of that file (`Foo`, `FooType`, `Review`, `ReviewType`,
//! `Customer`, `CustomerType`).
//!
//! Not ported yet: `testSubmitFormChoiceInvalid` (it needs `DateType`).
//!
//! Upstream: symfony/form Tests/Extension/Validator/Constraints/FormValidatorFunctionalTest.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility, engine,
};
use php2rs_compatibility_tools::value::spl::SplObjectStorage;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    collection_type, date_type, form_type, integer_type, text_type,
};
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_error::{FormError, FormErrorRef};
use php2rs_rustfony_form::form_error_iterator::FormErrorIterator;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{Child, FormRef, form_object};
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use rstest::rstest;
use symfony_options_resolver::OptionsResolver;
use symfony_php_classes::{Body, This, UserClass};
use symfony_type_info::class_table;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ConstraintViolationList;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use symfony_validator::constraints::composite::Nested;
use symfony_validator::constraints::count::{Count, CountOptions};
use symfony_validator::constraints::expression::{Expression, ExpressionOptions, ExpressionSource};
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::constraints::length::{Length, LengthOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::valid::Valid;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use symfony_validator::mapping::loader::static_method_loader::{self, StaticMethodLoader};
use symfony_validator::validation;
use symfony_validator::validator::recursive_validator::RecursiveValidator;
use symfony_validator::validator::{ConstraintObject, ValidatorInterface};

use crate::fixtures::classes;

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// The namespace of the test file's classes.
macro_rules! test_class {
    ($class:literal) => {
        concat!(
            "Symfony\\Component\\Form\\Tests\\Extension\\Validator\\Constraints\\",
            $class
        )
    };
}

const FOO: &str = test_class!("Foo");
const REVIEW: &str = test_class!("Review");
const CUSTOMER: &str = test_class!("Customer");
const PROFILE: &str = test_class!("Profile");
const PERSON: &str = test_class!("Person");

/// A class of public properties with a static `loadValidatorMetadata()`.
fn entity_class(class: &str, properties: &[&str]) -> ClassInfo {
    let mut load = MethodInfo::new("loadValidatorMetadata");
    load.binding = Binding::Static;
    properties
        .iter()
        .fold(ClassInfo::new(class), |info, property| {
            info.property(PropertyInfo::new(property))
        })
        .method(load)
}

static FOO_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| entity_class(FOO, &["bar", "baz"]));
static REVIEW_CLASS: LazyLock<ClassInfo> =
    LazyLock::new(|| entity_class(REVIEW, &["rating", "title", "author"]));
static CUSTOMER_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| entity_class(CUSTOMER, &["email"]));

static PROFILE_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| entity_class(PROFILE, &["person"]));
static PERSON_CLASS: LazyLock<ClassInfo> =
    LazyLock::new(|| entity_class(PERSON, &["name", "homeAddress", "officeAddress"]));

/// An object of one of the data classes: public properties only.
#[derive(Debug)]
struct Entity {
    info: &'static ClassInfo,
    store: PropertyStore,
}

impl Entity {
    fn object(info: &'static ClassInfo) -> Value {
        Value::new_object(Self {
            info,
            store: PropertyStore::new(info),
        })
    }
}

impl PhpObject for Entity {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `new NotBlank()`.
fn not_blank() -> ConstraintRef {
    not_blank_in(Common::default())
}

/// `new NotBlank(groups: $groups)`.
fn not_blank_in(common: Common) -> ConstraintRef {
    Arc::new(NotBlank::new(NotBlankOptions {
        common,
        ..NotBlankOptions::default()
    }))
}

/// `groups: $groups`.
fn in_groups(groups: &[&str]) -> Common {
    Common {
        groups: Some(groups.iter().map(|group| (*group).to_owned()).collect()),
        ..Common::default()
    }
}

/// `new Length(...)`.
fn length(options: LengthOptions) -> ConstraintRef {
    Arc::new(Length::new(options).unwrap_or_else(|e| panic!("{e}")))
}

/// Declares the classes of the test file: the data classes (for
/// `new $class()`, reflection and their static loaders) and the types.
fn declare_classes() {
    for info in [
        &*FOO_CLASS,
        &*REVIEW_CLASS,
        &*CUSTOMER_CLASS,
        &*PROFILE_CLASS,
        &*PERSON_CLASS,
    ] {
        if class_table::get(&info.name).is_none() {
            class_table::declare_class(info.clone());
        }
    }
    php2rs_rustfony_form::php::register_class(FOO, || Entity::object(&FOO_CLASS));
    php2rs_rustfony_form::php::register_class(REVIEW, || Entity::object(&REVIEW_CLASS));
    php2rs_rustfony_form::php::register_class(CUSTOMER, || Entity::object(&CUSTOMER_CLASS));
    php2rs_rustfony_form::php::register_class(PROFILE, || Entity::object(&PROFILE_CLASS));
    php2rs_rustfony_form::php::register_class(PERSON, || Entity::object(&PERSON_CLASS));
    static_method_loader::register(PROFILE, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("person", Arc::new(Valid::default()))?;
        Ok(())
    });
    static_method_loader::register(PERSON, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("homeAddress", not_blank())?;
        metadata.add_property_constraint("officeAddress", not_blank())?;
        Ok(())
    });
    static_method_loader::register(FOO, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("bar", not_blank())?;
        Ok(())
    });
    static_method_loader::register(REVIEW, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("title", not_blank())?;
        metadata.add_property_constraint("rating", not_blank())?;
        Ok(())
    });
    static_method_loader::register(CUSTOMER, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("email", not_blank())?;
        Ok(())
    });
    register_type(FooType::CLASS, || Arc::new(FooType));
    register_type(CustomerType::CLASS, || Arc::new(CustomerType));
    register_type(ReviewType::CLASS, || Arc::new(ReviewType));
}

/// An options resolver error, as a form error.
fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `$resolver->setDefault('data_class', $class)`.
fn data_class_default(resolver: &OptionsResolver, class: &str) -> Result<(), Error> {
    resolver
        .set_defaults([("data_class", Value::from(class))])
        .map(drop)
        .map_err(|e| resolver_error(&e))
}

/// `FooType`: `bar`, and `baz` with a `NotBlank` constraint.
#[derive(Debug)]
struct FooType;

impl FooType {
    const CLASS: &'static str = test_class!("FooType");
}

impl FormTypeInterface for FooType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(BuilderChild::from("bar"), None, PhpArray::new())?;
        builder.add(
            BuilderChild::from("baz"),
            None,
            options(vec![(
                "constraints",
                ConstraintObject::list(&[not_blank()]),
            )]),
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        data_class_default(resolver, FOO)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ReviewType`: `rating` (an integer), `title` and `author` (a
/// customer), both cascaded with `Valid`.
#[derive(Debug)]
struct ReviewType;

impl ReviewType {
    const CLASS: &'static str = test_class!("ReviewType");
}

impl FormTypeInterface for ReviewType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let valid = || {
            options(vec![(
                "constraints",
                ConstraintObject::list(&[Arc::new(Valid::default())]),
            )])
        };
        builder.add(
            BuilderChild::from("rating"),
            Some(integer_type::CLASS),
            valid(),
        )?;
        builder.add(BuilderChild::from("title"), None, PhpArray::new())?;
        builder.add(
            BuilderChild::from("author"),
            Some(CustomerType::CLASS),
            valid(),
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        data_class_default(resolver, REVIEW)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `CustomerType`: `email`.
#[derive(Debug)]
struct CustomerType;

impl CustomerType {
    const CLASS: &'static str = test_class!("CustomerType");
}

impl FormTypeInterface for CustomerType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(BuilderChild::from("email"), None, PhpArray::new())?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        data_class_default(resolver, CUSTOMER)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The state of one test (`setUp()`).
struct Test {
    validator: Arc<RecursiveValidator>,
    form_factory: FormFactoryRef,
}

fn set_up() -> Result<Test> {
    declare_classes();
    let metadata_factory: Arc<dyn MetadataFactoryInterface> =
        Arc::new(LazyLoadingMetadataFactory::new(Some(Arc::new(
            StaticMethodLoader::new("loadValidatorMetadata"),
        ))));
    let mut builder = validation::create_validator_builder();
    builder.set_metadata_factory(metadata_factory)?;
    let validator = builder.get_validator();
    let extension = validator_extension(validator.clone(), None, None, None)?;
    let form_factory: FormFactoryRef = FormFactoryBuilder::new(false)
        .add_extension(Arc::new(extension))
        .get_form_factory();
    Ok(Test {
        validator,
        form_factory,
    })
}

impl Test {
    /// `$this->formFactory->create($type, null, $options)`.
    fn create(&self, type_: &str, options: PhpArray) -> Result<FormRef> {
        Ok(self.form_factory.create(type_, Value::Null, options)?)
    }

    /// `$this->validator->validate($form)`.
    fn validate(&self, form: &FormRef) -> Result<ConstraintViolationList> {
        Ok(self.validator.validate(&form_object(form), None, None)?)
    }
}

/// `$options` from `(key, value)` pairs.
fn options(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(key, value);
    }
    options
}

/// `['validation_groups' => new GroupSequence($groups)]`.
fn group_sequence(groups: &[&str]) -> PhpArray {
    options(vec![(
        "validation_groups",
        Value::new_object(GroupSequence::new(groups.iter().copied())),
    )])
}

/// `$form->add($name, $type, $options)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the callers build the options in place, as PHP array literals"
)]
fn add(form: &FormRef, name: &str, type_: Option<&str>, options: PhpArray) -> Result {
    form.add(Child::Name(name.to_owned()), type_, &options)?;
    Ok(())
}

/// `['constraints' => $constraints]`.
fn constraints(constraints: &[ConstraintRef]) -> PhpArray {
    options(vec![("constraints", ConstraintObject::list(constraints))])
}

/// `$violations[$i]`: message and property path.
#[track_caller]
fn assert_violation(violations: &ConstraintViolationList, i: i64, message: &str, path: &str) {
    let violation = violations.get(i).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        message,
        violation.get_message().to_php_string().to_string_lossy()
    );
    assert_eq!(path, violation.get_property_path());
}

/// `assertInstanceOf(Length::class, $errors[$i]->getCause()->getConstraint())`.
#[track_caller]
fn assert_length_cause(errors: &FormErrorIterator, i: usize) {
    let violation = errors
        .offset_get(i)
        .ok()
        .and_then(|item| item.error().cloned())
        .and_then(|error| ViolationObject::of(error.get_cause()))
        .unwrap_or_else(|| panic!("error {i} has no violation"));
    assert!(
        violation
            .get_constraint()
            .is_some_and(|constraint| constraint.downcast_ref::<Length>().is_some())
    );
}

/// `$form->get($name)->getErrors()`, counted.
fn error_count(form: &FormRef) -> Result<usize> {
    Ok(form.get_errors(false, true)?.count())
}

#[test]
fn testDataConstraintsInvalidateFormEvenIfFieldIsNotSubmitted() -> Result {
    let t = set_up()?;
    let form = t.create(FooType::CLASS, PhpArray::new())?;
    form.submit(Value::Array(arr! { "baz" => "foobar" }), false)?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert!(!form.get("bar")?.is_submitted());
    assert_eq!(1, error_count(&form.get("bar")?)?);
    Ok(())
}

#[test]
fn testFieldConstraintsDoNotInvalidateFormIfFieldIsNotSubmitted() -> Result {
    let t = set_up()?;
    let form = t.create(FooType::CLASS, PhpArray::new())?;
    form.submit(Value::Array(arr! { "bar" => "foobar" }), false)?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testFieldConstraintsInvalidateFormIfFieldIsSubmitted() -> Result {
    let t = set_up()?;
    let form = t.create(FooType::CLASS, PhpArray::new())?;
    form.submit(Value::Array(arr! { "bar" => "foobar", "baz" => "" }), false)?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert!(form.get("bar")?.is_submitted());
    assert!(form.get("bar")?.is_valid()?);
    assert!(form.get("baz")?.is_submitted());
    assert!(!form.get("baz")?.is_valid()?);
    Ok(())
}

#[test]
fn testNonCompositeConstraintValidatedOnce() -> Result {
    let t = set_up()?;
    let form = t.create(
        text_type::CLASS,
        options(vec![
            (
                "constraints",
                ConstraintObject::list(&[not_blank_in(in_groups(&["foo", "bar"]))]),
            ),
            ("validation_groups", Value::Array(list!["foo", "bar"])),
        ]),
    )?;
    form.submit(Value::from(""), true)?;

    let violations = t.validate(&form)?;

    assert_eq!(1, violations.count());
    assert_violation(&violations, 0, "This value should not be blank.", "data");
    Ok(())
}

/// `new Collection(['field1' => NotBlank(groups: ['field1']), 'field2' => ...])`.
fn field_collection() -> ConstraintRef {
    let field = |name: &str| {
        (
            Key::from(name),
            Field::One(Nested::Constraint(not_blank_in(in_groups(&[name])))),
        )
    };
    Arc::new(
        Collection::new(
            Some(vec![field("field1"), field("field2")]),
            CollectionOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{e}")),
    )
}

/// The form of the two `testCompositeConstraintValidatedIn*()` tests.
fn composite_form(t: &Test, validation_groups: Value) -> Result<FormRef> {
    let form = t.create(
        form_type::CLASS,
        options(vec![
            ("constraints", ConstraintObject::list(&[field_collection()])),
            ("validation_groups", validation_groups),
        ]),
    )?;
    add(&form, "field1", None, PhpArray::new())?;
    add(&form, "field2", None, PhpArray::new())?;
    form.submit(Value::Array(arr! { "field1" => "", "field2" => "" }), true)?;
    Ok(form)
}

#[test]
fn testCompositeConstraintValidatedInEachGroup() -> Result {
    let t = set_up()?;
    let form = composite_form(&t, Value::Array(list!["field1", "field2"]))?;

    let violations = t.validate(&form)?;

    assert_eq!(2, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "data[field1]",
    );
    assert_violation(
        &violations,
        1,
        "This value should not be blank.",
        "data[field2]",
    );
    Ok(())
}

#[test]
fn testCompositeConstraintValidatedInSequence() -> Result {
    let t = set_up()?;
    let form = composite_form(
        &t,
        Value::new_object(GroupSequence::new(["field1", "field2"])),
    )?;

    let violations = t.validate(&form)?;

    assert_eq!(1, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "data[field1]",
    );
    Ok(())
}

#[test]
fn testFieldsValidateInSequence() -> Result {
    let t = set_up()?;
    let form = t.create(form_type::CLASS, group_sequence(&["group1", "group2"]))?;
    add(
        &form,
        "foo",
        Some(text_type::CLASS),
        constraints(&[length(LengthOptions {
            min: Some(10),
            common: in_groups(&["group1"]),
            ..LengthOptions::default()
        })]),
    )?;
    add(
        &form,
        "bar",
        Some(text_type::CLASS),
        constraints(&[not_blank_in(in_groups(&["group2"]))]),
    )?;

    form.submit(
        Value::Array(arr! { "foo" => "invalid", "bar" => Value::Null }),
        true,
    )?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(1, errors.count());
    assert_length_cause(&errors, 0);
    Ok(())
}

#[test]
fn testFieldsValidateInSequenceWithNestedGroupsArray() -> Result {
    let t = set_up()?;
    let sequence = GroupSequence::new(vec![
        symfony_validator::constraints::group_sequence::Step::Groups(vec![
            "group1".to_owned(),
            "group2".to_owned(),
        ]),
        symfony_validator::constraints::group_sequence::Step::Group("group3".to_owned()),
    ]);
    let form = t.create(
        form_type::CLASS,
        options(vec![("validation_groups", Value::new_object(sequence))]),
    )?;
    let min_10 = |group: &str| {
        length(LengthOptions {
            min: Some(10),
            common: in_groups(&[group]),
            ..LengthOptions::default()
        })
    };
    add(
        &form,
        "foo",
        Some(text_type::CLASS),
        constraints(&[min_10("group1")]),
    )?;
    add(
        &form,
        "bar",
        Some(text_type::CLASS),
        constraints(&[min_10("group2")]),
    )?;
    add(
        &form,
        "baz",
        Some(text_type::CLASS),
        constraints(&[not_blank_in(in_groups(&["group3"]))]),
    )?;

    form.submit(
        Value::Array(arr! { "foo" => "invalid", "bar" => "invalid", "baz" => Value::Null }),
        true,
    )?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(2, errors.count());
    assert_length_cause(&errors, 0);
    assert_length_cause(&errors, 1);
    Ok(())
}

/// `[new NotBlank(groups: ['group1']), new Length(groups: ['group2'], max: 3)]`.
fn not_blank_then_max_3() -> PhpArray {
    constraints(&[
        not_blank_in(in_groups(&["group1"])),
        length(LengthOptions {
            max: Some(3),
            common: in_groups(&["group2"]),
            ..LengthOptions::default()
        }),
    ])
}

#[test]
fn testConstraintsInDifferentGroupsOnSingleField() -> Result {
    let t = set_up()?;
    let form = t.create(form_type::CLASS, group_sequence(&["group1", "group2"]))?;
    add(&form, "foo", Some(text_type::CLASS), not_blank_then_max_3())?;
    form.submit(Value::Array(arr! { "foo" => "test@example.com" }), true)?;

    let errors = form.get_errors(true, true)?;

    assert!(!form.is_valid()?);
    assert_eq!(1, errors.count());
    assert_length_cause(&errors, 0);
    Ok(())
}

#[test]
fn testConstraintsInDifferentGroupsOnSingleFieldWithAdditionalFieldThatHasNoConstraintsAddedBeforeTheFieldWithConstraints()
-> Result {
    let t = set_up()?;
    let form = t.create(form_type::CLASS, group_sequence(&["group1", "group2"]))?;
    add(&form, "bar", None, PhpArray::new())?;
    add(&form, "foo", Some(text_type::CLASS), not_blank_then_max_3())?;
    form.submit(Value::Array(arr! { "foo" => "test@example.com" }), true)?;

    let errors = form.get_errors(true, true)?;

    assert!(!form.is_valid()?);
    assert_eq!(1, errors.count());
    assert_length_cause(&errors, 0);
    Ok(())
}

/// The form of the `testCascadeValidationToChildFormsUsingPropertyPaths*()`
/// tests.
fn property_path_form(t: &Test, validation_groups: Value) -> Result<FormRef> {
    let form = t.create(
        form_type::CLASS,
        options(vec![("validation_groups", validation_groups)]),
    )?;
    let field = |group: &str, path: &str| {
        let mut options = constraints(&[not_blank_in(in_groups(&[group]))]);
        options.insert("property_path", Value::from(path));
        options
    };
    add(&form, "field1", None, field("group1", "[foo]"))?;
    add(&form, "field2", None, field("group2", "[bar]"))?;

    form.submit(Value::Array(arr! { "field1" => "", "field2" => "" }), true)?;
    Ok(form)
}

#[test]
fn testCascadeValidationToChildFormsUsingPropertyPaths() -> Result {
    let t = set_up()?;
    let form = property_path_form(&t, Value::Array(list!["group1", "group2"]))?;

    let violations = t.validate(&form)?;

    assert_eq!(2, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "children[field1].data",
    );
    assert_violation(
        &violations,
        1,
        "This value should not be blank.",
        "children[field2].data",
    );
    Ok(())
}

/// `$form->getErrors($deep)->current()`.
fn first_error(form: &FormRef, deep: bool) -> Result<FormErrorRef> {
    let errors = form.get_errors(deep, true)?;
    let first = errors.iter().find_map(|item| item.error().cloned());
    Ok(first.ok_or("the form has no error")?)
}

/// `$error->getCause()->getPropertyPath()`.
fn cause_path(error: &FormError) -> Option<String> {
    ViolationObject::of(error.get_cause()).map(|cause| cause.get_property_path().to_owned())
}

/// `$form->getErrors(true)`, counted.
fn deep_error_count(form: &FormRef) -> Result<usize> {
    Ok(form.get_errors(true, true)?.count())
}

#[rstest]
fn testFieldConstraintsStayInTheirCollectionWithSharedPropertyPaths(
    #[values(["public", "private"], ["private", "public"])] names: [&str; 2],
) -> Result {
    assert_field_constraint_stays_in_its_collection(names, false)
}

#[rstest]
fn testFieldConstraintsStayInTheirCollectionWithSharedPropertyPathsAndErrorBubbling(
    #[values(["public", "private"], ["private", "public"])] names: [&str; 2],
) -> Result {
    assert_field_constraint_stays_in_its_collection(names, true)
}

fn assert_field_constraint_stays_in_its_collection(
    names: [&str; 2],
    error_bubbling: bool,
) -> Result {
    let t = set_up()?;
    let data = Value::Array(arr! { "employees" => PhpArray::list([Value::from("")]) });
    let form = t
        .form_factory
        .create(form_type::CLASS, data, PhpArray::new())?;

    for name in names {
        let mut entry_options = if name == "public" {
            constraints(&[not_blank()])
        } else {
            constraints(&[])
        };
        entry_options.insert("error_bubbling", Value::Bool(error_bubbling));
        add(
            &form,
            name,
            Some(collection_type::CLASS),
            options(vec![
                ("property_path", Value::from("[employees]")),
                ("entry_type", Value::from(text_type::CLASS)),
                ("entry_options", Value::Array(entry_options)),
                ("error_bubbling", Value::Bool(false)),
            ]),
        )?;
    }

    form.submit(
        Value::Array(arr! {
            "public" => PhpArray::list([Value::from("")]),
            "private" => PhpArray::list([Value::from("175")]),
        }),
        true,
    )?;

    let public = form.get("public")?;
    let private = form.get("private")?;
    assert!(!form.is_valid()?);
    assert!(!public.is_valid()?);
    assert!(private.is_valid()?);
    assert_eq!(1, deep_error_count(&public)?);
    assert_eq!(0, deep_error_count(&private)?);
    let error = first_error(&public, true)?;
    let origin = error.get_origin().ok_or("the error has no origin")?;
    assert!(Arc::ptr_eq(&public.get("0")?, &origin));
    assert_eq!(
        Some("children[public].children[0].data"),
        cause_path(&error).as_deref()
    );

    let shown_on = if error_bubbling {
        public
    } else {
        public.get("0")?
    };
    assert!(Arc::ptr_eq(&error, &first_error(&shown_on, false)?));
    Ok(())
}

#[test]
fn testTransformationErrorsStayOnTheirOriginatingFieldWithSharedPropertyPaths() -> Result {
    let t = set_up()?;
    let form = t.create(form_type::CLASS, PhpArray::new())?;
    for name in ["first", "second"] {
        add(
            &form,
            name,
            Some(integer_type::CLASS),
            options(vec![("property_path", Value::from("[value]"))]),
        )?;
    }

    form.submit(
        Value::Array(arr! { "first" => "invalid", "second" => "175" }),
        true,
    )?;

    let first = form.get("first")?;
    let second = form.get("second")?;
    assert!(!form.is_valid()?);
    assert!(!first.is_synchronized());
    assert!(second.is_synchronized());
    assert!(second.is_valid()?);
    assert_eq!(1, error_count(&first)?);
    assert_eq!(0, error_count(&second)?);
    assert_eq!(1, deep_error_count(&form)?);
    let origin = first_error(&first, false)?
        .get_origin()
        .ok_or("the error has no origin")?;
    assert!(Arc::ptr_eq(&first, &origin));
    Ok(())
}

#[rstest]
#[case::in_order([("withStreet", "street"), ("withZip", "zip")])]
#[case::reversed([("withZip", "zip"), ("withStreet", "street")])]
fn testDataConstraintsReachTheSubFormHavingTheFieldWithSharedPropertyPaths(
    #[case] fields: [(&str, &str); 2],
) -> Result {
    let t = set_up()?;
    let street = Collection::new(
        Some(vec![("street".into(), Field::from(not_blank()))]),
        CollectionOptions {
            allow_extra_fields: Some(true),
            ..CollectionOptions::default()
        },
    )?;
    let address = Collection::new(
        Some(vec![(
            "address".into(),
            Field::from(Arc::new(street) as ConstraintRef),
        )]),
        CollectionOptions::default(),
    )?;
    let data = Value::Array(arr! { "address" => arr! { "street" => "", "zip" => "1" } });
    let form = t
        .form_factory
        .create(form_type::CLASS, data, constraints(&[Arc::new(address)]))?;
    for (name, field) in fields {
        add(
            &form,
            name,
            Some(form_type::CLASS),
            options(vec![
                ("property_path", Value::from("[address]")),
                ("error_bubbling", Value::Bool(false)),
            ]),
        )?;
        add(
            &form.get(name)?,
            field,
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
    }

    form.submit(
        Value::Array(arr! {
            "withStreet" => arr! { "street" => "" },
            "withZip" => arr! { "zip" => "1" },
        }),
        true,
    )?;

    let with_street = form.get("withStreet")?;
    assert!(!form.is_valid()?);
    assert_eq!(1, deep_error_count(&form)?);
    assert_eq!(0, error_count(&form)?);
    assert_eq!(0, error_count(&with_street)?);
    assert_eq!(0, deep_error_count(&form.get("withZip")?)?);
    assert_eq!(
        Some("data[address][street]"),
        cause_path(&*first_error(&with_street.get("street")?, false)?).as_deref()
    );
    Ok(())
}

#[test]
fn testEntityConstraintsReachTheSubFormHavingTheFieldWithSharedPropertyPaths() -> Result {
    let t = set_up()?;
    let profile = Entity::object(&PROFILE_CLASS);
    let person = Entity::object(&PERSON_CLASS);
    profile
        .as_object()
        .and_then(|profile| profile.property_store())
        .ok_or("a profile has properties")?
        .set("person", person);
    let form = t.form_factory.create(
        form_type::CLASS,
        profile,
        options(vec![("data_class", Value::from(PROFILE))]),
    )?;
    for (name, field) in [
        ("pub", "name"),
        ("home", "homeAddress"),
        ("office", "officeAddress"),
    ] {
        add(
            &form,
            name,
            Some(form_type::CLASS),
            options(vec![
                ("property_path", Value::from("person")),
                ("data_class", Value::from(PERSON)),
            ]),
        )?;
        add(
            &form.get(name)?,
            field,
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
    }

    form.submit(
        Value::Array(arr! {
            "pub" => arr! { "name" => "Jane" },
            "home" => arr! { "homeAddress" => "" },
            "office" => arr! { "officeAddress" => "" },
        }),
        true,
    )?;

    assert!(!form.is_valid()?);
    assert_eq!(2, deep_error_count(&form)?);
    assert_eq!(0, error_count(&form)?);
    assert_eq!(0, deep_error_count(&form.get("pub")?)?);
    for (name, field) in [("home", "homeAddress"), ("office", "officeAddress")] {
        let child = form.get(name)?;
        assert_eq!(0, error_count(&child)?);
        assert_eq!(
            Some(format!("data.person.{field}")),
            cause_path(&*first_error(&child.get(field)?, false)?)
        );
    }
    Ok(())
}

#[test]
fn testCascadeValidationToChildFormsWithTwoValidConstraints() -> Result {
    let t = set_up()?;
    let form = t.create(ReviewType::CLASS, PhpArray::new())?;

    form.submit(
        Value::Array(arr! {
            "rating" => 1,
            "title" => "Sample Title",
        }),
        true,
    )?;

    let violations = t.validate(&form)?;

    assert_eq!(1, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "children[author].data.email",
    );
    Ok(())
}

#[test]
fn testCascadeValidationToChildFormsWithTwoValidConstraints2() -> Result {
    let t = set_up()?;
    let form = t.create(ReviewType::CLASS, PhpArray::new())?;

    form.submit(Value::Array(arr! { "title" => "Sample Title" }), true)?;

    let violations = t.validate(&form)?;

    assert_eq!(2, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "data.rating",
    );
    assert_violation(
        &violations,
        1,
        "This value should not be blank.",
        "children[author].data.email",
    );
    Ok(())
}

#[test]
fn testCascadeValidationToArrayChildForm() -> Result {
    let t = set_up()?;
    let form = t.create(
        form_type::CLASS,
        options(vec![("data_class", Value::from(REVIEW))]),
    )?;
    add(&form, "title", None, PhpArray::new())?;
    add(
        &form,
        "customers",
        Some(collection_type::CLASS),
        options(vec![
            ("mapped", Value::from(false)),
            ("entry_type", Value::from(CustomerType::CLASS)),
            ("allow_add", Value::from(true)),
            (
                "constraints",
                ConstraintObject::list(&[Arc::new(Valid::default())]),
            ),
        ]),
    )?;

    form.submit(
        Value::Array(arr! {
            "title" => "Sample Title",
            "customers" => list![arr! { "email" => Value::Null }],
        }),
        true,
    )?;

    let violations = t.validate(&form)?;

    assert_eq!(2, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "data.rating",
    );
    assert_violation(
        &violations,
        1,
        "This value should not be blank.",
        "children[customers].data[0].email",
    );
    Ok(())
}

#[test]
fn testCascadeValidationToChildFormsUsingPropertyPathsValidatedInSequence() -> Result {
    let t = set_up()?;
    let form = property_path_form(
        &t,
        Value::new_object(GroupSequence::new(["group1", "group2"])),
    )?;

    let violations = t.validate(&form)?;

    assert_eq!(1, violations.count());
    assert_violation(
        &violations,
        0,
        "This value should not be blank.",
        "children[field1].data",
    );
    Ok(())
}

/// `new Expression(expression: '!this.getParent().get("field2").getData()', ...)`.
fn parent_field2_expression(common: Common) -> ConstraintRef {
    Arc::new(
        Expression::new(ExpressionOptions {
            expression: Some(ExpressionSource::String(
                "!this.getParent().get(\"field2\").getData()".into(),
            )),
            common,
            ..ExpressionOptions::default()
        })
        .unwrap_or_else(|e| panic!("{e}")),
    )
}

/// The form of the two `testContextIsPopulatedWithFormBeingValidated*()`
/// tests.
fn expression_form(t: &Test, form_options: PhpArray, common: Common) -> Result<FormRef> {
    let form = t.create(form_type::CLASS, form_options)?;
    add(
        &form,
        "field1",
        None,
        constraints(&[parent_field2_expression(common)]),
    )?;
    add(&form, "field2", None, PhpArray::new())?;

    form.submit(Value::Array(arr! { "field1" => "", "field2" => "" }), true)?;
    Ok(form)
}

#[test]
fn testContextIsPopulatedWithFormBeingValidated() -> Result {
    let t = set_up()?;
    let form = expression_form(&t, PhpArray::new(), Common::default())?;

    let violations = t.validate(&form)?;

    assert_eq!(0, violations.count());
    Ok(())
}

#[test]
fn testContextIsPopulatedWithFormBeingValidatedUsingGroupSequence() -> Result {
    let t = set_up()?;
    let form = expression_form(&t, group_sequence(&["group1"]), in_groups(&["group1"]))?;

    let violations = t.validate(&form)?;

    assert_eq!(0, violations.count());
    Ok(())
}

/// `new CallbackTransformer(fn () => null, fn () => throw new
/// TransformationFailedException('This value is invalid.'))`.
fn failing_transformer() -> Arc<CallbackTransformer> {
    Arc::new(CallbackTransformer::new(
        |_| Ok(Value::Null),
        |_| Err(Error::transformation_failed("This value is invalid.")),
    ))
}

#[test]
fn testDoNotAddInvalidMessageIfChildFormIsAlreadyNotSynchronized() -> Result {
    let t = set_up()?;
    let form_builder =
        t.form_factory
            .create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    form_builder.add(BuilderChild::from("field1"), None, PhpArray::new())?;
    form_builder.add(BuilderChild::from("field2"), None, PhpArray::new())?;
    form_builder.add_model_transformer(failing_transformer(), false)?;
    form_builder
        .get("field2")?
        .add_model_transformer(failing_transformer(), false)?;
    let form = form_builder.get_form()?;

    form.submit(
        Value::Array(arr! { "field1" => "foo", "field2" => "bar" }),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert_eq!(0, error_count(&form)?);
    assert!(form.get("field1")?.is_valid()?);
    assert_eq!(0, error_count(&form.get("field1")?)?);
    assert!(!form.get("field2")?.is_valid()?);
    assert_eq!(1, error_count(&form.get("field2")?)?);
    Ok(())
}

#[test]
fn testDoNotAddInvalidMessageIfFieldOfChildInheritingDataIsAlreadyNotSynchronized() -> Result {
    let t = set_up()?;
    let form_builder =
        t.form_factory
            .create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    form_builder.add(BuilderChild::from("field1"), None, PhpArray::new())?;
    form_builder.add_model_transformer(failing_transformer(), false)?;
    let group = form_builder.create(
        "group",
        Some(form_type::CLASS),
        arr! { "inherit_data" => true },
    )?;
    group.add(BuilderChild::from("field2"), None, PhpArray::new())?;
    form_builder.add(BuilderChild::Builder(group), None, PhpArray::new())?;
    form_builder
        .get("group")?
        .get("field2")?
        .add_model_transformer(failing_transformer(), false)?;
    let form = form_builder.get_form()?;

    form.submit(
        Value::Array(arr! { "field1" => "foo", "group" => arr! { "field2" => "bar" } }),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert_eq!(0, error_count(&form)?);
    assert!(form.get("field1")?.is_valid()?);
    let group = form.get("group")?;
    assert_eq!(0, error_count(&group)?);
    let field2 = group.get("field2")?;
    assert!(!field2.is_valid()?);
    assert_eq!(1, error_count(&field2)?);
    Ok(())
}

#[test]
fn testSubmitFormChoiceInvalid() -> Result {
    let t = set_up()?;
    let form = t.create(
        date_type::CLASS,
        options(vec![
            ("widget", Value::from("choice")),
            ("years", Value::Array(list![2021])),
        ]),
    )?;

    form.submit(
        Value::Array(arr! { "year" => "2020", "month" => "13", "day" => "13" }),
        true,
    )?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    let errors = form.get_errors(false, true)?;
    assert_eq!(2, errors.count());
    for (i, child) in [(0, "year"), (1, "month")] {
        let error = errors
            .offset_get(i)
            .ok()
            .and_then(|item| item.error().cloned())
            .unwrap_or_else(|| panic!("no error {i}"));
        assert_eq!("Please enter a valid date.", error.get_message());
        let origin = error
            .get_origin()
            .unwrap_or_else(|| panic!("error {i} has no origin"));
        assert!(Arc::ptr_eq(&form.get(child)?, &origin));
    }
    Ok(())
}

const CUSTOMER_LIST: &str = test_class!("CustomerList");
const VIP_CUSTOMER_LIST: &str = test_class!("VipCustomerList");
const CUSTOMER_LIST_VALIDATED_BY_GETTER: &str = test_class!("CustomerListValidatedByGetter");
const CUSTOMER_STORAGE: &str = test_class!("CustomerStorage");

fn array_of(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `$this->$property[] = $entry;`.
fn adder(property: &'static str) -> Body {
    Body::rust(move |this, arguments| {
        let mut entries = array_of(this.get(property)?);
        entries
            .push(arguments[0].clone())
            .unwrap_or_else(|_| panic!("no free key"));
        this.set(property, Value::Array(entries))?;
        Ok(Value::Null)
    })
}

/// `unset($this->$property[array_search($entry, $this->$property, true)]);`.
fn remover(property: &'static str) -> Body {
    Body::rust(move |this, arguments| {
        let mut entries = array_of(this.get(property)?);
        let key = entries
            .iter()
            .find(|(_, entry)| entry.identical(&arguments[0]))
            .map(|(key, _)| key.clone());
        if let Some(key) = key {
            entries.remove(&key);
        }
        this.set(property, Value::Array(entries))?;
        Ok(Value::Null)
    })
}

/// `getCustomers()`, `addCustomer()` and `removeCustomer()`.
fn with_customers(info: ClassInfo) -> ClassInfo {
    let changes = |name: &str| {
        MethodInfo::new(name)
            .parameter(ParameterInfo::new("customer").typed(CUSTOMER))
            .returns("void")
    };
    info.method(MethodInfo::new("getCustomers").returns("array"))
        .method(changes("addCustomer"))
        .method(changes("removeCustomer"))
}

/// `return array_values($this->customers);` and the changes of the array.
fn with_customer_bodies(class: UserClass) -> UserClass {
    class
        .body(
            "getCustomers",
            Body::rust(|this, _| {
                let customers = array_of(this.get("customers")?);
                Ok(Value::Array(PhpArray::list(customers.values().cloned())))
            }),
        )
        .body("addCustomer", adder("customers"))
        .body("removeCustomer", remover("customers"))
}

fn private_array(name: &str) -> PropertyInfo {
    PropertyInfo::new(name)
        .typed("array")
        .default_value(Value::Array(PhpArray::new()))
        .visibility(Visibility::Private)
}

fn load_validator_metadata() -> MethodInfo {
    let mut load = MethodInfo::new("loadValidatorMetadata");
    load.binding = Binding::Static;
    load
}

fn valid() -> ConstraintRef {
    Arc::new(Valid::default())
}

fn declare_customer_lists() {
    let group_change = |name: &str| {
        MethodInfo::new(name)
            .parameter(ParameterInfo::new("group").typed(CUSTOMER_LIST))
            .returns("void")
    };
    let list = with_customers(
        ClassInfo::new(CUSTOMER_LIST)
            .property(private_array("customers"))
            .property(private_array("groups"))
            .method(load_validator_metadata()),
    )
    .method(MethodInfo::new("getGroups").returns("array"))
    .method(group_change("addGroup"))
    .method(group_change("removeGroup"));
    let vip = ClassInfo::new(VIP_CUSTOMER_LIST)
        .extends(&list)
        .method(load_validator_metadata());
    classes::declare(
        with_customer_bodies(UserClass::new(list))
            .body("getGroups", Body::rust(|this, _| this.get("groups")))
            .body("addGroup", adder("groups"))
            .body("removeGroup", remover("groups")),
        &[],
    );
    static_method_loader::register(CUSTOMER_LIST, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("customers", valid())?;
        metadata.add_property_constraint("groups", valid())?;
        Ok(())
    });
    classes::declare(UserClass::new(vip), &[]);
    static_method_loader::register(VIP_CUSTOMER_LIST, "loadValidatorMetadata", |_| Ok(()));

    classes::declare(
        with_customer_bodies(UserClass::new(with_customers(
            ClassInfo::new(CUSTOMER_LIST_VALIDATED_BY_GETTER)
                .property(private_array("customers"))
                .method(load_validator_metadata()),
        ))),
        &[],
    );
    static_method_loader::register(
        CUSTOMER_LIST_VALIDATED_BY_GETTER,
        "loadValidatorMetadata",
        |metadata| {
            let count = Count::new(CountOptions {
                max: Some(9),
                ..CountOptions::default()
            })?;
            metadata.add_property_constraint("customers", Arc::new(count))?;
            metadata.add_getter_constraint("customers", valid())?;
            Ok(())
        },
    );
    declare_customer_storage();
    register_type(CustomerListType::CLASS, || Arc::new(CustomerListType));
}

/// `CustomerStorage`, with its `\SplObjectStorage`.
fn declare_customer_storage() {
    fn storage<T>(
        this: &This,
        read: impl FnOnce(&SplObjectStorage) -> T,
    ) -> std::result::Result<T, Thrown> {
        let storage = this.get("customers")?;
        Ok(read(
            storage
                .as_object()
                .and_then(|object| object.downcast_ref::<SplObjectStorage>())
                .unwrap_or_else(|| panic!("no storage")),
        ))
    }

    classes::declare(
        UserClass::new(
            with_customers(
                ClassInfo::new(CUSTOMER_STORAGE)
                    .property(
                        PropertyInfo::new("customers")
                            .typed("SplObjectStorage")
                            .visibility(Visibility::Private),
                    )
                    .method(load_validator_metadata()),
            )
            .method(MethodInfo::new("__construct")),
        )
        .body(
            "__construct",
            Body::rust(|this, _| {
                this.set("customers", Value::new_object(SplObjectStorage::new()))?;
                Ok(Value::Null)
            }),
        )
        .body(
            "getCustomers",
            Body::rust(|this, _| {
                let entries = storage(this, SplObjectStorage::entries)?;
                Ok(Value::Array(PhpArray::list(
                    entries
                        .into_iter()
                        .map(|(customer, _)| Value::Object(customer)),
                )))
            }),
        )
        .body(
            "addCustomer",
            Body::rust(|this, arguments| {
                if let Value::Object(customer) = &arguments[0] {
                    storage(this, |s| s.attach(customer.clone(), Value::Null))?;
                }
                Ok(Value::Null)
            }),
        )
        .body(
            "removeCustomer",
            Body::rust(|this, arguments| {
                if let Value::Object(customer) = &arguments[0] {
                    storage(this, |s| s.detach(customer))?;
                }
                Ok(Value::Null)
            }),
        ),
        &[],
    );
    static_method_loader::register(CUSTOMER_STORAGE, "loadValidatorMetadata", |metadata| {
        metadata.add_property_constraint("customers", valid())?;
        Ok(())
    });
}

/// `CustomerListType`.
#[derive(Debug)]
struct CustomerListType;

impl CustomerListType {
    const CLASS: &'static str = test_class!("CustomerListType");
}

impl FormTypeInterface for CustomerListType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(
            BuilderChild::from("customers"),
            Some(collection_type::CLASS),
            arr! {
                "entry_type" => CustomerType::CLASS,
                "allow_add" => true,
                "by_reference" => false,
            },
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        data_class_default(resolver, CUSTOMER_LIST)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The rows of `provideEntriesOfReindexedCollections()` for a class.
#[rstest]
#[case::gaps_between_new_entries(
    &[],
    false,
    arr! { 1 => "a@example.com", 3 => "", 4 => "b@example.com", 7 => "" },
    &["3", "7"]
)]
#[case::new_entry_after_a_removed_one(
    &["a@example.com", "b@example.com"],
    false,
    arr! { 1 => "b@example.com", 5 => "" },
    &["5"]
)]
#[case::entries_renamed_by_keep_as_list(
    &["a@example.com", "b@example.com", "c@example.com"],
    true,
    arr! { 1 => "", 2 => "c@example.com", 3 => "" },
    &["0", "2"]
)]
fn testErrorsStayOnTheirEntryWhenTheModelReindexesTheCollection(
    #[values(CUSTOMER_LIST, VIP_CUSTOMER_LIST, CUSTOMER_LIST_VALIDATED_BY_GETTER)] class: &str,
    #[case] existing_emails: &[&str],
    #[case] keep_as_list: bool,
    #[case] submitted_emails: PhpArray,
    #[case] expected_names: &[&str],
) -> Result {
    assert_eq!(
        *expected_names,
        *names_of_invalid_entries(class, existing_emails, keep_as_list, &submitted_emails)?
    );
    Ok(())
}

/// The row "collection without string keys" of the same test.
#[test]
fn errors_stay_on_their_entry_in_a_collection_without_string_keys() -> Result {
    let submitted = arr! { 2 => "", 5 => "b@example.com", 7 => "" };
    let names = names_of_invalid_entries(CUSTOMER_STORAGE, &["a@example.com"], true, &submitted)?;
    assert_eq!(["0", "2"], *names);
    Ok(())
}

fn names_of_invalid_entries(
    class: &str,
    existing_emails: &[&str],
    keep_as_list: bool,
    submitted_emails: &PhpArray,
) -> Result<Vec<String>> {
    let t = set_up()?;
    declare_customer_lists();
    let data = classes::new(class, PhpArray::new());
    for email in existing_emails {
        let customer = Entity::object(&CUSTOMER_CLASS);
        classes::set(&customer, "email", *email);
        let object = data.as_object().ok_or("no object")?;
        engine::call(object, "addCustomer", &[customer]).map_err(Error::php)?;
    }

    let builder = t
        .form_factory
        .create_builder(form_type::CLASS, data, PhpArray::new())?;
    builder.add(
        BuilderChild::from("customers"),
        Some(collection_type::CLASS),
        arr! {
            "entry_type" => CustomerType::CLASS,
            "allow_add" => true,
            "allow_delete" => true,
            "by_reference" => false,
            "keep_as_list" => keep_as_list,
        },
    )?;
    let form = builder.get_form()?;

    let mut customers = PhpArray::new();
    for (key, email) in submitted_emails.iter() {
        customers.insert(key.clone(), Value::Array(arr! { "email" => email.clone() }));
    }
    form.submit(Value::Array(arr! { "customers" => customers }), true)?;

    let mut names = Vec::new();
    for item in &form.get_errors(true, true)? {
        let origin = item
            .error()
            .and_then(|error| error.get_origin())
            .ok_or("no origin")?;
        assert_eq!("email", origin.get_name());
        assert!(origin.get_data()?.is_null());
        names.push(origin.get_parent().ok_or("no parent")?.get_name());
    }
    Ok(names)
}

#[test]
fn testErrorsStayOnTheirEntryWhenTheModelReindexesNestedCollections() -> Result {
    let t = set_up()?;
    declare_customer_lists();
    let builder = t.form_factory.create_builder(
        form_type::CLASS,
        classes::new(CUSTOMER_LIST, PhpArray::new()),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("groups"),
        Some(collection_type::CLASS),
        arr! {
            "entry_type" => CustomerListType::CLASS,
            "allow_add" => true,
            "by_reference" => false,
        },
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(arr! { "groups" => arr! {
            2 => arr! { "customers" => arr! { 4 => arr! { "email" => "a@example.com" } } },
            5 => arr! { "customers" => arr! {
                1 => arr! { "email" => "b@example.com" },
                6 => arr! { "email" => "" },
            } },
        } }),
        true,
    )?;

    assert_eq!(1, form.get_errors(true, true)?.count());
    let email = form
        .get("groups")?
        .get("5")?
        .get("customers")?
        .get("6")?
        .get("email")?;
    assert_eq!(1, email.get_errors(false, true)?.count());
    Ok(())
}

//! Port of Extension/Validator/Constraints/FormValidatorFunctionalTest.php
//! and the classes of that file (`Foo`, `FooType`, `Review`, `ReviewType`,
//! `Customer`, `CustomerType`).
//!
//! Not ported yet: `testSubmitFormChoiceInvalid` (it needs `DateType`).
//!
//! Upstream: symfony/form Tests/Extension/Validator/Constraints/FormValidatorFunctionalTest.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php_value::reflection::{Binding, ClassInfo, MethodInfo, PropertyInfo, PropertyStore};
use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_form::callback_transformer::CallbackTransformer;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{
    collection_type, date_type, form_type, integer_type, text_type,
};
use symfony_form::extension::validator::validator_extension::validator_extension;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_error_iterator::FormErrorIterator;
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_interface::{Child, FormRef, form_object};
use symfony_form::form_registry::register_type;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::OptionsResolver;
use symfony_type_info::class_table;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ConstraintViolationList;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use symfony_validator::constraints::composite::Nested;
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

/// An object of `Foo`, `Review` or `Customer`: public properties only.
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
    for info in [&*FOO_CLASS, &*REVIEW_CLASS, &*CUSTOMER_CLASS] {
        if class_table::get(&info.name).is_none() {
            class_table::declare_class(info.clone());
        }
    }
    symfony_form::php::register_class(FOO, || Entity::object(&FOO_CLASS));
    symfony_form::php::register_class(REVIEW, || Entity::object(&REVIEW_CLASS));
    symfony_form::php::register_class(CUSTOMER, || Entity::object(&CUSTOMER_CLASS));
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
    Error::php(php_value::Thrown::new(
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

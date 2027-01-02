//! Port of Extension/Validator/Type/FormTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/FormTypeValidatorExtensionTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    collection_type, form_type, integer_type, submit_type, text_type,
};
use php2rs_rustfony_form::extension::validator::constraints::Form;
use php2rs_rustfony_form::extension::validator::validator_extension::{
    FORM_CLASS, validator_extension,
};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use php2rs_rustfony_form::form_error_iterator::FormErrorIterator;
use php2rs_rustfony_form::form_event::{FormEvent, listener};
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{Child, FormRef};
use php2rs_rustfony_form::{Callable, FormError, form_events};
use rstest::rstest;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ViolationRef;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::all::All;
use symfony_validator::constraints::composite::Nested;
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::constraints::length::{Length, LengthOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::constraints::valid::Valid;
use symfony_validator::exception::Error as ValidatorError;
use symfony_validator::mapping::MetadataRef;
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::validation;
use symfony_validator::validator::ConstraintObject;

use super::base_validator_extension_test_case::{self as base, Result};
use crate::common::assert_exception;
use crate::fixtures::author::{AUTHOR, Author};
use crate::fixtures::collection_types::AuthorType;
use crate::fixtures::organization::{ORGANIZATION, Organization};

/// `createForm()`: `$this->factory->create(FormTypeTest::TESTED_TYPE, null, $options)`.
const TESTED_TYPE: &str = form_type::CLASS;

#[test]
fn testValidationGroupNullByDefault() -> Result {
    base::test_validation_group_null_by_default(TESTED_TYPE)
}

#[test]
fn testValidationGroupsTransformedToArray() -> Result {
    base::test_validation_groups_transformed_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToArray() -> Result {
    base::test_validation_groups_can_be_set_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToFalse() -> Result {
    base::test_validation_groups_can_be_set_to_false(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToCallback() -> Result {
    base::test_validation_groups_can_be_set_to_callback(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToClosure() -> Result {
    base::test_validation_groups_can_be_set_to_closure(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToGroupSequence() -> Result {
    base::test_validation_groups_can_be_set_to_group_sequence(TESTED_TYPE)
}

#[test]
fn testInvalidMessage() -> Result {
    base::test_invalid_message(TESTED_TYPE, "This value is not valid.")
}

/// `$options` from `(key, value)` pairs.
fn options(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(key, value);
    }
    options
}

/// `new X(groups: $groups)`.
fn in_groups(groups: &[&str]) -> Common {
    Common {
        groups: Some(groups.iter().map(|group| (*group).to_owned()).collect()),
        ..Common::default()
    }
}

/// `new NotBlank(groups: $groups)`.
fn not_blank(common: Common) -> ConstraintRef {
    Arc::new(NotBlank::new(NotBlankOptions {
        common,
        ..NotBlankOptions::default()
    }))
}

/// `new Length(min: $min, groups: $groups)`.
fn length_min(min: i64, common: Common) -> ConstraintRef {
    Arc::new(
        Length::new(LengthOptions {
            min: Some(min),
            common,
            ..LengthOptions::default()
        })
        .unwrap_or_else(|e| panic!("{e}")),
    )
}

/// `$errors[$i]->getCause()`: the violation.
#[track_caller]
fn cause(errors: &FormErrorIterator, i: usize) -> ViolationRef {
    let error = errors
        .offset_get(i)
        .ok()
        .and_then(|item| item.error().cloned())
        .unwrap_or_else(|| panic!("no error {i}"));
    ViolationObject::of(error.get_cause()).unwrap_or_else(|| panic!("error {i} has no violation"))
}

/// `$form->add($name, $type, $options)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the callers build the options in place, as PHP array literals"
)]
fn add(form: &FormRef, name: &str, type_: &str, options: PhpArray) -> Result {
    form.add(Child::Name(name.to_owned()), Some(type_), &options)?;
    Ok(())
}

/// `Forms::createFormFactoryBuilder()->addExtension(new ValidatorExtension($validator))->getFormFactory()`.
fn factory_with(
    metadata_factory: Option<Arc<dyn MetadataFactoryInterface>>,
) -> Result<FormFactoryRef> {
    let validator = match metadata_factory {
        Some(metadata_factory) => {
            let mut builder = validation::create_validator_builder();
            builder.set_metadata_factory(metadata_factory)?;
            builder.get_validator()
        }
        None => validation::create_validator(),
    };
    let extension = validator_extension(validator, None, None, None)?;
    let factory: FormFactoryRef = FormFactoryBuilder::new(false)
        .add_extension(Arc::new(extension))
        .get_form_factory();
    Ok(factory)
}

/// `$this->createStub(MetadataFactoryInterface::class)` whose
/// `getMetadataFor()` returns the given metadata by class (and
/// `instanceof`), else a new `ClassMetadata`.
struct StubMetadataFactory {
    metadatas: Vec<Arc<SharedClassMetadata>>,
}

impl StubMetadataFactory {
    fn create(metadatas: Vec<ClassMetadata>) -> Arc<dyn MetadataFactoryInterface> {
        Arc::new(Self {
            metadatas: metadatas
                .into_iter()
                .map(SharedClassMetadata::new)
                .collect(),
        })
    }
}

impl MetadataFactoryInterface for StubMetadataFactory {
    fn get_metadata_for(&self, value: &Value) -> std::result::Result<MetadataRef, ValidatorError> {
        let matches = |class: &str| match value {
            Value::Object(object) => object.class() == class || object.instance_of(class),
            other => other.as_string().and_then(|s| s.to_str()) == Some(class),
        };
        for metadata in &self.metadatas {
            let class = metadata.read().get_class_name().to_owned();
            if matches(&class) {
                return Ok(Arc::clone(metadata) as MetadataRef);
            }
        }
        let class = match value {
            Value::Object(object) => object.class().to_owned(),
            other => other
                .as_string()
                .map_or_default(|s| s.to_string_lossy().into_owned()),
        };
        Ok(SharedClassMetadata::new(ClassMetadata::new(&class)) as MetadataRef)
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        false
    }
}

#[test]
fn testSubmitValidatesData() -> Result {
    let builder = base::factory()?.create_builder(
        form_type::CLASS,
        Value::Null,
        options(vec![("validation_groups", Value::from("group"))]),
    )?;
    builder.add(
        php2rs_rustfony_form::form_builder_interface::BuilderChild::from("firstName"),
        Some(text_type::CLASS),
        options(vec![(
            "constraints",
            ConstraintObject::value(Arc::new(NotNull::new(None, in_groups(&["group"])))),
        )]),
    )?;
    let form = builder.get_form()?;

    // specific data is irrelevant
    form.submit(Value::Array(PhpArray::new()), true)?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert!(!form.get("firstName")?.is_valid()?);
    Ok(())
}

#[test]
fn testValidConstraint() -> Result {
    let valid = ConstraintObject::value(Arc::new(Valid::default()));
    let form = base::create_form(TESTED_TYPE, options(vec![("constraints", valid.clone())]))?;

    let option = form.get_config().get_option("constraints", Value::Null);
    let option = option.as_array().cloned().unwrap_or_default();
    assert_eq!(1, option.len());
    assert!(option.get(&0.into()).is_some_and(|value| *value == valid));
    Ok(())
}

#[test]
fn testValidConstraintsArray() -> Result {
    let valid = ConstraintObject::value(Arc::new(Valid::default()));
    let form = base::create_form(
        TESTED_TYPE,
        options(vec![(
            "constraints",
            Value::Array(PhpArray::list([valid.clone()])),
        )]),
    )?;

    let option = form.get_config().get_option("constraints", Value::Null);
    let option = option.as_array().cloned().unwrap_or_default();
    assert_eq!(1, option.len());
    assert!(option.get(&0.into()).is_some_and(|value| *value == valid));
    Ok(())
}

#[test]
fn testInvalidConstraint() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        base::create_form(
            TESTED_TYPE,
            options(vec![("constraints", Value::Array(arr! { "foo" => "bar" }))]),
        )
        .map(drop)
        .map_err(|e| match e.downcast::<php2rs_rustfony_form::Error>() {
            Ok(e) => *e,
            Err(e) => panic!("{e}"),
        }),
    );
}

#[test]
fn testGroupSequenceWithConstraintsOption() -> Result {
    let form = factory_with(None)?.create(
        form_type::CLASS,
        Value::Null,
        options(vec![(
            "validation_groups",
            Value::new_object(GroupSequence::new(["First", "Second"])),
        )]),
    )?;
    add(
        &form,
        "field",
        text_type::CLASS,
        options(vec![(
            "constraints",
            ConstraintObject::list(&[
                length_min(10, in_groups(&["First"])),
                not_blank(in_groups(&["Second"])),
            ]),
        )]),
    )?;

    form.submit(Value::Array(arr! { "field" => "wrong" }), true)?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(1, errors.count());
    let violation = cause(&errors, 0);
    assert!(
        violation
            .get_constraint()
            .is_some_and(|constraint| constraint.downcast_ref::<Length>().is_some())
    );
    Ok(())
}

#[test]
fn testManyFieldsGroupSequenceWithConstraintsOption() -> Result {
    Author::register();
    let form_metadata = ClassMetadata::new(FORM_CLASS);
    let mut author_metadata = ClassMetadata::new(AUTHOR);
    author_metadata.add_property_constraint("firstName", not_blank(in_groups(&["Second"])))?;
    let metadata_factory = StubMetadataFactory::create(vec![author_metadata, form_metadata]);

    let form = factory_with(Some(metadata_factory))?.create(
        form_type::CLASS,
        Author::object(),
        options(vec![(
            "validation_groups",
            Value::new_object(GroupSequence::new(["First", "Second"])),
        )]),
    )?;
    add(&form, "firstName", text_type::CLASS, PhpArray::new())?;
    add(
        &form,
        "lastName",
        text_type::CLASS,
        options(vec![(
            "constraints",
            ConstraintObject::list(&[length_min(10, in_groups(&["First"]))]),
        )]),
    )?;
    add(
        &form,
        "australian",
        text_type::CLASS,
        options(vec![(
            "constraints",
            ConstraintObject::list(&[not_blank(in_groups(&["Second"]))]),
        )]),
    )?;

    form.submit(
        Value::Array(arr! { "firstName" => "", "lastName" => "wrong_1", "australian" => "" }),
        true,
    )?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(1, errors.count());
    let violation = cause(&errors, 0);
    assert!(
        violation
            .get_constraint()
            .is_some_and(|constraint| constraint.downcast_ref::<Length>().is_some())
    );
    assert_eq!("children[lastName].data", violation.get_property_path());
    Ok(())
}

#[test]
fn testValidationGroupsCallbackReturningFalseKeepsTransformationFailures() -> Result {
    let groups = Callable::new(|_| Ok(Value::Bool(false)));
    let form = factory_with(None)?.create(
        form_type::CLASS,
        Value::Null,
        arr!["validation_groups" => groups.to_value()],
    )?;
    add(&form, "number", integer_type::CLASS, PhpArray::new())?;
    add(
        &form,
        "name",
        text_type::CLASS,
        arr!["constraints" => list![ConstraintObject::value(not_blank(Common::default()))]],
    )?;

    form.submit(Value::from(arr!["number" => "abc", "name" => ""]), true)?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(1, errors.count());
    let origin = errors
        .offset_get(0)?
        .error()
        .and_then(|error| error.get_origin())
        .unwrap_or_else(|| panic!("no origin"));
    assert_eq!("number", origin.get_name());
    assert_eq!(
        Some(Form::NOT_SYNCHRONIZED_ERROR),
        cause(&errors, 0).get_code()
    );
    Ok(())
}

/// A collection of text entries with `keep_as_list` and `options`.
fn text_collection(data: PhpArray, options: &PhpArray) -> Result<FormRef> {
    let mut all = arr!["entry_type" => text_type::CLASS, "keep_as_list" => true];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    Ok(factory_with(None)?.create(collection_type::CLASS, data.into(), all)?)
}

/// `new Length(max: 1)`.
fn length_max_1() -> ConstraintRef {
    Arc::new(
        Length::new(LengthOptions {
            max: Some(1),
            ..LengthOptions::default()
        })
        .unwrap_or_else(|e| panic!("{e}")),
    )
}

/// `['constraints' => [$constraint]]`.
fn constraints(constraint: ConstraintRef) -> PhpArray {
    arr!["constraints" => list![ConstraintObject::value(constraint)]]
}

/// `new All([new Length(max: 1)])`.
fn all_length_max_1() -> ConstraintRef {
    Arc::new(
        All::new(vec![Nested::Constraint(length_max_1())], Common::default())
            .unwrap_or_else(|e| panic!("{e}")),
    )
}

/// The number of errors of the entry `name`.
fn entry_errors(form: &FormRef, name: &str) -> Result<usize> {
    Ok(form.get(name)?.get_errors(false, true)?.count())
}

#[test]
fn testCollectionTypeKeepAsListValidatesTheEntries() -> Result {
    let form = text_collection(
        PhpArray::new(),
        &arr![
            "entry_options" => constraints(not_blank(Common::default())),
            "allow_add" => true,
        ],
    )?;

    form.submit(Value::from(list!["foo", ""]), true)?;

    assert!(!form.is_valid()?);
    assert_eq!(1, form.get_errors(true, true)?.count());
    assert_eq!(0, entry_errors(&form, "0")?);
    assert_eq!(1, entry_errors(&form, "1")?);
    Ok(())
}

#[test]
fn testCollectionTypeKeepAsListValidatesTheEntriesBeforeAGap() -> Result {
    let mut options = constraints(all_length_max_1());
    options.insert(
        "entry_options",
        constraints(not_blank(Common::default())).into(),
    );
    options.insert("allow_delete", true.into());
    let form = text_collection(list!["a", "b", "c"], &options)?;

    form.submit(Value::from(arr![0 => "", 2 => "zz"]), true)?;

    assert_eq!(Value::from(list![Value::Null, "zz"]), form.get_data()?);
    assert!(!form.has("2"));
    assert_eq!(1, entry_errors(&form, "0")?);
    assert_eq!(Value::from("zz"), form.get("1")?.get_data()?);
    assert_eq!(1, entry_errors(&form, "1")?);
    Ok(())
}

#[test]
fn testCollectionTypeKeepAsListMapsTheViolationsOfTheEntriesFollowingADeletedEmptyOne() -> Result {
    let mut options = constraints(all_length_max_1());
    options.insert("allow_add", true.into());
    options.insert("delete_empty", true.into());
    let form = text_collection(PhpArray::new(), &options)?;

    form.submit(Value::from(list!["a", "", "b", "cc"]), true)?;

    assert_eq!(Value::from(list!["a", "b", "cc"]), form.get_data()?);
    assert!(!form.has("3"));
    assert_eq!(0, entry_errors(&form, "1")?);
    assert_eq!(Value::from("cc"), form.get("2")?.get_data()?);
    assert_eq!(1, entry_errors(&form, "2")?);
    Ok(())
}

#[rstest]
#[case::added_at_another_index(PhpArray::new(), arr!["allow_add" => true], arr![1 => "zz"])]
#[case::after_a_deleted_entry(list!["a", "b"], arr!["allow_delete" => true], arr![1 => "zz"])]
#[case::after_a_deleted_empty_entry(
    PhpArray::new(),
    arr!["allow_add" => true, "delete_empty" => true],
    list!["", "zz"],
)]
#[case::initial_data_that_is_not_a_list(arr![1 => "a"], PhpArray::new(), arr![1 => "zz"])]
fn testCollectionTypeKeepAsListValidatesTheRenumberedEntries(
    #[case] initial_data: PhpArray,
    #[case] mut options: PhpArray,
    #[case] submitted_data: PhpArray,
) -> Result {
    options.insert("entry_options", constraints(length_max_1()).into());
    let form = text_collection(initial_data, &options)?;

    form.submit(submitted_data.into(), true)?;

    assert_eq!(Value::from(list!["zz"]), form.get_data()?);
    assert!(form.get("0")?.is_submitted());
    assert!(!form.is_valid()?);
    assert_eq!(1, entry_errors(&form, "0")?);
    Ok(())
}

/// The form of the two `testCollectionTypeKeepAsListOption*()` tests.
fn organization_form(author_constraint: ConstraintRef, keep_as_list: bool) -> Result<FormRef> {
    crate::fixtures::collection_types::register();
    Organization::register();
    let form_metadata = ClassMetadata::new(FORM_CLASS);
    let mut author_metadata = ClassMetadata::new(AUTHOR);
    author_metadata.add_property_constraint("firstName", author_constraint)?;
    let mut organization_metadata = ClassMetadata::new(ORGANIZATION);
    organization_metadata.add_property_constraint("authors", Arc::new(Valid::default()))?;
    let metadata_factory =
        StubMetadataFactory::create(vec![author_metadata, organization_metadata, form_metadata]);

    let form = factory_with(Some(metadata_factory))?.create(
        form_type::CLASS,
        Organization::object(PhpArray::new()),
        options(vec![
            ("data_class", Value::from(ORGANIZATION)),
            ("by_reference", Value::from(false)),
        ]),
    )?;
    add(
        &form,
        "authors",
        collection_type::CLASS,
        options(vec![
            ("entry_type", Value::from(AuthorType::CLASS)),
            ("allow_add", Value::from(true)),
            ("allow_delete", Value::from(true)),
            ("keep_as_list", Value::from(keep_as_list)),
        ]),
    )?;
    Ok(form)
}

/// The submitted authors: `[0 => ..., 2 => ..., 3 => ...]`.
fn authors(first_names: [&str; 3]) -> Value {
    Value::Array(arr! {
        "authors" => arr! {
            0 => arr! { "firstName" => first_names[0], "lastName" => "lastName1" },
            2 => arr! { "firstName" => first_names[1], "lastName" => "lastName3" },
            3 => arr! { "firstName" => first_names[2], "lastName" => "lastName3" },
        },
    })
}

/// The property paths of the first three errors' violations.
fn error_paths(errors: &FormErrorIterator) -> Vec<String> {
    (0..3)
        .map(|i| cause(errors, i).get_property_path().to_owned())
        .collect()
}

#[test]
fn testCollectionTypeKeepAsListOptionFalse() -> Result {
    let form = organization_form(not_blank(Common::default()), false)?;

    form.submit(authors(["", "", ""]), true)?;

    // Form does have 3 not blank errors
    let errors = form.get_errors(true, true)?;
    assert_eq!(3, errors.count());

    // Form behaves as expected. It has index 0, 2 and 3 (1 has been removed)
    // But errors property paths mismatch happening with "keep_as_list" option set to false
    let error_paths = error_paths(&errors);
    let contains = |path: &str| error_paths.iter().any(|p| p == path);
    let authors = form.get("authors")?;

    assert!(authors.has("0"));
    assert!(contains("data.authors[0].firstName"));

    assert!(!authors.has("1"));
    assert!(contains("data.authors[1].firstName"));

    assert!(authors.has("2"));
    assert!(contains("data.authors[2].firstName"));

    assert!(authors.has("3"));
    assert!(!contains("data.authors[3].firstName"));

    // The errors are mapped to the entries that hold the invalid authors
    assert_eq!(0, form.get_errors(false, true)?.count());

    for name in ["0", "2", "3"] {
        let first_name = authors.get(name)?.get("firstName")?;
        assert_eq!(1, first_name.get_errors(false, true)?.count(), "{name}");
    }
    Ok(())
}

#[test]
fn testCollectionTypeKeepAsListOptionTrue() -> Result {
    let length: ConstraintRef = Arc::new(
        Length::new(LengthOptions {
            exactly: Some(1),
            ..LengthOptions::default()
        })
        .unwrap_or_else(|e| panic!("{e}")),
    );
    let form = organization_form(length, true)?;

    form.submit(authors(["foobar", "barfoo", "barbaz"]), true)?;

    // Form does have 3 length errors
    let errors = form.get_errors(true, true)?;
    assert_eq!(3, errors.count());

    // No property paths mismatch happening with "keep_as_list" option set to true
    let error_paths = error_paths(&errors);
    let contains = |path: &str| error_paths.iter().any(|p| p == path);
    let authors = form.get("authors")?;
    let first_name = |name: &str| -> Result<Value> {
        Ok(Author::get(&authors.get(name)?.get_data()?, "firstName"))
    };

    assert!(authors.has("0"));
    assert_eq!(
        Some("foobar"),
        first_name("0")?.as_string().and_then(|s| s.to_str())
    );
    assert!(contains("data.authors[0].firstName"));

    assert!(authors.has("1"));
    assert_eq!(
        Some("barfoo"),
        first_name("1")?.as_string().and_then(|s| s.to_str())
    );
    assert!(contains("data.authors[1].firstName"));

    assert!(authors.has("2"));
    assert_eq!(
        Some("barbaz"),
        first_name("2")?.as_string().and_then(|s| s.to_str())
    );
    assert!(contains("data.authors[2].firstName"));

    assert!(!authors.has("3"));
    assert!(!contains("data.authors[3].firstName"));

    // Root form does NOT contain errors
    assert_eq!(0, form.get_errors(false, true)?.count());
    Ok(())
}

/// The calls of the `POST_VALIDATE` listeners.
type Calls<T> = Arc<Mutex<Vec<T>>>;

/// Adds a `POST_VALIDATE` listener that keeps what `read` gives.
fn on_post_validate<T: Send + 'static>(
    builder: &FormBuilderRef,
    calls: &Calls<T>,
    read: impl Fn(&FormEvent) -> std::result::Result<T, Error> + Send + Sync + 'static,
) -> Result {
    let calls = Arc::clone(calls);
    builder.add_event_listener(
        form_events::POST_VALIDATE,
        listener(move |event| {
            let call = read(event)?;
            calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(call);
            Ok(())
        }),
        0,
    )?;
    Ok(())
}

/// `$calls`.
fn taken<T>(calls: &Calls<T>) -> Vec<T> {
    std::mem::take(&mut *calls.lock().unwrap_or_else(PoisonError::into_inner))
}

/// `$event->getForm()->getRoot()->isValid()`.
fn root_is_valid(event: &FormEvent) -> std::result::Result<bool, Error> {
    event.get_form().get_root().is_valid()
}

/// The builder of a compound form, with the validator extension.
fn form_builder() -> Result<FormBuilderRef> {
    Ok(factory_with(None)?.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?)
}

/// `$builder->add($name, TextType::class, $options)`, and the child.
fn add_text(builder: &FormBuilderRef, name: &str, options: PhpArray) -> Result<FormBuilderRef> {
    builder.add(BuilderChild::from(name), Some(text_type::CLASS), options)?;
    Ok(builder.get(name)?)
}

/// `['constraints' => new NotBlank()]`.
fn required_text() -> PhpArray {
    let constraint = ConstraintObject::value(not_blank(Common::default()));
    options(vec![("constraints", constraint)])
}

#[test]
fn testPostValidateEventIsDispatchedOnEachFormAfterValidation() -> Result {
    let calls: Calls<(&str, String, bool)> = Calls::default();
    let listen = |builder: &FormBuilderRef, key: &'static str| {
        on_post_validate(builder, &calls, move |event| {
            Ok((key, event.get_form().get_name(), root_is_valid(event)?))
        })
    };

    let builder = form_builder()?;
    listen(&builder, "root")?;
    listen(&add_text(&builder, "name", required_text())?, "name")?;
    builder.add(
        BuilderChild::from("sub"),
        Some(form_type::CLASS),
        PhpArray::new(),
    )?;
    let sub = builder.get("sub")?;
    let deep = add_text(&sub, "deep", PhpArray::new())?;
    listen(&sub, "sub")?;
    listen(&deep, "deep")?;
    builder.add(
        BuilderChild::from("save"),
        Some(submit_type::CLASS),
        PhpArray::new(),
    )?;

    let form = builder.get_form()?;
    let deep = options(vec![("deep", Value::from("foo"))]);
    form.submit(
        Value::Array(options(vec![
            ("name", Value::from("")),
            ("sub", Value::Array(deep)),
            ("save", Value::from("")),
        ])),
        true,
    )?;

    assert!(!form.is_valid()?);
    assert_eq!(
        vec![
            ("name", "name".to_owned(), false),
            ("deep", "deep".to_owned(), false),
            ("sub", "sub".to_owned(), false),
            ("root", "form".to_owned(), false),
        ],
        taken(&calls)
    );
    Ok(())
}

/// `['name' => 'foo']`.
fn name_foo() -> Value {
    Value::Array(options(vec![("name", Value::from("foo"))]))
}

#[test]
fn testPostValidateEventListenersSeeAValidFormTree() -> Result {
    let calls: Calls<(&str, bool, Value)> = Calls::default();
    let listen = |builder: &FormBuilderRef, key: &'static str| {
        on_post_validate(builder, &calls, move |event| {
            Ok((key, root_is_valid(event)?, event.get_data().clone()))
        })
    };

    let builder = form_builder()?;
    listen(&builder, "root")?;
    listen(&add_text(&builder, "name", required_text())?, "name")?;

    let form = builder.get_form()?;
    form.submit(name_foo(), true)?;

    assert!(form.is_valid()?);
    assert_eq!(
        vec![
            ("name", true, Value::from("foo")),
            ("root", true, name_foo())
        ],
        taken(&calls)
    );
    Ok(())
}

#[test]
fn testErrorsAddedByPostValidateEventListenersAreSeenByParentListeners() -> Result {
    let root_is_valid: Calls<bool> = Calls::default();

    let builder = form_builder()?;
    on_post_validate(&builder, &root_is_valid, |event| {
        event.get_form().is_valid()
    })?;
    add_text(&builder, "name", PhpArray::new())?.add_event_listener(
        form_events::POST_VALIDATE,
        listener(|event| event.get_form().add_error(FormError::message("invalid"))),
        0,
    )?;

    let form = builder.get_form()?;
    form.submit(name_foo(), true)?;

    assert_eq!(vec![false], taken(&root_is_valid));
    assert!(!form.is_valid()?);
    assert!(!form.get("name")?.is_valid()?);
    Ok(())
}

#[test]
fn testPostValidateEventIsNotDispatchedOnUnsubmittedForms() -> Result {
    let calls: Calls<&str> = Calls::default();
    let listen = |builder: &FormBuilderRef, key: &'static str| {
        on_post_validate(builder, &calls, move |_| Ok(key))
    };

    let builder = form_builder()?;
    listen(&builder, "root")?;
    listen(&add_text(&builder, "name", PhpArray::new())?, "name")?;
    listen(&add_text(&builder, "other", PhpArray::new())?, "other")?;

    let form = builder.get_form()?;
    form.submit(name_foo(), false)?;

    assert_eq!(vec!["name", "root"], taken(&calls));
    Ok(())
}

#[test]
fn testPostValidateEventIsDispatchedWhenOnlyAChildListens() -> Result {
    let calls: Calls<String> = Calls::default();

    let builder = form_builder()?;
    let name = add_text(&builder, "name", PhpArray::new())?;
    on_post_validate(&name, &calls, |event| Ok(event.get_form().get_name()))?;

    let form = builder.get_form()?;
    form.submit(name_foo(), true)?;

    assert_eq!(vec!["name"], taken(&calls));
    Ok(())
}

#[test]
fn testPostValidateEventDataCannotBeChanged() -> Result {
    let builder = form_builder()?;
    builder.add_event_listener(
        form_events::POST_VALIDATE,
        listener(|event| event.set_data(Value::Array(PhpArray::new()))),
        0,
    )?;
    let form = builder.get_form()?;

    let result = form.submit(Value::Array(PhpArray::new()), true);

    assert_eq!(
        Some(
            "Form data cannot be changed during \"form.post_validate\", you should use \"form.pre_submit\" or \"form.submit\" instead."
        ),
        result.as_ref().err().map(|error| error.message.as_str())
    );
    assert_exception("BadMethodCallException", result);
    Ok(())
}

//! Port of Extension/Validator/Type/FormTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/FormTypeValidatorExtensionTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_form::extension::core::types::{collection_type, form_type, text_type};
use symfony_form::extension::validator::validator_extension::{FORM_CLASS, validator_extension};
use symfony_form::form_error_iterator::FormErrorIterator;
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_interface::{Child, FormRef};
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ViolationRef;
use symfony_validator::constraints::Common;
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
        symfony_form::form_builder_interface::BuilderChild::from("firstName"),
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
        .map_err(|e| match e.downcast::<symfony_form::Error>() {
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

    // As result, root form contain errors
    assert_eq!(1, form.get_errors(false, true)?.count());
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

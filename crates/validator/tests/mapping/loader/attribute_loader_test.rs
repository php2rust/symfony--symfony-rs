//! Port of AttributeLoaderTest.php: the fixture classes and their
//! attributes are declared from PHP's recording
//! (`tests/data/fixtures.json`), the `_AttrMap_*` classes of the test file
//! included.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/AttributeLoaderTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::at_least_one_of::{AtLeastOneOf, AtLeastOneOfOptions};
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::choice::{Choice, ChoiceOptions};
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::email::{Email, EmailOptions};
use php2rs_rustfony_validator::constraints::existence::{Optional, Required};
use php2rs_rustfony_validator::constraints::expression::{
    Expression, ExpressionOptions, ExpressionSource,
};
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::is_true::IsTrue;
use php2rs_rustfony_validator::constraints::length::Length;
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::constraints::regex::Regex;
use php2rs_rustfony_validator::constraints::sequentially::Sequentially;
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::constraints::{Common, Names};
use php2rs_rustfony_validator::mapping::MetadataInterface;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};

use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::ConstraintA;

const NS: &str = "Symfony\\Component\\Validator\\Tests\\Mapping\\Loader\\";

fn entity() -> String {
    fixture("NestedAttribute\\Entity")
}

fn entity_parent() -> String {
    fixture("NestedAttribute\\EntityParent")
}

/// A class of the test file.
fn test_class(name: &str) -> String {
    format!("{NS}{name}")
}

fn not_null() -> ConstraintRef {
    shared(NotNull::new(None, Common::default()))
}

fn range_min(min: i64) -> Result<ConstraintRef, Box<dyn std::error::Error>> {
    Ok(shared(Range::new(RangeOptions {
        min: Value::Int(min),
        ..RangeOptions::default()
    })?))
}

fn payload(payload: &str) -> Common {
    Common {
        groups: None,
        payload: Value::string(payload),
    }
}

/// The `$expected` metadata of `Entity` in `testLoadClassMetadata()`.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's expected metadata, one statement per constraint"
)]
fn expected_entity() -> Result<ClassMetadata, Box<dyn std::error::Error>> {
    let mut expected = ClassMetadata::new(&entity());
    expected.set_group_sequence(GroupSequence::new(["Foo", "Entity"]))?;
    expected.add_constraint(shared(ConstraintA::new(Value::Null, Value::Null, None)))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Array(
            Value::string(fixture("CallbackClass")),
            "callback".to_owned(),
        ),
        Common::default(),
    )))?;
    expected.add_constraint(shared(Sequentially::new(
        list([shared(Expression::new(ExpressionOptions {
            expression: Some(ExpressionSource::String(PhpString::from(
                "this.getFirstName() != null",
            ))),
            ..ExpressionOptions::default()
        })?)]),
        Common::default(),
    )?))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Method("validateMe".to_owned()),
        payload("foo"),
    )))?;
    expected.add_constraint(shared(Callback::new(
        CallbackTarget::Method("validateMeStatic".to_owned()),
        Common::default(),
    )))?;
    expected.add_property_constraint("firstName", not_null())?;
    expected.add_property_constraint("firstName", range_min(3)?)?;
    expected.add_property_constraint(
        "firstName",
        shared(All::new(
            list([not_null(), range_min(3)?]),
            Common::default(),
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(All::new(
            list([not_null(), range_min(3)?]),
            Common::default(),
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(Collection::new(
            Some(vec![
                (
                    Key::from("foo"),
                    Field::from(vec![not_null(), range_min(3)?]),
                ),
                (Key::from("bar"), Field::from(range_min(5)?)),
                (
                    Key::from("baz"),
                    Field::from(shared(Required::new(
                        list([shared(Email::new(EmailOptions::default())?)]),
                        Common::default(),
                    )?)),
                ),
                (
                    Key::from("qux"),
                    Field::from(shared(Optional::new(
                        list([shared(NotBlank::new(NotBlankOptions::default()))]),
                        Common::default(),
                    )?)),
                ),
            ]),
            CollectionOptions {
                allow_extra_fields: Some(true),
                ..CollectionOptions::default()
            },
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(Choice::new(ChoiceOptions {
            message: Some("Must be one of %choices%".to_owned()),
            choices: Some(PhpArray::list([Value::string("A"), Value::string("B")])),
            ..ChoiceOptions::default()
        })),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(AtLeastOneOf::new(
            list([not_null(), range_min(3)?]),
            AtLeastOneOfOptions {
                message: Some("foo".to_owned()),
                include_internal_messages: Some(false),
                ..AtLeastOneOfOptions::default()
            },
        )?),
    )?;
    expected.add_property_constraint(
        "firstName",
        shared(Sequentially::new(
            list([
                shared(NotBlank::new(NotBlankOptions::default())),
                range_min(5)?,
            ]),
            Common::default(),
        )?),
    )?;
    expected.add_property_constraint("childA", shared(Valid::new(Common::default(), None)))?;
    expected.add_property_constraint("childB", shared(Valid::new(Common::default(), None)))?;
    expected.add_getter_constraint("lastName", not_null())?;
    expected.add_getter_method_constraint(
        "valid",
        "isValid",
        shared(IsTrue::new(None, Common::default())),
    )?;
    expected.add_getter_constraint("permissions", shared(IsTrue::new(None, Common::default())))?;
    expected.add_property_constraint(
        "other",
        shared(Type::new(
            Some(Names::from("integer")),
            None,
            Common::default(),
        )?),
    )?;
    Ok(expected)
}

/// The `$expected_parent` metadata of `EntityParent`.
fn expected_parent() -> Result<ClassMetadata, Box<dyn std::error::Error>> {
    let mut expected = ClassMetadata::new(&entity_parent());
    expected.add_property_constraint("other", not_null())?;
    Ok(expected)
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();
    let mut metadata = ClassMetadata::new(&entity());

    assert!(loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataReturnsFalseIfNotSuccessful() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();
    let mut metadata = ClassMetadata::new("\\stdClass");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadata() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();

    let mut metadata = ClassMetadata::new(&entity());

    loader.load_class_metadata(&mut metadata)?;

    assert_eq!(expected_entity()?, metadata);
    Ok(())
}

/// Test `MetaData` merge with parent attribute.
#[test]
fn testLoadParentClassMetadata() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();

    // Load Parent MetaData
    let mut parent_metadata = ClassMetadata::new(&entity_parent());
    loader.load_class_metadata(&mut parent_metadata)?;

    assert_eq!(expected_parent()?, parent_metadata);
    Ok(())
}

/// Test `MetaData` merge with parent attribute.
#[test]
fn testLoadClassMetadataAndMerge() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();

    // Load Parent MetaData
    let mut parent_metadata = ClassMetadata::new(&entity_parent());
    loader.load_class_metadata(&mut parent_metadata)?;

    let mut metadata = ClassMetadata::new(&entity());
    loader.load_class_metadata(&mut metadata)?;

    // Merge parent metaData.
    metadata.merge_constraints(&parent_metadata)?;

    let mut expected = expected_entity()?;
    expected.merge_constraints(&expected_parent()?)?;

    assert_eq!(expected, metadata);

    let other_metadata = metadata.get_property_metadata("other");
    assert_eq!(other_metadata.len(), 2);
    assert!(
        other_metadata[0].get_constraints()[0]
            .downcast_ref::<Type>()
            .is_some()
    );
    assert!(
        other_metadata[1].get_constraints()[0]
            .downcast_ref::<NotNull>()
            .is_some()
    );
    Ok(())
}

#[test]
fn testLoadGroupSequenceProviderAttribute() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();

    let class = fixture("NestedAttribute\\GroupSequenceProviderEntity");
    let mut metadata = ClassMetadata::new(&class);
    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&class);
    expected.set_group_sequence_provider(true)?;

    assert_eq!(expected, metadata);
    Ok(())
}

#[test]
fn testLoadExternalGroupSequenceProvider() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::default();

    let class = fixture("Attribute\\GroupProviderDto");
    let mut metadata = ClassMetadata::new(&class);
    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&class);
    expected.set_group_provider(Some(
        "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyGroupProvider".to_owned(),
    ));
    expected.set_group_sequence_provider(true)?;

    assert_eq!(expected, metadata);
    Ok(())
}

#[test]
fn testGetMappedClasses() {
    let classes = [
        ("App\\Entity\\User", vec!["App\\Entity\\User".to_owned()]),
        (
            "App\\Entity\\Product",
            vec!["App\\Entity\\Product".to_owned()],
        ),
        ("App\\Entity\\Order", vec!["App\\Entity\\Order".to_owned()]),
    ];
    let loader = AttributeLoader::new(
        false,
        classes
            .iter()
            .map(|(class, sources)| ((*class).to_owned(), sources.clone()))
            .collect(),
    );

    assert_eq!(
        classes.iter().map(|(class, _)| *class).collect::<Vec<_>>(),
        loader.get_mapped_classes()
    );
}

#[test]
fn testLoadClassMetadataReturnsFalseForUnmappedClass() -> TestResult {
    let loader = AttributeLoader::new(
        false,
        vec![(
            "App\\Entity\\User".to_owned(),
            vec!["App\\Entity\\User".to_owned()],
        )],
    );
    let mut metadata = ClassMetadata::new("App\\Entity\\Product");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataReturnsFalseForClassWithoutAttributes() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::new(
        false,
        vec![("stdClass".to_owned(), vec!["stdClass".to_owned()])],
    );
    let mut metadata = ClassMetadata::new("stdClass");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataForMappedClassWithAttributes() -> TestResult {
    declare_fixtures();
    let loader = AttributeLoader::new(false, vec![(entity(), vec![entity()])]);
    let mut metadata = ClassMetadata::new(&entity());

    assert!(loader.load_class_metadata(&mut metadata)?);

    assert_ne!(metadata.get_constraints().len(), 0);
    Ok(())
}

#[test]
fn testLoadClassMetadataFromExplicitAttributeMappings() -> TestResult {
    declare_fixtures();
    let target_class = test_class("_AttrMap_Target");
    let source_class = test_class("_AttrMap_Source");

    let loader = AttributeLoader::new(false, vec![(target_class.clone(), vec![source_class])]);
    let mut metadata = ClassMetadata::new(&target_class);

    assert!(loader.load_class_metadata(&mut metadata)?);
    assert!(
        metadata.get_property_metadata("name")[0].get_constraints()[0]
            .downcast_ref::<NotBlank>()
            .is_some()
    );
    Ok(())
}

#[test]
fn testLoadClassMetadataWithClassLevelConstraints() -> TestResult {
    declare_fixtures();
    let target_class = test_class("_AttrMap_Target");
    let source_class = test_class("_AttrMap_ClassLevelSource");

    let loader = AttributeLoader::new(false, vec![(target_class.clone(), vec![source_class])]);
    let mut metadata = ClassMetadata::new(&target_class);

    assert!(loader.load_class_metadata(&mut metadata)?);

    // Check that class-level constraints are added to the target
    let constraints = metadata.get_constraints();
    assert_eq!(constraints.len(), 2);

    // Check for Callback constraint
    let callback_constraint = constraints
        .iter()
        .find_map(|constraint| constraint.downcast_ref::<Callback>());
    assert!(matches!(
        callback_constraint.map(|c| &c.callback),
        Some(CallbackTarget::Method(name)) if name == "validateClass"
    ));

    // Check for Expression constraint
    let expression_constraint = constraints
        .iter()
        .find_map(|constraint| constraint.downcast_ref::<Expression>());
    assert!(matches!(
        expression_constraint.map(|c| &c.expression),
        Some(ExpressionSource::String(expression)) if expression.as_bytes() == b"this.name != null"
    ));

    // Check that property constraints are also added
    assert!(
        metadata.get_property_metadata("name")[0].get_constraints()[0]
            .downcast_ref::<NotBlank>()
            .is_some()
    );
    Ok(())
}

#[test]
fn testLoadClassMetadataMergesTargetOwnConstraints() -> TestResult {
    declare_fixtures();
    let target_class = test_class("_AttrMap_TargetWithOwnConstraints");
    let source_class = test_class("_AttrMap_ExtensionForTargetWithOwnConstraints");

    let loader = AttributeLoader::new(false, vec![(target_class.clone(), vec![source_class])]);
    let mut metadata = ClassMetadata::new(&target_class);

    assert!(loader.load_class_metadata(&mut metadata)?);

    // The target's own constraints must be merged with the extension's, not discarded.
    let mut constraints = Vec::new();
    for property_metadata in metadata.get_property_metadata("value") {
        constraints.extend(property_metadata.get_constraints().iter().cloned());
    }

    let constraint_classes: Vec<&str> = constraints.iter().map(|c| c.class()).collect();
    assert_eq!(constraint_classes.len(), 2);
    assert!(
        constraint_classes.contains(&Length::CLASS),
        "The target class' own constraints are dropped."
    );
    assert!(
        constraint_classes.contains(&Regex::CLASS),
        "The extension class constraints are dropped."
    );
    Ok(())
}

#[test]
fn testLoadGroupSequenceCascadeCurrentGroupAttribute() -> TestResult {
    declare_fixtures();
    super::file_loader_common::load_group_sequence_cascading_the_current_group(
        &AttributeLoader::default(),
        &fixture("Attribute\\GroupSequenceCascadeEntity"),
    )
}

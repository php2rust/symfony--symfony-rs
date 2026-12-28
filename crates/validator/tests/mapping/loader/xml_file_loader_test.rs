//! Port of XmlFileLoaderTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/XmlFileLoaderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::regex::Regex;
use php2rs_rustfony_validator::constraints::traverse::Traverse;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::MetadataInterface;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{LoaderInterface, XmlFileLoader};

use super::file_loader_common::{
    entity, expected_entity, load_group_sequence_cascading_the_current_group, mapping_file,
};
use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::{
    ConstraintWithNamedArguments, ConstraintWithRequiredArgument,
    ConstraintWithoutValueWithNamedArguments,
};

fn loader(name: &str) -> XmlFileLoader {
    declare_fixtures();
    XmlFileLoader::new(mapping_file(name))
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() -> TestResult {
    let loader = loader("constraint-mapping.xml");
    let mut metadata = ClassMetadata::new(&entity());

    assert!(loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataReturnsFalseIfNotSuccessful() -> TestResult {
    let loader = loader("constraint-mapping.xml");
    let mut metadata = ClassMetadata::new("\\stdClass");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadata() -> TestResult {
    let loader = loader("constraint-mapping.xml");
    let mut metadata = ClassMetadata::new(&entity());

    loader.load_class_metadata(&mut metadata)?;

    let expected = expected_entity(vec![
        shared(Traverse::new(Some(false))),
        shared(ConstraintWithNamedArguments::new(
            Value::string("foo"),
            None,
        )),
        shared(ConstraintWithNamedArguments::new(
            Value::Array(PhpArray::list([Value::string("foo"), Value::string("bar")])),
            None,
        )),
        shared(ConstraintWithoutValueWithNamedArguments::new(Some(vec![
            "foo".to_owned(),
        ]))),
    ])?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadClassMetadataWithNonStrings() -> TestResult {
    let loader = loader("constraint-mapping-non-strings.xml");
    let mut metadata = ClassMetadata::new(&entity());

    loader.load_class_metadata(&mut metadata)?;

    let properties = metadata.get_property_metadata("firstName");
    let constraints = properties
        .first()
        .map_or_else(Vec::new, |p| p.get_constraints());
    let regex = constraints.first().and_then(|c| c.downcast_ref::<Regex>());

    assert_eq!(regex.map(|r| r.r#match), Some(false));
    Ok(())
}

#[test]
fn testLoadClassMetadataWithRequiredArguments() -> TestResult {
    let loader = loader("constraint-mapping-required-arg.xml");
    let mut metadata = ClassMetadata::new(&fixture("Entity_81"));

    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&fixture("Entity_81"));
    expected.add_property_constraint("title", shared(ConstraintWithRequiredArgument::new("X")))?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadGroupSequenceProvider() -> TestResult {
    let loader = loader("constraint-mapping.xml");
    let class = fixture("NestedAttribute\\GroupSequenceProviderEntity");
    let mut metadata = ClassMetadata::new(&class);

    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&class);
    expected.set_group_sequence_provider(true)?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadGroupProvider() -> TestResult {
    let loader = loader("constraint-mapping.xml");
    let class = fixture("Attribute\\GroupProviderDto");
    let mut metadata = ClassMetadata::new(&class);

    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&class);
    expected.set_group_provider(Some(
        "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyGroupProvider".to_owned(),
    ));
    expected.set_group_sequence_provider(true)?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testThrowExceptionIfDocTypeIsSet() {
    let loader = loader("withdoctype.xml");
    let mut metadata = ClassMetadata::new(&entity());

    let result = loader.load_class_metadata(&mut metadata);

    assert!(
        result.as_ref().is_err_and(|e| e.class == Class::Mapping),
        "{result:?}"
    );
}

#[test]
fn testDoNotModifyStateIfExceptionIsThrown() {
    let loader = loader("withdoctype.xml");
    let mut metadata = ClassMetadata::new(&entity());

    if loader
        .load_class_metadata(&mut metadata)
        .is_err_and(|e| e.class == Class::Mapping)
    {
        let result = loader.load_class_metadata(&mut metadata);
        assert!(
            result.as_ref().is_err_and(|e| e.class == Class::Mapping),
            "{result:?}"
        );
    }
}

#[test]
fn testLoadGroupSequenceCascadingTheCurrentGroup() -> TestResult {
    load_group_sequence_cascading_the_current_group(
        &loader("constraint-mapping.xml"),
        &fixture("GroupSequenceCascadeEntity"),
    )
}

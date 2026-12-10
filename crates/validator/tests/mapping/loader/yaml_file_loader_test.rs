//! Port of YamlFileLoaderTest.php.
//!
//! `testSchemaAcceptsTheFilesTheLoaderAccepts` checks
//! `Mapping/Loader/schema/validation.schema.json` with opis/json-schema,
//! which has no Rust port here: it stays pending.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/YamlFileLoaderTest.php

use php_value::{PhpArray, Value};
use symfony_validator::constraints::range::RangeOptions;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{LoaderInterface, YamlFileLoader};

use super::file_loader_common::{entity, expected_entity, mapping_file, range};
use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::{
    ConstraintWithNamedArguments, ConstraintWithRequiredArgument,
    ConstraintWithoutValueWithNamedArguments,
};

fn loader(name: &str) -> YamlFileLoader {
    declare_fixtures();
    YamlFileLoader::new(mapping_file(name))
}

#[test]
fn testLoadClassMetadataReturnsFalseIfEmpty() -> TestResult {
    let loader = loader("empty-mapping.yml");
    let mut metadata = ClassMetadata::new(&entity());

    assert!(!loader.load_class_metadata(&mut metadata)?);

    assert_eq!(loader.classes()?, PhpArray::new());
    Ok(())
}

#[test]
fn testInvalidYamlFiles() {
    for path in ["nonvalid-mapping.yml", "bad-format.yml"] {
        let loader = loader(path);
        let mut metadata = ClassMetadata::new(&entity());

        let result = loader.load_class_metadata(&mut metadata);

        assert!(
            result
                .as_ref()
                .is_err_and(|e| e.is_a("InvalidArgumentException")),
            "{path}: {result:?}"
        );
    }
}

#[test]
fn testDoNotModifyStateIfExceptionIsThrown() {
    let loader = loader("nonvalid-mapping.yml");
    let mut metadata = ClassMetadata::new(&entity());
    if loader
        .load_class_metadata(&mut metadata)
        .is_err_and(|e| e.is_a("InvalidArgumentException"))
    {
        // Call again. Again an exception should be thrown
        let result = loader.load_class_metadata(&mut metadata);
        assert!(
            result
                .as_ref()
                .is_err_and(|e| e.is_a("InvalidArgumentException")),
            "{result:?}"
        );
    }
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() -> TestResult {
    let loader = loader("constraint-mapping.yml");
    let mut metadata = ClassMetadata::new(&entity());

    assert!(loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadataReturnsFalseIfNotSuccessful() -> TestResult {
    let loader = loader("constraint-mapping.yml");
    let mut metadata = ClassMetadata::new("stdClass");

    assert!(!loader.load_class_metadata(&mut metadata)?);
    Ok(())
}

#[test]
fn testLoadClassMetadata() -> TestResult {
    let loader = loader("constraint-mapping.yml");
    let mut metadata = ClassMetadata::new(&entity());

    loader.load_class_metadata(&mut metadata)?;

    let expected = expected_entity(vec![
        shared(ConstraintWithoutValueWithNamedArguments::new(None)),
        shared(ConstraintWithNamedArguments::new(
            Value::string("foo"),
            None,
        )),
        shared(ConstraintWithNamedArguments::new(
            Value::Array(PhpArray::list([Value::string("foo"), Value::string("bar")])),
            None,
        )),
    ])?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadClassMetadataWithConstants() -> TestResult {
    let loader = loader("mapping-with-constants.yml");
    let mut metadata = ClassMetadata::new(&entity());

    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&entity());
    expected.add_property_constraint(
        "firstName",
        range(RangeOptions {
            max: Value::Int(i64::MAX),
            ..RangeOptions::default()
        })?,
    )?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadClassMetadataWithRequiredArguments() -> TestResult {
    let loader = loader("constraint-mapping-required-arg.yml");
    let mut metadata = ClassMetadata::new(&fixture("Entity_81"));

    loader.load_class_metadata(&mut metadata)?;

    let mut expected = ClassMetadata::new(&fixture("Entity_81"));
    expected.add_property_constraint("title", shared(ConstraintWithRequiredArgument::new("X")))?;

    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn testLoadGroupSequenceProvider() -> TestResult {
    let loader = loader("constraint-mapping.yml");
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
    let loader = loader("constraint-mapping.yml");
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

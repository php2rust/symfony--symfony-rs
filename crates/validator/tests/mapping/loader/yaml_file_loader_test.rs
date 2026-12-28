//! Port of YamlFileLoaderTest.php.
//!
//! `testSchemaAcceptsTheFilesTheLoaderAccepts` checks the mapping files
//! with `resources/schema/validation.schema.json` (upstream's
//! `Mapping/Loader/schema/validation.schema.json`) and the opis/json-schema
//! port.
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/YamlFileLoaderTest.php

use opis_json_schema::error_formatter::Multiple;
use opis_json_schema::{ErrorFormatter, StopAt, Validator};
use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use php2rs_rustfony_validator::constraints::range::RangeOptions;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{LoaderInterface, YamlFileLoader};
use symfony_yaml::{Flags, TaggedValue};

use super::file_loader_common::{
    entity, expected_entity, load_group_sequence_cascading_the_current_group, mapping_file, range,
};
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

#[test]
fn testSchemaAcceptsTheFilesTheLoaderAccepts() -> TestResult {
    declare_fixtures();
    let validator = Validator::new(None, 100, StopAt::MaxErrors);
    let schema = json::decode_object(
        &std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/schema/validation.schema.json"
        ))?,
        512,
        false,
    )?;
    let mut failures = PhpArray::new();

    let mut files: Vec<_> = std::fs::read_dir(mapping_file(""))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    for file in files {
        if file.extension().is_none_or(|ext| ext != "yml") {
            continue;
        }
        let path = file.to_string_lossy().into_owned();
        let loader = YamlFileLoader::new(path.clone());
        let accepted = loader.get_mapped_classes().and_then(|classes| {
            classes.iter().try_for_each(|class| {
                loader
                    .load_class_metadata(&mut ClassMetadata::new(class))
                    .map(drop)
            })
        });
        if accepted.is_err() {
            continue;
        }

        let Ok(data) = symfony_yaml::parse_file(
            &path,
            Flags::PARSE_CONSTANT | Flags::PARSE_CUSTOM_TAGS | Flags::PARSE_OBJECT_FOR_MAP,
        ) else {
            // A file that does not parse made the loader fail above.
            continue;
        };
        if data.is_null() {
            continue;
        }

        let result = validator.validate(&to_json_data(&data), schema.clone(), None, None)?;

        if let Some(error) = result.error() {
            let name = file
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            failures.insert(
                name,
                Value::Array(ErrorFormatter::new().format(error, Multiple::First, None, None)),
            );
        }
    }

    assert_eq!(failures, PhpArray::new());
    Ok(())
}

/// `self::toJsonData($value)`.
fn to_json_data(value: &Value) -> Value {
    let object = value.as_object();
    if let Some(tagged) = object.and_then(|o| o.downcast_ref::<TaggedValue>()) {
        return to_json_data(tagged.get_value());
    }
    if let Some(case) = object.and_then(|o| o.downcast_ref::<EnumCase>()) {
        return Value::from(case.name());
    }
    if let Some(object) = object.filter(|o| o.downcast_ref::<StdClass>().is_some()) {
        return StdClass::object(map(&object.properties()));
    }
    match value {
        Value::Array(array) => Value::Array(map(array)),
        _ => value.clone(),
    }
}

/// `array_map(self::toJsonData(...), $array)`.
fn map(array: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        out.insert(key.clone(), to_json_data(value));
    }
    out
}

#[test]
fn testLoadGroupSequenceCascadingTheCurrentGroup() -> TestResult {
    load_group_sequence_cascading_the_current_group(
        &loader("constraint-mapping.yml"),
        &fixture("GroupSequenceCascadeEntity"),
    )
}

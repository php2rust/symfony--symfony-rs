//! Upstream: symfony/object-mapper Tests/Metadata/MetadataExportTest.php

use std::collections::BTreeSet;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_object_mapper::metadata::{
    ClassMetadata, ClassMetadataFactoryInterface, Mapping, PropertyMetadata,
    PropertyMetadataFactoryInterface, PropertyNameCollectionFactoryInterface,
    ReflectionPropertyNameCollectionFactory, mapping,
};
use rstest::rstest;
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::deep_clone::{self, Property, Restored, State};
use symfony_var_exporter::php_file::include_exported;

use super::{class_factory, property_factory, without_constructor};
use crate::object_mapper_test::{fx, s};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Lets the exporter read and build a `Mapping`, as PHP does by
/// reflection.
fn register_mapping() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        deep_clone::register_class(
            mapping::CLASS,
            Arc::new(|object: &Object| {
                let properties = object.properties();
                Some(State::Properties {
                    properties: properties
                        .iter()
                        .map(|(name, value)| {
                            Property::new(mapping::CLASS, name.clone(), value.clone())
                        })
                        .collect(),
                    wakeup: false,
                })
            }),
            Arc::new(|restored| {
                let Restored::Properties(properties) = restored else {
                    return Err(symfony_var_exporter::Error("no properties".to_owned()));
                };
                let at = |name: &str| {
                    properties
                        .iter()
                        .find(|property| property.name == Key::from(name))
                        .map_or_default(|property| property.value.clone())
                };
                let text = |name: &str| {
                    at(name)
                        .as_string()
                        .map(|text| text.to_string_lossy().into_owned())
                };
                Ok(php2rs_compatibility_tools::value::value::new_object(
                    Mapping::new(
                        text("target").as_deref(),
                        text("source").as_deref(),
                        at("if"),
                        at("transform"),
                        text("targetClass").as_deref(),
                    ),
                ))
            }),
        );
    });
}

fn source_with_metadata() -> (Object, Object) {
    (
        fx(
            "PrivateParentProperty\\ChildEntity",
            &[Value::Int(1), s("foo")],
        ),
        without_constructor("PrivateParentProperty\\ChildEntityDto"),
    )
}

fn metadata_of_the_target() -> (Object, Object) {
    (
        fx("ClassMap\\Cost", &[Value::Int(1), Value::Int(2)]),
        fx("ClassMap\\CostRequestWithSourceAndAutoMappedView", &[]),
    )
}

fn private_property_read_through_get() -> (Object, Object) {
    (
        fx("MagicGet\\MagicGetUser", &[]),
        fx("MagicGet\\MagicGetUserView", &[]),
    )
}

fn property_names(source: &Object, target: &Object) -> Result<BTreeSet<String>, String> {
    let factory = ReflectionPropertyNameCollectionFactory::new();
    let mut names = BTreeSet::new();
    for object in [source, target] {
        let of_object = factory.create(object).map_err(|e| e.message())?;
        names.extend(of_object.iter().cloned());
    }
    Ok(names)
}

/// `collectObjectTypes()`.
fn collect_object_types(value: &Value, objects: &mut Vec<String>) {
    match value {
        Value::Object(object) => objects.push(object.class().to_owned()),
        Value::Array(array) => {
            for item in array.values() {
                collect_object_types(item, objects);
            }
        }
        _ => {}
    }
}

#[track_caller]
fn assert_only_mappings_are_objects(value: &Value, message: &str) {
    let mut objects = Vec::new();
    collect_object_types(value, &mut objects);
    assert!(
        objects.iter().all(|class| class == mapping::CLASS),
        "{message}: only Mapping instances may be objects"
    );
    let (_, is_static) = VarExporter::export_static(value).expect("an exported value");
    assert_eq!(
        objects.is_empty(),
        is_static,
        "{message}: static iff it carries no Mapping"
    );
}

/// `eval('return '.VarExporter::export($value).';')`.
fn round_trip(value: &Value) -> Result<Value, Box<dyn std::error::Error>> {
    let mut code = b"<?php return ".to_vec();
    code.extend(VarExporter::export_bytes(value)?);
    code.push(b';');
    let value = include_exported(&code)
        .map_err(|e| e.message)?
        .map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

fn names_value(names: &[String]) -> Value {
    Value::Array(PhpArray::list(
        names.iter().map(|name| Value::string(name.as_str())),
    ))
}

#[rstest]
#[case::source_carries_the_metadata_and_the_target_has_a_constructor(source_with_metadata())]
#[case::metadata_is_read_from_the_target(metadata_of_the_target())]
#[case::private_property_read_through_get(private_property_read_through_get())]
fn testMetadataIsStaticExceptForTheMappingsItCarries(
    #[case] (source, target): (Object, Object),
) -> TestResult {
    register_mapping();
    let names = ReflectionPropertyNameCollectionFactory::new();
    let text = |e: php2rs_rustfony_object_mapper::exception::Error| e.message();

    let class_metadata = class_factory().create(&source, &target).map_err(text)?;
    assert_only_mappings_are_objects(&class_metadata.to_value(), "class metadata");
    for (object, message) in [
        (&source, "source property names"),
        (&target, "target property names"),
    ] {
        let names = names.create(object).map_err(text)?;
        assert_only_mappings_are_objects(&names_value(&names), message);
    }

    let properties = property_names(&source, &target)?;
    assert!(!properties.is_empty());

    let factory = property_factory();
    for property in properties {
        let metadata = factory.create(&source, &target, &property).map_err(text)?;
        assert_only_mappings_are_objects(&metadata.to_value(), &property);
    }
    Ok(())
}

#[rstest]
#[case::source_carries_the_metadata_and_the_target_has_a_constructor(source_with_metadata())]
#[case::metadata_is_read_from_the_target(metadata_of_the_target())]
#[case::private_property_read_through_get(private_property_read_through_get())]
fn testMetadataSurvivesAVarExporterRoundTrip(
    #[case] (source, target): (Object, Object),
) -> TestResult {
    register_mapping();
    let text = |e: php2rs_rustfony_object_mapper::exception::Error| e.message();

    let class_metadata = class_factory().create(&source, &target).map_err(text)?;
    assert_eq!(
        Some((*class_metadata).clone()),
        ClassMetadata::from_value(&round_trip(&class_metadata.to_value())?)
    );

    let factory = property_factory();
    for property in property_names(&source, &target)? {
        let metadata = factory.create(&source, &target, &property).map_err(text)?;
        assert_eq!(
            Some((*metadata).clone()),
            PropertyMetadata::from_value(&round_trip(&metadata.to_value())?),
            "{property}"
        );
    }
    Ok(())
}

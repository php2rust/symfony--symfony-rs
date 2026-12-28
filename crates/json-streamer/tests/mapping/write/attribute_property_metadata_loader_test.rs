//! Port of symfony/json-streamer Tests/Mapping/Write/AttributePropertyMetadataLoaderTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Mapping/Write/AttributePropertyMetadataLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::mapping::write::AttributePropertyMetadataLoader;
use php2rs_rustfony_json_streamer::mapping::{
    PropertyMetadata, PropertyMetadataLoader, PropertyMetadataLoaderInterface, ValueTransformerRef,
};
use php2rs_rustfony_json_streamer::transformer::DateTimeValueObjectTransformer;
use php2rs_rustfony_json_streamer::transformers::{Transformer, TransformerMap};
use symfony_type_info::Type;

use crate::declared::{declare, model};
use crate::fixtures::{
    BooleanToStringValueTransformer, DoubleIntAndCastToStringValueTransformer, property,
    service_container, transformer_class, value_object,
};
use crate::mapping::{context, keys, no_options, type_resolver};
use crate::support::assert_invalid_argument;

const PROPERTY_VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\PropertyValueTransformerInterface";
const VALUE_OBJECT_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\ValueObjectTransformerInterface";
const DATE_TIME_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer";

fn loader(transformers: Arc<TransformerMap>) -> AttributePropertyMetadataLoader {
    declare();
    AttributePropertyMetadataLoader::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        transformers,
        type_resolver(),
    )
}

fn load(
    loader: &AttributePropertyMetadataLoader,
    class: &str,
) -> php2rs_rustfony_json_streamer::Result<php2rs_rustfony_json_streamer::mapping::Metadata> {
    loader.load(class, &no_options(), &context(Type::object_of(class)))
}

#[test]
fn testRetrieveStreamedName() {
    let loader = loader(service_container(Vec::new()));
    let metadata = load(&loader, &model("DummyWithNameAttributes")).unwrap();
    assert_eq!(vec!["@id", "name"], keys(&metadata));
}

#[test]
fn testRetrieveValueTransformer() {
    let loader = loader(service_container(vec![
        (
            transformer_class("DoubleIntAndCastToStringValueTransformer"),
            property(DoubleIntAndCastToStringValueTransformer),
        ),
        (
            transformer_class("BooleanToStringValueTransformer"),
            property(BooleanToStringValueTransformer),
        ),
    ]));
    let metadata = load(&loader, &model("DummyWithValueTransformerAttributes")).unwrap();

    assert_eq!(vec!["id", "active", "name", "range"], keys(&metadata));
    assert_eq!(
        &PropertyMetadata::new(
            Some("id".to_owned()),
            Type::string(),
            vec![ValueTransformerRef::Service(transformer_class(
                "DoubleIntAndCastToStringValueTransformer"
            ))]
        ),
        metadata.get("id").unwrap()
    );
    assert_eq!(
        &PropertyMetadata::new(
            Some("active".to_owned()),
            Type::string(),
            vec![ValueTransformerRef::Service(transformer_class(
                "BooleanToStringValueTransformer"
            ))]
        ),
        metadata.get("active").unwrap()
    );

    let name = metadata.get("name").unwrap();
    assert_eq!(Some("name"), name.name());
    assert_eq!(&Type::string(), name.get_type());
    assert_eq!(1, name.value_transformers().len());
    let ValueTransformerRef::Closure(closure) = &name.value_transformers()[0] else {
        panic!("a closure");
    };
    assert_eq!(
        Value::string("foo"),
        closure.call(&[Value::string("FOO")]).unwrap()
    );

    let range = metadata.get("range").unwrap();
    assert_eq!(Some("range"), range.name());
    assert_eq!(&Type::string(), range.get_type());
    assert_eq!(1, range.value_transformers().len());
    let ValueTransformerRef::Closure(closure) = &range.value_transformers()[0] else {
        panic!("a closure");
    };
    assert_eq!(
        Value::string("10..20"),
        closure
            .call(&[Value::Array(PhpArray::list([
                Value::Int(10),
                Value::Int(20)
            ]))])
            .unwrap()
    );
}

#[test]
fn testThrowWhenCannotRetrieveValueTransformer() {
    let loader = loader(service_container(Vec::new()));
    let error = load(&loader, &model("DummyWithValueTransformerAttributes")).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!(
            "You have requested a non-existent property value transformer service \"{}\". Did you implement \"{PROPERTY_VALUE_TRANSFORMER_INTERFACE}\"?",
            transformer_class("DoubleIntAndCastToStringValueTransformer")
        ),
    );
}

#[test]
fn testThrowWhenValueObjectTransformer() {
    let loader = loader(service_container(vec![(
        DATE_TIME_VALUE_OBJECT_TRANSFORMER.to_owned(),
        value_object(DateTimeValueObjectTransformer),
    )]));
    let error = load(&loader, &model("DummyWithValueObjectTransformerAttributes")).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!(
            "\"{DATE_TIME_VALUE_OBJECT_TRANSFORMER}\" is a \"{VALUE_OBJECT_TRANSFORMER_INTERFACE}\" and must not be specified as a property value transformer."
        ),
    );
}

#[test]
fn testThrowWhenInvalidValueTransformer() {
    let loader = loader(service_container(vec![
        (
            transformer_class("DoubleIntAndCastToStringValueTransformer"),
            Transformer::Other("bool".to_owned()),
        ),
        (
            transformer_class("BooleanToStringValueTransformer"),
            property(BooleanToStringValueTransformer),
        ),
    ]));
    let error = load(&loader, &model("DummyWithValueTransformerAttributes")).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!(
            "The \"{}\" property value transformer service does not implement \"{PROPERTY_VALUE_TRANSFORMER_INTERFACE}\".",
            transformer_class("DoubleIntAndCastToStringValueTransformer")
        ),
    );
}

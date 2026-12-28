//! Port of JsonStreamerBundleTest.php.
//!
//! Upstream: symfony/json-streamer Tests/JsonStreamerBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_streamer::attribute::json_streamable;
use php2rs_rustfony_json_streamer::bundle::JsonStreamerBundle;
use php2rs_rustfony_json_streamer::dependency_injection::VALUE_OBJECT_TRANSFORMER_INTERFACE;
use php2rs_rustfony_json_streamer::dependency_injection::services::{
    self, JSON_STREAM_READER, JSON_STREAM_WRITER, JsonStreamerObject,
};
use php2rs_rustfony_json_streamer::json_stream_reader::Input;
use php2rs_rustfony_json_streamer::transformer::ValueObjectTransformerInterface;
use rstest::rstest;
use symfony_bundle_test::{TestKernel, get, load, public_aliases, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::kernel::{AbstractKernel, KernelInterface as _};
use symfony_type_info::Type;
use symfony_type_info::bundle::TypeInfoBundle;

use crate::declared::{assert_equals, declare, fixture, model, new, set, value};
use crate::fixtures::{HeightValueObjectTransformer, transformer_class, value_object};

type Kernel = Arc<AbstractKernel<TestKernel>>;

fn classes(registry: &mut ClassRegistry) {
    declare();
    symfony_type_info::services::register_classes(registry);
    services::register_classes(registry);
    let mut dummy = ClassMetadata::class(&model("StreamableDummy"));
    dummy.attributes.push(AttributeMetadata {
        class: json_streamable::CLASS.to_owned(),
        arguments: PhpArray::new(),
    });
    registry.add_class(dummy);
    let transformer = transformer_class("HeightValueObjectTransformer");
    registry.add_class(
        ClassMetadata::class(&transformer)
            .with_interfaces(&[VALUE_OBJECT_TRANSFORMER_INTERFACE])
            .with_method(
                MethodMetadata::public("getValueObjectClassName")
                    .with_static(true)
                    .with_returns(Value::from(
                        ValueObjectTransformerInterface::value_object_class_name(
                            &HeightValueObjectTransformer,
                        ),
                    )),
            )
            .with_constructor(move |_| {
                Ok(JsonStreamerObject::transformer(
                    transformer.clone(),
                    value_object(HeightValueObjectTransformer),
                ))
            }),
    );
}

/// `new TestJsonStreamerKernel(...)`.
fn kernel(config: PhpArray, with_type_info: bool) -> TestKernel {
    TestKernel::new(
        "Symfony\\Component\\JsonStreamer\\Tests\\TestJsonStreamerKernel",
        &registry(classes),
        || {
            vec![
                Arc::new(TypeInfoBundle::bundle()) as _,
                Arc::new(JsonStreamerBundle::bundle()) as _,
            ]
        },
    )
    .with_configuration(move |container| {
        container.extension("json_streamer", config.clone(), false)?;
        if !with_type_info {
            container.extension("type_info", php_array!["enabled" => false], false)?;
        }
        let services = container.services()?;
        for class in [
            model("StreamableDummy"),
            transformer_class("HeightValueObjectTransformer"),
        ] {
            services.set(Some(&class), None)?.autoconfigure(true)?;
        }
        public_aliases(
            container,
            &[
                ("test.stream_writer", "json_streamer.stream_writer"),
                ("test.stream_reader", "json_streamer.stream_reader"),
                ("test.cache_warmer", ".json_streamer.cache_warmer.streamer"),
            ],
        )
    })
}

fn boot(config: PhpArray) -> Kernel {
    kernel(config, true).boot()
}

/// `new StreamableDummy()`, with a height of 10 meters.
fn dummy() -> Value {
    let dummy = new(&model("StreamableDummy"), &[]);
    let height = value(
        &fixture("ValueObject\\Height"),
        &[Value::Int(10), Value::from("meters")],
    );
    set(&dummy, "height", height);
    Value::Object(dummy)
}

/// `(string) $kernel->getContainer()->get('test.stream_writer')->write(...)`.
fn write(kernel: &Kernel, data: Value) -> String {
    let writer = JsonStreamerObject::writer_of(&get(kernel, "test.stream_writer")).unwrap();
    let ty = Type::object_of(&model("StreamableDummy"));
    writer
        .write(data, &ty, &PhpArray::new())
        .unwrap()
        .to_string()
}

/// `glob($container->getParameter('kernel.cache_dir').'/json_streamer/'.$dir.'/*.php')`.
fn files(kernel: &Kernel, dir: &str) -> Vec<String> {
    let path = format!("{}/json_streamer/{dir}", kernel.get_cache_dir());
    std::fs::read_dir(path).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .filter(|file: &String| {
                    let extension = std::path::Path::new(file).extension();
                    extension.is_some_and(|extension| extension == "php")
                })
                .collect()
        },
    )
}

fn warm_up(kernel: &Kernel) {
    let warmer = JsonStreamerObject::cache_warmer_of(&get(kernel, "test.cache_warmer")).unwrap();
    warmer.warm_up(&kernel.get_cache_dir(), None).unwrap();
}

#[test]
fn testTheStreamWriterUsesTheAutoconfiguredTransformers() {
    let kernel = boot(PhpArray::new());

    assert_eq!(r#"{"@id":1,"height":"10 meters"}"#, write(&kernel, dummy()));
}

#[test]
fn testTheStreamReaderUsesTheAutoconfiguredTransformers() {
    let kernel = boot(PhpArray::new());
    let reader = JsonStreamerObject::reader_of(&get(&kernel, "test.stream_reader")).unwrap();

    let expected = new(&model("StreamableDummy"), &[]);
    set(&expected, "id", 2);
    let height = value(
        &fixture("ValueObject\\Height"),
        &[Value::Int(20), Value::from("meters")],
    );
    set(&expected, "height", height);

    let read = reader
        .read(
            Input::String(br#"{"@id": 2, "height": "20 meters"}"#),
            &Type::object_of(&model("StreamableDummy")),
            &PhpArray::new(),
        )
        .unwrap();
    assert_equals(&Value::Object(expected), &read);
}

#[test]
fn testTheDefaultOptionsAreForwarded() {
    let kernel = boot(php_array![
        "default_options" => php_array!["include_null_properties" => true]
    ]);

    assert_eq!(
        r#"{"@id":1,"name":null,"height":"10 meters"}"#,
        write(&kernel, dummy())
    );
}

#[test]
fn testTheStreamableClassesAreWarmedUp() {
    let kernel = boot(PhpArray::new());

    warm_up(&kernel);

    assert_eq!(2, files(&kernel, "stream_writer").len());
}

#[test]
fn testTheStreamableClassesAreWarmedUpWithTheDefaultOptions() {
    let kernel = boot(php_array![
        "default_options" => php_array!["cache_variant" => "api"]
    ]);

    warm_up(&kernel);

    let writers = files(&kernel, "stream_writer");
    assert_eq!(2, writers.len());
    assert!(writers.iter().all(|file| file.ends_with(".api.php")));
    let readers = files(&kernel, "stream_reader");
    assert_eq!(4, readers.len());
    assert!(
        readers
            .iter()
            .all(|file| file.ends_with(".api.php") || file.ends_with(".api.stream.php"))
    );
}

#[test]
fn testTypeInfoIsReportedAsRequired() {
    let error = kernel(PhpArray::new(), false).try_boot().unwrap_err();

    assert_eq!(
        "JsonStreamer support cannot be enabled as the TypeInfo component is not enabled. Try setting \"type_info.enabled\" to true.",
        error.message()
    );
}

/// `$bundle->getContainerExtension()->load([$config], new ContainerBuilder())`.
fn load_config(config: PhpArray) -> symfony_dependency_injection::Result<ContainerBuilder> {
    let bundle = JsonStreamerBundle::bundle();
    load(&bundle, &[Value::Array(config)], ContainerBuilder::new())
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = load_config(php_array!["enabled" => false]).unwrap();

    assert!(!container.has_definition("json_streamer.stream_writer"));
    assert!(!container.has_definition(".json_streamer.cache_warmer.streamer"));
}

#[rstest]
#[case("api.v2", r#""api.v2""#)]
#[case("api\n", r#""api\n""#)]
fn testTheCacheVariantDefaultOptionIsValidated(#[case] variant: &str, #[case] given: &str) {
    let error = load_config(php_array![
        "default_options" => php_array!["cache_variant" => variant]
    ])
    .unwrap_err();

    let message =
        format!("The \"cache_variant\" option must match \"[a-zA-Z0-9_-]+\", {given} given.");
    assert!(error.message().contains(&message), "{}", error.message());
}

#[test]
fn testTheCacheVariantDefaultOptionAcceptsAnEnvVarWithoutDefault() {
    let config = php_array![
        "default_options" => php_array!["cache_variant" => "%env(JSON_STREAMER_CACHE_VARIANT)%"]
    ];
    let kernel = kernel(config, true).create();

    let name = "JSON_STREAMER_CACHE_VARIANT";
    kernel.globals().server.insert(name, Value::from("api"));
    kernel.boot().unwrap();
    // Upstream does not read the stream: its height is not initialized
    let writer = JsonStreamerObject::writer_of(&get(&kernel, "test.stream_writer")).unwrap();
    let ty = Type::object_of(&model("StreamableDummy"));
    let dummy = Value::Object(new(&model("StreamableDummy"), &[]));
    writer.write(dummy, &ty, &PhpArray::new()).unwrap_err();

    let writers = files(&kernel, "stream_writer");
    assert_eq!(1, writers.len());
    assert!(writers[0].ends_with(".api.php"));
}

#[test]
fn testTheStreamerIsAutowiredByItsInterfaces() {
    let container = load_config(PhpArray::new()).unwrap();
    let alias = |id: &str| container.get_alias(id).unwrap();

    for (interface, id) in [
        ("StreamWriterInterface", "json_streamer.stream_writer"),
        ("StreamReaderInterface", "json_streamer.stream_reader"),
    ] {
        let interface = format!("Symfony\\Component\\JsonStreamer\\{interface}");
        assert_eq!(id, alias(&interface).id());
    }
    assert!(alias(JSON_STREAM_WRITER).is_deprecated());
    assert!(alias(JSON_STREAM_READER).is_deprecated());
}

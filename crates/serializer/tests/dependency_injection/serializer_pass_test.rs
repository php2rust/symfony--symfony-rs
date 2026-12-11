//! SerializerPassTest.php at symfony/serializer.
//!
//! The tests that compile and dump a container with
//! `NamedSerializerNestedNormalizersPass` (not ported yet) stay pending.
//!
//! Upstream: symfony/serializer Tests/DependencyInjection/SerializerPassTest.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::compiler::{CompilerPassInterface, ResolveChildDefinitionsPass};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};
use symfony_serializer::dependency_injection::SerializerPass;

const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const TRACEABLE_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer";
const TRACEABLE_ENCODER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder";
const TRACEABLE_SERIALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";
const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// `new ContainerBuilder()` with `kernel.debug`.
fn container(debug: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", debug).unwrap();
    container
}

fn register(container: &mut ContainerBuilder, id: &str) -> Definition {
    container.register(id, None).unwrap()
}

fn null_args() -> PhpArray {
    php_array![Value::Null, Value::Null]
}

fn null_args_and_context() -> PhpArray {
    php_array![Value::Null, Value::Null, PhpArray::new()]
}

fn process(container: &mut ContainerBuilder) -> symfony_dependency_injection::Result<()> {
    SerializerPass::new().process(container)
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// A value as PHPUnit's `assertEquals()` sees it: a `Reference` compares
/// as its id (`Reference::__toString()`).
fn loose(value: &Value) -> Value {
    if let Some(reference) = Reference::from_value(value) {
        return Value::from(reference.id());
    }
    match value {
        Value::Array(array) => {
            let mut result = PhpArray::new();
            for (key, item) in array.iter() {
                result.insert(key.clone(), loose(item));
            }
            Value::Array(result)
        }
        other => other.clone(),
    }
}

/// `assertEquals($expected, $actual)` on values that hold references.
fn assert_loose_eq(expected: &Value, actual: &Value) {
    assert_eq!(loose(expected), loose(actual));
}

/// `assertEquals(new BoundArgument($context, false), $bindings['array $defaultContext'])`.
fn assert_default_context_binding(definition: &Definition, context: &PhpArray) {
    let bindings = definition.bindings();
    let binding = bindings
        .get(&Key::from("array $defaultContext"))
        .expect("array $defaultContext is bound");
    let actual = BoundArgument::from_value(binding)
        .expect("a BoundArgument")
        .values();
    let expected = BoundArgument::new(Value::Array(context.clone()), false, 0, None).values();
    assert_loose_eq(&Value::Array(expected), &Value::Array(actual));
}

/// `getArgument($index)` as a value.
fn argument(
    definition: &Definition,
    index: impl Into<symfony_dependency_injection::Index>,
) -> Value {
    definition.argument(index).unwrap()
}

#[test]
fn testThrowExceptionWhenNoNormalizers() {
    let mut container = container(false);
    register(&mut container, "serializer");

    let error = process(&mut container).unwrap_err();
    assert!(error.message().contains(
        "You must tag at least one service as \"serializer.normalizer\" to use the \"serializer\" service"
    ));
}

#[test]
fn testThrowExceptionWhenNoEncoders() {
    let mut container = container(false);
    register(&mut container, "serializer")
        .add_argument(PhpArray::new())
        .add_argument(PhpArray::new());
    register(&mut container, "normalizer").add_tag("serializer.normalizer", PhpArray::new());

    let error = process(&mut container).unwrap_err();
    assert!(error.message().contains(
        "You must tag at least one service as \"serializer.encoder\" to use the \"serializer\" service"
    ));
}

#[test]
fn testServicesAreOrderedAccordingToPriority() {
    let mut container = container(false);
    let definition = register(&mut container, "serializer");
    definition.set_arguments(null_args());
    register(&mut container, "n2")
        .add_tag("serializer.normalizer", php_array!["priority" => 100])
        .add_tag("serializer.encoder", php_array!["priority" => 100]);
    register(&mut container, "n1")
        .add_tag("serializer.normalizer", php_array!["priority" => 200])
        .add_tag("serializer.encoder", php_array!["priority" => 200]);
    register(&mut container, "n3")
        .add_tag("serializer.normalizer", PhpArray::new())
        .add_tag("serializer.encoder", PhpArray::new());

    process(&mut container).unwrap();

    let expected = Value::from(php_array![
        reference("n1"),
        reference("n2"),
        reference("n3")
    ]);
    assert_loose_eq(&expected, &argument(&definition, 0));
    assert_loose_eq(&expected, &argument(&definition, 1));
}

#[test]
fn testBindSerializerDefaultContext() {
    let context = php_array!["enable_max_depth" => true];

    let mut container = container(false);
    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .set_parameter("serializer.default_context", context.clone())
        .unwrap();
    let definition = register(&mut container, "n1");
    definition
        .add_tag("serializer.normalizer", PhpArray::new())
        .add_tag("serializer.encoder", PhpArray::new());

    process(&mut container).unwrap();

    assert_default_context_binding(&definition, &context);
    assert_eq!(
        argument(
            &container.get_definition("serializer").unwrap(),
            "$defaultContext"
        ),
        Value::Array(context)
    );
}

#[test]
fn testBindObjectNormalizerDefaultContext() {
    // TestWith rows: parameters, expected context.
    let cases = [
        (PhpArray::new(), PhpArray::new()),
        (
            php_array!["serializer.default_context" => php_array!["enable_max_depth" => true]],
            php_array!["enable_max_depth" => true],
        ),
        (
            php_array![".serializer.circular_reference_handler" => "foo"],
            php_array!["circular_reference_handler" => "foo"],
        ),
        (
            php_array![".serializer.max_depth_handler" => "bar"],
            php_array!["max_depth_handler" => "bar"],
        ),
        (
            php_array![
                "serializer.default_context" => php_array!["enable_max_depth" => true],
                ".serializer.circular_reference_handler" => "foo",
                ".serializer.max_depth_handler" => "bar",
            ],
            php_array![
                "enable_max_depth" => true,
                "circular_reference_handler" => "foo",
                "max_depth_handler" => "bar",
            ],
        ),
    ];
    for (parameters, context) in cases {
        let mut container = container(false);
        register(&mut container, "serializer").set_arguments(null_args_and_context());
        container.get_parameter_bag_mut().add(&parameters).unwrap();
        let definition = register(&mut container, "serializer.normalizer.object");
        definition
            .set_class(Some(OBJECT_NORMALIZER))
            .add_tag("serializer.normalizer", PhpArray::new())
            .add_tag("serializer.encoder", PhpArray::new());

        process(&mut container).unwrap();

        assert_default_context_binding(&definition, &context);
    }
}

#[test]
fn testNormalizersAndEncodersAreDecoratedAndOrderedWhenCollectingData() {
    let mut container = container(true);
    register(&mut container, "serializer.data_collector");

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n").add_tag("serializer.normalizer", PhpArray::new());
    register(&mut container, "e").add_tag("serializer.encoder", PhpArray::new());

    process(&mut container).unwrap();

    let normalizer = container
        .get_definition(".debug.serializer.normalizer.n")
        .unwrap();
    let encoder = container
        .get_definition(".debug.serializer.encoder.e")
        .unwrap();

    for (definition, class, id) in [
        (normalizer, TRACEABLE_NORMALIZER, "n"),
        (encoder, TRACEABLE_ENCODER, "e"),
    ] {
        assert_eq!(definition.class().as_deref(), Some(class));
        assert_loose_eq(&reference(id), &argument(&definition, 0));
        assert_loose_eq(
            &reference("serializer.data_collector"),
            &argument(&definition, 1),
        );
        assert_eq!(argument(&definition, 2), Value::from("default"));
    }
}

/// `provideDefaultSerializerTagsData()`: normalizer tag, encoder tag,
/// expected normalizer tags, expected encoder tags.
fn default_serializer_tags_data() -> Vec<(PhpArray, PhpArray, PhpArray, PhpArray)> {
    let one_empty = || php_array![PhpArray::new()];
    vec![
        // include no name
        (PhpArray::new(), PhpArray::new(), one_empty(), one_empty()),
        // include name
        (
            php_array!["serializer" => "default"],
            php_array!["serializer" => "default"],
            one_empty(),
            one_empty(),
        ),
        // include built-in with different name
        (
            php_array!["built_in" => true, "serializer" => "api"],
            php_array!["built_in" => true, "serializer" => "api"],
            one_empty(),
            one_empty(),
        ),
        // include no name with priority
        (
            php_array!["priority" => 200],
            php_array!["priority" => 100],
            php_array![php_array!["priority" => 200]],
            php_array![php_array!["priority" => 100]],
        ),
        // include name with priority
        (
            php_array!["serializer" => "default", "priority" => 200],
            php_array!["serializer" => "default", "priority" => 100],
            php_array![php_array!["priority" => 200]],
            php_array![php_array!["priority" => 100]],
        ),
        // include wildcard
        (
            php_array!["serializer" => "*"],
            php_array!["serializer" => "*"],
            one_empty(),
            one_empty(),
        ),
        // is unique when built-in with name
        (
            php_array!["built_in" => true, "serializer" => "default"],
            php_array!["built_in" => true, "serializer" => "default"],
            one_empty(),
            one_empty(),
        ),
        // do not include different name
        (
            php_array!["serializer" => "api"],
            php_array!["serializer" => "api"],
            PhpArray::new(),
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testDefaultSerializerTagsAreResolvedCorrectly() {
    for (normalizer_tag, encoder_tag, expected_normalizer_tags, expected_encoder_tags) in
        default_serializer_tags_data()
    {
        let mut container = container(false);
        container
            .set_parameter(".serializer.named_serializers", PhpArray::new())
            .unwrap();

        register(&mut container, "serializer").set_arguments(null_args());
        register(&mut container, "n0").add_tag(
            "serializer.normalizer",
            php_array!["serializer" => "default"],
        );
        register(&mut container, "e0")
            .add_tag("serializer.encoder", php_array!["serializer" => "default"]);

        let normalizer = register(&mut container, "n1");
        normalizer.add_tag("serializer.normalizer", normalizer_tag);
        let encoder = register(&mut container, "e1");
        encoder.add_tag("serializer.encoder", encoder_tag);

        process(&mut container).unwrap();

        assert_eq!(
            normalizer.tag("serializer.normalizer.default"),
            expected_normalizer_tags
        );
        assert_eq!(
            encoder.tag("serializer.encoder.default"),
            expected_encoder_tags
        );
    }
}

/// `provideNamedSerializerTagsData()`: config, normalizer tag, encoder
/// tag, expected normalizer tags, expected encoder tags.
fn named_serializer_tags_data() -> Vec<(PhpArray, PhpArray, PhpArray, PhpArray, PhpArray)> {
    let one_empty = || php_array![PhpArray::new()];
    let built_in = || php_array!["built_in" => true];
    let config = |normalizers: bool, encoders: bool| {
        php_array![
            "include_built_in_normalizers" => normalizers,
            "include_built_in_encoders" => encoders,
        ]
    };
    vec![
        // include built-in
        (
            config(true, true),
            built_in(),
            built_in(),
            one_empty(),
            one_empty(),
        ),
        // include built-in normalizers only
        (
            config(true, false),
            built_in(),
            built_in(),
            one_empty(),
            PhpArray::new(),
        ),
        // include built-in encoders only
        (
            config(false, true),
            built_in(),
            built_in(),
            PhpArray::new(),
            one_empty(),
        ),
        // include name
        (
            config(false, false),
            php_array!["serializer" => "api"],
            php_array!["serializer" => "api"],
            one_empty(),
            one_empty(),
        ),
        // include name with priority
        (
            config(false, false),
            php_array!["serializer" => "api", "priority" => 200],
            php_array!["serializer" => "api", "priority" => 100],
            php_array![php_array!["priority" => 200]],
            php_array![php_array!["priority" => 100]],
        ),
        // include wildcard
        (
            config(false, false),
            php_array!["serializer" => "*"],
            php_array!["serializer" => "*"],
            one_empty(),
            one_empty(),
        ),
        // do not include when include built-in not set
        (
            PhpArray::new(),
            built_in(),
            built_in(),
            PhpArray::new(),
            PhpArray::new(),
        ),
        // do not include not built-in and no name
        (
            config(false, false),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
        ),
        // do not include different name
        (
            config(false, false),
            php_array!["serializer" => "api2"],
            php_array!["serializer" => "api2"],
            PhpArray::new(),
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testNamedSerializerTagsAreResolvedCorrectly() {
    for (config, normalizer_tag, encoder_tag, expected_normalizer_tags, expected_encoder_tags) in
        named_serializer_tags_data()
    {
        let mut container = container(false);
        container
            .set_parameter(".serializer.named_serializers", php_array!["api" => config])
            .unwrap();

        register(&mut container, "serializer").set_arguments(null_args());
        register(&mut container, "n0").add_tag(
            "serializer.normalizer",
            php_array!["serializer" => php_array!["default", "api"]],
        );
        register(&mut container, "e0").add_tag(
            "serializer.encoder",
            php_array!["serializer" => php_array!["default", "api"]],
        );

        let normalizer = register(&mut container, "n1");
        normalizer.add_tag("serializer.normalizer", normalizer_tag);
        let encoder = register(&mut container, "e1");
        encoder.add_tag("serializer.encoder", encoder_tag);

        process(&mut container).unwrap();

        assert_eq!(
            normalizer.tag("serializer.normalizer.api"),
            expected_normalizer_tags
        );
        assert_eq!(encoder.tag("serializer.encoder.api"), expected_encoder_tags);
    }
}

#[test]
fn testMultipleNamedSerializerTagsAreResolvedCorrectly() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new(), "api2" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n0").add_tag(
        "serializer.normalizer",
        php_array!["serializer" => "default"],
    );
    register(&mut container, "e0")
        .add_tag("serializer.encoder", php_array!["serializer" => "default"]);

    let normalizer = register(&mut container, "n1");
    normalizer.add_tag(
        "serializer.normalizer",
        php_array!["serializer" => php_array!["api", "api2"]],
    );
    let encoder = register(&mut container, "e1");
    encoder
        .add_tag(
            "serializer.encoder",
            php_array!["serializer" => php_array!["api", "api2"]],
        )
        .add_tag(
            "serializer.encoder",
            php_array!["serializer" => php_array!["api", "api2"], "priority" => 100],
        );

    process(&mut container).unwrap();

    for (tag, count) in [
        ("serializer.normalizer.api", 1),
        ("serializer.normalizer.api2", 1),
    ] {
        assert!(normalizer.has_tag(tag));
        assert_eq!(normalizer.tag(tag).len(), count);
    }
    for (tag, count) in [
        ("serializer.encoder.api", 2),
        ("serializer.encoder.api2", 2),
    ] {
        assert!(encoder.has_tag(tag));
        assert_eq!(encoder.tag(tag).len(), count);
    }
}

#[test]
fn testEmptyTagsAreIgnoredWhenNonEmptyArePresent() {
    let one_empty = || php_array![PhpArray::new()];
    // provideEmptyTagsData(): tag attributes list, expected default tags,
    // expected api tags.
    let cases = [
        // with default name
        (
            php_array![PhpArray::new(), php_array!["serializer" => "default"]],
            one_empty(),
            PhpArray::new(),
        ),
        // with non-default name
        (
            php_array![PhpArray::new(), php_array!["serializer" => "api"]],
            PhpArray::new(),
            one_empty(),
        ),
        // with wildcard
        (
            php_array![PhpArray::new(), php_array!["serializer" => "*"]],
            one_empty(),
            one_empty(),
        ),
        // with priority and no name
        (
            php_array![PhpArray::new(), php_array!["priority" => 100]],
            php_array![php_array!["priority" => 100]],
            PhpArray::new(),
        ),
    ];
    for (tag_attributes_list, expected_default_tags, expected_api_tags) in cases {
        let mut container = container(false);
        container
            .set_parameter(
                ".serializer.named_serializers",
                php_array!["api" => PhpArray::new()],
            )
            .unwrap();

        register(&mut container, "serializer").set_arguments(null_args());
        register(&mut container, "n0").add_tag(
            "serializer.normalizer",
            php_array!["serializer" => php_array!["default", "api"]],
        );
        register(&mut container, "e0").add_tag(
            "serializer.encoder",
            php_array!["serializer" => php_array!["default", "api"]],
        );

        let normalizer = register(&mut container, "n1");
        normalizer.set_tags(php_array!["serializer.normalizer" => tag_attributes_list.clone()]);
        let encoder = register(&mut container, "e1");
        encoder.set_tags(php_array!["serializer.encoder" => tag_attributes_list]);

        process(&mut container).unwrap();

        assert_eq!(
            normalizer.tag("serializer.normalizer.default"),
            expected_default_tags
        );
        assert_eq!(
            normalizer.tag("serializer.normalizer.api"),
            expected_api_tags
        );
        assert_eq!(
            encoder.tag("serializer.encoder.default"),
            expected_default_tags
        );
        assert_eq!(encoder.tag("serializer.encoder.api"), expected_api_tags);
    }
}

#[test]
fn testThrowExceptionWhenNoNormalizersForNamedSerializers() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n0").add_tag("serializer.normalizer", PhpArray::new());
    register(&mut container, "e0").add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    let error = process(&mut container).unwrap_err();
    assert!(error.message().contains(
        "The named serializer \"api\" requires at least one registered normalizer. Tag the normalizers as \"serializer.normalizer\" with the \"serializer\" attribute set to \"api\"."
    ));
}

#[test]
fn testThrowExceptionWhenNoEncodersForNamedSerializers() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n0")
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    register(&mut container, "e0").add_tag("serializer.encoder", PhpArray::new());

    let error = process(&mut container).unwrap_err();
    assert!(error.message().contains(
        "The named serializer \"api\" requires at least one registered encoder. Tag the encoders as \"serializer.encoder\" with the \"serializer\" attribute set to \"api\"."
    ));
}

/// `ContainerBuilder::hash($nameConverter)`.
fn hash(name_converter: Option<&str>) -> String {
    ContainerBuilder::hash(&name_converter.map_or(Value::Null, Value::from))
}

fn name_converter_value(name_converter: Option<&str>) -> Value {
    name_converter.map_or(Value::Null, Value::from)
}

/// The container of the name converter tests.
fn name_converter_container(default: Option<&str>, named: Option<&str>) -> ContainerBuilder {
    let mut container = container(false);
    container
        .set_parameter(".serializer.name_converter", name_converter_value(default))
        .unwrap();
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => php_array!["name_converter" => name_converter_value(named)]],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n").add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    register(&mut container, "e").add_tag("serializer.encoder", php_array!["serializer" => "*"]);
    container
}

#[test]
fn testChildNameConverterIsNotBuiltWhenExpected() {
    for name_converter in [None, Some("some.converter")] {
        let mut container = name_converter_container(name_converter, name_converter);

        process(&mut container).unwrap();

        assert!(!container.has_definition(&format!(
            "serializer.name_converter.metadata_aware.{}",
            hash(name_converter)
        )));
    }
}

#[test]
fn testChildNameConverterIsBuiltWhenExpected() {
    let with_null = format!("serializer.name_converter.metadata_aware.{}", hash(None));
    let with_converter = format!(
        "serializer.name_converter.metadata_aware.{}",
        hash(Some("some.converter"))
    );
    // provideChildNameConverterCases()
    let cases = [
        (
            None,
            Some("some.converter"),
            &with_null,
            &with_converter,
            php_array![reference("some.converter")],
        ),
        (
            Some("some.converter"),
            None,
            &with_converter,
            &with_null,
            PhpArray::new(),
        ),
    ];
    for (default, named, exists, does_not_exist, arguments) in cases {
        let mut container = name_converter_container(default, named);

        process(&mut container).unwrap();

        assert!(!container.has_definition(exists));
        assert!(container.has_definition(does_not_exist));
        assert_loose_eq(
            &Value::Array(arguments),
            &Value::Array(
                container
                    .get_definition(does_not_exist)
                    .unwrap()
                    .arguments(),
            ),
        );
    }
}

#[test]
fn testNamedSerializersCreateNewServices() {
    // provideDifferentNamedSerializerConfigsCases()
    let cases = [
        (
            php_array!["a" => true, "b" => 3],
            None,
            php_array!["default_context" => php_array!["c" => 3, "a" => true]],
            "serializer.name_converter.metadata_aware".to_owned(),
        ),
        (
            PhpArray::new(),
            Some("some.converter"),
            php_array!["name_converter" => Value::Null],
            format!("serializer.name_converter.metadata_aware.{}", hash(None)),
        ),
        (
            php_array!["a" => true, "b" => 3],
            None,
            php_array![
                "default_context" => php_array!["c" => 3, "a" => true],
                "name_converter" => "some.converter",
            ],
            format!(
                "serializer.name_converter.metadata_aware.{}",
                hash(Some("some.converter"))
            ),
        ),
    ];
    for (default_context, default_name_converter, config, name_converter_id) in cases {
        let mut container = container(false);
        container
            .set_parameter("serializer.default_context", default_context)
            .unwrap();
        container
            .set_parameter(
                ".serializer.name_converter",
                name_converter_value(default_name_converter),
            )
            .unwrap();
        container
            .set_parameter(".serializer.named_serializers", php_array!["api" => config])
            .unwrap();

        register(&mut container, "serializer").set_arguments(null_args());
        register(&mut container, "n")
            .add_argument(reference("serializer.name_converter.metadata_aware"))
            .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
        register(&mut container, "e")
            .add_argument(reference("serializer.name_converter.metadata_aware"))
            .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

        process(&mut container).unwrap();

        let serializer = container.get_definition("serializer.api").unwrap();
        assert_loose_eq(
            &Value::from(php_array![reference("n.api")]),
            &argument(&serializer, 0),
        );
        assert_loose_eq(
            &reference(&name_converter_id),
            &argument(&container.get_definition("n.api").unwrap(), 0),
        );
        assert_loose_eq(
            &Value::from(php_array![reference("e.api")]),
            &argument(&serializer, 1),
        );
        assert_loose_eq(
            &reference(&name_converter_id),
            &argument(&container.get_definition("e.api").unwrap(), 0),
        );
    }
}

#[test]
fn testServicesAreOrderedAccordingToPriorityForNamedSerializers() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n2")
        .add_tag(
            "serializer.normalizer",
            php_array!["serializer" => "*", "priority" => 100],
        )
        .add_tag(
            "serializer.encoder",
            php_array!["serializer" => "*", "priority" => 100],
        );
    register(&mut container, "n1")
        .add_tag(
            "serializer.normalizer",
            php_array!["serializer" => "api", "priority" => 200],
        )
        .add_tag(
            "serializer.encoder",
            php_array!["serializer" => "api", "priority" => 200],
        );
    register(&mut container, "n3")
        .add_tag("serializer.normalizer", php_array!["serializer" => "api"])
        .add_tag("serializer.encoder", php_array!["serializer" => "api"]);

    process(&mut container).unwrap();

    assert!(container.has_definition("serializer.api"));
    let definition = container.get_definition("serializer.api").unwrap();

    let expected = Value::from(php_array![
        reference("n1.api"),
        reference("n2.api"),
        reference("n3.api")
    ]);
    assert_loose_eq(&expected, &argument(&definition, 0));
    assert_loose_eq(&expected, &argument(&definition, 1));
}

#[test]
fn testBindSerializerDefaultContextToNamedSerializers() {
    let default_context = php_array!["enable_max_depth" => true];
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => php_array!["default_context" => default_context.clone()]],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    let definition = register(&mut container, "n1");
    definition
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();

    assert_default_context_binding(&definition, &PhpArray::new());
    assert_default_context_binding(
        &container.get_definition("n1.api").unwrap(),
        &default_context,
    );
    assert!(
        container
            .get_definition("serializer")
            .unwrap()
            .arguments()
            .get(&Key::from("$defaultContext"))
            .is_none()
    );
    assert_eq!(
        argument(
            &container.get_definition("serializer.api").unwrap(),
            "$defaultContext"
        ),
        Value::Array(default_context)
    );
}

#[test]
fn testBindNamedSerializerObjectNormalizerDefaultContext() {
    // TestWith rows: default context, parameters, expected context.
    let cases = [
        (PhpArray::new(), PhpArray::new(), PhpArray::new()),
        (
            php_array!["enable_max_depth" => true],
            PhpArray::new(),
            php_array!["enable_max_depth" => true],
        ),
        (
            PhpArray::new(),
            php_array![".serializer.circular_reference_handler" => "foo"],
            php_array!["circular_reference_handler" => "foo"],
        ),
        (
            PhpArray::new(),
            php_array![".serializer.max_depth_handler" => "bar"],
            php_array!["max_depth_handler" => "bar"],
        ),
        (
            php_array!["enable_max_depth" => true],
            php_array![
                ".serializer.circular_reference_handler" => "foo",
                ".serializer.max_depth_handler" => "bar",
            ],
            php_array![
                "enable_max_depth" => true,
                "circular_reference_handler" => "foo",
                "max_depth_handler" => "bar",
            ],
        ),
    ];
    for (default_context, parameters, context) in cases {
        let mut container = container(false);
        container
            .set_parameter(
                ".serializer.named_serializers",
                php_array!["api" => php_array!["default_context" => default_context]],
            )
            .unwrap();

        register(&mut container, "serializer").set_arguments(null_args_and_context());
        container.get_parameter_bag_mut().add(&parameters).unwrap();
        register(&mut container, "serializer.normalizer.object")
            .set_class(Some(OBJECT_NORMALIZER))
            .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
            .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

        process(&mut container).unwrap();

        assert_default_context_binding(
            &container
                .get_definition("serializer.normalizer.object.api")
                .unwrap(),
            &context,
        );
    }
}

#[test]
fn testNamedSerializersAreRegistered() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new(), "api2" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n").add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    register(&mut container, "e").add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();

    assert!(!container.has_alias(&format!("{SERIALIZER_INTERFACE} $defaultSerializer")));

    assert!(container.has_definition("serializer.api"));
    assert!(container.has_alias(&format!("{SERIALIZER_INTERFACE} $apiSerializer")));
    assert!(container.has_definition("serializer.api2"));
    assert!(container.has_alias(&format!("{SERIALIZER_INTERFACE} $api2Serializer")));
    assert!(container.has_alias(&format!("{NORMALIZER_INTERFACE} $api2Normalizer")));
    assert!(container.has_alias(&format!("{DENORMALIZER_INTERFACE} $api2Denormalizer")));
}

#[test]
fn testNormalizersAndEncodersAreDecoratedAndOrderedWhenCollectingDataForNamedSerializers() {
    let mut container = container(true);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => php_array!["default_context" => php_array!["enable_max_depth" => true]]],
        )
        .unwrap();
    register(&mut container, "serializer.data_collector");

    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n").add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    register(&mut container, "e").add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    let debug = container
        .register("debug.serializer", Some(TRACEABLE_SERIALIZER))
        .unwrap();
    debug
        .set_decorated_service(
            Some("serializer"),
            None,
            0,
            symfony_dependency_injection::InvalidBehavior::Exception,
        )
        .unwrap();
    debug.set_arguments(php_array![
        reference("debug.serializer.inner"),
        reference("serializer.data_collector"),
        "default",
    ]);

    process(&mut container).unwrap();

    let normalizer = container
        .get_definition(".debug.serializer.normalizer.n.api")
        .unwrap();
    let encoder = container
        .get_definition(".debug.serializer.encoder.e.api")
        .unwrap();

    let serializer = container.get_definition("debug.serializer.api").unwrap();
    assert_eq!(
        serializer.decorated_service().map(|d| d.id),
        Some("serializer.api".to_owned())
    );
    assert_loose_eq(
        &reference("debug.serializer.api.inner"),
        &argument(&serializer, 0),
    );
    assert_eq!(argument(&serializer, 2), Value::from("api"));

    for (definition, class, id) in [
        (normalizer, TRACEABLE_NORMALIZER, "n.api"),
        (encoder, TRACEABLE_ENCODER, "e.api"),
    ] {
        assert_eq!(definition.class().as_deref(), Some(class));
        assert_loose_eq(&reference(id), &argument(&definition, 0));
        assert_loose_eq(
            &reference("serializer.data_collector"),
            &argument(&definition, 1),
        );
        assert_eq!(argument(&definition, 2), Value::from("api"));
    }
}

/// A context of handler references: `[$key => new Reference($id)]`.
fn handler_context(handlers: &[(&str, &str)]) -> PhpArray {
    let mut context = PhpArray::new();
    for (key, id) in handlers {
        context.insert(Key::from(*key), reference(id));
    }
    context
}

#[test]
fn testBindObjectNormalizerDefaultContextForChildDefinitions() {
    let mut container = container(false);
    container
        .set_parameter(".serializer.circular_reference_handler", "foo")
        .unwrap();
    container
        .set_parameter(".serializer.max_depth_handler", "bar")
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .register("serializer.normalizer.object", Some(OBJECT_NORMALIZER))
        .unwrap();
    let definition = container
        .register_child("app.normalizer.object", "serializer.normalizer.object")
        .unwrap();
    definition
        .add_tag("serializer.normalizer", PhpArray::new())
        .add_tag("serializer.encoder", PhpArray::new());

    process(&mut container).unwrap();

    assert_default_context_binding(
        &definition,
        &handler_context(&[
            ("circular_reference_handler", "foo"),
            ("max_depth_handler", "bar"),
        ]),
    );
}

#[test]
fn testBindNamedSerializerObjectNormalizerDefaultContextForChildDefinitions() {
    let mut container = container(false);
    container
        .set_parameter(".serializer.circular_reference_handler", "foo")
        .unwrap();
    container
        .set_parameter(".serializer.max_depth_handler", "bar")
        .unwrap();
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .register("serializer.normalizer.object", Some(OBJECT_NORMALIZER))
        .unwrap();
    container
        .register_child("app.normalizer.object", "serializer.normalizer.object")
        .unwrap()
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();

    assert_default_context_binding(
        &container
            .get_definition("app.normalizer.object.api")
            .unwrap(),
        &handler_context(&[
            ("circular_reference_handler", "foo"),
            ("max_depth_handler", "bar"),
        ]),
    );
}

#[test]
fn testNamedSerializerChildDefinitionsInheritTheClassOfTheirParents() {
    let mut container = container(false);
    container
        .set_parameter(".serializer.circular_reference_handler", "foo")
        .unwrap();
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .register("serializer.normalizer.object", Some(OBJECT_NORMALIZER))
        .unwrap();
    container
        .set_alias("app.normalizer.alias", "serializer.normalizer.object")
        .unwrap();
    container
        .register_child("app.normalizer.abstract", "app.normalizer.alias")
        .unwrap()
        .set_abstract(true);
    container
        .register_child("app.normalizer.object", "app.normalizer.abstract")
        .unwrap()
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();
    ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap();

    let definition = container
        .get_definition("app.normalizer.object.api")
        .unwrap();
    assert_eq!(definition.class().as_deref(), Some(OBJECT_NORMALIZER));
    assert_default_context_binding(
        &definition,
        &handler_context(&[("circular_reference_handler", "foo")]),
    );
}

#[test]
fn testNamedSerializerNameConverterIsInjectedIntoChildDefinitions() {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => php_array!["name_converter" => "some.converter"]],
        )
        .unwrap();

    let metadata_aware = || reference("serializer.name_converter.metadata_aware");
    let tags = |definition: &Definition| {
        definition
            .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
            .add_tag("serializer.encoder", php_array!["serializer" => "*"]);
    };
    register(&mut container, "serializer").set_arguments(null_args_and_context());
    register(
        &mut container,
        "serializer.name_converter.metadata_aware.abstract",
    );
    container
        .register("n", Some(OBJECT_NORMALIZER))
        .unwrap()
        .set_arguments(php_array![Value::Null, metadata_aware()]);
    tags(&container.register_child("n.inherited", "n").unwrap());
    let replaced = container.register_child("n.replaced", "n").unwrap();
    replaced.replace_argument(1, metadata_aware()).unwrap();
    tags(&replaced);
    let overridden = container.register_child("n.overridden", "n").unwrap();
    overridden
        .replace_argument(1, reference("app.name_converter"))
        .unwrap();
    tags(&overridden);
    container
        .register("n.abstract", Some(OBJECT_NORMALIZER))
        .unwrap()
        .set_abstract(true);
    let appended = container
        .register_child("n.appended", "n.abstract")
        .unwrap();
    appended.set_arguments(php_array![Value::Null, metadata_aware()]);
    tags(&appended);

    process(&mut container).unwrap();
    ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap();

    let name_converter = reference(&format!(
        "serializer.name_converter.metadata_aware.{}",
        hash(Some("some.converter"))
    ));
    let argument_1 = |id: &str| argument(&container.get_definition(id).unwrap(), 1);
    assert_loose_eq(&name_converter, &argument_1("n.inherited.api"));
    assert_loose_eq(&name_converter, &argument_1("n.replaced.api"));
    assert_loose_eq(
        &reference("app.name_converter"),
        &argument_1("n.overridden.api"),
    );
    assert_loose_eq(&name_converter, &argument_1("n.appended.api"));
    assert_loose_eq(&metadata_aware(), &argument_1("n.inherited"));
}

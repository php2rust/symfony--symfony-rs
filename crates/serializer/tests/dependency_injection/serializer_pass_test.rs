//! SerializerPassTest.php at symfony/serializer.
//!
//! The tests that compile a container and normalize with the named
//! serializers check the compiled container builder only: the half that
//! dumps it with `PhpDumper` and `eval()`s the PHP is not ported (Daniel's
//! choice, 2026-12-14). The container's class registry holds the serializer
//! classes the named serializer tests reflect, and the
//! `DeepObjectPopulateChild*Normalizer` fixtures are Rust components.
//!
//! Upstream: symfony/serializer Tests/DependencyInjection/SerializerPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::dependency_injection::{
    NamedSerializerNestedNormalizersPass, SerializerPass,
};
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ResolveChildDefinitionsPass};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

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

/// The container with the named serializer `api`.
fn container_with_api_serializer() -> ContainerBuilder {
    let mut container = container(false);
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array!["api" => PhpArray::new()],
        )
        .unwrap();
    container
}

#[test]
fn testNamedSerializersDoNotShareTheCacheOfTheDefaultSerializer() {
    let mut container = container_with_api_serializer();
    register(&mut container, "serializer")
        .set_arguments(null_args())
        .set_argument("$sharedCacheKey", "build_id");
    register(&mut container, "n").add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    register(&mut container, "e").add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();

    let key_of = |id: &str| {
        container
            .get_definition(id)
            .unwrap()
            .argument("$sharedCacheKey")
            .unwrap()
    };
    assert_eq!(Value::from("build_id"), key_of("serializer"));
    assert_eq!(Value::Null, key_of("serializer.api"));
}

#[test]
fn testNormalizersOfNamedSerializersKeepTheirResetTag() {
    let mut container = container_with_api_serializer();
    register(&mut container, "serializer").set_arguments(null_args());
    register(&mut container, "n")
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("kernel.reset", php_array!["method" => "reset"]);
    register(&mut container, "e").add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    process(&mut container).unwrap();

    assert_eq!(
        php_array![php_array!["method" => "reset"]],
        container
            .get_definition("n.api")
            .unwrap()
            .tag("kernel.reset")
    );
    assert!(
        container
            .get_definition("e.api")
            .unwrap()
            .tag("kernel.reset")
            .is_empty()
    );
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

const PROPERTY_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer";
const ARRAY_DENORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer";
const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";

/// The serializer classes the named serializer tests reflect, as
/// `ReflectionClass` sees them: their parents, interfaces and
/// constructors.
fn serializer_classes() -> std::sync::Arc<ClassRegistry> {
    const NS: &str = "Symfony\\Component\\Serializer\\";
    let name = |short: &str| format!("{NS}{short}");
    let mut registry = ClassRegistry::new();
    for interface in [
        "SerializerInterface",
        "SerializerAwareInterface",
        "Normalizer\\NormalizerInterface",
        "Normalizer\\DenormalizerInterface",
        "Normalizer\\NormalizerAwareInterface",
        "Normalizer\\DenormalizerAwareInterface",
        "Encoder\\ContextAwareEncoderInterface",
        "Encoder\\ContextAwareDecoderInterface",
    ] {
        registry.add_class(ClassMetadata::interface(&name(interface)));
    }
    let nullable = |parameter: &str, ty: &str| {
        ParameterMetadata::new(parameter, Some(ty)).with_default(Value::Null)
    };
    let object_normalizer_constructor = |property_type_extractor: &str| {
        MethodMetadata::public("__construct").with_parameters(vec![
            nullable(
                "classMetadataFactory",
                "?Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
            ),
            nullable(
                "nameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
            ),
            nullable(property_type_extractor, "?object"),
            nullable(
                "classDiscriminatorResolver",
                "?Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
            ),
            nullable("objectClassResolver", "?callable"),
            ParameterMetadata::new("defaultContext", Some("array"))
                .with_default(Value::Array(PhpArray::new())),
        ])
    };
    registry.add_class(
        ClassMetadata::class(&name("Normalizer\\AbstractNormalizer"))
            .with_abstract(true)
            .with_interfaces(&[
                &name("Normalizer\\NormalizerInterface"),
                &name("Normalizer\\DenormalizerInterface"),
                &name("SerializerAwareInterface"),
            ]),
    );
    registry.add_class(
        ClassMetadata::class(&name("Normalizer\\AbstractObjectNormalizer"))
            .with_abstract(true)
            .with_parent(&name("Normalizer\\AbstractNormalizer"))
            .with_method(object_normalizer_constructor("propertyTypeExtractor")),
    );
    registry.add_class(
        ClassMetadata::class(PROPERTY_NORMALIZER)
            .with_parent(&name("Normalizer\\AbstractObjectNormalizer"))
            .with_method(object_normalizer_constructor("propertyTypeExtractor")),
    );
    registry.add_class(ClassMetadata::class(ARRAY_DENORMALIZER).with_interfaces(&[
        &name("Normalizer\\DenormalizerInterface"),
        &name("Normalizer\\DenormalizerAwareInterface"),
    ]));
    registry.add_class(
        ClassMetadata::class(TRACEABLE_NORMALIZER)
            .with_interfaces(&[
                &name("Normalizer\\NormalizerInterface"),
                &name("Normalizer\\DenormalizerInterface"),
                &name("SerializerAwareInterface"),
                &name("Normalizer\\NormalizerAwareInterface"),
                &name("Normalizer\\DenormalizerAwareInterface"),
            ])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("normalizer", Some("object")),
                ParameterMetadata::new(
                    "dataCollector",
                    Some("Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector"),
                ),
                ParameterMetadata::new("serializerName", Some("string"))
                    .with_default(Value::from("default")),
            ])),
    );
    registry.add_class(
        ClassMetadata::class(SERIALIZER)
            .with_interfaces(&[
                &name("SerializerInterface"),
                &name("Normalizer\\NormalizerInterface"),
                &name("Normalizer\\DenormalizerInterface"),
                &name("Encoder\\ContextAwareEncoderInterface"),
                &name("Encoder\\ContextAwareDecoderInterface"),
            ])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("normalizers", Some("array"))
                    .with_default(Value::Array(PhpArray::new())),
                ParameterMetadata::new("encoders", Some("array"))
                    .with_default(Value::Array(PhpArray::new())),
                ParameterMetadata::new("defaultContext", Some("array"))
                    .with_default(Value::Array(PhpArray::new())),
                ParameterMetadata::new("sharedCacheKey", Some("?string"))
                    .with_default(Value::Null),
            ])),
    );
    std::sync::Arc::new(registry)
}

/// `new ContainerBuilder()` with `kernel.debug` false, the serializer
/// classes and `.serializer.named_serializers`.
fn named_container(named_serializers: PhpArray) -> ContainerBuilder {
    let mut container = container(false);
    container.set_class_registry(serializer_classes());
    container
        .set_parameter(".serializer.named_serializers", named_serializers)
        .unwrap();
    container
}

/// `processNamedSerializers($container)`.
fn process_named_serializers(container: &mut ContainerBuilder) {
    SerializerPass::new().process(container).unwrap();
    ResolveChildDefinitionsPass::new()
        .process(container)
        .unwrap();
    NamedSerializerNestedNormalizersPass::new()
        .process(container)
        .unwrap();
}

/// `$container->register('n')->setArguments($arguments)` tagged for
/// every serializer.
fn register_n(container: &mut ContainerBuilder, arguments: PhpArray) {
    register(container, "n")
        .set_arguments(arguments)
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);
}

fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}

#[test]
fn testNamedSerializerNormalizersGetTheirOwnInstanceOfTheNormalizersTheyDependOn() {
    let mut container =
        named_container(php_array!["api" => php_array!["name_converter" => "some.converter"]]);

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    register(
        &mut container,
        "serializer.name_converter.metadata_aware.abstract",
    );
    container
        .register("serializer.normalizer.property", Some(PROPERTY_NORMALIZER))
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            reference("serializer.name_converter.metadata_aware")
        ]);
    register_n(
        &mut container,
        php_array![reference("serializer.normalizer.property")],
    );

    process_named_serializers(&mut container);

    assert_loose_eq(
        &reference("serializer.normalizer.property"),
        &argument(&definition(&container, "n"), 0),
    );
    assert_loose_eq(
        &reference("serializer.normalizer.property.api"),
        &argument(&definition(&container, "n.api"), 0),
    );
    assert_loose_eq(
        &Value::Array(php_array![reference("n.api")]),
        &argument(&definition(&container, "serializer.api"), 0),
    );

    let name_converter = reference(&format!(
        "serializer.name_converter.metadata_aware.{}",
        ContainerBuilder::hash(&Value::from("some.converter"))
    ));
    assert_loose_eq(
        &name_converter,
        &argument(
            &definition(&container, "serializer.normalizer.property.api"),
            1,
        ),
    );
}

#[test]
fn testNamedSerializerNormalizersShareTheNormalizersTheyDependOnWithTheNamedSerializer() {
    for priority in [10, -10] {
        let mut container = named_container(
            php_array!["api" => php_array!["default_context" => php_array!["foo" => "bar"]]],
        );

        register(&mut container, "serializer").set_arguments(null_args_and_context());
        container
            .register("serializer.normalizer.property", Some(PROPERTY_NORMALIZER))
            .unwrap()
            .add_tag(
                "serializer.normalizer",
                php_array!["serializer" => "*", "priority" => priority],
            )
            .add_tag(
                "serializer.encoder",
                php_array!["serializer" => "*", "priority" => priority],
            );
        register_n(
            &mut container,
            php_array![reference("serializer.normalizer.property")],
        );

        process_named_serializers(&mut container);

        assert_loose_eq(
            &reference("serializer.normalizer.property.api"),
            &argument(&definition(&container, "n.api"), 0),
        );
        let normalizers = loose(&argument(&definition(&container, "serializer.api"), 0));
        assert!(
            normalizers
                .as_array()
                .unwrap()
                .values()
                .any(|n| *n == Value::from("serializer.normalizer.property.api")),
            "{normalizers:?}"
        );

        assert_default_context_binding(
            &definition(&container, "serializer.normalizer.property.api"),
            &php_array!["foo" => "bar"],
        );
    }
}

#[test]
fn testNamedSerializerDefaultContextIsSetOnTheNormalizersItsNormalizersDependOn() {
    let mut container = named_container(
        php_array!["api" => php_array!["default_context" => php_array!["foo" => "api"]]],
    );

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    let bindings = php_array![
        "array $defaultContext" => BoundArgument::new(
            Value::Array(php_array!["foo" => "default"]),
            false,
            0,
            None,
        )
        .to_value()
    ];
    container
        .register("serializer.normalizer.property", Some(PROPERTY_NORMALIZER))
        .unwrap()
        .set_bindings(&bindings);
    register_n(
        &mut container,
        php_array![reference("serializer.normalizer.property")],
    );

    process_named_serializers(&mut container);

    assert_default_context_binding(
        &definition(&container, "serializer.normalizer.property"),
        &php_array!["foo" => "default"],
    );
    assert_eq!(
        PhpArray::new(),
        definition(&container, "serializer.normalizer.property").arguments()
    );
    assert_eq!(
        php_array![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            php_array!["foo" => "api"]
        ],
        definition(&container, "serializer.normalizer.property.api").arguments()
    );
}

#[test]
fn testNamedSerializerKeepsTheExplicitDefaultContextOfTheNormalizersItsNormalizersDependOn() {
    let mut container = named_container(
        php_array!["api" => php_array!["default_context" => php_array!["foo" => "api"]]],
    );

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    let bindings = php_array![
        "array $defaultContext" => BoundArgument::new(
            Value::Array(php_array!["foo" => "default"]),
            false,
            0,
            None,
        )
        .to_value()
    ];
    container
        .register("serializer.normalizer.property", Some(PROPERTY_NORMALIZER))
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            php_array!["foo" => "explicit"]
        ])
        .set_bindings(&bindings);
    register_n(
        &mut container,
        php_array![reference("serializer.normalizer.property")],
    );

    process_named_serializers(&mut container);

    assert_eq!(
        Value::Array(php_array!["foo" => "explicit"]),
        argument(
            &definition(&container, "serializer.normalizer.property.api"),
            5
        )
    );
}

#[test]
fn testNamedSerializerNormalizersKeepReferencesToSerializers() {
    let mut container = named_container(php_array!["api" => PhpArray::new()]);

    container
        .register("serializer", Some(SERIALIZER))
        .unwrap()
        .set_arguments(null_args_and_context());
    container
        .register("app.serializer", Some(SERIALIZER))
        .unwrap();
    register_n(
        &mut container,
        php_array![reference("serializer"), reference("app.serializer")],
    );

    process_named_serializers(&mut container);

    assert_loose_eq(
        &Value::Array(php_array![
            reference("serializer"),
            reference("app.serializer")
        ]),
        &Value::Array(definition(&container, "n.api").arguments()),
    );
    assert!(!container.has_definition("serializer.api.api"));
    assert!(!container.has_definition("app.serializer.api"));
}

#[test]
fn testNamedSerializerNormalizersKeepTheBehaviorOfReferencesToSharedDependencies() {
    use symfony_dependency_injection::InvalidBehavior;

    let mut container = named_container(php_array!["api" => PhpArray::new()]);
    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .register("dependency", Some(PROPERTY_NORMALIZER))
        .unwrap();
    let with = |behavior| Value::from(Reference::with_behavior("dependency", behavior));
    register_n(
        &mut container,
        php_array![
            with(InvalidBehavior::IgnoreUninitialized),
            with(InvalidBehavior::Null),
            reference("dependency"),
        ],
    );

    process_named_serializers(&mut container);

    let arguments: Vec<Reference> = definition(&container, "n.api")
        .arguments()
        .values()
        .map(|argument| Reference::from_value(argument).unwrap().clone())
        .collect();
    assert_eq!(
        InvalidBehavior::IgnoreUninitialized,
        arguments[0].invalid_behavior()
    );
    assert_eq!(InvalidBehavior::Null, arguments[1].invalid_behavior());
    assert_eq!(InvalidBehavior::Exception, arguments[2].invalid_behavior());
    assert_eq!(
        vec!["dependency.api", "dependency.api", "dependency.api"],
        arguments.iter().map(Reference::id).collect::<Vec<_>>()
    );
}

#[test]
fn testNamedSerializerIsSetOnItsCopiesOfTheNormalizersItDoesNotIncludeThroughTheirAwareInterfaces()
{
    let mut container = named_container(php_array!["api" => PhpArray::new()]);

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .register("dependency", Some(TRACEABLE_NORMALIZER))
        .unwrap();
    container
        .register("denormalizer", Some(ARRAY_DENORMALIZER))
        .unwrap();
    register_n(
        &mut container,
        php_array![reference("dependency"), reference("denormalizer")],
    );

    process_named_serializers(&mut container);

    let serializer = reference("serializer.api");
    assert_loose_eq(
        &Value::Array(php_array![
            php_array!["setSerializer", php_array![serializer.clone()]],
            php_array!["setDenormalizer", php_array![serializer.clone()]],
            php_array!["setNormalizer", php_array![serializer.clone()]],
        ]),
        &Value::Array(definition(&container, "dependency.api").method_calls()),
    );
    assert_loose_eq(
        &Value::Array(php_array![php_array![
            "setDenormalizer",
            php_array![serializer]
        ]]),
        &Value::Array(definition(&container, "denormalizer.api").method_calls()),
    );
    assert_eq!(
        PhpArray::new(),
        definition(&container, "n.api").method_calls()
    );
    assert_eq!(
        PhpArray::new(),
        definition(&container, "dependency").method_calls()
    );
}

#[test]
fn testCircularParentDefinitionsAreLeftToResolveChildDefinitionsPass() {
    let mut container = named_container(php_array!["api" => PhpArray::new()]);

    register(&mut container, "serializer").set_arguments(null_args_and_context());
    container
        .set_definition("n1", Definition::child("n2"))
        .unwrap()
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);
    container
        .set_definition("n2", Definition::child("n1"))
        .unwrap();

    process(&mut container).unwrap();

    let error = ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap_err();
    assert!(
        error.instance_of(
            "Symfony\\Component\\DependencyInjection\\Exception\\ServiceCircularReferenceException"
        ),
        "{error:?}"
    );
}

/// `testNamedSerializerMimeMessageNormalizersDoNotShareState($namedSerializerFirst)`:
/// the e-mail is a value of the Rust Mime component, given to the
/// serializers as a PHP object (`php2rs_rustfony_serializer::mime`).
#[rstest::rstest]
#[case::default_first(false)]
#[case::named_first(true)]
fn testNamedSerializerMimeMessageNormalizersDoNotShareState(#[case] named_serializer_first: bool) {
    use std::sync::Arc;

    use php2rs_rustfony_serializer::dependency_injection::service_objects::ComponentObject;
    use php2rs_rustfony_serializer::mime;
    use symfony_dependency_injection::InvalidBehavior;
    use symfony_dependency_injection::compiler::{Pass, PassType};
    use symfony_mime::{AnyMessage, Email};

    let registry = compiled_classes(&[]);
    let mut container = container(false);
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array![
                "api" => php_array![
                    "name_converter" => "some.converter",
                    "default_context" => php_array!["datetime_format" => "Y", "skip_null_values" => true],
                ],
            ],
        )
        .unwrap();

    container
        .register("serializer", Some(SERIALIZER))
        .unwrap()
        .set_arguments(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])
        .set_public(true);
    container
        .register(
            "metadata.loader",
            Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader"),
        )
        .unwrap();
    container
        .register(
            "metadata.factory",
            Some("Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactory"),
        )
        .unwrap()
        .set_arguments(php_array![reference("metadata.loader")]);
    container
        .register(
            "serializer.name_converter.metadata_aware.abstract",
            Some("Symfony\\Component\\Serializer\\NameConverter\\MetadataAwareNameConverter"),
        )
        .unwrap()
        .set_abstract(true)
        .set_arguments(php_array![reference("metadata.factory")]);
    container
        .register_child(
            "serializer.name_converter.metadata_aware",
            "serializer.name_converter.metadata_aware.abstract",
        )
        .unwrap();
    container
        .register(
            "some.converter",
            Some(
                "Symfony\\Component\\Serializer\\NameConverter\\CamelCaseToSnakeCaseNameConverter",
            ),
        )
        .unwrap();
    container
        .register("serializer.normalizer.property", Some(PROPERTY_NORMALIZER))
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            reference("serializer.name_converter.metadata_aware"),
            Value::Null,
            Value::Null,
            Value::Null,
        ]);
    container
        .register(
            "serializer.normalizer.mime_message",
            Some("Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer"),
        )
        .unwrap()
        .set_arguments(php_array![reference("serializer.normalizer.property")])
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    container
        .register(
            "serializer.normalizer.datetime",
            Some("Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer"),
        )
        .unwrap()
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    container
        .register(
            "serializer.encoder.json",
            Some("Symfony\\Component\\Serializer\\Encoder\\JsonEncoder"),
        )
        .unwrap()
        .set_arguments(php_array![Value::Null, Value::Null])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    SerializerPass::new().process(&mut container).unwrap();
    container
        .get_definition("serializer.api")
        .unwrap()
        .set_public(true);
    container
        .add_compiler_pass(
            Pass::new(NamedSerializerNestedNormalizersPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let mut get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    let (first, second) = if named_serializer_first {
        ("serializer.api", "serializer")
    } else {
        ("serializer", "serializer.api")
    };
    get(first);
    get(second);

    let mut email = Email::default();
    email.text(Some("Body".into()), "utf-8").unwrap();
    email
        .date(
            php2rs_compatibility_tools::date::DateTimeImmutable::new(
                "2020-01-02 03:04:05 +00:00",
                None,
            )
            .unwrap(),
        )
        .unwrap();
    let email = mime::message_to_value(&AnyMessage::from(email)).unwrap();
    let normalize = |service: &Value| {
        ComponentObject::of(service)
            .unwrap()
            .as_normalizer()
            .unwrap()
            .normalize(&email, None, &PhpArray::new())
            .unwrap()
    };
    let default_data = normalize(&get("serializer"));
    let named_data = normalize(&get("serializer.api"));

    let has = |data: &Value, key: &str| data.as_array().unwrap().get(&Key::from(key)).is_some();
    let date = |data: &Value, key: &str| {
        let item = |value: &Value, key: Key| value.as_array().unwrap().get(&key).unwrap().clone();
        let header = item(
            &item(&item(data, Key::from("headers")), Key::from("date")),
            Key::Int(0),
        );
        item(&header, Key::from(key))
    };
    assert!(has(&default_data, "textCharset"));
    assert!(has(&default_data, "html"));
    assert_eq!(
        Value::from("2020-01-02T03:04:05+00:00"),
        date(&default_data, "dateTime")
    );
    assert!(has(&named_data, "text_charset"));
    assert!(!has(&named_data, "html"));
    assert_eq!(Value::from("2020"), date(&named_data, "date_time"));
}

/// The reflection of the classes the passes read, then the objects the
/// compiled container creates, with `fixtures` (the test's own classes).
fn compiled_classes(fixtures: &[ClassMetadata]) -> ClassRegistry {
    use symfony_property_access::dependency_injection as property_access_dependency_injection;

    let Ok(mut registry) = std::sync::Arc::try_unwrap(serializer_classes()) else {
        unreachable!("a new registry")
    };
    let nullable = |parameter: &str, ty: &str| {
        ParameterMetadata::new(parameter, Some(ty)).with_default(Value::Null)
    };
    let default_context = || {
        ParameterMetadata::new("defaultContext", Some("array"))
            .with_default(Value::Array(PhpArray::new()))
    };
    registry.add_class(
        ClassMetadata::class("Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer")
            .with_method(
                MethodMetadata::public("__construct").with_parameters(vec![default_context()]),
            ),
    );
    registry.add_class(
        ClassMetadata::class("Symfony\\Component\\Serializer\\Encoder\\JsonEncoder").with_method(
            MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new(
                    "encodingImpl",
                    Some("?Symfony\\Component\\Serializer\\Encoder\\JsonEncode"),
                )
                .with_default(Value::Null),
                ParameterMetadata::new(
                    "decodingImpl",
                    Some("?Symfony\\Component\\Serializer\\Encoder\\JsonDecode"),
                )
                .with_default(Value::Null),
                default_context(),
            ]),
        ),
    );
    registry.add_class(
        ClassMetadata::class("Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer")
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("normalizer", Some(PROPERTY_NORMALIZER)),
            ])),
    );
    registry.add_class(
        ClassMetadata::class(OBJECT_NORMALIZER)
            .with_parent("Symfony\\Component\\Serializer\\Normalizer\\AbstractObjectNormalizer")
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                nullable(
                    "classMetadataFactory",
                    "?Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                ),
                nullable(
                    "nameConverter",
                    "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                ),
                nullable(
                    "propertyAccessor",
                    "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
                ),
                nullable(
                    "propertyTypeExtractor",
                    "?Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
                ),
                nullable(
                    "classDiscriminatorResolver",
                    "?Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
                ),
                nullable("objectClassResolver", "?callable"),
                default_context(),
                nullable(
                    "propertyInfoExtractor",
                    "?Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
                ),
            ])),
    );
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector",
    ));
    registry.add_class(
        ClassMetadata::class(TRACEABLE_SERIALIZER)
            .with_interfaces(&[
                SERIALIZER_INTERFACE,
                NORMALIZER_INTERFACE,
                DENORMALIZER_INTERFACE,
                "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface",
                "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
            ])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("serializer", Some(SERIALIZER_INTERFACE)),
                ParameterMetadata::new(
                    "dataCollector",
                    Some("Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector"),
                ),
                ParameterMetadata::new("serializerName", Some("string"))
                    .with_default(Value::from("default")),
            ])),
    );
    for interface in ["EncoderInterface", "DecoderInterface"] {
        registry.add_class(ClassMetadata::interface(&format!(
            "Symfony\\Component\\Serializer\\Encoder\\{interface}"
        )));
    }
    for fixture in fixtures {
        registry.add_class(fixture.clone());
    }
    property_access_dependency_injection::register_classes(&mut registry);
    php2rs_rustfony_serializer::dependency_injection::register_classes(&mut registry);
    registry
}

/// `DeepObjectPopulateChildNormalizer` and
/// `DeepObjectPopulateChildTypedNormalizer` (Tests/Fixtures): normalize
/// a `DeepObjectPopulateChildDummy` with the normalizer they take.
#[derive(Debug)]
struct DeepObjectPopulateChildNormalizer {
    class: &'static str,
    normalizer: php2rs_rustfony_serializer::Component,
}

const DEEP_OBJECT_POPULATE_CHILD_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\DeepObjectPopulateChildNormalizer";
const DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\DeepObjectPopulateChildTypedNormalizer";

fn deep_object_populate_child_dummy() -> String {
    crate::declared::fixture("DeepObjectPopulateChildDummy")
}

impl php2rs_rustfony_serializer::normalizer::SupportedTypesInterface
    for DeepObjectPopulateChildNormalizer
{
    fn get_supported_types(
        &self,
        _: Option<&str>,
    ) -> php2rs_rustfony_serializer::normalizer::SupportedTypes {
        vec![(deep_object_populate_child_dummy(), Some(true))]
    }
}

impl php2rs_rustfony_serializer::normalizer::NormalizerInterface
    for DeepObjectPopulateChildNormalizer
{
    fn normalize(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &PhpArray,
    ) -> php2rs_rustfony_serializer::Result<Value> {
        let Some(normalizer) = self.normalizer.as_normalizer() else {
            unreachable!("the constructor takes a normalizer")
        };
        normalizer.normalize(data, format, context)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _: Option<&str>,
        _: &PhpArray,
    ) -> php2rs_rustfony_serializer::Result<bool> {
        Ok(data
            .as_object()
            .is_some_and(|object| object.instance_of(&deep_object_populate_child_dummy())))
    }
}

impl php2rs_rustfony_serializer::SerializerComponent for DeepObjectPopulateChildNormalizer {
    fn debug_type(&self) -> String {
        self.class.to_owned()
    }

    fn as_normalizer(
        &self,
    ) -> Option<&dyn php2rs_rustfony_serializer::normalizer::NormalizerInterface> {
        Some(self)
    }
}

/// The class of a `DeepObjectPopulateChild*Normalizer`, which the
/// container creates with its `$normalizer`.
fn deep_object_populate_child_normalizer_class(
    class: &'static str,
    normalizer: ParameterMetadata,
) -> ClassMetadata {
    use php2rs_rustfony_serializer::dependency_injection::service_objects::ComponentObject;

    ClassMetadata::class(class)
        .with_interfaces(&[NORMALIZER_INTERFACE])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![normalizer]))
        .with_constructor(move |arguments| {
            let normalizer = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("$normalizer")))
                .and_then(php2rs_rustfony_serializer::dependency_injection::component_of)
                .expect("a normalizer");
            let component: php2rs_rustfony_serializer::Component =
                std::sync::Arc::new(DeepObjectPopulateChildNormalizer { class, normalizer });
            Ok(ComponentObject::value(component))
        })
}

/// The two fixture normalizers: `#[Autowire(service:
/// 'serializer.normalizer.object')] NormalizerInterface $normalizer` and
/// `ObjectNormalizer $normalizer`.
fn deep_object_populate_child_normalizers() -> [ClassMetadata; 2] {
    use symfony_dependency_injection::class_metadata::AttributeMetadata;

    let mut autowired = ParameterMetadata::new("normalizer", Some(NORMALIZER_INTERFACE));
    autowired.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php_array!["service" => "serializer.normalizer.object"],
    });
    [
        deep_object_populate_child_normalizer_class(
            DEEP_OBJECT_POPULATE_CHILD_NORMALIZER,
            autowired,
        ),
        deep_object_populate_child_normalizer_class(
            DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER,
            ParameterMetadata::new("normalizer", Some(OBJECT_NORMALIZER)),
        ),
    ]
}

/// `createContainerWithObjectNormalizer($debug, $includeBuiltInNormalizers)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of the upstream helper"
)]
fn create_container_with_object_normalizer(
    debug: bool,
    include_built_in_normalizers: bool,
) -> ContainerBuilder {
    let mut container = container(debug);
    container.set_class_registry(std::sync::Arc::new(compiled_classes(
        &deep_object_populate_child_normalizers(),
    )));
    container
        .set_parameter(
            ".serializer.named_serializers",
            php_array![
                "api" => php_array![
                    "include_built_in_normalizers" => include_built_in_normalizers,
                    "default_context" => php_array!["datetime_format" => "Y"],
                ],
            ],
        )
        .unwrap();

    container
        .register("serializer", Some(SERIALIZER))
        .unwrap()
        .set_arguments(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])
        .set_public(true);
    container
        .register("serializer.normalizer.object", Some(OBJECT_NORMALIZER))
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null
        ])
        .add_tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -1000],
        );
    container
        .register(
            "serializer.normalizer.datetime",
            Some("Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer"),
        )
        .unwrap()
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);
    container
        .register(
            "serializer.encoder.json",
            Some("Symfony\\Component\\Serializer\\Encoder\\JsonEncoder"),
        )
        .unwrap()
        .set_arguments(php_array![Value::Null, Value::Null])
        .add_tag("serializer.encoder", php_array!["serializer" => "*"]);

    if debug {
        container
            .register("serializer.data_collector", Some(SERIALIZER_DATA_COLLECTOR))
            .unwrap();
        let serializer = container
            .register("debug.serializer", Some(TRACEABLE_SERIALIZER))
            .unwrap();
        serializer
            .set_decorated_service(
                Some("serializer"),
                None,
                0,
                symfony_dependency_injection::InvalidBehavior::Exception,
            )
            .unwrap();
        serializer.set_arguments(php_array![
            reference("debug.serializer.inner"),
            reference("serializer.data_collector"),
            "default"
        ]);
    }

    container
}

const SERIALIZER_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector";

/// `assertEachSerializerNormalizesWithItsOwnContext($container,
/// $serializerIds)`, on the compiled container only: this port has no
/// `PhpDumper` (Daniel's choice: the dumped container half stays out).
///
/// The compiled builder is shared, as a kernel's is: its lazy services are
/// proxies that create the real service with it.
fn assert_each_serializer_normalizes_with_its_own_context(
    mut container: ContainerBuilder,
    serializer_ids: &[&str],
) -> std::sync::Arc<std::sync::Mutex<ContainerBuilder>> {
    use symfony_dependency_injection::InvalidBehavior;
    use symfony_dependency_injection::compiler::{Pass, PassType};

    SerializerPass::new().process(&mut container).unwrap();
    container
        .get_definition("serializer.api")
        .unwrap()
        .set_public(true);
    container
        .add_compiler_pass(
            Pass::new(NamedSerializerNestedNormalizersPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
    let container = std::sync::Arc::new(std::sync::Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(std::sync::Arc::downgrade(&container));

    let child = crate::declared::new(&deep_object_populate_child_dummy(), &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &child,
        "foo",
        Value::new_object(
            php2rs_compatibility_tools::date::DateTimeImmutable::new(
                "2020-01-02 03:04:05 +00:00",
                None,
            )
            .unwrap(),
        ),
    )
    .unwrap();
    let child = Value::Object(child);
    let expected = |id: &str| {
        if id == "serializer" {
            php_array!["foo" => "2020-01-02T03:04:05+00:00", "bar" => Value::Null]
        } else {
            php_array!["foo" => "2020", "bar" => Value::Null]
        }
    };

    let get = |id: &str| {
        container
            .lock()
            .unwrap()
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    for id in serializer_ids {
        get(id);
    }
    for id in serializer_ids {
        let service = get(id);
        let normalized = php2rs_rustfony_serializer::dependency_injection::component_of(&service)
            .unwrap()
            .as_normalizer()
            .unwrap()
            .normalize(&child, None, &PhpArray::new())
            .unwrap();
        assert_eq!(Value::Array(expected(id)), normalized, "{id}");
    }
    container
}

#[rstest::rstest]
#[case::api(false, &["serializer.api"])]
#[case::default_then_api(false, &["serializer", "serializer.api"])]
#[case::api_then_default(false, &["serializer.api", "serializer"])]
#[case::debug_api(true, &["serializer.api"])]
#[case::debug_default_then_api(true, &["serializer", "serializer.api"])]
#[case::debug_api_then_default(true, &["serializer.api", "serializer"])]
fn testNamedSerializerIsSetOnItsCopiesOfTheNormalizersItDoesNotInclude(
    #[case] debug: bool,
    #[case] serializer_ids: &[&str],
) {
    let mut container = create_container_with_object_normalizer(debug, false);
    container
        .register(
            "app.normalizer",
            Some(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER),
        )
        .unwrap()
        .set_arguments(php_array![reference("serializer.normalizer.object")])
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);

    assert_each_serializer_normalizes_with_its_own_context(container, serializer_ids);
}

/// `provideAutowiredNestedNormalizers()`: for each class, the 6 cases of
/// `$debug` and `$serializerIds`, then one with the built-in normalizers
/// and one with a lazy object normalizer.
#[rstest::rstest]
#[case::untyped_api(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, false, &["serializer.api"])]
#[case::untyped_default_then_api(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, false, &["serializer", "serializer.api"])]
#[case::untyped_api_then_default(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, false, &["serializer.api", "serializer"])]
#[case::untyped_debug_api(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, true, &["serializer.api"])]
#[case::untyped_debug_default_then_api(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, true, &["serializer", "serializer.api"])]
#[case::untyped_debug_api_then_default(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, false, true, &["serializer.api", "serializer"])]
#[case::untyped_built_in(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, true, false, false, &["serializer.api"])]
#[case::untyped_lazy(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER, false, true, false, &["serializer.api", "serializer"])]
#[case::typed_api(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, false, &["serializer.api"])]
#[case::typed_default_then_api(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, false, &["serializer", "serializer.api"])]
#[case::typed_api_then_default(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, false, &["serializer.api", "serializer"])]
#[case::typed_debug_api(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, true, &["serializer.api"])]
#[case::typed_debug_default_then_api(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, true, &["serializer", "serializer.api"])]
#[case::typed_debug_api_then_default(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, false, true, &["serializer.api", "serializer"])]
#[case::typed_built_in(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, true, false, false, &["serializer.api"])]
#[case::typed_lazy(DEEP_OBJECT_POPULATE_CHILD_TYPED_NORMALIZER, false, true, false, &["serializer.api", "serializer"])]
fn testNamedSerializerGetsItsOwnInstanceOfAutowiredNestedNormalizers(
    #[case] class: &str,
    #[case] include_built_in_normalizers: bool,
    #[case] lazy: bool,
    #[case] debug: bool,
    #[case] serializer_ids: &[&str],
) {
    let mut container =
        create_container_with_object_normalizer(debug, include_built_in_normalizers);
    container
        .get_definition("serializer.normalizer.object")
        .unwrap()
        .set_lazy(lazy);
    container
        .set_alias(OBJECT_NORMALIZER, "serializer.normalizer.object")
        .unwrap();
    container
        .register("app.normalizer", Some(class))
        .unwrap()
        .set_autowired(true)
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);

    assert_each_serializer_normalizes_with_its_own_context(container, serializer_ids);
}

#[rstest::rstest]
#[case::api(&["serializer.api"])]
#[case::default_then_api(&["serializer", "serializer.api"])]
#[case::api_then_default(&["serializer.api", "serializer"])]
fn testNamedSerializerGetsItsOwnInstanceOfDecoratedNestedNormalizers(
    #[case] serializer_ids: &[&str],
) {
    let mut container = create_container_with_object_normalizer(false, false);
    container
        .register("serializer.data_collector", Some(SERIALIZER_DATA_COLLECTOR))
        .unwrap();
    let decorator = container
        .register("app.decorator", Some(TRACEABLE_NORMALIZER))
        .unwrap();
    decorator
        .set_decorated_service(
            Some("serializer.normalizer.object"),
            None,
            0,
            symfony_dependency_injection::InvalidBehavior::Exception,
        )
        .unwrap();
    decorator.set_arguments(php_array![
        reference("app.decorator.inner"),
        reference("serializer.data_collector"),
        "default"
    ]);
    container
        .register(
            "app.normalizer",
            Some(DEEP_OBJECT_POPULATE_CHILD_NORMALIZER),
        )
        .unwrap()
        .set_autowired(true)
        .add_tag("serializer.normalizer", php_array!["serializer" => "*"]);

    let container =
        assert_each_serializer_normalizes_with_its_own_context(container, serializer_ids);
    let container = container.lock().unwrap();
    let removed = container.get_removed_ids();
    assert!(removed.contains_key("app.decorator.api"));
    assert!(removed.contains_key("app.decorator.inner.api"));
}

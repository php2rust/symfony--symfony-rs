//! Port of Symfony\Component\Validator\Tests\DependencyInjection\AttributeMetadataPassTest.php.
//!
//! The container's class registry holds the test file's classes as PHP
//! reflects them (`tests/data/fixtures.json`, recorded by
//! `oracle/recorders/validator_fixtures.php`), each with the file that
//! declares it in `upstream/`. `$builder->$method(...$arguments)` replays
//! the recorded `addAttributeMappings` calls on a validator builder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/AttributeMetadataPassTest.php

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_validator::dependency_injection::AttributeMetadataPass;
use php2rs_rustfony_validator::validator::ValidatorInterface as _;
use serde_json::Value as Json;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, PropertyMetadata,
    Visibility,
};
use symfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;

use crate::class_def::{ClassDef, first};

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Tests\\DependencyInjection\\";
const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";
const TRAIT_WITH_PRIVATE_PROPERTY: &str =
    "Symfony\\Component\\Validator\\Tests\\Fixtures\\TraitWithPrivateProperty";

/// `_AttrMeta_X::class`.
fn class(name: &str) -> String {
    format!("{NAMESPACE}_AttrMeta_{name}")
}

static FIXTURES: LazyLock<Vec<Json>> = LazyLock::new(recorded);

/// The recorded classes.
#[expect(
    clippy::expect_used,
    reason = "recorded data; a failure fails the test"
)]
fn recorded() -> Vec<Json> {
    serde_json::from_str(include_str!("../data/fixtures.json")).expect("valid JSON")
}

/// `upstream/symfony/validator/Tests`.
fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/symfony/validator/Tests")
}

/// The file a recorded class names: relative to Tests/Fixtures, or to
/// Tests/ for the classes of a test file.
fn file_of(recorded: &str) -> String {
    let fixtures = tests_dir().join("Fixtures").join(recorded);
    let path = if fixtures.is_file() {
        fixtures
    } else {
        tests_dir().join(recorded)
    };
    let path = php2rs_compatibility_tools::value::path::from_path(&path);
    String::from_utf8_lossy(
        &php2rs_compatibility_tools::value::path::realpath(&path).unwrap_or(path),
    )
    .into_owned()
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().map_or_else(String::new, str::to_owned)
}

fn visibility(json: &Json) -> Visibility {
    match json["visibility"].as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// The recorded attributes of the member `name` (`properties` or
/// `methods`).
fn member_attributes(class: &Json, members: &str, name: &str) -> Vec<AttributeMetadata> {
    class["attributes"][members]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|member| member[0] == name)
        .flat_map(|member| member[1].as_array().cloned().unwrap_or_default())
        .map(|attribute| AttributeMetadata {
            class: text(&attribute, "name"),
            arguments: PhpArray::new(),
        })
        .collect()
}

/// The recorded class `name` as the container reflects it.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn reflected(name: &str) -> ClassMetadata {
    let json = FIXTURES
        .iter()
        .find(|c| c["name"] == name)
        .expect("a recorded class");
    let mut metadata = ClassMetadata::class(name).with_file(&file_of(&text(json, "file")));
    if json["kind"] == "trait" {
        metadata.kind = ClassKind::Trait;
    }
    metadata.traits = json["traits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    for property in json["properties"].as_array().into_iter().flatten() {
        let property_name = text(property, "name");
        metadata = metadata.with_property(PropertyMetadata {
            visibility: visibility(property),
            is_static: property["static"].as_bool().unwrap_or(false),
            attributes: member_attributes(json, "properties", &property_name),
            name: property_name,
            ..PropertyMetadata::default()
        });
    }
    for method in json["methods"].as_array().into_iter().flatten() {
        let method_name = text(method, "name");
        let mut reflected = MethodMetadata::public(&method_name);
        reflected.visibility = visibility(method);
        reflected.attributes = member_attributes(json, "methods", &method_name);
        metadata = metadata.with_method(reflected);
    }
    metadata
}

/// The class registry: the test file's classes, the trait one of them
/// uses, and the constraint classes of their attributes.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(CONSTRAINT).with_abstract(true));
    for constraint in ["NotBlank", "Callback"] {
        registry.add_class(
            ClassMetadata::class(&format!(
                "Symfony\\Component\\Validator\\Constraints\\{constraint}"
            ))
            .with_parent(CONSTRAINT),
        );
    }
    for json in FIXTURES.iter() {
        let name = text(json, "name");
        if name.starts_with(&format!("{NAMESPACE}_AttrMeta_"))
            || name == TRAIT_WITH_PRIVATE_PROPERTY
        {
            registry.add_class(reflected(&name));
        }
    }
    Arc::new(registry)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// The method calls of `validator.builder`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn method_calls(container: &ContainerBuilder) -> Vec<(String, PhpArray)> {
    container
        .get_definition("validator.builder")
        .expect("validator.builder")
        .method_calls()
        .values()
        .map(|call| {
            let call = call.as_array().expect("a call");
            (
                call.get(&Key::Int(0))
                    .and_then(Value::as_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
                call.get(&Key::Int(1))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect()
}

/// An `addAttributeMappings` argument, `[$for => [$class, ...]]`, in its
/// order.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn mappings(value: &Value) -> Vec<(String, Vec<String>)> {
    let string = |value: &Value| {
        value
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned())
    };
    value
        .as_array()
        .expect("an array")
        .iter()
        .map(|(key, classes)| {
            (
                String::from_utf8_lossy(&key.bytes()).into_owned(),
                classes
                    .as_array()
                    .expect("a list")
                    .values()
                    .map(string)
                    .collect(),
            )
        })
        .collect()
}

fn same(class: &str) -> (String, Vec<String>) {
    (class.to_owned(), vec![class.to_owned()])
}

#[test]
fn testProcessWithNoValidatorBuilder() {
    let mut container = container();

    // Should not throw any exception
    AttributeMetadataPass::new()
        .process(&mut container)
        .expect("process");
}

#[test]
fn testProcessWithValidatorBuilderButNoTaggedServices() {
    let mut container = container();
    container
        .register("validator.builder", None)
        .expect("register");

    let mut pass = AttributeMetadataPass::new();
    pass.process(&mut container).expect("process");

    assert_eq!(0, method_calls(&container).len());
}

#[test]
fn testProcessWithTaggedServices() {
    let mut container = container();
    container
        .set_parameter("user_entity.class", "App\\Entity\\User")
        .expect("setParameter");
    container
        .register("validator.builder", None)
        .expect("register")
        .add_method_call("addAttributeMappings", php_array![PhpArray::new()], false)
        .expect("addMethodCall");

    for (id, class) in [
        ("service1", "%user_entity.class%"),
        ("service2", "App\\Entity\\Product"),
        ("service3", "App\\Entity\\Order"),
        // Classes should be deduplicated
        ("service4", "App\\Entity\\Order"),
    ] {
        container
            .register(id, Some(class))
            .expect("register")
            .add_tag("validator.attribute_metadata", PhpArray::new());
    }

    AttributeMetadataPass::new()
        .process(&mut container)
        .expect("process");

    let method_calls = method_calls(&container);
    assert_eq!(2, method_calls.len());
    assert_eq!("addAttributeMappings", method_calls[1].0);

    // Classes should be sorted alphabetically
    let expected_classes = vec![
        same("App\\Entity\\Order"),
        same("App\\Entity\\Product"),
        same("App\\Entity\\User"),
    ];
    assert_eq!(1, method_calls[1].1.len());
    assert_eq!(
        expected_classes,
        mappings(method_calls[1].1.get(&Key::Int(0)).expect("the argument"))
    );
}

#[test]
fn testProcessWithForOptionAndMatchingMembers() {
    let source_class = class("Source");
    let target_class = class("Target");

    let mut container = container();
    container
        .register("validator.builder", None)
        .expect("register");

    container
        .register("service.source", Some(&source_class))
        .expect("register")
        .add_tag(
            "validator.attribute_metadata",
            php_array!["for" => target_class.as_str()],
        );

    AttributeMetadataPass::new()
        .process(&mut container)
        .expect("process");

    let method_calls = method_calls(&container);
    assert_ne!(0, method_calls.len());
    assert_eq!("addAttributeMappings", method_calls[0].0);
    assert_eq!(
        vec![(target_class, vec![source_class])],
        mappings(method_calls[0].1.get(&Key::Int(0)).expect("the argument"))
    );
}

#[test]
fn testProcessWithForOptionAndMissingMemberThrows() {
    let source_class = class("BadSource");
    let target_class = class("Target");

    let mut container = container();
    container
        .register("validator.builder", None)
        .expect("register");

    container
        .register("service.source", Some(&source_class))
        .expect("register")
        .add_tag(
            "validator.attribute_metadata",
            php_array!["for" => target_class.as_str()],
        );

    let error = AttributeMetadataPass::new()
        .process(&mut container)
        .expect_err("a MappingException");
    assert!(
        error.instance_of("Symfony\\Component\\Validator\\Exception\\MappingException"),
        "{error:?}"
    );
}

#[test]
fn testProcessDiscoversConstraintsOnNonPublicMembers() {
    let mut container = create_container_with_autoconfigured_constraints();

    for name in [
        "PublicProperty",
        "PrivateProperty",
        "PrivatePromotedProperty",
        "PrivateCallback",
        "NoConstraint",
    ] {
        let class = class(name);
        container
            .register(&class, Some(&class))
            .expect("register")
            .set_autoconfigured(true);
    }
    container
        .register("not_autoconfigured", Some(&class("NotAutoconfigured")))
        .expect("register");
    container
        .register("ignored", Some(&class("IgnoredAttributes")))
        .expect("register")
        .set_autoconfigured(true)
        .add_tag("container.ignore_attributes", PhpArray::new());

    process_passes(&mut container);

    let method_calls = method_calls(&container);
    assert_eq!("addAttributeMappings", method_calls[0].0);

    let expected_classes = vec![
        same(&class("PrivateCallback")),
        same(&class("PrivatePromotedProperty")),
        same(&class("PrivateProperty")),
        same(&class("PublicProperty")),
    ];
    assert_eq!(1, method_calls[0].1.len());
    assert_eq!(
        expected_classes,
        mappings(method_calls[0].1.get(&Key::Int(0)).expect("the argument"))
    );
}

#[test]
fn testNonPublicMembersAreValidatedWhenConstraintsAreDiscoveredAtCompileTimeOnly() {
    crate::class_def::declare_fixtures();
    let mut container = create_container_with_autoconfigured_constraints();
    container
        .register("dto", Some(&class("PrivatePromotedProperty")))
        .expect("register")
        .set_autoconfigured(true);

    process_passes(&mut container);

    let mut builder = php2rs_rustfony_validator::validation::create_validator_builder();
    for (method, arguments) in method_calls(&container) {
        assert_eq!("addAttributeMappings", method);
        builder
            .add_attribute_mappings(mappings(arguments.get(&Key::Int(0)).expect("the argument")))
            .expect("addAttributeMappings");
    }

    let object = ClassDef::of(&class("PrivatePromotedProperty"))
        .body("__construct", |this, args| {
            this.set("name", first(args));
            Ok(Value::Null)
        })
        .value(&[Value::from("")])
        .expect("new _AttrMeta_PrivatePromotedProperty('')");
    assert_eq!(
        1,
        builder
            .get_validator()
            .validate(&object, None, None)
            .expect("validate")
            .count()
    );
}

#[test]
fn testNonPublicMembersAreIgnoredWhenConstraintsAreNotAutoconfigured() {
    let mut container = container();
    container
        .register("validator.builder", None)
        .expect("register");
    container
        .register("dto", Some(&class("PrivateProperty")))
        .expect("register")
        .set_autoconfigured(true);

    process_passes(&mut container);

    assert_eq!(0, method_calls(&container).len());
}

#[test]
fn testProcessTracksTheFilesOfInspectedClassesAndOfTheirTraits() {
    let mut container = create_container_with_autoconfigured_constraints();
    container
        .register("dto", Some(&class("PrivatePropertyFromTrait")))
        .expect("register")
        .set_autoconfigured(true);

    process_passes(&mut container);

    assert_eq!(0, method_calls(&container).len());

    let resources: Vec<String> = container
        .get_resources()
        .iter()
        .map(|resource| String::from_utf8_lossy(&resource.to_string()).into_owned())
        .collect();
    let this_file = file_of("DependencyInjection/AttributeMetadataPassTest.php");
    let trait_file = file_of("TraitWithPrivateProperty.php");
    assert!(resources.contains(&this_file), "{resources:?}");
    assert!(resources.contains(&trait_file), "{resources:?}");
}

/// `createContainerWithAutoconfiguredConstraints()`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn create_container_with_autoconfigured_constraints() -> ContainerBuilder {
    let mut container = container();
    container
        .register("validator.builder", None)
        .expect("register");
    container.register_attribute_for_autoconfiguration_with_reflector(
        CONSTRAINT,
        Arc::new(|definition, _, _| {
            definition.add_tag("validator.attribute_metadata", PhpArray::new());
            Ok(())
        }),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_owned(),
            "ReflectionMethod".to_owned(),
            "ReflectionProperty".to_owned(),
        ]),
    );

    container
}

/// `processPasses($container)`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn process_passes(container: &mut ContainerBuilder) {
    AttributeAutoconfigurationPass::new()
        .process(container)
        .expect("AttributeAutoconfigurationPass");
    ResolveInstanceofConditionalsPass::new()
        .process(container)
        .expect("ResolveInstanceofConditionalsPass");
    AttributeMetadataPass::new()
        .process(container)
        .expect("AttributeMetadataPass");
}

#[test]
fn testProcessPassesMappedClassesToThePropertyInfoCacheWarmer() {
    let mut container = ContainerBuilder::new();
    let mut mapped = PhpArray::new();
    mapped.insert("App\\Entity\\FromFile", Value::Int(0));
    mapped.insert("App\\Entity\\User", Value::Int(1));
    let mut by_file = PhpArray::new();
    by_file.insert("validation.yaml", Value::Array(mapped));
    container
        .register("validator.builder", None)
        .expect("register")
        .add_method_call(
            "addMappedClasses",
            PhpArray::list([Value::Array(by_file)]),
            false,
        )
        .expect("a method call");
    container
        .register("property_info.cache_warmer", None)
        .expect("register")
        .set_arguments(PhpArray::list([
            Value::Null,
            Value::Array(PhpArray::list([Value::from("App\\Entity\\Order")])),
            Value::from("property_info.php"),
        ]));
    for (id, class) in [
        ("service1", "App\\Entity\\User"),
        ("service2", "App\\Entity\\Product"),
    ] {
        container
            .register(id, Some(class))
            .expect("register")
            .add_tag("validator.attribute_metadata", PhpArray::new());
    }

    AttributeMetadataPass
        .process(&mut container)
        .expect("process");

    let expected_classes = PhpArray::list([
        Value::from("App\\Entity\\FromFile"),
        Value::from("App\\Entity\\Order"),
        Value::from("App\\Entity\\Product"),
        Value::from("App\\Entity\\User"),
    ]);
    assert_eq!(
        container
            .get_definition("property_info.cache_warmer")
            .expect("property_info.cache_warmer")
            .argument(1)
            .expect("an argument"),
        Value::Array(expected_classes)
    );
}

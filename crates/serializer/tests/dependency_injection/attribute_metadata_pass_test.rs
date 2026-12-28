//! AttributeMetadataPassTest.php at symfony/serializer.
//!
//! The container's class registry holds the test file's classes as PHP
//! reflects them, each with the file that declares it in `upstream/`.
//!
//! Upstream: symfony/serializer Tests/DependencyInjection/AttributeMetadataPassTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, Visibility as PropertyVisibility,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::dependency_injection::AttributeMetadataPass;
use php2rs_rustfony_serializer::mapping::ClassMetadata as SerializerClassMetadata;
use php2rs_rustfony_serializer::mapping::loader::{AttributeLoader, LoaderInterface};
use php2rs_rustfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, PropertyMetadata,
    Visibility,
};
use symfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;

const NAMESPACE: &str = "Symfony\\Component\\Serializer\\Tests\\DependencyInjection\\";
const GROUPS: &str = "Symfony\\Component\\Serializer\\Attribute\\Groups";
const DISCRIMINATOR_MAP_TYPE: &str =
    "Symfony\\Component\\Serializer\\Attribute\\DiscriminatorMapType";
const SERIALIZED_NAME: &str = "Symfony\\Component\\Serializer\\Attribute\\SerializedName";
const TRAIT_WITH_PRIVATE_PROPERTY: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\TraitWithPrivateProperty";

/// `_AttrMeta_X::class`.
fn class(name: &str) -> String {
    format!("{NAMESPACE}_AttrMeta_{name}")
}

/// A file of `upstream/symfony/serializer/Tests`.
fn file_of(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/serializer/Tests")
        .join(relative);
    let path = php2rs_compatibility_tools::value::path::from_path(&path);
    String::from_utf8_lossy(
        &php2rs_compatibility_tools::value::path::realpath(&path).unwrap_or(path),
    )
    .into_owned()
}

fn groups() -> AttributeMetadata {
    AttributeMetadata {
        class: GROUPS.to_owned(),
        arguments: php_array![php_array!["read"]],
    }
}

fn property(
    name: &str,
    visibility: Visibility,
    attributes: Vec<AttributeMetadata>,
) -> PropertyMetadata {
    PropertyMetadata {
        name: name.to_owned(),
        visibility,
        type_: Some("string".to_owned()),
        attributes,
        ..PropertyMetadata::default()
    }
}

/// The test file's classes, as `ReflectionClass` sees them.
fn test_file_classes() -> Vec<ClassMetadata> {
    let this_file = file_of("DependencyInjection/AttributeMetadataPassTest.php");
    let in_file = |name: &str| ClassMetadata::class(&class(name)).with_file(&this_file);
    let private_promoted_property = in_file("PrivatePromotedProperty")
        .with_property(PropertyMetadata {
            type_: Some("int".to_owned()),
            ..property(
                "id",
                Visibility::Private,
                vec![
                    groups(),
                    AttributeMetadata {
                        class: SERIALIZED_NAME.to_owned(),
                        arguments: php_array!["identifier"],
                    },
                ],
            )
        })
        .with_method(MethodMetadata::public("__construct"));
    let mut protected_method = MethodMetadata::public("getName").with_return_type("string");
    protected_method.visibility = Visibility::Protected;
    protected_method.attributes = vec![groups()];
    let mut trait_ = ClassMetadata::class(TRAIT_WITH_PRIVATE_PROPERTY)
        .with_file(&file_of("Fixtures/TraitWithPrivateProperty.php"))
        .with_property(property("name", Visibility::Private, Vec::new()));
    trait_.kind = ClassKind::Trait;
    let mut from_trait = in_file("PrivatePropertyFromTrait").with_property(property(
        "name",
        Visibility::Private,
        Vec::new(),
    ));
    from_trait.traits = vec![TRAIT_WITH_PRIVATE_PROPERTY.to_owned()];
    let mut child_with_private_property = in_file("DiscriminatorChildWithPrivateProperty")
        .with_parent(&class("DiscriminatorParent"))
        .with_property(property("name", Visibility::Private, vec![groups()]));
    child_with_private_property.attributes = vec![AttributeMetadata {
        class: DISCRIMINATOR_MAP_TYPE.to_owned(),
        arguments: php_array!["private", class("DiscriminatorParent")],
    }];
    vec![
        in_file("DiscriminatorParent"),
        in_file("DiscriminatorChild").with_parent(&class("DiscriminatorParent")),
        in_file("SecondDiscriminatorChild").with_parent(&class("DiscriminatorParent")),
        child_with_private_property,
        in_file("Source")
            .with_property(property("name", Visibility::Public, Vec::new()))
            .with_method(MethodMetadata::public("getName")),
        in_file("Target")
            .with_property(property("name", Visibility::Public, Vec::new()))
            .with_method(MethodMetadata::public("getName")),
        in_file("BadSource").with_property(property("extra", Visibility::Public, Vec::new())),
        in_file("PublicProperty").with_property(property(
            "name",
            Visibility::Public,
            vec![groups()],
        )),
        in_file("PrivateProperty").with_property(property(
            "name",
            Visibility::Private,
            vec![groups()],
        )),
        private_promoted_property,
        in_file("ProtectedMethod").with_method(protected_method),
        in_file("NoAttribute").with_property(property("name", Visibility::Private, Vec::new())),
        in_file("NotAutoconfigured").with_property(property(
            "name",
            Visibility::Private,
            vec![groups()],
        )),
        in_file("IgnoredAttributes").with_property(property(
            "name",
            Visibility::Private,
            vec![groups()],
        )),
        trait_,
        from_trait,
    ]
}

fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for attribute in [DISCRIMINATOR_MAP_TYPE, GROUPS, SERIALIZED_NAME] {
        registry.add_class(ClassMetadata::class(attribute));
    }
    for class in test_file_classes() {
        registry.add_class(class);
    }
    Arc::new(registry)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// `$container->register('serializer.mapping.attribute_loader',
/// AttributeLoader::class)->setArguments([$allowAnyClass, []])`.
fn register_attribute_loader(container: &mut ContainerBuilder, allow_any_class: bool) {
    container
        .register(
            "serializer.mapping.attribute_loader",
            Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader"),
        )
        .unwrap()
        .set_arguments(php_array![allow_any_class, PhpArray::new()]);
}

fn loader_arguments(container: &ContainerBuilder) -> PhpArray {
    container
        .get_definition("serializer.mapping.attribute_loader")
        .unwrap()
        .arguments()
}

fn same(class: &str) -> (Key, Value) {
    (Key::from(class), Value::Array(php_array![class]))
}

#[test]
fn testProcessWithNoAttributeLoader() {
    let mut container = container();

    // Should not throw any exception
    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();
}

#[test]
fn testProcessWithAttributeLoaderButNoTaggedServices() {
    let mut container = container();
    register_attribute_loader(&mut container, false);

    // Should not throw any exception
    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        php_array![false, PhpArray::new(), PhpArray::new()],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessWithTaggedServices() {
    let mut container = container();
    container
        .set_parameter("user_entity.class", "App\\Entity\\User")
        .unwrap();
    register_attribute_loader(&mut container, false);

    for (id, class) in [
        ("service1", "%user_entity.class%"),
        ("service2", "App\\Entity\\Product"),
        ("service3", "App\\Entity\\Order"),
        // Classes should be deduplicated
        ("service4", "App\\Entity\\Order"),
    ] {
        container
            .register(id, Some(class))
            .unwrap()
            .add_tag("serializer.attribute_metadata", PhpArray::new());
    }

    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    // Classes should be sorted alphabetically
    let expected_classes: PhpArray = [
        same("App\\Entity\\Order"),
        same("App\\Entity\\Product"),
        same("App\\Entity\\User"),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        php_array![false, expected_classes, PhpArray::new()],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessWithForOptionAndMatchingMembers() {
    let source_class = class("Source");
    let target_class = class("Target");

    let mut container = container();
    register_attribute_loader(&mut container, false);

    container
        .register("service.source", Some(&source_class))
        .unwrap()
        .add_tag(
            "serializer.attribute_metadata",
            php_array!["for" => target_class.as_str()],
        );

    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    let mut expected = PhpArray::new();
    expected.insert(
        Key::from(target_class.as_str()),
        Value::Array(php_array![source_class.as_str()]),
    );
    assert_eq!(
        php_array![false, expected, PhpArray::new()],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessWithForOptionAndMissingMemberThrows() {
    let source_class = class("BadSource");
    let target_class = class("Target");

    let mut container = container();
    register_attribute_loader(&mut container, false);

    container
        .register("service.source", Some(&source_class))
        .unwrap()
        .add_tag(
            "serializer.attribute_metadata",
            php_array!["for" => target_class.as_str()],
        );

    let error = AttributeMetadataPass::new()
        .process(&mut container)
        .expect_err("a MappingException");
    assert!(
        error.instance_of("Symfony\\Component\\Serializer\\Exception\\MappingException"),
        "{error:?}"
    );
}

/// The container with the loader and, for each class, a service with the
/// tag that `#[DiscriminatorMapType($type, $for)]` gives.
fn container_with_map_types(services: &[(&str, &str, &str)]) -> ContainerBuilder {
    let mut container = container();
    register_attribute_loader(&mut container, false);
    for (position, (source, for_, ty)) in services.iter().enumerate() {
        container
            .register(&format!("service.{position}"), Some(source))
            .unwrap()
            .add_tag(
                "serializer.attribute_metadata",
                php_array!["for" => *for_, "type" => *ty, "discriminator_map_type" => true],
            );
    }
    container
}

/// `[$parent => [$type => $class]]`.
fn map_type(parent: &str, ty: &str, mapped: &str) -> PhpArray {
    let mut types = PhpArray::new();
    types.insert(Key::from(ty), Value::from(mapped));
    let mut map = PhpArray::new();
    map.insert(Key::from(parent), Value::Array(types));
    map
}

#[track_caller]
fn assert_mapping_exception(container: &mut ContainerBuilder, message: &str) {
    let error = AttributeMetadataPass::new()
        .process(container)
        .expect_err("a MappingException");
    assert!(
        error.instance_of("Symfony\\Component\\Serializer\\Exception\\MappingException"),
        "{error:?}"
    );
    assert!(error.to_string().contains(message), "{error}");
}

#[test]
fn testProcessWithDiscriminatorMapType() {
    let child = class("DiscriminatorChild");
    let parent = class("DiscriminatorParent");
    let mut container =
        container_with_map_types(&[(&child, &parent, "child"), (&child, &parent, "child")]);

    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        php_array![false, PhpArray::new(), map_type(&parent, "child", &child)],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessCollectsSelfContributedDiscriminatorMapType() {
    let parent = class("DiscriminatorParent");
    let mut container = container_with_map_types(&[(&parent, &parent, "parent")]);

    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        php_array![false, PhpArray::new(), map_type(&parent, "parent", &parent)],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessRejectsDiscriminatorMapTypeOnUnknownClass() {
    let parent = class("DiscriminatorParent");
    assert_mapping_exception(
        &mut container_with_map_types(&[("App\\MissingChild", &parent, "child")]),
        &format!(
            "Class \"App\\MissingChild\" cannot add a discriminator map type for \"{parent}\" because it cannot be found."
        ),
    );
}

#[test]
fn testProcessRejectsDiscriminatorMapTypeForUnknownTargetClass() {
    let child = class("DiscriminatorChild");
    assert_mapping_exception(
        &mut container_with_map_types(&[(&child, "App\\MissingParent", "child")]),
        &format!(
            "Class \"{child}\" cannot add a discriminator map type for \"App\\MissingParent\" because the target class cannot be found."
        ),
    );
}

#[test]
fn testProcessRejectsUnknownTargetClass() {
    let source = class("Source");
    let mut container = container();
    register_attribute_loader(&mut container, false);
    container
        .register("service.source", Some(&source))
        .unwrap()
        .add_tag(
            "serializer.attribute_metadata",
            php_array!["for" => "App\\MissingTarget"],
        );

    assert_mapping_exception(
        &mut container,
        &format!(
            "Class \"{source}\" cannot extend serialization for \"App\\MissingTarget\" because the target class cannot be found."
        ),
    );
}

#[test]
fn testProcessRejectsDiscriminatorMapTypeThatIsNotASubtype() {
    assert_mapping_exception(
        &mut container_with_map_types(&[(
            &class("Source"),
            &class("DiscriminatorParent"),
            "source",
        )]),
        "is not a subtype",
    );
}

#[test]
fn testProcessRejectsDuplicateDiscriminatorMapTypes() {
    let parent = class("DiscriminatorParent");
    let child = class("DiscriminatorChild");
    assert_mapping_exception(
        &mut container_with_map_types(&[
            (&child, &parent, "child"),
            (&class("SecondDiscriminatorChild"), &parent, "child"),
        ]),
        &format!(
            "Discriminator map type \"child\" for \"{parent}\" is already mapped to \"{child}\"."
        ),
    );
}

#[test]
fn testProcessPassesMappedClassesToThePropertyInfoCacheWarmer() {
    let parent = class("DiscriminatorParent");
    let mut container =
        container_with_map_types(&[(&class("DiscriminatorChild"), &parent, "child")]);
    let mut from_files = PhpArray::new();
    from_files.insert(
        Key::Int(1),
        Value::Array(php_array!["App\\Entity\\FromFile" => 0, "App\\Entity\\User" => 1]),
    );
    container
        .register(
            "serializer.mapping.chain_loader",
            Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderChain"),
        )
        .unwrap()
        .set_arguments(php_array![PhpArray::new(), from_files]);
    container
        .register("property_info.cache_warmer", None)
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            php_array!["App\\Entity\\Order"],
            "property_info.php"
        ]);
    for (id, class) in [
        ("service1", "App\\Entity\\User"),
        ("service2", "App\\Entity\\Product"),
    ] {
        container
            .register(id, Some(class))
            .unwrap()
            .add_tag("serializer.attribute_metadata", PhpArray::new());
    }

    AttributeMetadataPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Array(php_array![
            "App\\Entity\\FromFile",
            "App\\Entity\\Order",
            "App\\Entity\\Product",
            "App\\Entity\\User",
            parent,
        ]),
        container
            .get_definition("property_info.cache_warmer")
            .unwrap()
            .argument(1)
            .unwrap()
    );
}

#[test]
fn testProcessDiscoversAttributesOnNonPublicMembers() {
    let mut container = create_container_with_autoconfigured_attributes();

    for name in [
        "PublicProperty",
        "PrivateProperty",
        "PrivatePromotedProperty",
        "ProtectedMethod",
        "NoAttribute",
        "DiscriminatorChildWithPrivateProperty",
    ] {
        let class = class(name);
        container
            .register(&class, Some(&class))
            .unwrap()
            .set_autoconfigured(true);
    }
    container
        .register("not_autoconfigured", Some(&class("NotAutoconfigured")))
        .unwrap();
    container
        .register("ignored", Some(&class("IgnoredAttributes")))
        .unwrap()
        .set_autoconfigured(true)
        .add_tag("container.ignore_attributes", PhpArray::new());

    process_passes(&mut container);

    let expected_classes: PhpArray = [
        same(&class("DiscriminatorChildWithPrivateProperty")),
        same(&class("PrivatePromotedProperty")),
        same(&class("PrivateProperty")),
        same(&class("ProtectedMethod")),
        same(&class("PublicProperty")),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        Value::Array(expected_classes),
        container
            .get_definition("serializer.mapping.attribute_loader")
            .unwrap()
            .argument(1)
            .unwrap()
    );
}

#[test]
fn testNonPublicMembersAreLoadedWhenAttributesAreDiscoveredAtCompileTimeOnly() {
    let dto = class("PrivatePromotedProperty");
    // The class as the serializer reflects it.
    let mut info = ClassInfo::new(&dto);
    let mut id = PropertyInfo::new("id").typed("int");
    id.visibility = PropertyVisibility::Private;
    info = info.property(id);
    symfony_type_info::class_table::declare_class(info);
    attribute::declare(
        &dto,
        ClassAttributes {
            properties: vec![(
                "id".to_owned(),
                vec![
                    Attribute::new(GROUPS, php_array![php_array!["read"]]),
                    Attribute::new(SERIALIZED_NAME, php_array!["identifier"]),
                ],
            )],
            ..ClassAttributes::default()
        },
    );

    let mut container = create_container_with_autoconfigured_attributes();
    container
        .register("dto", Some(&dto))
        .unwrap()
        .set_autoconfigured(true);

    process_passes(&mut container);

    let mapped: Vec<(String, Vec<String>)> = container
        .get_definition("serializer.mapping.attribute_loader")
        .unwrap()
        .argument(1)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|(for_, classes)| {
            (
                String::from_utf8_lossy(&for_.bytes()).into_owned(),
                classes
                    .as_array()
                    .unwrap()
                    .values()
                    .map(|c| c.as_string().unwrap().to_string_lossy().into_owned())
                    .collect(),
            )
        })
        .collect();
    let loader = AttributeLoader::new(false, mapped);
    let mut metadata = SerializerClassMetadata::new(&dto, None);

    assert!(loader.load_class_metadata(&mut metadata).unwrap());
    let id = metadata.attribute("id").unwrap();
    assert_eq!(["read".to_owned()], id.get_groups());
    assert_eq!(Some("identifier"), id.get_serialized_name());
}

#[test]
fn testNonPublicMembersAreIgnoredWhenAttributesAreNotAutoconfigured() {
    let mut container = container();
    register_attribute_loader(&mut container, true);
    container
        .register("dto", Some(&class("PrivateProperty")))
        .unwrap()
        .set_autoconfigured(true);

    process_passes(&mut container);

    assert_eq!(
        php_array![true, PhpArray::new(), PhpArray::new()],
        loader_arguments(&container)
    );
}

#[test]
fn testProcessTracksTheFilesOfInspectedClassesAndOfTheirTraits() {
    let mut container = create_container_with_autoconfigured_attributes();
    container
        .register("dto", Some(&class("PrivatePropertyFromTrait")))
        .unwrap()
        .set_autoconfigured(true);

    process_passes(&mut container);

    assert_eq!(
        Value::Array(PhpArray::new()),
        container
            .get_definition("serializer.mapping.attribute_loader")
            .unwrap()
            .argument(1)
            .unwrap()
    );

    let resources: Vec<String> = container
        .get_resources()
        .iter()
        .map(|resource| String::from_utf8_lossy(&resource.to_string()).into_owned())
        .collect();
    let this_file = file_of("DependencyInjection/AttributeMetadataPassTest.php");
    let trait_file = file_of("Fixtures/TraitWithPrivateProperty.php");
    assert!(resources.contains(&this_file), "{resources:?}");
    assert!(resources.contains(&trait_file), "{resources:?}");
}

/// `createContainerWithAutoconfiguredAttributes()`.
fn create_container_with_autoconfigured_attributes() -> ContainerBuilder {
    let mut container = container();
    register_attribute_loader(&mut container, false);

    for attribute in [GROUPS, SERIALIZED_NAME] {
        container.register_attribute_for_autoconfiguration_with_reflector(
            attribute,
            Arc::new(|definition, _, _| {
                definition.add_tag("serializer.attribute_metadata", PhpArray::new());
                Ok(())
            }),
            AttributeConfiguratorReflector::Typed(vec![
                "ReflectionClass".to_owned(),
                "ReflectionMethod".to_owned(),
                "ReflectionProperty".to_owned(),
            ]),
        );
    }
    container.register_attribute_for_autoconfiguration_with_reflector(
        DISCRIMINATOR_MAP_TYPE,
        Arc::new(|definition, attribute, _| {
            definition.add_tag(
                "serializer.attribute_metadata",
                php_array![
                    "for" => attribute.arguments.get(&Key::Int(1)).cloned().unwrap_or(Value::Null),
                    "type" => attribute.arguments.get(&Key::Int(0)).cloned().unwrap_or(Value::Null),
                    "discriminator_map_type" => true,
                ],
            );
            Ok(())
        }),
        AttributeConfiguratorReflector::None,
    );

    container
}

/// `processPasses($container)`.
fn process_passes(container: &mut ContainerBuilder) {
    AttributeAutoconfigurationPass::new()
        .process(container)
        .unwrap();
    ResolveInstanceofConditionalsPass::new()
        .process(container)
        .unwrap();
    AttributeMetadataPass::new().process(container).unwrap();
}

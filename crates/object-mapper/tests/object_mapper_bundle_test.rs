//! Port of ObjectMapperBundleTest.php.
//!
//! Upstream: symfony/object-mapper Tests/ObjectMapperBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_object_mapper::bundle::ObjectMapperBundle;
use php2rs_rustfony_object_mapper::dependency_injection::factory_services::{
    CACHE_PROPERTY_METADATA_FACTORY, SHARED_CLASS_METADATA_FACTORY,
    SHARED_PROPERTY_METADATA_FACTORY, SHARED_PROPERTY_NAME_COLLECTION_FACTORY, property_factory_of,
};
use php2rs_rustfony_object_mapper::dependency_injection::services;
use php2rs_rustfony_object_mapper::metadata::PropertyReadability;
use php2rs_rustfony_object_mapper::object_mapper_interface::{self, Target, mapper_of};
use php2rs_rustfony_object_mapper::transform::map_collection;
use php2rs_rustfony_object_mapper::{object_mapper, transform_callable_interface};
use symfony_bundle_test::{TestKernel, get, public_aliases, registry, try_get};
use symfony_cache::ArrayAdapter;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, DecoratorServicePass, MergeExtensionConfigurationPass,
    RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface as _};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{ContainerBuilder, Parameter};
use symfony_property_access::dependency_injection::CLASS as PROPERTY_ACCESSOR;
use symfony_property_access::property_accessor::{
    MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_PROPERTY_PATH,
};
use symfony_property_info::dependency_injection::reflection_extractor_object;

use crate::declared::{call, declare, fixture, get as property, new, value};

const READ_INFO_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface";
const WRITE_INFO_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface";

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `Fixtures\Bundle\$name::class`.
fn class(name: &str) -> String {
    fixture(&format!("Bundle\\{name}"))
}

fn classes(registry: &mut ClassRegistry) {
    declare();
    symfony_cache::dependency_injection::register_classes(registry);
    symfony_property_info::dependency_injection::register_classes(registry);
    symfony_property_access::dependency_injection::register_classes(registry);
    services::register_classes(registry);
    let transform = class("TransformCallable");
    registry.add_class(
        ClassMetadata::class(&transform)
            .with_interfaces(&[transform_callable_interface::INTERFACE])
            .with_constructor(move |_| Ok(value(&transform, &[]))),
    );
    for (resource, source) in [
        ("ParentEntityResource", "ParentEntity"),
        ("NestedEntityResource", "NestedEntity"),
    ] {
        let source = class(source);
        let mut metadata = ClassMetadata::class(&class(resource));
        metadata.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\ObjectMapper\\Attribute\\Map".to_owned(),
            arguments: php_array!["source" => source.as_str()],
        });
        registry.add_class(metadata);
    }
}

/// The services of `TestObjectMapperKernel`.
fn with_property_accessor(
    container: &ContainerConfigurator,
) -> symfony_dependency_injection::Result<()> {
    let services = container.services()?;
    services.set(
        Some("property_info.reflection_extractor"),
        Some(reflection_extractor_object::CLASS),
    )?;
    services.alias(READ_INFO_EXTRACTOR, "property_info.reflection_extractor")?;
    services.alias(WRITE_INFO_EXTRACTOR, "property_info.reflection_extractor")?;
    services
        .set(Some("property_accessor"), Some(PROPERTY_ACCESSOR))?
        .args(php_array![
            MAGIC_GET | MAGIC_SET,
            THROW_ON_INVALID_PROPERTY_PATH,
            Value::Null,
            service(READ_INFO_EXTRACTOR),
            service(WRITE_INFO_EXTRACTOR),
        ])?;
    for class in [
        map_collection::CLASS.to_owned(),
        class("ParentEntityResource"),
        class("NestedEntityResource"),
    ] {
        services.set(Some(&class), None)?.autoconfigure(true)?;
    }
    Ok(())
}

/// Which test kernel.
#[derive(Clone, Copy, PartialEq)]
enum Which {
    /// `TestObjectMapperKernel`.
    PropertyAccessor,
    /// `TestObjectMapperWithoutPropertyAccessorKernel`.
    Plain,
    /// `TestObjectMapperWithSystemCacheKernel`, not in debug mode.
    SystemCache,
}

fn boot(which: Which) -> Kernel {
    let kernel = TestKernel::new(
        "Symfony\\Component\\ObjectMapper\\Tests\\TestObjectMapperKernel",
        &registry(classes),
        || [Arc::new(ObjectMapperBundle::bundle()) as _],
    );
    let kernel = if which == Which::SystemCache {
        kernel.without_debug()
    } else {
        kernel
    };
    kernel
        .with_configuration(move |container| {
            let services = container.services()?;
            services
                .set(Some(&class("TransformCallable")), None)?
                .autoconfigure(true)?;
            match which {
                Which::PropertyAccessor => with_property_accessor(container)?,
                Which::Plain => {}
                Which::SystemCache => {
                    services.set(Some("cache.system"), Some(ArrayAdapter::CLASS))?;
                    public_aliases(
                        container,
                        &[(
                            "test.cached_factory",
                            "object_mapper.metadata.shared_property_metadata_factory.inner",
                        )],
                    )?;
                }
            }
            public_aliases(
                container,
                &[
                    ("test.object_mapper", "object_mapper"),
                    (
                        "test.object_mapper_interface",
                        object_mapper_interface::INTERFACE,
                    ),
                    (
                        "test.property_metadata_factory",
                        "object_mapper.property_metadata_factory",
                    ),
                ],
            )
        })
        .boot()
}

/// `$container->get('test.object_mapper')->map($source, $target)`.
#[track_caller]
fn map(kernel: &Kernel, source: &Object, target: Option<&str>) -> Object {
    let mapper = mapper_of(&get(kernel, "test.object_mapper")).unwrap();
    let target = target.map_or(Target::None, |target| Target::Class(target.to_owned()));
    mapper.map(source, target).unwrap()
}

#[test]
fn testObjectMapperIsRegistered() {
    let kernel = boot(Which::PropertyAccessor);

    let mapper = get(&kernel, "test.object_mapper");
    assert_eq!(object_mapper::CLASS, mapper.debug_type());
    assert!(mapper.identical(&get(&kernel, "test.object_mapper_interface")));
}

#[test]
fn testPublicPropertiesAreReadWithoutThePropertyAccessorWhenItUsesThePropertyInfoExtractors() {
    let kernel = boot(Which::PropertyAccessor);

    let factory = property_factory_of(&get(&kernel, "test.property_metadata_factory")).unwrap();
    let source = new(&class("ObjectToBeMapped"), &[]);
    let target = new(&class("ObjectMapped"), &[]);
    assert_eq!(
        PropertyReadability::Initialized,
        factory.create(&source, &target, "a").unwrap().readability
    );
}

#[track_caller]
fn assert_transformed(kernel: &Kernel) {
    let mapped = map(kernel, &new(&class("ObjectToBeMapped"), &[]), None);
    assert_eq!(class("ObjectMapped"), mapped.class());
    assert_eq!(Value::from("transformed"), property(&mapped, "a"));
}

#[test]
fn testTransformCallableIsAutoconfigured() {
    assert_transformed(&boot(Which::PropertyAccessor));
}

#[test]
fn testMapCollectionUsesContainerObjectMapper() {
    let kernel = boot(Which::PropertyAccessor);
    let item = |name: &str| value(&class("CollectionSourceItem"), &[Value::from(name)]);
    let items = Value::Array(php_array![item("foo"), item("bar")]);
    let source = new(&class("CollectionSource"), &[items]);

    let mapped = map(&kernel, &source, None);

    let items = property(&mapped, "items");
    let names: Vec<Value> = items
        .as_array()
        .unwrap()
        .values()
        .map(|item| match item {
            Value::Object(item) => call(item, "getName", &[]),
            _ => Value::Null,
        })
        .collect();
    assert_eq!(vec![Value::from("foo"), Value::from("bar")], names);
}

/// Maps a `ParentEntity` to a `ParentEntityResource`.
#[track_caller]
fn assert_nested_is_mapped(kernel: &Kernel) {
    let nested = value(&class("NestedEntity"), &[Value::from("Electronics")]);
    let source = new(&class("ParentEntity"), &[Value::from("Laptop"), nested]);

    let mapped = map(kernel, &source, Some(&class("ParentEntityResource")));

    assert_eq!(Value::from("Laptop"), property(&mapped, "name"));
    let Value::Object(nested) = property(&mapped, "nested") else {
        panic!("no nested object");
    };
    assert_eq!(class("NestedEntityResource"), nested.class());
    assert_eq!(Value::from("Electronics"), property(&nested, "name"));
}

#[test]
fn testMapNestedObjectWhoseClassDeclaresNoMapping() {
    assert_nested_is_mapped(&boot(Which::PropertyAccessor));
}

#[test]
fn testConvertsBackedEnumReturnedByAGetter() {
    let source = new(&fixture("EnumMapping\\ComputedStatusSource"), &[]);

    let mapped = map(
        &boot(Which::PropertyAccessor),
        &source,
        Some(&fixture("EnumMapping\\StatusTarget")),
    );

    assert_eq!(Value::from("active"), property(&mapped, "status"));
}

#[test]
fn testMapNestedObjectWhenNoClassMapIsBuilt() {
    assert_nested_is_mapped(&boot(Which::Plain));
}

#[test]
fn testObjectMapperWorksWithoutPropertyAccessor() {
    let kernel = boot(Which::Plain);

    try_get(&kernel, "property_accessor").unwrap_err();
    assert_transformed(&kernel);
}

#[test]
fn testTheObjectMapperMapsThroughTheMetadataCacheWhenNotInDebug() {
    let kernel = boot(Which::SystemCache);

    assert_transformed(&kernel);
    let class_of = |id: &str| get(&kernel, id).debug_type();
    assert_eq!(
        SHARED_PROPERTY_METADATA_FACTORY,
        class_of("test.property_metadata_factory")
    );
    assert_eq!(
        CACHE_PROPERTY_METADATA_FACTORY,
        class_of("test.cached_factory")
    );
}

/// `$this->load($debug, $cache)`.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's arguments")]
fn load(debug: bool, cache: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    for (name, value) in [
        ("kernel.debug", Value::Bool(debug)),
        ("kernel.build_dir", Value::from("/tmp")),
        ("kernel.project_dir", Value::from("/app")),
        ("kernel.bundles_metadata", Value::Array(php_array![])),
        ("kernel.container_class", Value::from("TestContainer")),
    ] {
        container.set_parameter(name, value).unwrap();
    }
    if cache {
        container
            .register("cache.system", Some("stdClass"))
            .unwrap();
    }
    let extension = ObjectMapperBundle::bundle().get_container_extension();
    container.register_extension(extension.unwrap().unwrap());
    container
        .load_from_extension("object_mapper", Some(php_array![]))
        .unwrap();
    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();
    RemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    container
}

const CACHE_SERVICES: [&str; 4] = [
    "object_mapper.metadata.cache_class_metadata_factory",
    "object_mapper.metadata.cache_property_name_collection_factory",
    "object_mapper.metadata.cache_property_metadata_factory",
    "object_mapper.metadata.cache_warmer",
];

#[test]
fn testTheMetadataCacheAndItsWarmerAreRegisteredWhenNotInDebug() {
    let container = load(false, true);

    for id in CACHE_SERVICES {
        assert!(container.has_definition(id), "{id}");
    }
    assert!(container.has_definition("cache.object_mapper"));
}

#[test]
fn testTheMetadataIsSharedByTheContainersOfTheSameBuildOutsideDebugMode() {
    let mut container = load(false, true);
    DecoratorServicePass::default()
        .process(&mut container)
        .unwrap();

    for (id, class) in [
        ("class_metadata_factory", SHARED_CLASS_METADATA_FACTORY),
        (
            "property_name_collection_factory",
            SHARED_PROPERTY_NAME_COLLECTION_FACTORY,
        ),
        (
            "property_metadata_factory",
            SHARED_PROPERTY_METADATA_FACTORY,
        ),
    ] {
        let id = format!("object_mapper.{id}");
        let definition = container.find_definition(&id).unwrap();
        assert_eq!(Some(class), definition.class().as_deref());
        let key = definition.argument(1).unwrap();
        assert_eq!(
            Some(&Parameter::new("container.build_id")),
            Parameter::from_value(&key)
        );
    }

    let container = load(true, true);
    for id in [
        "object_mapper.metadata.shared_class_metadata_factory",
        "object_mapper.metadata.shared_property_name_collection_factory",
        "object_mapper.metadata.shared_property_metadata_factory",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}

#[test]
fn testTheMetadataCacheAndItsWarmerAreRemovedInDebug() {
    let container = load(true, true);

    for id in CACHE_SERVICES {
        assert!(!container.has_definition(id), "{id}");
    }
    assert!(container.has_definition("object_mapper.property_metadata_factory"));
}

#[test]
fn testTheMetadataCacheAndItsWarmerAreRemovedWithoutTheSystemCachePool() {
    let container = load(false, false);

    for id in [
        "object_mapper.metadata.cache_property_metadata_factory",
        "object_mapper.metadata.cache_warmer",
        "cache.object_mapper",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
    assert!(container.has_definition("object_mapper.property_metadata_factory"));
}

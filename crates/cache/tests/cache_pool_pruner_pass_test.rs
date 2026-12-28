//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CachePoolPrunerPassTest.php.
//!
//! Which classes implement `PruneableInterface` is what the container's
//! class registry says: the test declares the adapters it uses.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CachePoolPrunerPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::dependency_injection::{CachePoolPass, CachePoolPrunerPass};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

const PRUNEABLE_INTERFACE: &str = "Symfony\\Component\\Cache\\PruneableInterface";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const PHP_FILES_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";
const CACHE_POOL_PRUNE_COMMAND: &str = "Symfony\\Component\\Cache\\Command\\CachePoolPruneCommand";
const PRUNEABLE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Tests\\DependencyInjection\\PruneableAdapter";
const NON_PRUNEABLE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Tests\\DependencyInjection\\NonPruneableAdapter";

/// The classes: the two adapters are pruneable, as are the fixture's
/// `PruneableAdapter`; `NonPruneableAdapter` is not.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(PRUNEABLE_INTERFACE));
    for class in [FILESYSTEM_ADAPTER, PHP_FILES_ADAPTER, PRUNEABLE_ADAPTER] {
        registry.add_class(ClassMetadata::class(class).with_interfaces(&[PRUNEABLE_INTERFACE]));
    }
    registry.add_class(ClassMetadata::class(NON_PRUNEABLE_ADAPTER));
    Arc::new(registry)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    container
}

/// `$arg->getValues()` of the command's iterator argument.
fn command_values(container: &ContainerBuilder) -> PhpArray {
    let argument = container
        .get_definition("console.command.cache_pool_prune")
        .unwrap()
        .argument(0)
        .unwrap();
    IteratorArgument::from_value(&argument)
        .expect("an instance of IteratorArgument")
        .values()
}

/// The kernel parameters the two later tests set.
fn kernel_parameters(container: &mut ContainerBuilder) {
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();
    container
        .set_parameter(
            "kernel.project_dir",
            Value::from("/app/vendor/symfony/cache/Tests/DependencyInjection"),
        )
        .unwrap();
    container
        .set_parameter("kernel.container_class", Value::from("TestContainer"))
        .unwrap();
}

#[test]
fn testCompilerPassReplacesCommandArgument() {
    let mut container = container();
    container
        .register("console.command.cache_pool_prune", None)
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));
    container
        .register("pool.foo", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("pool.bar", Some(PHP_FILES_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());

    CachePoolPrunerPass::new().process(&mut container).unwrap();

    let mut expected = PhpArray::new();
    expected.insert("pool.foo", Value::from(Reference::new("pool.foo")));
    expected.insert("pool.bar", Value::from(Reference::new("pool.bar")));
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(command_values(&container))
    ));
}

#[test]
fn testCompilePassIsIgnoredIfCommandDoesNotExist() {
    let mut container = container();

    let definitions_before = container.get_definitions().len();
    let aliases_before = container.get_aliases().len();

    CachePoolPrunerPass::new().process(&mut container).unwrap();

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(definitions_before, container.get_definitions().len());
    assert_eq!(aliases_before, container.get_aliases().len());
}

#[test]
fn testNonPruneablePoolsAreNotAdded() {
    let mut container = container();
    kernel_parameters(&mut container);

    container
        .register(
            "console.command.cache_pool_prune",
            Some(CACHE_POOL_PRUNE_COMMAND),
        )
        .unwrap()
        .set_arguments(PhpArray::list([Value::from(IteratorArgument::new(
            PhpArray::new(),
        ))]));

    container
        .register("cache.null", Some(NON_PRUNEABLE_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null]))
        .add_tag("cache.pool", PhpArray::new());

    container
        .register("cache.fs", Some(PRUNEABLE_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null]))
        .add_tag("cache.pool", PhpArray::new());

    CachePoolPass::new().process(&mut container).unwrap();
    CachePoolPrunerPass::new().process(&mut container).unwrap();

    let values = command_values(&container);
    assert!(!values.contains_key(&Key::from("cache.null")));
    assert!(values.contains_key(&Key::from("cache.fs")));
}

#[test]
fn testPruneableAttributeOverridesInterfaceCheck() {
    let mut container = container();
    kernel_parameters(&mut container);

    container
        .register("console.command.cache_pool_prune", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([Value::from(IteratorArgument::new(
            PhpArray::new(),
        ))]));

    container
        .register("manual.pool", Some(NON_PRUNEABLE_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null]))
        .add_tag("cache.pool", php_array!["pruneable" => true]);

    CachePoolPass::new().process(&mut container).unwrap();
    CachePoolPrunerPass::new().process(&mut container).unwrap();

    let values = command_values(&container);
    assert!(values.contains_key(&Key::from("manual.pool")));
}

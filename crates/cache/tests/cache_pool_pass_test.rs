//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CachePoolPassTest.php.
//!
//! The tests that `get()` pools from a compiled container create them with
//! the constructors of `php2rs_rustfony_cache::dependency_injection::register_classes`.
//! `PhpDumper` is not ported: the Rust emitter (`symfony-di-emitter`) that
//! replaces it dumps the container, and reads an env var with `get_env()`
//! where `PhpDumper`'s code calls `getEnv()`.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CachePoolPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::dependency_injection::{CachePoolPass, pool_of, register_classes};
use psr_cache::CacheItemInterface;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, ResolveChildDefinitionsPass,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference,
};
use symfony_di_emitter::{DumperParameters, Graph, RuntimeConfig, compile_container};

const APCU_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CHAIN_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const FILESYSTEM_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\FilesystemTagAwareAdapter";
const PHP_FILES_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";
const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";
const ABSTRACT_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";
const NULL_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\NullAdapter";
const PARAMETER_NORMALIZER: &str = "Symfony\\Component\\Cache\\Adapter\\ParameterNormalizer";
const REDIS_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const PSR6_CACHE_CLEARER: &str = "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer";

/// A container with `kernel.container_class` "app" and
/// `kernel.project_dir` "foo".
fn app_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("kernel.project_dir", Value::from("foo"))
        .unwrap();
    container
}

fn process(container: &mut ContainerBuilder) -> symfony_dependency_injection::Result<()> {
    CachePoolPass::new().process(container)
}

fn string(value: &Value) -> String {
    value.as_string().unwrap().to_string_lossy().into_owned()
}

/// `$container->getDefinition((string) $arguments[$i])`.
fn definition_at(container: &ContainerBuilder, arguments: &Value, i: i64) -> Definition {
    let list = arguments.as_array().unwrap();
    let id = Reference::from_value(list.get(&Key::Int(i)).unwrap()).unwrap();
    container.get_definition(&id.to_string()).unwrap()
}

/// An abstract `app.cache_adapter` tagged `cache.pool`, aliased as
/// `app.cache_adapter_alias`.
fn abstract_adapter(container: &mut ContainerBuilder, class: Option<&str>) {
    let adapter = Definition::new(class, PhpArray::new());
    adapter.set_abstract(true);
    adapter.add_tag("cache.pool", PhpArray::new());
    container
        .set_definition("app.cache_adapter", adapter)
        .unwrap();
    container
        .set_alias("app.cache_adapter_alias", "app.cache_adapter")
        .unwrap();
}

/// A child of `app.cache_adapter_alias` with a `null` argument, tagged.
fn child_pool(container: &mut ContainerBuilder, id: &str) -> Definition {
    let cache_pool = Definition::child("app.cache_adapter_alias");
    cache_pool.add_argument(Value::Null);
    cache_pool.add_tag("cache.pool", PhpArray::new());
    container.set_definition(id, cache_pool.clone()).unwrap();
    cache_pool
}

#[test]
fn testNamespaceArgumentIsReplaced() {
    let mut container = app_container();
    abstract_adapter(&mut container, None);
    let cache_pool = child_pool(&mut container, "app.cache_pool");

    process(&mut container).unwrap();

    assert_eq!(Value::from("cKLcR15Llk"), cache_pool.argument(0).unwrap());
}

#[test]
fn testNamespaceArgumentIsSeededWithAdapterClassName() {
    let mut container = app_container();
    abstract_adapter(&mut container, Some(REDIS_ADAPTER));
    let cache_pool = child_pool(&mut container, "app.cache_pool");

    process(&mut container).unwrap();

    assert_eq!(Value::from("mVXLns1cYU"), cache_pool.argument(0).unwrap());
}

#[test]
fn testNamespaceArgumentIsSeededWithAdapterClassNameWithoutAffectingOtherCachePools() {
    let mut container = app_container();
    abstract_adapter(&mut container, Some(REDIS_ADAPTER));
    child_pool(&mut container, "app.other_cache_pool");
    let cache_pool = child_pool(&mut container, "app.cache_pool");

    process(&mut container).unwrap();

    assert_eq!(Value::from("mVXLns1cYU"), cache_pool.argument(0).unwrap());
}

#[test]
fn testNamespaceArgumentIsNotReplacedIfAdapterWithoutNamespace() {
    // providerAdaptersNotNamespace
    for adapter_class in [ARRAY_ADAPTER, NULL_ADAPTER, TAG_AWARE_ADAPTER] {
        let mut container = app_container();
        container
            .register("cache.adapter", Some(adapter_class))
            .unwrap()
            .add_argument(Value::Int(0));

        let cache_pool = Definition::child("cache.adapter");
        cache_pool.add_tag("cache.pool", PhpArray::new());
        container
            .set_definition("app.cache_pool", cache_pool)
            .unwrap();

        process(&mut container).unwrap();

        assert_eq!(
            0,
            container
                .get_definition("app.cache_pool")
                .unwrap()
                .arguments()
                .len(),
            "{adapter_class}"
        );
    }
}

#[test]
fn testArgsAreReplaced() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", Value::from("foo"))
        .unwrap();
    let cache_pool = Definition::new(None, PhpArray::new());
    cache_pool.add_tag(
        "cache.pool",
        php_array!["provider" => "foobar", "default_lifetime" => 3],
    );
    cache_pool.add_argument(Value::Null);
    cache_pool.add_argument(Value::Null);
    cache_pool.add_argument(Value::Null);
    container
        .set_definition("app.cache_pool", cache_pool.clone())
        .unwrap();

    process(&mut container).unwrap();

    let provider = cache_pool.argument(0).unwrap();
    let provider = Reference::from_value(&provider).expect("an instance of Reference");
    assert_eq!("foobar", provider.to_string());
    assert_eq!(Value::from("ZmalVIjCbI"), cache_pool.argument(1).unwrap());
    assert_eq!(Value::Int(3), cache_pool.argument(2).unwrap());
}

#[test]
fn testResetAttributePassesTheShutdownFlagToReset() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", Value::from("foo"))
        .unwrap();
    container
        .register("app.cache_pool", Some(ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", php_array!["reset" => "reset"]);
    container
        .register("app.custom_pool", Some(ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", php_array!["reset" => "clear"]);

    process(&mut container).unwrap();

    assert_eq!(
        reset_with_the_flag(),
        container
            .get_definition("app.cache_pool")
            .unwrap()
            .tag("kernel.reset")
    );
    assert_eq!(
        PhpArray::list([Value::Array(php_array!["method" => "clear"])]),
        container
            .get_definition("app.custom_pool")
            .unwrap()
            .tag("kernel.reset")
    );
}

/// `[['method' => 'reset', 'on_shutdown' => 'flag']]`.
fn reset_with_the_flag() -> PhpArray {
    PhpArray::list([Value::Array(
        php_array!["method" => "reset", "on_shutdown" => "flag"],
    )])
}

/// The container of `testChainedAdaptersAreResetOnTheirOwn`.
fn container_with_chains() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", Value::from("foo"))
        .unwrap();
    let reset = || php_array!["reset" => "reset"];
    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .add_tag("cache.pool", reset());
    container
        .register("cache.adapter.filesystem", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(PhpArray::list([Value::Null, Value::Int(0), Value::Null]))
        .add_tag("cache.pool", reset());
    container
        .set_definition(
            "app.public_pool",
            Definition::child("cache.adapter.filesystem"),
        )
        .unwrap()
        .set_public(true)
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("app.chain", Some(CHAIN_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Array(php_array!["cache.adapter.array", "app.public_pool"]),
            Value::Int(0),
        ]))
        .add_tag("cache.pool", reset());
    container
        .register("app.chain_without_reset", Some(CHAIN_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Array(php_array!["cache.adapter.array"]),
            Value::Int(0),
        ]))
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("console.command.cache_pool_list", None)
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));
    container
}

#[test]
fn testChainedAdaptersAreResetOnTheirOwn() {
    let mut container = container_with_chains();

    process(&mut container).unwrap();
    ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap();

    let chain = container.get_definition("app.chain").unwrap();
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([
            Value::from(Reference::new(".app.chain.chained.0")),
            Value::from(Reference::new(".app.chain.chained.1")),
        ])),
        &chain.argument(0).unwrap()
    ));
    assert_eq!(reset_with_the_flag(), chain.tag("kernel.reset"));

    for (id, class) in [
        (".app.chain.chained.0", ARRAY_ADAPTER),
        (".app.chain.chained.1", FILESYSTEM_ADAPTER),
    ] {
        let adapter = container.get_definition(id).unwrap();
        assert_eq!(Some(class.to_owned()), adapter.class());
        assert!(!adapter.is_public());
        assert_eq!(
            php_array!["kernel.reset" => reset_with_the_flag()],
            adapter.tags()
        );
    }

    assert_eq!(
        PhpArray::new(),
        container
            .get_definition(".app.chain_without_reset.chained.0")
            .unwrap()
            .tags()
    );
    assert_eq!(
        Value::Array(php_array![
            "app.public_pool",
            "app.chain",
            "app.chain_without_reset"
        ]),
        container
            .get_definition("console.command.cache_pool_list")
            .unwrap()
            .argument(0)
            .unwrap()
    );
}

#[test]
fn testWithNameAttribute() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.container_class", Value::from("app"))
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", Value::from("foo"))
        .unwrap();
    let cache_pool = Definition::new(None, PhpArray::new());
    cache_pool.add_tag(
        "cache.pool",
        php_array!["name" => "foobar", "provider" => "foobar"],
    );
    cache_pool.add_argument(Value::Null);
    cache_pool.add_argument(Value::Null);
    cache_pool.add_argument(Value::Null);
    container
        .set_definition("app.cache_pool", cache_pool.clone())
        .unwrap();

    process(&mut container).unwrap();

    assert_eq!(Value::from("5SvqAqqNBH"), cache_pool.argument(1).unwrap());
}

#[test]
fn testThrowsExceptionWhenCachePoolTagHasUnknownAttributes() {
    let mut container = app_container();
    let adapter = Definition::new(None, PhpArray::new());
    adapter.set_abstract(true);
    adapter.add_tag("cache.pool", PhpArray::new());
    container
        .set_definition("app.cache_adapter", adapter)
        .unwrap();
    let cache_pool = Definition::child("app.cache_adapter");
    cache_pool.add_tag("cache.pool", php_array!["foobar" => 123]);
    container
        .set_definition("app.cache_pool", cache_pool)
        .unwrap();

    let error = process(&mut container).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::InvalidArgument),
        "{error:?}"
    );
    assert!(
        error.message().contains(
            "Invalid \"cache.pool\" tag for service \"app.cache_pool\": accepted attributes are"
        ),
        "{}",
        error.message()
    );
}

#[test]
fn testChainAdapterPool() {
    let mut container = app_container();

    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("cache.adapter.apcu", Some(APCU_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Int(0), Value::Null]))
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("cache.adapter.chain", Some(CHAIN_ADAPTER))
        .unwrap();
    container
        .set_definition("cache.chain", Definition::child("cache.adapter.chain"))
        .unwrap()
        .add_argument(Value::Array(php_array![
            "cache.adapter.array",
            "cache.adapter.apcu"
        ]))
        .add_tag("cache.pool", PhpArray::new());
    container
        .set_definition("cache.app", Definition::child("cache.chain"))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());
    container
        .set_definition("doctrine.result_cache_pool", Definition::child("cache.app"))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());

    process(&mut container).unwrap();

    let app_cache_pool = container.get_definition("cache.app").unwrap();
    assert!(app_cache_pool.is_child());
    assert_eq!(Some("cache.chain".to_owned()), app_cache_pool.parent());

    let chain_cache_pool = container.get_definition("cache.chain").unwrap();
    assert!(chain_cache_pool.is_child());
    let adapters = chain_cache_pool.argument(0).unwrap();
    assert_eq!(2, adapters.as_array().unwrap().len());
    let first = definition_at(&container, &adapters, 0);
    assert!(first.is_child());
    assert_eq!(Some("cache.adapter.array".to_owned()), first.parent());
    let second = definition_at(&container, &adapters, 1);
    assert!(second.is_child());
    assert_eq!(Some("cache.adapter.apcu".to_owned()), second.parent());

    let doctrine_cache_pool = container
        .get_definition("doctrine.result_cache_pool")
        .unwrap();
    assert!(doctrine_cache_pool.is_child());
    assert_eq!(Some("cache.app".to_owned()), doctrine_cache_pool.parent());
}

#[test]
fn testChainChildDefinitionGetsOwnNamespace() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("cache.prefix.seed", Value::from("test"))
        .unwrap();

    container
        .register("cache.adapter.filesystem", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(PhpArray::list([Value::Null, Value::Int(0), Value::Null]));
    container
        .register("cache.adapter.chain", Some(CHAIN_ADAPTER))
        .unwrap()
        .set_abstract(true);

    container
        .set_definition(
            "cache.parent.chain",
            Definition::child("cache.adapter.chain"),
        )
        .unwrap()
        .add_argument(Value::Array(php_array!["cache.adapter.filesystem"]))
        .add_tag("cache.pool", PhpArray::new());

    container
        .set_definition(
            "foobar.chained.cache",
            Definition::child("cache.parent.chain"),
        )
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());

    process(&mut container).unwrap();

    let parent_chain = container.get_definition("cache.parent.chain").unwrap();
    let child_chain = container.get_definition("foobar.chained.cache").unwrap();

    let parent_namespace = definition_at(&container, &parent_chain.argument(0).unwrap(), 0)
        .argument(0)
        .unwrap();
    let child_namespace = definition_at(&container, &child_chain.argument(0).unwrap(), 0)
        .argument(0)
        .unwrap();

    assert_ne!(string(&parent_namespace), string(&child_namespace));
}

#[test]
fn testCustomMarshallerForPool() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("cache.prefix.seed", Value::from("test"))
        .unwrap();

    container
        .register("cache.default_marshaller", None)
        .unwrap();
    container.register("app.custom_marshaller", None).unwrap();

    let default_marshaller = || {
        PhpArray::list([
            Value::Null,
            Value::Int(0),
            Value::Null,
            Value::from(Reference::new("cache.default_marshaller")),
        ])
    };
    container
        .register("cache.adapter.filesystem", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(default_marshaller())
        .add_tag("cache.pool", PhpArray::new());

    container
        .register("cache.adapter.apcu", Some(APCU_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(default_marshaller())
        .add_tag("cache.pool", PhpArray::new());

    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .add_tag("cache.pool", PhpArray::new());

    container
        .register("cache.adapter.chain", Some(CHAIN_ADAPTER))
        .unwrap()
        .set_abstract(true);

    let marshaller = || php_array!["marshaller" => "app.custom_marshaller"];
    container
        .set_definition(
            "cache.with_marshaller",
            Definition::child("cache.adapter.filesystem"),
        )
        .unwrap()
        .add_tag("cache.pool", marshaller());
    container
        .set_definition(
            "cache.apcu_with_marshaller",
            Definition::child("cache.adapter.apcu"),
        )
        .unwrap()
        .add_tag("cache.pool", marshaller());
    container
        .set_definition(
            "cache.chain_with_marshaller",
            Definition::child("cache.adapter.chain"),
        )
        .unwrap()
        .add_argument(Value::Array(php_array![
            "cache.adapter.array",
            "cache.adapter.filesystem"
        ]))
        .add_tag("cache.pool", marshaller());

    process(&mut container).unwrap();

    let expected_marshaller_ref = Value::from(Reference::new("app.custom_marshaller"));

    for id in ["cache.with_marshaller", "cache.apcu_with_marshaller"] {
        assert!(
            phpunit_equals(
                &expected_marshaller_ref,
                &container.get_definition(id).unwrap().argument(3).unwrap()
            ),
            "{id}"
        );
    }

    let adapters = container
        .get_definition("cache.chain_with_marshaller")
        .unwrap()
        .argument(0)
        .unwrap();
    assert!(
        !definition_at(&container, &adapters, 0)
            .arguments()
            .contains_key(&Key::from("index_3"))
    );
    assert!(phpunit_equals(
        &expected_marshaller_ref,
        &definition_at(&container, &adapters, 1).argument(3).unwrap()
    ));
}

#[test]
fn testChainAdapterNormalizesDefaultLifetimeDurationString() {
    let mut container = app_container();

    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("cache.adapter.apcu", Some(APCU_ADAPTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Int(0), Value::Null]))
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("cache.adapter.chain", Some(CHAIN_ADAPTER))
        .unwrap();
    container
        .set_definition("cache.chain", Definition::child("cache.adapter.chain"))
        .unwrap()
        .add_argument(Value::Array(php_array![
            "cache.adapter.array",
            "cache.adapter.apcu"
        ]))
        .add_tag("cache.pool", php_array!["default_lifetime" => "1 week"]);

    process(&mut container).unwrap();

    let chain_pool = container.get_definition("cache.chain").unwrap();
    let adapters = chain_pool.argument(0).unwrap();
    for inner_adapter in adapters.as_array().unwrap().values() {
        let inner_adapter = Reference::from_value(inner_adapter).expect("a Reference");
        let inner_adapter = container
            .get_definition(&inner_adapter.to_string())
            .unwrap();
        let arguments = inner_adapter.arguments();
        let lifetime_arg = arguments.values().last().unwrap();
        let lifetime_arg = Definition::from_value(lifetime_arg).expect("a Definition");
        assert_eq!(
            Value::Array(php_array![PARAMETER_NORMALIZER, "normalizeDuration"]),
            lifetime_arg.factory()
        );
        assert_eq!(php_array!["1 week"], lifetime_arg.arguments());
    }
}

#[test]
fn testGlobalClearerAlias() {
    let mut container = app_container();

    container
        .register("cache.default_clearer", Some(PSR6_CACHE_CLEARER))
        .unwrap();

    container
        .set_definition(
            "cache.system_clearer",
            Definition::child("cache.default_clearer"),
        )
        .unwrap();

    container
        .set_definition(
            "cache.foo_bar_clearer",
            Definition::child("cache.default_clearer"),
        )
        .unwrap();
    container
        .set_alias("cache.global_clearer", "cache.foo_bar_clearer")
        .unwrap();

    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .add_tag("cache.pool", PhpArray::new());

    let cache_pool = Definition::child("cache.adapter.array");
    cache_pool.add_tag(
        "cache.pool",
        php_array!["clearer" => "cache.system_clearer"],
    );
    container
        .set_definition("app.cache_pool", cache_pool)
        .unwrap();

    process(&mut container).unwrap();

    let definition = container.get_definition("cache.foo_bar_clearer").unwrap();

    assert!(definition.has_tag("cache.pool.clearer"));
    let mut expected = PhpArray::new();
    expected.insert(
        "app.cache_pool",
        Value::from(Reference::with_behavior(
            "app.cache_pool",
            InvalidBehavior::IgnoreUninitialized,
        )),
    );
    assert!(phpunit_equals(
        &Value::Array(expected),
        &definition.argument(0).unwrap()
    ));
}

/// A container with `cache.prefix.seed` "test" whose services are
/// created with the cache crate's constructors.
fn seeded_container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter("cache.prefix.seed", Value::from("test"))
        .unwrap();
    container
}

/// `$container->addCompilerPass($this->cachePoolPass); $container->compile();`.
fn compile(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(CachePoolPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
}

/// `$container->get($id)`.
fn service(container: &mut ContainerBuilder, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `assertInstanceOf($class, $value)`.
fn assert_instance_of(class: &str, value: &Value) {
    let object = value.as_object().unwrap();
    assert!(
        object.instance_of(class),
        "{} is not a {class}",
        object.class()
    );
}

#[test]
fn testUnusedProviderIsIgnored() {
    for adapter_class in [ARRAY_ADAPTER, NULL_ADAPTER] {
        for chained in [false, true] {
            let mut container = seeded_container();
            container
                .register("cache.adapter", Some(adapter_class))
                .unwrap()
                .set_abstract(true)
                .set_arguments(if adapter_class == ARRAY_ADAPTER {
                    PhpArray::list([Value::Int(0)])
                } else {
                    PhpArray::new()
                })
                .add_tag("cache.pool", PhpArray::new());

            let pool = if chained {
                container
                    .register("cache.adapter.chain", Some(CHAIN_ADAPTER))
                    .unwrap()
                    .set_abstract(true)
                    .set_arguments(PhpArray::list([
                        Value::Array(PhpArray::new()),
                        Value::Int(0),
                    ]));
                let pool = Definition::child("cache.adapter.chain");
                pool.add_argument(Value::Array(
                    php_array!["unused.provider" => "cache.adapter"],
                ));
                pool
            } else {
                Definition::child("cache.adapter")
            };
            pool.set_public(true).add_tag(
                "cache.pool",
                php_array!["provider" => "unused.provider", "default_lifetime" => 30],
            );
            container.set_definition("cache.pool", pool).unwrap();
            compile(&mut container);

            let cache = service(&mut container, "cache.pool");
            assert_instance_of(
                if chained {
                    CHAIN_ADAPTER
                } else {
                    adapter_class
                },
                &cache,
            );
            let pool = pool_of(&cache).unwrap();
            assert!(!pool.get_item(b"missing").unwrap().is_hit());
        }
    }
}

#[test]
fn testEnvVarsOfIgnoredAttributesAreNotReportedAsUnused() {
    let mut container = seeded_container();
    container
        .register("cache.adapter.array", Some(ARRAY_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .add_argument(Value::Int(0))
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("cache.adapter.null", Some(NULL_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .add_tag("cache.pool", PhpArray::new());

    let bag = container.get_parameter_bag();
    let array_dsn = bag.get("env(ARRAY_DSN)").unwrap();
    let null_dsn = bag.get("env(NULL_DSN)").unwrap();
    let null_lifetime = bag.get("env(NULL_LIFETIME)").unwrap();
    let mut tag = PhpArray::new();
    tag.insert("provider", array_dsn);
    tag.insert("default_lifetime", Value::Int(30));
    container
        .set_definition("array.pool", Definition::child("cache.adapter.array"))
        .unwrap()
        .set_public(true)
        .add_tag("cache.pool", tag);
    let mut tag = PhpArray::new();
    tag.insert("provider", null_dsn);
    tag.insert("default_lifetime", null_lifetime);
    container
        .set_definition("null.pool", Definition::child("cache.adapter.null"))
        .unwrap()
        .set_public(true)
        .add_tag("cache.pool", tag);

    compile(&mut container);

    let dumped = Graph::from_container_builder(&container, &DumperParameters::from_seed(b""))
        .and_then(|graph| compile_container(&graph, &RuntimeConfig::default()))
        .unwrap();
    assert!(!dumped.code.contains("get_env"));
}

#[test]
fn testProviderIsIgnoredByAdaptersThatTakeANamespaceFirst() {
    let dir = std::env::temp_dir()
        .join("symfony-cache")
        .to_string_lossy()
        .into_owned();
    let mut container = seeded_container();
    container
        .register("app.provider", Some("stdClass"))
        .unwrap();
    let namespaced = |default: Value| PhpArray::list([Value::from(""), Value::Int(0), default]);
    container
        .register("cache.adapter.apcu", Some(APCU_ADAPTER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(namespaced(Value::from("version")))
        .add_tag("cache.pool", PhpArray::new());
    for (id, class) in [
        ("cache.adapter.filesystem", FILESYSTEM_ADAPTER),
        (
            "cache.adapter.filesystem_tag_aware",
            FILESYSTEM_TAG_AWARE_ADAPTER,
        ),
        ("cache.adapter.php_files", PHP_FILES_ADAPTER),
    ] {
        container
            .register(id, Some(class))
            .unwrap()
            .set_abstract(true)
            .set_arguments(namespaced(Value::from(dir.as_str())))
            .add_tag("cache.pool", PhpArray::new());
    }
    container
        .register("cache.adapter.system", Some(ADAPTER_INTERFACE))
        .unwrap()
        .set_abstract(true)
        .set_factory(Value::Array(php_array![
            ABSTRACT_ADAPTER,
            "createSystemCache"
        ]))
        .set_arguments(PhpArray::list([
            Value::from(""),
            Value::Int(0),
            Value::from("version"),
            Value::from(dir.as_str()),
        ]))
        .add_tag("cache.pool", PhpArray::new());

    for (id, adapter) in [
        ("apcu.pool", "cache.adapter.apcu"),
        ("filesystem.pool", "cache.adapter.filesystem"),
        (
            "filesystem_tag_aware.pool",
            "cache.adapter.filesystem_tag_aware",
        ),
        ("php_files.pool", "cache.adapter.php_files"),
        ("system.pool", "cache.adapter.system"),
    ] {
        container
            .set_definition(id, Definition::child(adapter))
            .unwrap()
            .set_public(true)
            .add_tag(
                "cache.pool",
                php_array!["provider" => "app.provider", "default_lifetime" => 30],
            );
    }
    container
        .register("chain.pool", Some(CHAIN_ADAPTER))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([
            Value::Array(php_array!["app.provider" => "cache.adapter.filesystem"]),
            Value::Int(0),
        ]))
        .add_tag("cache.pool", php_array!["default_lifetime" => 30]);

    compile(&mut container);

    assert_instance_of(
        FILESYSTEM_ADAPTER,
        &service(&mut container, "filesystem.pool"),
    );
    assert_instance_of(
        FILESYSTEM_TAG_AWARE_ADAPTER,
        &service(&mut container, "filesystem_tag_aware.pool"),
    );
    assert_instance_of(
        PHP_FILES_ADAPTER,
        &service(&mut container, "php_files.pool"),
    );
    assert_instance_of(ADAPTER_INTERFACE, &service(&mut container, "system.pool"));
    assert_instance_of(CHAIN_ADAPTER, &service(&mut container, "chain.pool"));
    assert!(phpunit_equals(
        &Value::Int(30),
        &container
            .get_definition("apcu.pool")
            .unwrap()
            .argument(1)
            .unwrap()
    ));
}

/// `createTaggableContainer()`: a pool and its `TagAwareAdapter`.
fn taggable_container(
    adapter_class: &str,
    wrapper_id: &str,
    pool_id: &str,
    public: bool,
) -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let mut container = app_container();
    container.set_class_registry(Arc::new(registry));
    container
        .register("app.adapter", Some(adapter_class))
        .unwrap()
        .set_arguments(php_array!["", 0]);

    let pool = Definition::child("app.adapter");
    pool.add_tag("cache.pool", php_array!["name" => "app.pool"]);
    container.set_definition(pool_id, pool).unwrap();

    let wrapper = container
        .register(wrapper_id, Some(TAG_AWARE_ADAPTER))
        .unwrap();
    wrapper.set_public(public);
    wrapper.add_argument(Value::from(Reference::new(pool_id)));
    wrapper.add_tag("cache.taggable", php_array!["pool" => "app.pool"]);
    container
}

/// `provideNativelyTagAwarePools()`.
#[rstest]
#[case::pool_without_tags(".app.pool.taggable", "app.pool", false)]
#[case::pool_with_tags("app.pool", ".app.pool.inner", true)]
fn testNativelyTagAwarePoolIsNotWrapped(
    #[case] wrapper_id: &str,
    #[case] pool_id: &str,
    #[case] public: bool,
) {
    let mut container =
        taggable_container(FILESYSTEM_TAG_AWARE_ADAPTER, wrapper_id, pool_id, public);

    process(&mut container).unwrap();

    assert!(container.has_alias(wrapper_id));
    let alias = container.get_alias(wrapper_id).unwrap();
    assert_eq!(pool_id, alias.to_string());
    assert_eq!(public, alias.is_public());
    assert_eq!(
        php_array![php_array!["pool" => "app.pool"]],
        container
            .get_definition(pool_id)
            .unwrap()
            .tag("cache.taggable")
    );
}

#[test]
fn testOtherPoolsAreStillWrapped() {
    let mut container =
        taggable_container(FILESYSTEM_ADAPTER, ".app.pool.taggable", "app.pool", false);

    process(&mut container).unwrap();

    assert!(!container.has_alias(".app.pool.taggable"));
    let wrapper = container.get_definition(".app.pool.taggable").unwrap();
    assert_eq!(Some(TAG_AWARE_ADAPTER.to_owned()), wrapper.class());
    let pool = container.get_definition("app.pool").unwrap();
    assert!(!pool.has_tag("cache.taggable"));
}

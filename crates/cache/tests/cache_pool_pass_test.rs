//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CachePoolPassTest.php.
//!
//! testUnusedProviderIsIgnored, testEnvVarsOfIgnoredAttributesAreNotReportedAsUnused
//! and testProviderIsIgnoredByAdaptersThatTakeANamespaceFirst build the
//! adapters from a compiled container (or dump it with `PhpDumper`), which
//! this port does not do; they stay pending.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CachePoolPassTest.php

use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_cache::dependency_injection::CachePoolPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference,
};

const APCU_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CHAIN_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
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

/// `$definition->getArgument($i)` as a definition.
fn definition_at(arguments: &Value, i: i64) -> Definition {
    let list = arguments.as_array().unwrap();
    Definition::from_value(list.get(&Key::Int(i)).unwrap()).unwrap()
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
    let first = definition_at(&adapters, 0);
    assert!(first.is_child());
    assert_eq!(Some("cache.adapter.array".to_owned()), first.parent());
    let second = definition_at(&adapters, 1);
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

    let parent_namespace = definition_at(&parent_chain.argument(0).unwrap(), 0)
        .argument(0)
        .unwrap();
    let child_namespace = definition_at(&child_chain.argument(0).unwrap(), 0)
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
        !definition_at(&adapters, 0)
            .arguments()
            .contains_key(&Key::from("index_3"))
    );
    assert!(phpunit_equals(
        &expected_marshaller_ref,
        &definition_at(&adapters, 1).argument(3).unwrap()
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
        let inner_adapter = Definition::from_value(inner_adapter).expect("a Definition");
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

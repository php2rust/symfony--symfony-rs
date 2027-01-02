//! Port of CacheBundleExtensionTest.php and its fixtures.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CacheBundleExtensionTest.php Tests/DependencyInjection/Fixtures/cache.php Tests/DependencyInjection/Fixtures/cache_default_provider.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::bundle::CacheBundle;
use php2rs_rustfony_cache::dependency_injection::register_classes;
use rstest::rstest;
use symfony_bundle_test::{Passes, container, container_from, reference_id, registry};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::loader::{ConfigArguments, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

const ABSTRACT_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";

/// `Fixtures/cache.php`
fn cache(container: &mut ContainerBuilder) -> Result<()> {
    container.load_from_extension(
        "cache",
        Some(php_array!["pools" => php_array![
            "cache.foo" => php_array![
                "adapters" => "cache.adapter.apcu",
                "default_lifetime" => 30,
            ],
            "cache.bar" => php_array![
                "adapters" => "cache.adapter.array",
                "tags" => true,
                "public" => true,
            ],
        ]]),
    )?;
    Ok(())
}

/// `Fixtures/cache_default_provider.php`
fn cache_default_provider(container: &mut ContainerBuilder) -> Result<()> {
    container.set_parameter("env(APP_CACHE_DSN)", "redis://localhost")?;
    container.load_from_extension(
        "cache",
        Some(php_array![
            "default_provider" => "%env(APP_CACHE_DSN)%",
            "prefix_seed" => "my-app",
        ]),
    )?;
    Ok(())
}

type File = fn(&mut ContainerBuilder) -> Result<()>;

type Configure = Box<dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync>;

/// `createContainerFromFile($file, $configure)`.
fn create_container_from_file(
    file: File,
    configure: impl Into<Option<Configure>>,
) -> ContainerBuilder {
    let configure = configure.into();
    let dir = env!("CARGO_MANIFEST_DIR");
    let container = container(
        &registry(register_classes),
        &php_array![
            "kernel.debug" => false,
            "kernel.cache_dir" => dir,
            "kernel.share_dir" => dir,
            "kernel.project_dir" => dir,
            "kernel.container_class" => "testContainer",
            "container.build_id" => "abc123",
        ],
    )
    .unwrap();
    container_from(
        &[&CacheBundle::bundle()],
        container,
        Passes::ChildDefinitions,
        move |arguments: &ConfigArguments| {
            let mut container = lock(&arguments.container);
            file(&mut container)?;
            configure
                .as_ref()
                .map_or(Ok(()), |configure| configure(&mut container))
        },
    )
    .unwrap()
}

/// `$container->getDefinition($id)->getClass()`.
#[track_caller]
fn class(container: &ContainerBuilder, id: &str) -> Option<String> {
    container.get_definition(id).unwrap().class()
}

/// `[AbstractAdapter::class, $method]`.
fn factory(method: &str) -> Value {
    Value::Array(php_array![ABSTRACT_ADAPTER, method])
}

/// The first argument of `cache.app`: its connection.
fn connection(container: &ContainerBuilder) -> Definition {
    let app = container.get_definition("cache.app").unwrap();
    container
        .get_definition(&reference_id(&app.argument(0).unwrap()))
        .unwrap()
}

#[test]
fn testTheDefaultPoolsAreRegistered() {
    let container = create_container_from_file(cache, None);

    assert_eq!(
        Some(FILESYSTEM_ADAPTER.to_owned()),
        class(&container, "cache.app")
    );
    assert!(container.get_definition("cache.app").unwrap().is_public());
    assert!(
        container
            .get_definition("cache.system")
            .unwrap()
            .is_public()
    );
    assert_eq!(
        Some(TAG_AWARE_ADAPTER.to_owned()),
        class(&container, "cache.app.taggable")
    );

    for id in [
        "cache.default_marshaller",
        "cache.default_clearer",
        "cache.system_clearer",
        "cache.global_clearer",
    ] {
        assert!(container.has_definition(id), "{id}");
    }
}

/// The pools of the sections that use them are declared by the bundles
/// owning those sections.
#[rstest]
#[case::validator("cache.validator")]
#[case::serializer("cache.serializer")]
#[case::property_info("cache.property_info")]
#[case::property_access("cache.property_access")]
#[case::asset_mapper("cache.asset_mapper")]
#[case::restart_workers_signal("cache.messenger.restart_workers_signal")]
#[case::scheduler("cache.scheduler")]
fn testTheSectionPoolsAreNotRegistered(#[case] id: &str) {
    assert!(!create_container_from_file(cache, None).has(id));
}

#[test]
fn testTheConfiguredPoolsAreRegistered() {
    let container = create_container_from_file(cache, None);

    let foo = container.get_definition("cache.foo").unwrap();
    let tag = foo.tag("cache.pool");
    let attributes = tag.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    assert_eq!(
        Some(&Value::Int(30)),
        attributes.get(&Key::from("default_lifetime"))
    );

    let bar = container.get_definition("cache.bar").unwrap();
    assert_eq!(Some(TAG_AWARE_ADAPTER.to_owned()), bar.class());
    assert_eq!(".cache.bar.inner", reference_id(&bar.argument(0).unwrap()));
}

#[rstest]
#[case::mongodb("cache.adapter.mongodb")]
#[case::mongodb_tag_aware("cache.adapter.mongodb_tag_aware")]
fn testTheMongoDbAdaptersUseTheClock(#[case] id: &str) {
    let container = create_container_from_file(cache, None);
    let adapter = container.get_definition(id).unwrap();

    let clock = adapter.argument(5).unwrap();
    let clock = Reference::from_value(&clock).unwrap();
    assert_eq!("clock", clock.id());
    assert_eq!(InvalidBehavior::Null, clock.invalid_behavior());
}

#[test]
fn testTheDefaultProviderDeducesTheAdapterFromTheDsn() {
    let container = create_container_from_file(cache_default_provider, None);

    let app = container.get_definition("cache.app").unwrap();
    assert_eq!(factory("createAdapter"), app.factory());

    let connection = connection(&container);
    assert_eq!(factory("createConnection"), connection.factory());
    let dsn = connection.argument(0).unwrap();
    assert!(
        dsn.as_string()
            .unwrap()
            .to_string_lossy()
            .contains("APP_CACHE_DSN")
    );

    assert_eq!(
        Value::from("my-app"),
        container.get_parameter("cache.prefix.seed").unwrap()
    );
}

#[test]
fn testAPoolCanBeAChildOfAPoolDeclaredByAnotherExtension() {
    let container = create_container_from_file(
        cache,
        Box::new(|container: &mut ContainerBuilder| {
            let acme = Definition::child("cache.system");
            acme.add_tag("cache.pool", PhpArray::new());
            container.set_definition("cache.acme", acme)?;
            Ok(())
        }) as Configure,
    );

    assert_eq!(
        class(&container, "cache.system"),
        class(&container, "cache.acme")
    );
}

#[test]
fn testCompileTimeOptionsResolveEnvVarsWhileTheProviderStaysDynamic() {
    let mut container = create_container_from_file(
        cache_default_provider,
        Box::new(|container: &mut ContainerBuilder| {
            container.set_parameter("env(CACHE_PREFIX)", "my-app")?;
            container.set_parameter("env(CACHE_ADAPTER)", "cache.adapter.array")?;
            container.set_parameter("env(CACHE_TAGS)", "0")?;
            container.load_from_extension(
                "cache",
                Some(php_array![
                    "prefix_seed" => "%env(string:CACHE_PREFIX)%",
                    "pools" => php_array!["cache.env" => php_array![
                        "adapters" => php_array!["%env(CACHE_ADAPTER)%"],
                        "tags" => "%env(bool:CACHE_TAGS)%",
                    ]],
                ]),
            )?;
            Ok(())
        }) as Configure,
    );

    assert_eq!(
        Value::from("my-app"),
        container.get_parameter("cache.prefix.seed").unwrap()
    );
    assert_eq!(
        Some(ARRAY_ADAPTER.to_owned()),
        class(&container, "cache.env")
    );
    let dsn = connection(&container).argument(0).unwrap();
    assert_eq!(
        Value::from("%env(APP_CACHE_DSN)%"),
        container
            .resolve_env_placeholders(dsn, &EnvFormat::Placeholder, None)
            .unwrap()
    );
}

#[rstest]
#[case::app("cache.app.taggable")]
#[case::pool_without_tags(".cache.foo.taggable")]
#[case::pool_with_tags("cache.bar")]
fn testTheTagAwarePoolsAreReset(#[case] id: &str) {
    let container = create_container_from_file(cache, None);

    assert_eq!(
        php_array![php_array!["method" => "reset", "on_shutdown" => "flag"]],
        container.get_definition(id).unwrap().tag("kernel.reset")
    );
}

#[test]
fn testAPoolConfiguredWithADsnIsClearedResetAndPruned() {
    let container = create_container_from_file(cache_default_provider, None);

    let app = container.get_definition("cache.app").unwrap();
    assert!(app.has_method_call("setLogger"));
    let tags = app.tag("cache.pool");
    let tag = tags.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    for (attribute, expected) in [
        ("clearer", Value::from("cache.default_clearer")),
        ("reset", Value::from("reset")),
        ("pruneable", Value::Bool(true)),
    ] {
        assert_eq!(
            Some(&expected),
            tag.get(&Key::from(attribute)),
            "{attribute}"
        );
    }
}

/// `providePoolsWithAProviderOnly()`.
#[rstest]
#[case::dsn("cache.adapter.filesystem", "redis://localhost", None)]
#[case::dsn_of_another_kind_than_cache_app("cache.adapter.redis", "sqlite::memory:", None)]
#[case::dsn_when_cache_app_is_natively_tag_aware(
    "cache.adapter.redis_tag_aware",
    "redis://localhost",
    Some("RedisTagAwareAdapter")
)]
#[case::connection_when_cache_app_takes_no_provider("cache.adapter.filesystem", "my_redis", None)]
#[case::dbal_connection(
    "cache.adapter.doctrine_dbal",
    "my_connection",
    Some("DoctrineDbalAdapter")
)]
#[case::psr6_pool("cache.adapter.psr6", "my_pool", Some("ProxyAdapter"))]
fn testAPoolWithAProviderOnly(
    #[case] app_adapter: &'static str,
    #[case] provider: &'static str,
    #[case] expected_class: Option<&str>,
) {
    let container = create_container_from_file(
        cache,
        Box::new(move |container: &mut ContainerBuilder| {
            container.load_from_extension(
                "cache",
                Some(php_array![
                    "app" => app_adapter,
                    "pools" => php_array![
                        "cache.provider_only" => php_array!["provider" => provider],
                    ],
                ]),
            )?;
            Ok(())
        }) as Configure,
    );

    let pool = container.get_definition("cache.provider_only").unwrap();
    let expected_factory = match expected_class {
        Some(_) => Value::Null,
        None => factory("createAdapter"),
    };
    assert_eq!(expected_factory, pool.factory());
    assert_eq!(
        Some(format!(
            "Symfony\\Component\\Cache\\Adapter\\{}",
            expected_class.unwrap_or("AdapterInterface")
        )),
        pool.class()
    );
}

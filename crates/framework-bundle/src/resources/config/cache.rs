//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\cache.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/cache.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.app"), None)?
        .parent("cache.adapter.filesystem")?
        .public()?
        .tag("cache.pool", php_array!["clearer" => "cache.app_clearer"])?;
    services
        .set(
            Some("cache.app.taggable"),
            Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter"),
        )?
        .args(php_array![service("cache.app")])?
        .tag("cache.taggable", php_array!["pool" => "cache.app"])?;
    services
        .set(Some("cache.system"), None)?
        .parent("cache.adapter.system")?
        .public()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.validator"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.serializer"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.property_info"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.asset_mapper"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.messenger.restart_workers_signal"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.scheduler"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("cache.adapter.system"),
            Some("Symfony\\Component\\Cache\\Adapter\\AdapterInterface"),
        )?
        .r#abstract(true)?
        .factory(php_array![
            "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter",
            "createSystemCache",
        ])?
        .args(php_array![
            "", // namespace
            0,  // default lifetime
            abstract_arg("version"),
            "%kernel.cache_dir%/pools/system",
            service("logger").ignore_on_invalid(),
        ])?
        .tag(
            "cache.pool",
            php_array![
                "clearer" => "cache.system_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.apcu"),
            Some("Symfony\\Component\\Cache\\Adapter\\ApcuAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            "", // namespace
            0,  // default lifetime
            abstract_arg("version"),
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.filesystem"),
            Some("Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            "", // namespace
            0,  // default lifetime
            "%kernel.cache_dir%/pools/app",
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.psr6"),
            Some("Symfony\\Component\\Cache\\Adapter\\ProxyAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("PSR-6 provider service"),
            "", // namespace
            0,  // default lifetime
        ])?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_psr6_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?;
    services
        .set(
            Some("cache.adapter.redis"),
            Some("Symfony\\Component\\Cache\\Adapter\\RedisAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("Redis connection service"),
            "", // namespace
            0,  // default lifetime
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_redis_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.adapter.valkey"), None)?
        .parent("cache.adapter.redis")?
        .r#abstract(true)?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_valkey_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.redis_tag_aware"),
            Some("Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("Redis connection service"),
            "", // namespace
            0,  // default lifetime
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_redis_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.adapter.valkey_tag_aware"), None)?
        .parent("cache.adapter.redis_tag_aware")?
        .r#abstract(true)?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_valkey_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.memcached"),
            Some("Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("Memcached connection service"),
            "", // namespace
            0,  // default lifetime
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_memcached_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.doctrine_dbal"),
            Some("Symfony\\Component\\Cache\\Adapter\\DoctrineDbalAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("DBAL connection service"),
            "",              // namespace
            0,               // default lifetime
            PhpArray::new(), // table options
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_doctrine_dbal_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.pdo"),
            Some("Symfony\\Component\\Cache\\Adapter\\PdoAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("PDO connection service"),
            "",              // namespace
            0,               // default lifetime
            PhpArray::new(), // table options
            service("cache.default_marshaller").ignore_on_invalid(),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "provider" => "cache.default_pdo_provider",
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.adapter.array"),
            Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"),
        )?
        .r#abstract(true)?
        .args(php_array![
            0, // default lifetime
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array![
                "clearer" => "cache.default_clearer",
                "reset" => "reset",
            ],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(
            Some("cache.default_marshaller"),
            Some("Symfony\\Component\\Cache\\Marshaller\\DefaultMarshaller"),
        )?
        .args(php_array![
            Value::Null, // use igbinary_serialize() when available
            "%kernel.debug%",
        ])?;
    services
        .set(
            Some("cache.early_expiration_handler"),
            Some("Symfony\\Component\\Cache\\Messenger\\EarlyExpirationHandler"),
        )?
        .args(php_array![service("reverse_container")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(
            Some("cache.default_clearer"),
            Some("Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(Some("cache.system_clearer"), None)?
        .parent("cache.default_clearer")?
        .public()?;
    services
        .set(Some("cache.global_clearer"), None)?
        .parent("cache.default_clearer")?
        .public()?;
    let _ = services
        .alias("cache.app_clearer", "cache.default_clearer")?
        .public();
    services.alias("Psr\\Cache\\CacheItemPoolInterface", "cache.app")?;
    services.alias("Symfony\\Contracts\\Cache\\CacheInterface", "cache.app")?;
    services.alias(
        "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
        "cache.app",
    )?;
    services.alias(
        "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
        "cache.app.taggable",
    )?;

    Ok(())
}

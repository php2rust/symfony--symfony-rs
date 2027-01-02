//! The service definitions of `Resources/config/cache.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Resources/config/cache.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

const ABSTRACT_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";
const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";
const APCU_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const DEFAULT_MARSHALLER: &str = "Symfony\\Component\\Cache\\Marshaller\\DefaultMarshaller";
const DOCTRINE_DBAL_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\DoctrineDbalAdapter";
const EARLY_EXPIRATION_HANDLER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationHandler";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const MEMCACHED_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter";
const MONGO_DB_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\MongoDbAdapter";
const MONGO_DB_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\MongoDbTagAwareAdapter";
const NAMESPACED_POOL_INTERFACE: &str = "Symfony\\Contracts\\Cache\\NamespacedPoolInterface";
const PDO_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PdoAdapter";
const PDO_TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PdoTagAwareAdapter";
const PROXY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ProxyAdapter";
const PSR6_CACHE_CLEARER: &str = "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer";
const REDIS_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisAdapter";
const REDIS_TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream file, kept in its order"
)]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.app"), None)?
        .parent("cache.adapter.filesystem")?
        .public()?
        .tag("cache.pool", php_array!["clearer" => "cache.app_clearer"])?;
    services
        .set(Some("cache.app.taggable"), Some(TAG_AWARE_ADAPTER))?
        .args(php_array![service("cache.app")])?
        .tag("cache.taggable", php_array!["pool" => "cache.app"])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        )?;
    services
        .set(Some("cache.system"), None)?
        .parent("cache.adapter.system")?
        .public()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("cache.adapter.system"), Some(ADAPTER_INTERFACE))?
        .r#abstract(true)?
        .factory(php_array![ABSTRACT_ADAPTER, "createSystemCache"])?
        .args(php_array![
            "",
            0,
            abstract_arg("version"),
            "%kernel.cache_dir%/pools/system",
            service("logger").ignore_on_invalid()
        ])?
        .tag(
            "cache.pool",
            php_array!["clearer" => "cache.system_clearer", "reset" => "reset"],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.adapter.apcu"), Some(APCU_ADAPTER))?
        .r#abstract(true)?
        .args(php_array![
            "",
            0,
            abstract_arg("version"),
            service("cache.default_marshaller").ignore_on_invalid()
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array!["clearer" => "cache.default_clearer", "reset" => "reset"],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.adapter.filesystem"), Some(FILESYSTEM_ADAPTER))?
        .r#abstract(true)?
        .args(php_array![
            "",
            0,
            "%kernel.cache_dir%/pools/app",
            service("cache.default_marshaller").ignore_on_invalid()
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array!["clearer" => "cache.default_clearer", "reset" => "reset"],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.psr6"), Some(PROXY_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("PSR-6 provider service"), "", 0])?.tag("cache.pool", php_array!["provider" => "cache.default_psr6_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?;
    services.set(Some("cache.adapter.redis"), Some(REDIS_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("Redis connection service"), "", 0, service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_redis_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.valkey"), None)?.parent("cache.adapter.redis")?.r#abstract(true)?.tag("cache.pool", php_array!["provider" => "cache.default_valkey_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.redis_tag_aware"), Some(REDIS_TAG_AWARE_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("Redis connection service"), "", 0, service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_redis_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.valkey_tag_aware"), None)?.parent("cache.adapter.redis_tag_aware")?.r#abstract(true)?.tag("cache.pool", php_array!["provider" => "cache.default_valkey_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.memcached"), Some(MEMCACHED_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("Memcached connection service"), "", 0, service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_memcached_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.doctrine_dbal"), Some(DOCTRINE_DBAL_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("DBAL connection service"), "", 0, PhpArray::new(), service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_doctrine_dbal_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.pdo"), Some(PDO_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("PDO connection service"), "", 0, PhpArray::new(), service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_pdo_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.pdo_tag_aware"), Some(PDO_TAG_AWARE_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("PDO connection service"), "", 0, PhpArray::new(), service("cache.default_marshaller").ignore_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_pdo_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.mongodb"), Some(MONGO_DB_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("MongoDB connection service"), "", 0, PhpArray::new(), service("cache.default_marshaller").ignore_on_invalid(), service("clock").null_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_mongodb_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services.set(Some("cache.adapter.mongodb_tag_aware"), Some(MONGO_DB_TAG_AWARE_ADAPTER))?.r#abstract(true)?.args(php_array![abstract_arg("MongoDB connection service"), "", 0, PhpArray::new(), service("cache.default_marshaller").ignore_on_invalid(), service("clock").null_on_invalid()])?.call("setLogger", php_array![service("logger").ignore_on_invalid()], false)?.tag("cache.pool", php_array!["provider" => "cache.default_mongodb_provider", "clearer" => "cache.default_clearer", "reset" => "reset"])?.tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.adapter.array"), Some(ARRAY_ADAPTER))?
        .r#abstract(true)?
        .args(php_array![0])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag(
            "cache.pool",
            php_array!["clearer" => "cache.default_clearer", "reset" => "reset"],
        )?
        .tag("monolog.logger", php_array!["channel" => "cache"])?;
    services
        .set(Some("cache.default_marshaller"), Some(DEFAULT_MARSHALLER))?
        .args(php_array![Value::Null, "%kernel.debug%"])?;
    services
        .set(
            Some("cache.early_expiration_handler"),
            Some(EARLY_EXPIRATION_HANDLER),
        )?
        .args(php_array![service("reverse_container")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(Some("cache.default_clearer"), Some(PSR6_CACHE_CLEARER))?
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
    services.alias(CACHE_ITEM_POOL_INTERFACE, "cache.app")?;
    services.alias(CACHE_INTERFACE, "cache.app")?;
    services.alias(NAMESPACED_POOL_INTERFACE, "cache.app")?;
    services.alias(TAG_AWARE_CACHE_INTERFACE, "cache.app.taggable")?;

    Ok(())
}

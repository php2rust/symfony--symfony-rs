//! Port of `RateLimiterBundle.php`: the rate limiter services
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter RateLimiterBundle.php

mod rate_limiter;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Error, Reference, Result};
use symfony_rate_limiter::service_object::{CACHE_STORAGE, RATE_LIMITER_FACTORY_INTERFACE};
use symfony_rate_limiter::{CompoundRateLimiterFactory, RateLimiterBuilder};

use crate::default_lock_factory_pass::{DefaultLockFactoryPass, LOCK_FACTORIES};

/// `RateLimiterBundle::class`.
pub const RATE_LIMITER_BUNDLE: &str = "Symfony\\Component\\RateLimiter\\RateLimiterBundle";
const LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\LockInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/rate-limiter",
    class_file: "RateLimiterBundle.php",
    configs: &[("Resources/config/rate_limiter.php", rate_limiter::configure)],
};

/// `class RateLimiterBundle extends AbstractBundle`: the subclass's methods;
/// [`RateLimiterBundle::bundle`] is `new RateLimiterBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RateLimiterBundle;

impl RateLimiterBundle {
    /// `new RateLimiterBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(RATE_LIMITER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for RateLimiterBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .normalize_keys(false)
    .accept_and_wrap(&[ExprType::Array], Some(b"limiters"))?
    .children()
    .array_node("builder", None)?
    .info("Configuration for the RateLimiterBuilder service.")
    .add_defaults_if_not_set()
    .children()
    .scalar_node("lock_factory")?
    .resolves_at_compile_time(true)
    .info("The service ID of the lock factory to use with the RateLimiterBuilder.")
    .default_value(Value::from("auto"))?
    .end()
    .scalar_node("cache_pool")?
    .resolves_at_compile_time(true)
    .info("The cache pool to use with RateLimiterBuilder.")
    .default_value(Value::from("cache.rate_limiter"))?
    .end()
    .scalar_node("storage_service")?
    .resolves_at_compile_time(true)
    .info("The service ID of a custom storage implementation, this precedes any configured \"cache_pool\".")
    .default_null()?
    .end()
    .end()
    .end()
    .array_node("limiters", Some("limiter"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .scalar_node("lock_factory")?
    .resolves_at_compile_time(true)
    .info("The service ID of the lock factory used by this limiter (or null to disable locking).")
    .default_value(Value::from("auto"))?
    .end()
    .scalar_node("cache_pool")?
    .resolves_at_compile_time(true)
    .info("The cache pool to use for storing the current limiter state.")
    .default_value(Value::from("cache.rate_limiter"))?
    .end()
    .scalar_node("storage_service")?
    .resolves_at_compile_time(true)
    .info("The service ID of a custom storage implementation, this precedes any configured \"cache_pool\".")
    .default_null()?
    .end()
    .enum_node("policy")?
    .resolves_at_compile_time(true)
    .info("The algorithm to be used by this limiter.")
    .is_required()?
    .values(vec!["fixed_window".into(), "token_bucket".into(), "sliding_window".into(), "compound".into(), "no_limit".into()])?
    .end()
    .array_node("limiters", Some("limiter"))?
    .info("The limiters to use when using the \"compound\" policy.")
    .normalize_keys(false)
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(|v| Ok(Value::Array(normalized_limiters(&v))))
    .end()?
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .scalar_node("key")?
    .info("The key to pass to this limiter, instead of the one passed to the compound limiter's create() method.")
    .default_null()?
    .end()
    .end()
    .end()
    .end()
    .integer_node("limit")?
    .info("The maximum allowed hits in a fixed interval or burst.")
    .end()
    .scalar_node("interval")?
    .info("Configures the fixed interval if \"policy\" is set to \"fixed_window\" or \"sliding_window\". The value must be a number followed by \"second\", \"minute\", \"hour\", \"day\", \"week\" or \"month\" (or their plural equivalent).")
    .end()
    .array_node("rate", None)?
    .info("Configures the fill rate if \"policy\" is set to \"token_bucket\".")
    .children()
    .scalar_node("interval")?
    .info("Configures the rate interval. The value must be a number followed by \"second\", \"minute\", \"hour\", \"day\", \"week\" or \"month\" (or their plural equivalent).")
    .end()
    .integer_node("amount")?
    .info("Amount of tokens to add each interval.")
    .default_value(Value::Int(1))?
    .end()
    .end()
    .end()
    .scalar_node("anchor_at")?
    .info("Aligns the \"fixed_window\" policy to a calendar (e.g. \"2024-01-05 00:00:00 UTC\" combined with `interval: 1 month` resets the counter on the 5th of each month). UTC if not specified.")
    .default_null()?
    .end()
    .end()
    .validate()
    .if_true_with(|v| {
        let policy = tree::get(v, "policy").cloned().unwrap_or_default();
        (is(&policy, "fixed_window") || is(&policy, "sliding_window"))
            && !tree::isset(v, "interval")
    })
    .then_invalid("An \"interval\" must be provided when using the \"fixed_window\" or \"sliding_window\" policy.")
    .end()?
    .validate()
    .if_true_with(|v| {
        let policy = tree::get(v, "policy").cloned().unwrap_or_default();
        is(&policy, "token_bucket")
            && !tree::get(v, "rate").is_some_and(|rate| tree::isset(rate, "interval"))
    })
    .then_invalid("A \"rate\" with an \"interval\" must be provided when using the \"token_bucket\" policy.")
    .end()?
    .validate()
    .if_true_with(|v| {
        let policy = tree::get(v, "policy").cloned().unwrap_or_default();
        !is(&policy, "no_limit") && !is(&policy, "compound") && !tree::isset(v, "limit")
    })
    .then_invalid("A limit must be provided when using a policy different than \"compound\" or \"no_limit\".")
    .end()?
    .validate()
    .if_true_with(|v| {
        let policy = tree::get(v, "policy").cloned().unwrap_or_default();
        tree::isset(v, "anchor_at") && !is(&policy, "fixed_window")
    })
    .then_invalid("The \"anchor_at\" option is only supported with the \"fixed_window\" policy.")
    .end()?
    .validate()
    .if_true_with(|v| {
        tree::isset(v, "anchor_at")
            && tree::get(v, "interval")
                .filter(|interval| !interval.is_null())
                .is_some_and(|interval| !has_month_or_year(&tree::text(interval)))
    })
    .then_invalid("The \"anchor_at\" option requires an \"interval\" of at least one month.")
    .end()?
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for RateLimiterBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/rate_limiter.php")?;

        let mut c = lock(container);
        let has_lock = config::Classes(c.class_registry()).interface_exists(LOCK_INTERFACE);
        let mut lock_factories = PhpArray::new();
        let limiters = config::array(config, "limiters");
        let mut single = Vec::new();
        let mut compound = Vec::new();
        for (name, limiter_config) in &limiters {
            let limiter_config = limiter_config.as_array().cloned().unwrap_or_default();
            let is_compound = is(config::get(&limiter_config, "policy"), "compound");
            let list = if is_compound {
                &mut compound
            } else {
                &mut single
            };
            list.push((config::key(name), limiter_config));
        }
        for (name, limiter_config) in &single {
            register_limiter(
                &mut c,
                name,
                limiter_config.clone(),
                has_lock,
                &mut lock_factories,
            )?;
        }
        for (name, limiter_config) in &compound {
            register_compound_limiter(&mut c, name, limiter_config, &single)?;
        }
        register_builder(
            &mut c,
            &config::array(config, "builder"),
            has_lock,
            &mut lock_factories,
        )?;

        if !lock_factories.is_empty() {
            c.set_parameter(LOCK_FACTORIES, Value::Array(lock_factories))?;
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for RateLimiterBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(DefaultLockFactoryPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// `['name', 'other' => null]` as `['name' => [], 'other' => []]`.
fn normalized_limiters(v: &Value) -> PhpArray {
    let mut limiters = PhpArray::new();
    for (name, config) in v.as_array().into_iter().flatten() {
        match (name, config) {
            (Key::Int(_), Value::String(config)) => {
                limiters.insert(config.clone(), Value::Array(PhpArray::new()));
            }
            (name, Value::Null) => {
                limiters.insert(name.clone(), Value::Array(PhpArray::new()));
            }
            (name, config) => {
                limiters.insert(name.clone(), config.clone());
            }
        }
    }
    limiters
}

/// `preg_match('/\\b(months?|years?)\\b/i', $interval)`.
fn has_month_or_year(interval: &[u8]) -> bool {
    interval
        .split(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_')
        .any(|word| {
            [&b"month"[..], b"months", b"year", b"years"]
                .iter()
                .any(|unit| word.eq_ignore_ascii_case(unit))
        })
}

/// `$text === $value`.
fn is(value: &Value, text: &str) -> bool {
    matches!(value, Value::String(value) if value.as_bytes() == text.as_bytes())
}

/// A limiter with a policy of its own.
fn register_limiter(
    container: &mut ContainerBuilder,
    name: &str,
    mut limiter_config: PhpArray,
    has_lock: bool,
    lock_factories: &mut PhpArray,
) -> Result<()> {
    limiter_config.remove(&Key::from("limiters"));

    // default configuration (when used by other DI extensions)
    limiter_config
        .union(&php_array!["lock_factory" => "lock.factory", "cache_pool" => "cache.rate_limiter"]);

    let limiter_id = format!("limiter.{name}");
    let limiter = container.set_definition(&limiter_id, Definition::child("limiter"))?;
    limiter.add_tag("rate_limiter", php_array!["name" => name]);

    let lock_factory = config::get(&limiter_config, "lock_factory").clone();
    if is(&lock_factory, "auto") {
        lock_factories.insert(
            limiter_id.as_str(),
            Value::Array(php_array![2, Value::Null]),
        );
    } else if !lock_factory.is_null() {
        if !has_lock {
            return Err(Error::logic(format!(
                "Rate limiter \"{name}\" requires the Lock component to be installed. Try running \"composer require symfony/lock\"."
            )));
        }
        if is(&lock_factory, "lock.factory") {
            let required_by = format!("Rate limiter \"{name}\"");
            lock_factories.insert(
                limiter_id.as_str(),
                Value::Array(php_array![2, required_by]),
            );
        } else {
            limiter.replace_argument(2, Reference::new(config::string(&lock_factory)))?;
        }
    }
    limiter_config.remove(&Key::from("lock_factory"));

    let storage_id = storage(
        container,
        &limiter_config,
        format!("limiter.storage.{name}"),
    )?;
    limiter.replace_argument(1, Reference::new(storage_id))?;
    limiter_config.remove(&Key::from("storage_service"));
    limiter_config.remove(&Key::from("cache_pool"));

    limiter_config.insert("id", Value::from(name));
    limiter.replace_argument(0, Value::Array(limiter_config))?;

    register_alias(container, &limiter_id, name)
}

/// The id of the configured storage service, or of a new storage with the
/// configured cache pool.
fn storage(container: &mut ContainerBuilder, config: &PhpArray, id: String) -> Result<String> {
    if let Some(storage_service) = config::opt_string(config, "storage_service") {
        return Ok(storage_service);
    }
    container
        .register(&id, Some(CACHE_STORAGE))?
        .add_argument(Reference::new(config::string(config::get(
            config,
            "cache_pool",
        ))));
    Ok(id)
}

fn register_alias(container: &mut ContainerBuilder, limiter_id: &str, name: &str) -> Result<()> {
    let argument = format!("{name}.limiter");
    container.register_alias_for_argument(
        limiter_id,
        RATE_LIMITER_FACTORY_INTERFACE,
        Some(&argument),
        Some(name),
    )?;
    Ok(())
}

fn register_compound_limiter(
    container: &mut ContainerBuilder,
    name: &str,
    limiter_config: &PhpArray,
    limiters: &[(String, PhpArray)],
) -> Result<()> {
    let sub_limiters = config::array(limiter_config, "limiters");
    if sub_limiters.is_empty() {
        return Err(Error::logic(format!(
            "Compound rate limiter \"{name}\" requires at least one sub-limiter."
        )));
    }

    let unknown_limiters: Vec<String> = sub_limiters
        .keys()
        .map(config::key)
        .filter(|sub_name| !limiters.iter().any(|(name, _)| name == sub_name))
        .collect();
    if !unknown_limiters.is_empty() {
        return Err(Error::logic(format!(
            "Compound rate limiter \"{name}\" references unknown limiter(s) \"{}\".",
            unknown_limiters.join("\", \"")
        )));
    }

    let mut factories = PhpArray::new();
    let mut keys = PhpArray::new();
    for (sub_name, sub_config) in &sub_limiters {
        let factory = Reference::new(format!("limiter.{}", config::key(sub_name)));
        factories.insert(sub_name.clone(), Value::from(factory));

        let key = config::at(sub_config, "key");
        if !key.is_null() {
            keys.insert(sub_name.clone(), key.clone());
        }
    }

    let limiter_id = format!("limiter.{name}");
    container
        .register(&limiter_id, Some(CompoundRateLimiterFactory::CLASS))?
        .add_tag("rate_limiter", php_array!["name" => name])
        .set_arguments(php_array![IteratorArgument::new(factories), keys]);

    register_alias(container, &limiter_id, name)
}

/// The arguments of `limiter_builder`.
fn register_builder(
    container: &mut ContainerBuilder,
    builder_config: &PhpArray,
    has_lock: bool,
    lock_factories: &mut PhpArray,
) -> Result<()> {
    let builder = container.get_definition("limiter_builder")?;
    let storage_id = storage(
        container,
        builder_config,
        "limiter_builder.storage".to_owned(),
    )?;
    builder.replace_argument(0, Reference::new(storage_id))?;

    let lock_factory = config::get(builder_config, "lock_factory");
    if is(lock_factory, "auto") {
        if has_lock {
            lock_factories.insert("limiter_builder", Value::Array(php_array![1, Value::Null]));
        }
    } else if lock_factory.is_truthy() {
        if !has_lock {
            return Err(Error::logic(
                "Rate Limiter Builder requires the Lock component to be installed. Try running \"composer require symfony/lock\".",
            ));
        }
        if is(lock_factory, "lock.factory") {
            let wiring = php_array![1, "Rate Limiter Builder"];
            lock_factories.insert("limiter_builder", Value::Array(wiring));
        } else {
            builder.replace_argument(1, Reference::new(config::string(lock_factory)))?;
        }
    }

    container.set_alias(
        RateLimiterBuilder::CLASS,
        Alias::new("limiter_builder", false),
    )?;
    Ok(())
}

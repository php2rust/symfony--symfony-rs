//! Port of Symfony\Component\Cache\DependencyInjection\CachePoolPass.php:
//! configures each `cache.pool` service from its tag (provider,
//! namespace, default lifetime, marshaller, reset, early expiration),
//! expands chain adapters into child pools, and wires the pools into the
//! clearers and the `cache:pool:*` commands.
//!
//! `implementsInterface(PruneableInterface::class)` asks the container's
//! class registry. A pool's namespace is PHP's
//! `base64_encode(hash('xxh128', $name.$seed, true))`, cut to ten
//! characters.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache DependencyInjection/CachePoolPass.php

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::definition::Index;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, Error, InvalidBehavior, Reference, Result,
};

use super::cache_pool_pruner_pass::implements_pruneable;
use super::{attribute, first_attributes, id_string};

const ABSTRACT_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";
const APCU_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CHAIN_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const FILESYSTEM_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\FilesystemTagAwareAdapter";
const NULL_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\NullAdapter";
const PARAMETER_NORMALIZER: &str = "Symfony\\Component\\Cache\\Adapter\\ParameterNormalizer";
const PHP_FILES_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const TAG_AWARE_ADAPTER_INTERFACE: &str =
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";
const EARLY_EXPIRATION_DISPATCHER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationDispatcher";

/// The service whose argument 0 has the pools of the configuration.
const CONFIGURED_POOLS: &str = ".cache.configured_pools";

/// The service whose argument 0 has the ids of the services of the app.
pub(crate) const APP_SERVICES: &str = ".cache.app_services";

/// `self::ADAPTERS_WITHOUT_PROVIDER`.
const ADAPTERS_WITHOUT_PROVIDER: [&str; 6] = [
    APCU_ADAPTER,
    ARRAY_ADAPTER,
    FILESYSTEM_ADAPTER,
    FILESYSTEM_TAG_AWARE_ADAPTER,
    NULL_ADAPTER,
    PHP_FILES_ADAPTER,
];

/// The tag attributes `process()` applies, in order.
const ATTRIBUTES: [&str; 7] = [
    "provider",
    "name",
    "namespace",
    "default_lifetime",
    "early_expiration_message_bus",
    "reset",
    "pruneable",
];

/// `class CachePoolPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CachePoolPass;

impl CachePoolPass {
    /// `CachePoolPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\DependencyInjection\\CachePoolPass";

    /// `new CachePoolPass()`.
    pub const fn new() -> Self {
        Self
    }

    /// `getServiceProvider($container, $name)`: the id of the service
    /// that provides a pool's connection; a DSN (an env var or a
    /// `scheme:` string) becomes a `.cache_connection.*` service made by
    /// `AbstractAdapter::createConnection()`.
    ///
    /// # Errors
    ///
    /// What resolving the env placeholders throws.
    pub fn get_service_provider(container: &mut ContainerBuilder, name: &str) -> Result<String> {
        let mut used_envs = Vec::new();
        container.resolve_env_placeholders(
            Value::from(name),
            &EnvFormat::Placeholder,
            Some(&mut used_envs),
        )?;

        if !used_envs.is_empty() || starts_with_scheme(name) {
            let dsn = name;
            let id = format!(
                ".cache_connection.{}",
                ContainerBuilder::hash(&Value::from(dsn))
            );

            if !container.has_definition(&id) {
                let definition = Definition::new(Some(ABSTRACT_ADAPTER), PhpArray::new());
                definition.set_factory(Value::Array(PhpArray::list([
                    Value::from(ABSTRACT_ADAPTER),
                    Value::from("createConnection"),
                ])));
                let mut options = PhpArray::new();
                options.insert("lazy", Value::Bool(true));
                definition.set_arguments(PhpArray::list([Value::from(dsn), Value::Array(options)]));
                container.set_definition(&id, definition)?;
            }
            return Ok(id);
        }

        Ok(name.to_owned())
    }
}

/// `preg_match('#^[a-z]++:#', $name)`.
fn starts_with_scheme(name: &str) -> bool {
    let letters = name.bytes().take_while(u8::is_ascii_lowercase).count();
    letters > 0 && name.as_bytes().get(letters) == Some(&b':')
}

/// `getNamespace($seed, $id)`.
fn get_namespace(seed: &str, id: &str) -> String {
    let hash = twox_hash::XxHash3_128::oneshot(format!("{id}{seed}").as_bytes()).to_be_bytes();
    php2rs_compatibility_tools::value::base64::encode(&hash)
        .replace('/', "-")
        .chars()
        .take(10)
        .collect()
}

/// `(string) $value`, as PHP converts a scalar.
fn to_php_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `is_numeric($value)`.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `$a += $b`: the keys of `b` that `a` lacks, added at the end.
fn union(a: &mut PhpArray, b: &PhpArray) {
    for (key, value) in b.iter() {
        if !a.contains_key(key) {
            a.insert(key.clone(), value.clone());
        }
    }
}

/// `is_subclass_of($class, $interface)`.
fn is_subclass_of(container: &ContainerBuilder, class: &str, interface: &str) -> bool {
    container.class_registry().is_a(class, interface)
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    attribute(array, key).is_some()
}

/// `$definition->getTag('cache.pool')[0]`, when the tag is there.
fn first_pool_tag(definition: &Definition) -> Option<PhpArray> {
    let tag = definition.tag("cache.pool");
    (!tag.is_empty()).then(|| first_attributes(&tag))
}

/// `new Definition('int', [$lifetime])` made by
/// `ParameterNormalizer::normalizeDuration()`, for a lifetime that is not
/// numeric.
fn normalized_lifetime(lifetime: Value) -> Value {
    if is_numeric(&lifetime) {
        return lifetime;
    }
    let definition = Definition::new(Some("int"), PhpArray::list([lifetime]));
    definition.set_factory(Value::Array(PhpArray::list([
        Value::from(PARAMETER_NORMALIZER),
        Value::from("normalizeDuration"),
    ])));
    definition.to_value()
}

/// `findDefaultMarshallerArgumentIndex($definition)`.
fn find_default_marshaller_argument_index(definition: &Definition) -> Option<Index> {
    for (index, argument) in definition.arguments().iter() {
        if Reference::from_value(argument).is_some_and(|r| r.id() == "cache.default_marshaller") {
            return Some(match index {
                Key::Int(i) => Index::Int(*i),
                Key::Str(s) => {
                    let s = s.to_string_lossy();
                    match s.strip_prefix("index_") {
                        // `(int) substr($index, 6)`.
                        Some(rest) => Index::Int(leading_int(rest)),
                        None => Index::Str(s.into_owned()),
                    }
                }
            });
        }
    }
    None
}

/// `(int) $string`: the leading decimal digits, 0 when there are none.
fn leading_int(s: &str) -> i64 {
    let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The `InvalidArgumentException` of a `cache.pool` tag.
fn invalid(message: String) -> Error {
    Error::invalid_argument(message)
}

/// `addResetTag($definition, $method)`.
fn add_reset_tag(definition: &Definition, method: Value) {
    let mut attributes = PhpArray::new();
    if method == Value::from("reset") {
        attributes.insert("method", method);
        attributes.insert("on_shutdown", Value::from("flag"));
    } else if method.is_truthy() {
        attributes.insert("method", method);
    } else {
        return;
    }
    definition.add_tag("kernel.reset", attributes);
}

/// What one pool contributes after its tag is applied.
struct PoolState {
    needs_message_handler: bool,
}

impl CompilerPassInterface for CachePoolPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_definition(CONFIGURED_POOLS) {
            let app_services = if container.has_definition(APP_SERVICES) {
                container.get_definition(APP_SERVICES)?.argument(0)?
            } else {
                Value::Array(PhpArray::new())
            };
            let replaced: Vec<String> = app_services
                .as_array()
                .into_iter()
                .flat_map(PhpArray::values)
                .map(to_php_string)
                .collect();
            let configured = container.get_definition(CONFIGURED_POOLS)?.argument(0)?;
            for (id, definition) in configured.as_array().into_iter().flat_map(PhpArray::iter) {
                let id = to_php_string(&Value::from(id.clone()));
                if let Some(definition) = Definition::from_value(definition)
                    && !replaced.contains(&id)
                {
                    container.set_definition(&id, definition)?;
                }
            }
            container.remove_definition(CONFIGURED_POOLS);
        }
        container.remove_definition(APP_SERVICES);

        let seed = if container.has_parameter("cache.prefix.seed") {
            let seed = container.get_parameter("cache.prefix.seed")?;
            to_php_string(&container.get_parameter_bag().resolve_value(&seed, &[])?)
        } else {
            let project_dir = to_php_string(&container.get_parameter("kernel.project_dir")?);
            let container_class =
                to_php_string(&container.get_parameter("kernel.container_class")?);
            format!("_{project_dir}.{container_class}")
        };

        let mut state = PoolState {
            needs_message_handler: false,
        };
        let mut all_pools = PhpArray::new();
        // `$clearers[$clearer][$name]`, by clearer id in insertion order.
        let mut clearers: Vec<(String, PhpArray)> = Vec::new();
        let mut tag_aware_pools = HashSet::new();

        let tagged = container.find_tagged_service_ids("cache.pool", false)?;
        for (id, tags) in tagged.iter() {
            let pool = container.get_definition(id)?;
            if pool.is_abstract() {
                continue;
            }
            let mut tags0 = first_attributes(tags);
            let mut adapter = pool.clone();
            let mut class = adapter.class();
            let mut factory = adapter.factory();
            let mut providers = adapter.arguments();
            while let Some(parent) = adapter.parent() {
                adapter = container.find_definition(&parent)?;
                if !class.as_deref().is_some_and(|c| Value::from(c).is_truthy()) {
                    class = adapter.class();
                }
                if !factory.is_truthy() {
                    factory = adapter.factory();
                }
                union(&mut providers, &adapter.arguments());
                if let Some(t) = first_pool_tag(&adapter) {
                    union(&mut tags0, &t);
                }
            }
            let name = attribute(&tags0, "name").unwrap_or_else(|| Value::from(id));
            let name_string = to_php_string(&name);
            if !isset(&tags0, "namespace") {
                let mut namespace_seed = seed.clone();
                if let Some(class) = &class {
                    namespace_seed.push('.');
                    namespace_seed.push_str(class);
                }

                tags0.insert(
                    "namespace",
                    Value::from(get_namespace(&namespace_seed, &name_string)),
                );
            }
            let clearer = match attribute(&tags0, "clearer") {
                Some(clearer) => {
                    let mut clearer = to_php_string(&clearer);
                    while container.has_alias(&clearer) {
                        clearer = container.get_alias(&clearer)?.to_string();
                    }
                    Some(clearer)
                }
                None => None,
            };
            let marshaller_service_id = attribute(&tags0, "marshaller").map(|m| to_php_string(&m));
            for key in ["clearer", "name", "marshaller"] {
                tags0.remove(&Key::from(key));
            }

            // count the env vars of ignored attributes, so that the dumper doesn't report them as unused
            let class_is =
                |candidates: &[&str]| class.as_deref().is_some_and(|c| candidates.contains(&c));
            let system_cache_factory = factory.as_array().is_some_and(|f| {
                *f == PhpArray::list([
                    Value::from(ABSTRACT_ADAPTER),
                    Value::from("createSystemCache"),
                ])
            });
            if class_is(&ADAPTERS_WITHOUT_PROVIDER) || system_cache_factory {
                let provider = tags0
                    .get(&Key::from("provider"))
                    .cloned()
                    .unwrap_or(Value::Null);
                container.resolve_env_placeholders(provider, &EnvFormat::Placeholder, None)?;
                tags0.remove(&Key::from("provider"));
            }
            if class_is(&[NULL_ADAPTER]) {
                let lifetime = tags0
                    .get(&Key::from("default_lifetime"))
                    .cloned()
                    .unwrap_or(Value::Null);
                container.resolve_env_placeholders(lifetime, &EnvFormat::Placeholder, None)?;
                tags0.remove(&Key::from("default_lifetime"));
            }

            if let Some(provider) = attribute(&tags0, "provider") {
                let provider = Self::get_service_provider(container, &to_php_string(&provider))?;
                tags0.insert("provider", Value::from(Reference::new(provider)));
            }

            let pruneable = match attribute(&tags0, "pruneable") {
                Some(pruneable) => pruneable,
                None => {
                    Value::Bool(implements_pruneable(container, class.as_deref())?.unwrap_or(false))
                }
            };

            let mut i: i64 = if class_is(&[CHAIN_ADAPTER]) {
                Self::chain(
                    container,
                    id,
                    &pool,
                    &providers,
                    &tags0,
                    marshaller_service_id.as_deref(),
                )?;
                tags0.remove(&Key::from("provider"));
                tags0.remove(&Key::from("namespace"));
                1
            } else {
                0
            };

            for attr in ATTRIBUTES {
                if let Some(value) = attribute(&tags0, attr) {
                    match attr {
                        "reset" => add_reset_tag(&pool, value),
                        "early_expiration_message_bus" => {
                            state.needs_message_handler = true;
                            let callable = Definition::new(Some("callable"), PhpArray::new());
                            callable.set_factory(Value::Array(PhpArray::list([
                                Value::from(Reference::new(id)),
                                Value::from("setCallbackWrapper"),
                            ])));
                            callable.add_argument(Value::Null);
                            let dispatcher =
                                Definition::new(Some(EARLY_EXPIRATION_DISPATCHER), PhpArray::new());
                            dispatcher
                                .add_argument(Value::from(Reference::new(to_php_string(&value))))
                                .add_argument(Value::from(Reference::new("reverse_container")))
                                .add_argument(callable.to_value());
                            pool.add_method_call(
                                "setCallbackWrapper",
                                PhpArray::list([dispatcher.to_value()]),
                                false,
                            )?;
                            pool.add_tag("container.reversible", PhpArray::new());
                        }
                        "pruneable" => {}
                        _ if attr != "namespace"
                            || !class_is(&[ARRAY_ADAPTER, NULL_ADAPTER, TAG_AWARE_ADAPTER]) =>
                        {
                            let argument = if attr == "default_lifetime" {
                                normalized_lifetime(value)
                            } else {
                                value
                            };
                            pool.replace_argument(i, argument)?;
                            i += 1;
                        }
                        _ => {}
                    }
                }
                tags0.remove(&Key::from(attr));
            }

            if let Some(marshaller) = &marshaller_service_id
                && !class_is(&[CHAIN_ADAPTER])
            {
                let Some(index) = find_default_marshaller_argument_index(&adapter) else {
                    return Err(invalid(format!(
                        "The \"marshaller\" attribute of the \"cache.pool\" tag for service \"{id}\" is not supported by adapter \"{}\"; its service definition must wire \"cache.default_marshaller\" as one of its arguments.",
                        class.as_deref().unwrap_or_default()
                    )));
                };
                pool.replace_argument(index, Value::from(Reference::new(marshaller)))?;
            }

            if !tags0.is_empty() {
                let found: Vec<String> = tags0
                    .keys()
                    .map(|k| to_php_string(&Value::from(k.clone())))
                    .collect();
                return Err(invalid(format!(
                    "Invalid \"cache.pool\" tag for service \"{id}\": accepted attributes are \"clearer\", \"provider\", \"name\", \"namespace\", \"default_lifetime\", \"early_expiration_message_bus\", \"reset\", \"pruneable\" and \"marshaller\", found \"{}\".",
                    found.join("\", \"")
                )));
            }

            let name_key = Key::from_value(&name).unwrap_or_else(|| Key::from(id));
            let weak = || {
                Value::from(Reference::with_behavior(
                    id,
                    InvalidBehavior::IgnoreUninitialized,
                ))
            };
            if let Some(clearer) = clearer {
                if let Some((_, pools)) = clearers.iter_mut().find(|(c, _)| *c == clearer) {
                    pools.insert(name_key.clone(), weak());
                } else {
                    let mut pools = PhpArray::new();
                    pools.insert(name_key.clone(), weak());
                    clearers.push((clearer, pools));
                }
            }

            // `$poolTags['cache.pool'][0]['pruneable'] ??= $pruneable`.
            let mut pool_tags = pool.tags();
            let mut cache_pool = pool_tags
                .get(&Key::from("cache.pool"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut first = first_attributes(&cache_pool);
            if attribute(&first, "pruneable").is_none() {
                first.insert("pruneable", pruneable);
            }
            cache_pool.insert(Key::Int(0), Value::Array(first));
            pool_tags.insert("cache.pool", Value::Array(cache_pool));
            pool.set_tags(pool_tags);

            all_pools.insert(name_key, weak());

            if let Some(class) = &class
                && is_subclass_of(container, class, TAG_AWARE_ADAPTER_INTERFACE)
                && is_subclass_of(container, class, TAG_AWARE_CACHE_INTERFACE)
            {
                tag_aware_pools.insert(id.to_owned());
            }
        }

        Self::unwrap_tag_aware_pools(container, &tag_aware_pools)?;

        if !state.needs_message_handler {
            container.remove_definition("cache.early_expiration_handler");
        }

        let mut not_aliased_cache_clearer_id = "cache.global_clearer".to_owned();
        while container.has_alias(&not_aliased_cache_clearer_id) {
            not_aliased_cache_clearer_id = container
                .get_alias(&not_aliased_cache_clearer_id)?
                .to_string();
        }
        if container.has_definition(&not_aliased_cache_clearer_id) {
            match clearers
                .iter_mut()
                .find(|(c, _)| *c == not_aliased_cache_clearer_id)
            {
                Some((_, pools)) => *pools = all_pools.clone(),
                None => clearers.push((not_aliased_cache_clearer_id, all_pools.clone())),
            }
        }

        for (id, pools) in clearers {
            let clearer = container.get_definition(&id)?;
            if clearer.is_child() {
                clearer.replace_argument(0, Value::Array(pools))?;
            } else {
                clearer.set_argument(0, Value::Array(pools));
            }
            clearer.add_tag("cache.pool.clearer", PhpArray::new());
        }

        let all_pools_keys = Value::Array(PhpArray::list(
            all_pools.keys().map(|k| Value::from(k.clone())),
        ));

        if container.has_definition("console.command.cache_pool_list") {
            container
                .get_definition("console.command.cache_pool_list")?
                .replace_argument(0, all_pools_keys.clone())?;
        }

        for command in [
            "console.command.cache_pool_clear",
            "console.command.cache_pool_delete",
        ] {
            if container.has_definition(command) {
                container
                    .get_definition(command)?
                    .add_argument(all_pools_keys.clone());
            }
        }
        Ok(())
    }
}

impl CachePoolPass {
    /// `unwrapTagAwarePools($container, $tagAwarePools)`: pools that support
    /// tags natively must not be wrapped in a `TagAwareAdapter`: they'd read
    /// the tag versions it generates as tags.
    fn unwrap_tag_aware_pools(
        container: &mut ContainerBuilder,
        tag_aware_pools: &HashSet<String>,
    ) -> Result<()> {
        let taggable = container.find_tagged_service_ids("cache.taggable", false)?;
        for (id, tags) in taggable.iter() {
            let wrapper = container.get_definition(id)?;
            if wrapper.class().as_deref() != Some(TAG_AWARE_ADAPTER) {
                continue;
            }
            let arguments = wrapper.arguments();
            let Some(pool) = arguments.get(&Key::Int(0)).and_then(Reference::from_value) else {
                continue;
            };

            let mut pool_id = pool.id().to_owned();
            while container.has_alias(&pool_id) {
                pool_id = container.get_alias(&pool_id)?.to_string();
            }

            if pool_id == id || !tag_aware_pools.contains(&pool_id) {
                continue;
            }

            let pool_definition = container.get_definition(&pool_id)?;
            if !pool_definition.has_tag("cache.taggable") {
                pool_definition.add_tag("cache.taggable", first_attributes(tags));
            }
            container.set_alias(id, Alias::new(pool_id, wrapper.is_public()))?;
        }
        Ok(())
    }

    /// The `ChainAdapter` branch of `process()`: a child pool per chained
    /// adapter, given the chain's provider, namespace, lifetime and
    /// marshaller, as the pool's first argument.
    fn chain(
        container: &mut ContainerBuilder,
        id: &str,
        pool: &Definition,
        providers: &PhpArray,
        tags0: &PhpArray,
        marshaller_service_id: Option<&str>,
    ) -> Result<()> {
        let mut adapters = Vec::new();
        let chained = providers
            .get(&Key::from("index_0"))
            .filter(|v| !v.is_null())
            .or_else(|| providers.get(&Key::Int(0)))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (provider, adapter) in chained.iter() {
            let (chained_pool, mut adapter) = match Definition::from_value(adapter) {
                Some(child) if child.is_child() => (child.clone_object(), child),
                _ => {
                    // a parent chain lists its adapters as references
                    let child = Definition::child(&id_string(adapter));
                    (child.clone(), child)
                }
            };

            let mut chained_tags0 = PhpArray::new();
            if let Key::Str(_) = provider {
                chained_tags0.insert("provider", Value::from(provider.clone()));
            }
            let mut chained_class = String::new();

            while let Some(parent) = adapter.parent() {
                adapter = container.find_definition(&parent)?;
                if !Value::from(chained_class.as_str()).is_truthy() {
                    chained_class = adapter.class().unwrap_or_default();
                }
                if let Some(t) = first_pool_tag(&adapter) {
                    union(&mut chained_tags0, &t);
                }
            }

            if chained_class == CHAIN_ADAPTER {
                return Err(invalid(format!(
                    "Invalid service \"{id}\": chain of adapters cannot reference another chain, found \"{}\".",
                    chained_pool.parent().unwrap_or_default()
                )));
            }

            let mut i: i64 = 0;

            if let Some(provider) = attribute(&chained_tags0, "provider")
                && !ADAPTERS_WITHOUT_PROVIDER.contains(&chained_class.as_str())
            {
                let provider = Self::get_service_provider(container, &to_php_string(&provider))?;
                chained_pool.replace_argument(i, Value::from(Reference::new(provider)))?;
                i += 1;
            }

            if let Some(namespace) = attribute(tags0, "namespace")
                && !adapter
                    .class()
                    .is_some_and(|c| c == ARRAY_ADAPTER || c == NULL_ADAPTER)
            {
                chained_pool.replace_argument(i, namespace)?;
                i += 1;
            }

            if let Some(default_lifetime) = attribute(tags0, "default_lifetime")
                && chained_class != NULL_ADAPTER
            {
                chained_pool.replace_argument(i, normalized_lifetime(default_lifetime))?;
            }

            if let Some(marshaller) = marshaller_service_id {
                if let Some(index) = find_default_marshaller_argument_index(&adapter) {
                    chained_pool
                        .replace_argument(index, Value::from(Reference::new(marshaller)))?;
                } else if chained_class != ARRAY_ADAPTER && chained_class != NULL_ADAPTER {
                    return Err(invalid(format!(
                        "The \"marshaller\" attribute of the \"cache.pool\" tag for service \"{id}\" is not supported by chained adapter \"{chained_class}\"."
                    )));
                }
            }

            if attribute(tags0, "reset").is_some_and(|reset| reset.is_truthy()) {
                add_reset_tag(
                    &chained_pool,
                    attribute(&chained_tags0, "reset").unwrap_or_default(),
                );
            }

            chained_pool.set_public(false).set_shared(pool.is_shared());
            let chained_id = format!(".{id}.chained.{}", adapters.len());
            container.set_definition(&chained_id, chained_pool)?;
            adapters.push(Value::from(Reference::new(chained_id)));
        }

        pool.replace_argument(0, Value::Array(PhpArray::list(adapters)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{get_namespace, starts_with_scheme};

    #[test]
    fn the_namespace_is_ten_characters_of_the_base64_hash() {
        // upstream's testNamespaceArgumentIsReplaced: seed "_foo.app"
        assert_eq!("cKLcR15Llk", get_namespace("_foo.app", "app.cache_pool"));
    }

    #[test]
    fn a_scheme_is_lowercase_letters_and_a_colon() {
        assert!(starts_with_scheme("redis://localhost"));
        assert!(!starts_with_scheme("Redis://localhost"));
        assert!(!starts_with_scheme(":memory"));
        assert!(!starts_with_scheme("cache.provider"));
    }
}

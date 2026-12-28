//! Port of Symfony\Component\DependencyInjection\Compiler\MergeExtensionConfigurationPass.php:
//! merges extension configs into the container builder.
//!
//! The file's two internal subclasses have no Rust subclasses:
//!
//! - `MergeExtensionConfigurationContainerBuilder` is a `ContainerBuilder`
//!   made with [`ContainerBuilder::for_extension`], which refuses
//!   `addCompilerPass()`, `compile()` and a cast env var resolved at
//!   compile time (not `registerExtension()`, which cannot fail in this
//!   port).
//! - `MergeExtensionConfigurationParameterBag` is an env placeholder bag
//!   whose placeholders `freezeAfterProcessing()` replaces with the
//!   processed ones (and the others become its unused ones), which is
//!   what its `getEnvPlaceholders()` and `getUnusedEnvPlaceholders()`
//!   overrides return.
//!
//! When the extension is not an `Extension`, upstream hands the
//! container's own bag to the extension's container; here it is a copy,
//! whose parameters `merge()` adds back (and whose env placeholders are
//! merged back when `load()` fails), as sharing the object does.
//!
//! The value of an option that must be known when the container is
//! compiled comes from a builder beside the extension's container, which
//! has the parameters of the time before `load()`.
//!
//! Upstream: symfony/dependency-injection Compiler/MergeExtensionConfigurationPass.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::definition::{Node, PlaceholderResolver, Processor, set_placeholder_resolver};

use super::compiler_pass_interface::CompilerPassInterface;
use super::validate_env_placeholders_pass::config_error;
use crate::container_builder::{ContainerBuilder, EnvFormat};
use crate::exception::{Error, ErrorKind, Result};
use crate::expression_language::Provider;
use crate::extension::ExtensionInterface;
use crate::loader::{UndefinedExtensionHandler, cfg, from_config_error};
use crate::parameter_bag::{EnvPlaceholderMap, ParameterBag};
use crate::service_creator::trigger_deprecation;

/// `MergeExtensionConfigurationPass`.
#[derive(Debug, Clone, Default)]
pub struct MergeExtensionConfigurationPass {
    extensions: Vec<String>,
}

impl MergeExtensionConfigurationPass {
    /// `new MergeExtensionConfigurationPass()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new MergeExtensionConfigurationPass($extensions)`: the aliases of
    /// the extensions to load when no configuration is given for them.
    pub fn with_extensions(extensions: Vec<String>) -> Self {
        Self { extensions }
    }
}

fn configs_value(configs: &[Value]) -> Value {
    Value::Array(PhpArray::list(configs.iter().cloned()))
}

fn configs_from(value: Value) -> Vec<Value> {
    match value {
        Value::Array(a) => a.values().cloned().collect(),
        _ => Vec::new(),
    }
}

impl CompilerPassInterface for MergeExtensionConfigurationPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\MergeExtensionConfigurationPass"
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for extension in &self.extensions {
            if container.get_extension_config(extension).is_empty() {
                container.load_from_extension(extension, Some(PhpArray::new()))?;
            }
        }
        let parameters = container.get_parameter_bag().all().clone();
        let definitions = container.get_definitions().clone();
        let aliases = container.get_aliases().clone();
        let expr_lang_providers = container.get_expression_language_providers().to_vec();

        let extensions: Vec<_> = container.get_extensions().values().cloned().collect();
        for extension in &extensions {
            if let Some(result) = extension.prepend(container) {
                result?;
            }
        }

        let forwarding_bags = forward_extension_aliases(container)?;

        let extensions: Vec<(String, _)> = container
            .get_extensions()
            .iter()
            .map(|(name, e)| (name.to_string(), e.clone()))
            .collect();
        for (name, extension) in extensions {
            let config = container.get_extension_config(&name);
            if config.is_empty() {
                // this extension was not called
                continue;
            }
            let bag = container.get_parameter_bag();
            let dedicated = bag.is_env_placeholder() && extension.is_extension();
            let resolving_bag = if dedicated {
                // create a dedicated bag so that we can track env vars per-extension
                let resolving = dedicated_bag(bag)?;
                symfony_config::definition::set_placeholder_unique_prefix(
                    resolving.get_env_placeholder_unique_prefix().as_bytes(),
                );
                resolving
            } else {
                bag.clone()
            };
            if let Some((_, forwarding_bag)) = forwarding_bags.iter().find(|(n, _)| *n == name)
                && resolving_bag.is_env_placeholder()
            {
                resolving_bag.merge_env_placeholders(forwarding_bag);
            }

            let config = match resolving_bag.resolve_value(&configs_value(&config), &[]) {
                Ok(config) => configs_from(config),
                Err(mut e) => {
                    if e.is(&ErrorKind::ParameterNotFound) {
                        e.update_parameter_not_found(|f| {
                            f.source_extension_name = Some(name.clone());
                        });
                    }
                    if !dedicated {
                        container
                            .get_parameter_bag()
                            .merge_env_placeholders(&resolving_bag);
                    }
                    return Err(e);
                }
            };

            let mut tmp_container =
                ContainerBuilder::for_extension(extension.class(), resolving_bag);
            tmp_container.set_class_registry(container.class_registry());
            tmp_container.share_env_vars(container);
            let loaded = load(
                extension.as_ref(),
                &config,
                container,
                &expr_lang_providers,
                &mut tmp_container,
            );
            let inlined_options = match loaded {
                Ok(inlined_options) => inlined_options,
                Err(e) => {
                    container
                        .get_parameter_bag()
                        .merge_env_placeholders(tmp_container.get_parameter_bag());
                    return Err(e);
                }
            };

            for (env, paths) in &inlined_options {
                for path in paths {
                    container.log(
                        self.class(),
                        &format!("Inlined env var \"%env({env})%\" into option \"{path}\"."),
                    )?;
                }
            }
            for env in tmp_container.get_inlined_env_vars() {
                if !inlined_options.iter().any(|(e, _)| e == env) {
                    container.log(
                        self.class(),
                        &format!(
                            "Inlined env var \"%env({env})%\" while loading extension \"{name}\"."
                        ),
                    )?;
                }
            }

            if dedicated {
                // don't keep track of env vars that are *overridden* when configs are merged
                freeze_after_processing(extension.as_ref(), &tmp_container);
            }

            container.merge(&tmp_container)?;
            container.get_parameter_bag_mut().add(&parameters)?;
        }

        let current: Vec<(String, _)> = container
            .get_definitions()
            .iter()
            .map(|(id, d)| (id.to_string(), d.clone()))
            .collect();
        for (id, definition) in current {
            if aliases.contains_key(&id)
                || definitions.get(&id).is_some_and(|d| !d.ptr_eq(&definition))
            {
                // count the env vars of extension definitions that user-defined services or aliases replace
                container.resolve_env_placeholders(
                    definition.to_value(),
                    &EnvFormat::Placeholder,
                    None,
                )?;
            }
        }

        container.add_definitions(
            definitions
                .iter()
                .map(|(id, d)| (id.to_string(), d.clone())),
        )?;
        container.add_aliases(aliases.iter().map(|(id, a)| (id.to_string(), a.clone())))?;
        Ok(())
    }
}

/// The paths of the options each env var was inlined into
/// (`$inlinedOptions`).
type InlinedOptions = Vec<(String, Vec<String>)>;

/// The `try` block around `$extension->load()`.
fn load(
    extension: &dyn ExtensionInterface,
    config: &[Value],
    container: &ContainerBuilder,
    expr_lang_providers: &[Provider],
    tmp_container: &mut ContainerBuilder,
) -> Result<InlinedOptions> {
    tmp_container.set_resource_tracking(container.is_tracking_resources());
    tmp_container.add_object_resource(extension.class())?;
    if let Some(configuration) = extension.get_configuration_class(config, tmp_container) {
        tmp_container.add_object_resource(&configuration)?;
    }

    for provider in expr_lang_providers {
        tmp_container.add_expression_language_provider(Arc::clone(provider));
    }

    // The extension has the container while it loads, so that the resolver
    // reads the env vars from a builder of its own, with the same
    // parameters. The ones the extension sets before it processes its
    // configuration (the defaults of env vars) come through a list.
    let set_parameters = tmp_container.record_set_parameters();
    let mut resolving = ContainerBuilder::for_extension(
        extension.class(),
        tmp_container.get_parameter_bag().clone(),
    );
    resolving.set_class_registry(tmp_container.class_registry());
    resolving.share_env_vars(tmp_container);
    let state = Arc::new(Mutex::new((resolving, InlinedOptions::new())));
    let resolver: PlaceholderResolver = {
        let state = Arc::clone(&state);
        Arc::new(move |value, path| {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            let (resolving, inlined) = &mut *state;
            let path = String::from_utf8_lossy(path).into_owned();
            let new_parameters = std::mem::take(
                &mut *set_parameters
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            );
            for (name, value) in new_parameters {
                resolving.set_parameter(&name, value).map_err(cfg)?;
            }
            let mut used_envs = Vec::new();
            let value = resolving
                .resolve_static_value(value, &mut used_envs)
                .map_err(|e| {
                    cfg(Error::runtime(format!(
                        "The value of the configuration option \"{path}\" must be known when the container is compiled: {}",
                        e.message()
                    ))
                    .with_previous(e))
                })?;
            for env in used_envs {
                if !inlined.iter().any(|(e, _)| *e == env) {
                    inlined.push((env.clone(), Vec::new()));
                }
                if let Some((_, paths)) = inlined.iter_mut().find(|(e, _)| *e == env)
                    && !paths.contains(&path)
                {
                    paths.push(path.clone());
                }
            }
            Ok(value)
        })
    };
    set_placeholder_resolver(Some(resolver));
    let loaded = extension.load(config, tmp_container);
    set_placeholder_resolver(None);
    loaded?;

    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    tmp_container.add_resolved_envs(&state.0);
    Ok(std::mem::take(&mut state.1))
}

/// A bag of its own for an env placeholder bag
/// (`new MergeExtensionConfigurationParameterBag($bag)`).
fn dedicated_bag(bag: &ParameterBag) -> Result<ParameterBag> {
    let resolving = ParameterBag::env_placeholder(bag.all())?;
    resolving.merge_env_placeholders(bag);
    Ok(resolving)
}

/// A node declared with `NodeDefinition::aliasOf()`.
struct AliasNode {
    key: String,
    node: Node,
    alias: String,
}

/// A value to add to the configs of another extension: the index of the
/// config it comes from, the alias of that extension and the value.
type Forwarded = (usize, String, Value);

/// `forwardExtensionAliases($container)`: moves the values of the nodes
/// declared with `NodeDefinition::aliasOf()` to the configuration of the
/// extension with that alias. Returns the bags that resolved the
/// forwarded values, by the alias of their extension.
fn forward_extension_aliases(
    container: &mut ContainerBuilder,
) -> Result<Vec<(String, ParameterBag)>> {
    let mut forwarding_bags = Vec::new();
    let extensions: Vec<(String, _)> = container
        .get_extensions()
        .iter()
        .map(|(name, e)| (name.to_string(), e.clone()))
        .collect();

    for (name, extension) in extensions {
        let configs = container.get_extension_config(&name);
        if configs.is_empty() {
            continue;
        }
        let Some(configuration) = extension.get_configuration(&configs, container) else {
            continue;
        };
        let tree = configuration
            .build_config_tree()
            .map_err(|e| config_error(&e))?;
        // `$tree instanceof ArrayNode`: another node has no children
        if let Ok(children) = tree.get_children() {
            let result = forward_configs(
                container,
                &name,
                configs,
                &tree,
                children,
                &mut forwarding_bags,
            );
            tree.collect_cycle();
            result?;
        }
    }

    Ok(forwarding_bags)
}

/// The loop's body, for one extension.
fn forward_configs(
    container: &mut ContainerBuilder,
    name: &str,
    mut configs: Vec<Value>,
    tree: &Node,
    children: Vec<(Key, Node)>,
    forwarding_bags: &mut Vec<(String, ParameterBag)>,
) -> Result<()> {
    let aliases: Vec<AliasNode> = children
        .into_iter()
        .filter(|(_, child)| child.is_base_node())
        .filter_map(|(key, node)| {
            let alias = node.get_attribute(b"alias_of", Value::Null);
            let alias = alias.to_php_string().filter(|_| !alias.is_null())?;
            Some(AliasNode {
                key: String::from_utf8_lossy(&symfony_config::php::key_bytes(&key)).into_owned(),
                node,
                alias: alias.to_string_lossy().into_owned(),
            })
        })
        .collect();
    if aliases.is_empty() {
        return Ok(());
    }

    let mut forwarded: Vec<Forwarded> = Vec::new();
    let mut disabled: Vec<(usize, bool)> = Vec::new();
    let mut changed = false;
    for (i, config) in configs.iter_mut().enumerate() {
        let Value::Array(config) = config else {
            continue;
        };

        for (singular, plural) in tree.get_xml_remappings().map_err(|e| config_error(&e))? {
            let singular_key = Key::from_bytes(singular.as_bytes());
            if aliases
                .iter()
                .any(|a| a.key.as_bytes() == plural.as_bytes())
                && config.get(&singular_key).is_some_and(|v| !v.is_null())
            {
                let values = Processor::normalize_config(
                    config,
                    singular.as_bytes(),
                    Some(plural.as_bytes()),
                )
                .map_err(|e| config_error(&e))?;
                config.insert(Key::from_bytes(plural.as_bytes()), Value::Array(values));
                config.remove(&singular_key);
                changed = true;
            }
        }

        for (at, alias) in aliases.iter().enumerate() {
            let mut config_key = Key::from_bytes(alias.key.as_bytes());
            if !config.contains_key(&config_key) {
                // ArrayNode::preNormalize() turns hyphenated keys into their underscored form
                config_key = Key::from_bytes(alias.key.replace('_', "-").as_bytes());
                if !alias.key.contains('_') || !config.contains_key(&config_key) {
                    continue;
                }
            }
            let Some(value) = config.remove(&config_key) else {
                continue;
            };
            changed = true;

            if let Some(value) = forwarded_value(container, name, alias, &value, forwarding_bags)? {
                forwarded.push((i, value.0, Value::Array(value.1)));
                continue;
            }

            let value = container.get_parameter_bag().resolve_value(&value, &[])?;
            let is_disabled = match alias
                .node
                .normalize(value)
                .map_err(|e| from_config_error(&e))?
            {
                Value::Array(value) => {
                    matches!(value.get(&Key::from("enabled")), Some(Value::Bool(false)))
                }
                _ => false,
            };
            match disabled.iter_mut().find(|(d, _)| *d == at) {
                Some((_, last)) => *last = is_disabled,
                None => disabled.push((at, is_disabled)),
            }
        }
    }

    // as when the configs are merged, the last value of a section decides whether it is enabled
    if let Some((at, _)) = disabled.iter().find(|(_, is_disabled)| !is_disabled) {
        let alias = &aliases[*at];
        return Err(UndefinedExtensionHandler::create_undefined_alias_exception(
            name,
            &alias.key,
            &alias.alias,
            container,
        ));
    }

    if changed {
        container.set_extension_config(name, configs);
        for (i, alias, value) in forwarded {
            container.forward_extension_config(name, i, &alias, value);
        }
    }
    Ok(())
}

/// The alias of the extension a node's value goes to, and the value
/// resolved and normalized: `None` when that extension is not registered.
fn forwarded_value(
    container: &ContainerBuilder,
    name: &str,
    alias: &AliasNode,
    value: &Value,
    forwarding_bags: &mut Vec<(String, ParameterBag)>,
) -> Result<Option<(String, PhpArray)>> {
    if !container.has_extension(&alias.alias) {
        return Ok(None);
    }

    if alias.node.is_deprecated() {
        let deprecation = alias
            .node
            .get_deprecation(alias.key.as_bytes(), &alias.node.get_path())
            .map_err(|e| config_error(&e))?;
        trigger_deprecation(
            &deprecation.package,
            &deprecation.version,
            &deprecation.message,
        );
    }

    let target = container.get_extension(&alias.alias)?.get_alias();
    let bag = container.get_parameter_bag();
    // the value is merged into another extension's configuration, which is resolved
    // before that extension is loaded, so resolve it before normalizing it here
    let resolved = if bag.is_env_placeholder() {
        // the env vars of the value are tracked by the aliased extension, which ignores the ones of overridden values
        let known = forwarding_bags.iter().position(|(n, _)| *n == target);
        let at = if let Some(at) = known {
            at
        } else {
            forwarding_bags.push((target.clone(), dedicated_bag(bag)?));
            forwarding_bags.len() - 1
        };
        forwarding_bags[at].1.resolve_value(value, &[])
    } else {
        bag.resolve_value(value, &[])
    };
    let resolved = resolved.map_err(|mut e| {
        if e.is(&ErrorKind::ParameterNotFound) {
            e.update_parameter_not_found(|f| {
                f.source_extension_name = Some(name.to_string());
            });
        }
        e
    })?;

    match alias
        .node
        .normalize(resolved)
        .map_err(|e| from_config_error(&e))?
    {
        Value::Null => Ok(Some((target, PhpArray::new()))),
        Value::Array(value) => Ok(Some((target, value))),
        value => Err(Error::invalid_argument(format!(
            "The \"{name}.{}\" configuration must be an array or null, \"{}\" given.",
            alias.key,
            value.debug_type()
        ))),
    }
}

/// `$a + $b` of two placeholder maps.
fn union(a: &EnvPlaceholderMap, b: &EnvPlaceholderMap) -> EnvPlaceholderMap {
    let mut out = a.clone();
    out.union(b);
    out
}

/// `array_diff_key($a, $b)`.
fn diff_key(a: &EnvPlaceholderMap, b: &EnvPlaceholderMap) -> EnvPlaceholderMap {
    let mut out = EnvPlaceholderMap::new();
    for (k, v) in a.iter() {
        if !b.contains_key(k) {
            out.insert(k, v.clone());
        }
    }
    out
}

/// `MergeExtensionConfigurationParameterBag::freezeAfterProcessing()`.
fn freeze_after_processing(extension: &dyn ExtensionInterface, container: &ContainerBuilder) {
    let bag = container.get_parameter_bag();
    let placeholders = bag.get_env_placeholders();
    let unused = bag.get_unused_env_placeholders();
    let config = extension.get_processed_configs().unwrap_or_default();
    let (mut processed, candidates) = if config.is_empty() {
        // Extension::processConfiguration() wasn't called, we cannot know how configs were merged
        let processed = placeholders.clone();
        let candidates = diff_key(&unused, &processed);
        (processed, candidates)
    } else {
        (EnvPlaceholderMap::new(), union(&placeholders, &unused))
    };

    // serialize config and container to catch env vars nested in object graphs
    let mut definitions = PhpArray::new();
    for (id, definition) in container.get_definitions().iter() {
        definitions.insert(id, definition.to_value());
    }
    let mut aliases = PhpArray::new();
    for (id, alias) in container.get_aliases().iter() {
        aliases.insert(id, alias.to_value());
    }
    let config = PhpArray::list(config.into_iter().map(Value::Array));
    let mut serialized = serialize(&Value::Array(config)).as_bytes().to_vec();
    serialized.extend_from_slice(serialize(&Value::Array(definitions)).as_bytes());
    serialized.extend_from_slice(serialize(&Value::Array(aliases)).as_bytes());
    serialized.extend_from_slice(serialize(&Value::Array(bag.all().clone())).as_bytes());

    if !candidates.is_empty() && contains_ci(&serialized, b"env_") {
        let used = env_placeholder_matches(&serialized);
        for (env, list) in candidates.iter() {
            if list.iter().any(|p| used.contains(&p.as_bytes().to_vec())) {
                processed.insert(env, list.clone());
            }
        }
    }

    bag.set_unused_env_placeholders(diff_key(&placeholders, &processed));
    bag.set_env_placeholders(processed);
}

/// `false !== stripos($haystack, $needle)`.
fn contains_ci(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn hex_run(s: &[u8], n: usize) -> bool {
    s.len() >= n && s[..n].iter().all(u8::is_ascii_hexdigit)
}

/// `preg_match_all('/env_[a-f0-9]{16}_\w+_[a-f0-9]{32}/Ui', ...)`: the
/// matches, in order (the `U` flag makes `\w+` lazy).
fn env_placeholder_matches(subject: &[u8]) -> Vec<Vec<u8>> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i + 4 <= subject.len() {
        if let Some(end) = match_at(subject, i) {
            matches.push(subject[i..end].to_vec());
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    matches
}

fn match_at(s: &[u8], start: usize) -> Option<usize> {
    let rest = &s[start..];
    if rest.len() < 4 || !rest[..4].eq_ignore_ascii_case(b"env_") || !hex_run(&rest[4..], 16) {
        return None;
    }
    let mut pos = 4 + 16;
    if rest.get(pos) != Some(&b'_') {
        return None;
    }
    pos += 1;
    // \w+ lazily: at least one word byte, then `_` and 32 hex digits.
    let mut k = pos + 1;
    while k <= rest.len() && rest[pos..k].iter().all(|&b| is_word(b)) {
        if rest.get(k) == Some(&b'_') && hex_run(&rest[k + 1..], 32) {
            return Some(start + k + 1 + 32);
        }
        k += 1;
    }
    None
}

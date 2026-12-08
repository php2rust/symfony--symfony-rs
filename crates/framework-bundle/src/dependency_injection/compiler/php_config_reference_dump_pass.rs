//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\PhpConfigReferenceDumpPass.php:
//! writes `config/reference.php`, the `App` and `Routes` classes whose
//! doc comments give the array shapes of the application's configuration
//! (one `@psalm-type` per bundle extension, from its configuration tree).
//!
//! `is_subclass_of($bundle, BundleInterface::class)` and `new $bundle()`
//! go through the kernel's bundle classes (the container builder's
//! [`ContainerBuilder::bundle_classes`]); `class_exists(Expression::class)`
//! asks the class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/PhpConfigReferenceDumpPass.php

use std::fmt::Write as _;
use std::sync::Arc;

use php_value::ops::compare;
use php_value::{Key, PhpArray, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::array_shape_generator::ArrayShapeGenerator;
use symfony_config::resource::FileResource;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::loader::configurator::AppReference;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};
use symfony_routing::loader::configurator::RoutesReference;

const PARAM_CONFIGURATOR: &str = "Symfony\\Component\\Config\\Loader\\ParamConfigurator";
const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";

/// `self::REFERENCE_TEMPLATE`.
const REFERENCE_TEMPLATE: &str = r"<?php

// This file is auto-generated and is for apps only. Bundles SHOULD NOT rely on its content.

namespace Symfony\Component\DependencyInjection\Loader\Configurator;

use Symfony\Component\Config\Loader\ParamConfigurator as Param;

{APP_TYPES}
final class App
{
    {APP_PARAM}
    public static function config(array $config): array
    {
        /** @var ConfigType $config */
        $config = AppReference::config($config);

        return $config;
    }
}

namespace Symfony\Component\Routing\Loader\Configurator;

{ROUTES_TYPES}
final class Routes
{
    {ROUTES_PARAM}
    public static function config(array $config): array
    {
        return $config;
    }
}
";

/// `self::WHEN_ENV_APP_TEMPLATE`.
const WHEN_ENV_APP_TEMPLATE: &str = "
 *     \"when@{ENV}\"?: array{
 *         imports?: ImportsConfig,
 *         parameters?: ParametersConfig,
 *         services?: ServicesConfig,{SHAPE}
 *     },";

/// `self::ROUTES_TYPES_TEMPLATE`.
const ROUTES_TYPES_TEMPLATE: &str = "
 * @psalm-type RoutesConfig = array{{SHAPE}
 *     ...<string, RouteConfig|ImportConfig|AliasConfig>
 * }
 */";

/// `self::WHEN_ENV_ROUTES_TEMPLATE`.
const WHEN_ENV_ROUTES_TEMPLATE: &str = "
 *     \"when@{ENV}\"?: array<string, RouteConfig|ImportConfig|AliasConfig>,";

/// Extensions by alias, in insertion order.
type Extensions = Vec<(String, Arc<dyn ExtensionInterface>)>;

/// `@internal class PhpConfigReferenceDumpPass implements CompilerPassInterface`.
#[derive(Debug, Clone)]
pub struct PhpConfigReferenceDumpPass {
    reference_file: String,
    bundles_definition: PhpArray,
}

impl PhpConfigReferenceDumpPass {
    /// `PhpConfigReferenceDumpPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\PhpConfigReferenceDumpPass";

    /// `new PhpConfigReferenceDumpPass($referenceFile, $bundlesDefinition)`.
    pub fn new(reference_file: impl Into<String>, bundles_definition: PhpArray) -> Self {
        Self {
            reference_file: reference_file.into(),
            bundles_definition,
        }
    }
}

/// `strtr($template, $pairs)`.
fn strtr(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    'outer: while !rest.is_empty() {
        // the longest key first, as strtr() does
        let mut best: Option<(&str, &str)> = None;
        for (from, to) in pairs {
            if !from.is_empty()
                && rest.starts_with(from)
                && best.is_none_or(|(b, _)| from.len() > b.len())
            {
                best = Some((from, to));
            }
        }
        if let Some((from, to)) = best {
            out.push_str(to);
            rest = &rest[from.len()..];
            continue 'outer;
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    out
}

/// `camelCase($input)`: `ucfirst(str_replace(' ', '', ucwords(str_replace('_', ' ', $input))))`
/// without the non-word characters.
fn camel_case(input: &str) -> String {
    let spaced = input.replace('_', " ");
    let mut words = String::with_capacity(spaced.len());
    let mut at_word_start = true;
    for c in spaced.chars() {
        // ucwords(): after the default delimiters (space, tab, CR, LF, FF, VT)
        if at_word_start {
            words.push(c.to_ascii_uppercase());
        } else {
            words.push(c);
        }
        at_word_start = matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c' | '\x0b');
    }
    let mut output: String = words.chars().filter(|c| *c != ' ').collect();
    if let Some(first) = output.get(..1) {
        let upper = first.to_ascii_uppercase();
        output.replace_range(..1, &upper);
    }
    // preg_replace('#\W#', '', $output): ASCII word characters
    output
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// `getConfiguration($extension, $container)`.
fn get_configuration(
    extension: &Arc<dyn ExtensionInterface>,
    container: &ContainerBuilder,
) -> Option<Box<dyn ConfigurationInterface>> {
    extension.get_configuration(&[], container)
}

fn config_error(e: &impl std::fmt::Display) -> Error {
    Error::runtime(e.to_string())
}

/// `@psalm-type <Alias>Config = <shape>`, or `None` for an extension
/// without configuration or with an empty one.
fn psalm_type(
    alias: &str,
    extension: &Arc<dyn ExtensionInterface>,
    container: &ContainerBuilder,
) -> Result<Option<String>> {
    let Some(configuration) = get_configuration(extension, container) else {
        return Ok(None);
    };
    let tree = configuration
        .get_config_tree_builder()
        .and_then(|b| b.build_tree())
        .map_err(|e| config_error(&e))?;
    if tree.is_array_node()
        && !tree.is_prototyped_array_node()
        && tree
            .get_children()
            .map_err(|e| config_error(&e))?
            .is_empty()
    {
        return Ok(None);
    }
    let shape = ArrayShapeGenerator::generate(&tree).map_err(|e| config_error(&e))?;
    Ok(Some(format!(
        "\n * @psalm-type {}Config = {}",
        camel_case(alias),
        String::from_utf8_lossy(&shape)
    )))
}

/// `getShapeForExtensions($extensions, $container, $indent)`.
fn shape_for_extensions(
    extensions: &[(String, Arc<dyn ExtensionInterface>)],
    container: &ContainerBuilder,
    indent: &str,
) -> String {
    let mut shape = String::new();
    for (_, extension) in extensions {
        if get_configuration(extension, container).is_some() {
            let alias = extension.get_alias();
            let type_ = format!("{}Config", camel_case(&alias));
            let _ = write!(shape, "\n *     {indent}{alias}?: {type_},");
        }
    }
    shape
}

/// `$array[$key] = $value` on an ordered map: replaces in place, or appends.
fn set<V>(entries: &mut Vec<(String, V)>, key: &str, value: V) {
    match entries.iter_mut().find(|(k, _)| k == key) {
        Some((_, slot)) => *slot = value,
        None => entries.push((key.to_owned(), value)),
    }
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// PHP's `dirname()` of a path with `/` (and `\` on Windows) separators.
fn dirname(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(0) => "/".to_owned(),
        Some(i) => trimmed[..i].trim_end_matches(['/', '\\']).to_owned(),
        None => ".".to_owned(),
    }
}

/// `is_dir($dir) && is_writable($dir)`.
fn is_writable_dir(dir: &str) -> bool {
    std::fs::metadata(dir).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
}

impl CompilerPassInterface for PhpConfigReferenceDumpPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let known_envs = if container.has_parameter(".container.known_envs") {
            container.get_parameter(".container.known_envs")?
        } else {
            Value::Array(PhpArray::list([
                container.get_parameter("kernel.environment")?
            ]))
        };
        // array_unique($knownEnvs); sort($knownEnvs)
        let mut envs: Vec<Value> = Vec::new();
        for env in known_envs.as_array().cloned().unwrap_or_default().values() {
            if !envs.iter().any(|e| string(e) == string(env)) {
                envs.push(env.clone());
            }
        }
        envs.sort_by(compare);
        let known_envs: Vec<String> = envs.iter().map(string).collect();

        let mut extensions_per_env: Vec<(String, Extensions)> = Vec::new();
        let mut app_types = String::new();

        let mut any_env_extensions: Vec<(String, Arc<dyn ExtensionInterface>)> = Vec::new();
        let mut registered_extensions: Vec<(String, Arc<dyn ExtensionInterface>)> = container
            .get_extensions()
            .iter()
            .map(|(alias, extension)| (alias.to_owned(), Arc::clone(extension)))
            .collect();
        let bundle_classes = container.bundle_classes().clone();
        for (bundle, envs) in self.bundles_definition.iter() {
            let bundle = String::from_utf8_lossy(&bundle.bytes()).into_owned();
            if !bundle_classes.exists(&bundle) {
                continue;
            }
            let Some(mut extension) = bundle_classes
                .instantiate(&bundle)?
                .get_container_extension()?
            else {
                continue;
            };

            let extension_alias = extension.get_alias();
            if let Some(i) = registered_extensions
                .iter()
                .position(|(alias, _)| *alias == extension_alias)
            {
                extension = registered_extensions.remove(i).1;
            }

            let Some(type_) = psalm_type(&extension_alias, &extension, container)? else {
                continue;
            };
            set(
                &mut any_env_extensions,
                &extension_alias,
                Arc::clone(&extension),
            );
            app_types.push_str(&type_);

            let envs = envs.as_array().cloned().unwrap_or_default();
            for env in &known_envs {
                // `$envs[$env] ?? $envs['all'] ?? false`
                let enabled = envs
                    .get(&Key::from(env.as_str()))
                    .filter(|v| !v.is_null())
                    .or_else(|| envs.get(&Key::from("all")).filter(|v| !v.is_null()))
                    .is_some_and(Value::is_truthy);
                if enabled {
                    match extensions_per_env.iter_mut().find(|(e, _)| e == env) {
                        Some((_, list)) => {
                            list.push((extension_alias.clone(), Arc::clone(&extension)));
                        }
                        None => extensions_per_env.push((
                            env.clone(),
                            vec![(extension_alias.clone(), Arc::clone(&extension))],
                        )),
                    }
                } else {
                    any_env_extensions.retain(|(alias, _)| *alias != extension_alias);
                }
            }
        }
        for (alias, extension) in &registered_extensions {
            let Some(type_) = psalm_type(alias, extension, container)? else {
                continue;
            };
            set(&mut any_env_extensions, alias, Arc::clone(extension));
            app_types.push_str(&type_);
        }
        // krsort($extensionsPerEnv)
        extensions_per_env
            .sort_by(|(a, _), (b, _)| compare(&Value::from(b.as_str()), &Value::from(a.as_str())));

        let phpdoc = AppReference::DOC_COMMENT;
        let Some(i) = phpdoc.find("\n * @psalm-type ConfigType = ") else {
            return Err(Error::logic(format!(
                "Cannot insert config shape in \"{}\".",
                AppReference::CLASS
            )));
        };
        let app_types = format!("{}{app_types}{}", &phpdoc[..i], &phpdoc[i..]);

        let phpdoc = app_types;
        let Some(i) = phpdoc.rfind("\n *     ...<string, ExtensionType|array{") else {
            return Err(Error::logic(format!(
                "Cannot insert config shape in \"{}\".",
                AppReference::CLASS
            )));
        };
        let any_env_shape = shape_for_extensions(&any_env_extensions, container, "");
        let mut app_types = format!("{}{any_env_shape}{}", &phpdoc[..i], &phpdoc[i..]);
        let i = i + app_types.len() - phpdoc.len();

        for (env, extensions) in &extensions_per_env {
            let shape = shape_for_extensions(extensions, container, "    ");
            let when = strtr(
                WHEN_ENV_APP_TEMPLATE,
                &[("{ENV}", env), ("{SHAPE}", &shape)],
            );
            app_types.insert_str(i, &when);
        }
        let app_param = AppReference::CONFIG_DOC_COMMENT;

        let phpdoc = RoutesReference::DOC_COMMENT;
        let Some(i) = phpdoc.find("\n * @psalm-type RoutesConfig = ") else {
            return Err(Error::logic(format!(
                "Cannot insert config shape in \"{}\".",
                RoutesReference::CLASS
            )));
        };
        let mut routes_types = String::new();
        for env in &known_envs {
            routes_types.push_str(&strtr(WHEN_ENV_ROUTES_TEMPLATE, &[("{ENV}", env)]));
        }
        if !routes_types.is_empty() {
            routes_types = strtr(ROUTES_TYPES_TEMPLATE, &[("{SHAPE}", &routes_types)]);
            // substr_replace($phpdoc, $routesTypes, $i): the rest is replaced
            routes_types = format!("{}{routes_types}", &phpdoc[..i]);
        }

        let mut app_types = app_types.replace(&format!("\\{PARAM_CONFIGURATOR}"), "Param");

        let registry = container.class_registry();
        if registry.class(EXPRESSION).is_none() {
            app_types = app_types.replace("|ExpressionConfigurator", "");
        }

        let config_reference = strtr(
            REFERENCE_TEMPLATE,
            &[
                ("{APP_TYPES}", &app_types),
                ("{APP_PARAM}", app_param),
                ("{ROUTES_TYPES}", &routes_types),
                ("{ROUTES_PARAM}", RoutesReference::CONFIG_DOC_COMMENT),
            ],
        );

        let dir = dirname(&self.reference_file);
        if is_writable_dir(&dir) {
            let current = std::fs::read(&self.reference_file).ok();
            if current.as_deref() != Some(config_reference.as_bytes()) {
                // file_put_contents() warns and returns false on failure
                let _ = std::fs::write(&self.reference_file, config_reference.as_bytes());
            }
            let resource =
                FileResource::new(self.reference_file.as_bytes()).map_err(|e| config_error(&e))?;
            container.add_resource(Arc::new(resource));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_matches_php() {
        assert_eq!("Framework", camel_case("framework"));
        assert_eq!("TwigExtra", camel_case("twig_extra"));
        assert_eq!("WebProfiler", camel_case("web_profiler"));
        assert_eq!("Foo2Bar", camel_case("foo-2_bar"));
    }

    #[test]
    fn strtr_replaces_each_key_once() {
        assert_eq!("{B}b", strtr("{A}{B}", &[("{A}", "{B}"), ("{B}", "b")]));
        assert_eq!("x", strtr("{ENV}", &[("{ENV}", "x")]));
    }

    #[test]
    fn dirname_matches_php() {
        assert_eq!("/tmp/x", dirname("/tmp/x/reference.php"));
        assert_eq!(".", dirname("reference.php"));
        assert_eq!("/", dirname("/reference.php"));
    }
}

//! Port of Symfony\Component\DependencyInjection\Compiler\PhpConfigReferenceDumpPass.php:
//! writes `config/reference.php`, the `App` and `Routes` classes whose
//! doc comments give the array shapes of the application's configuration
//! (one `@psalm-type` per bundle extension, from its configuration tree).
//!
//! `class_exists()` of `Expression` and of `RoutesReference` ask the class
//! registry, whose metadata gives the doc comments of `RoutesReference`
//! (symfony/routing, which depends on this crate).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Compiler/PhpConfigReferenceDumpPass.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::path::dirname_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::definition::array_shape_generator::ArrayShapeGenerator;
use symfony_config::resource::FileResource;

use super::CompilerPassInterface;
use super::extension_config_trees::{ExtensionConfigTrees, is_writable_dir};
use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, ErrorKind, Result};
use crate::extension::ExtensionInterface;
use crate::loader::configurator::AppReference;
use crate::loader::from_config_error;

const PARAM_CONFIGURATOR: &str = "Symfony\\Component\\Config\\Loader\\ParamConfigurator";
const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";
const ROUTES_REFERENCE: &str = "Symfony\\Component\\Routing\\Loader\\Configurator\\RoutesReference";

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
";

/// `self::ROUTES_TEMPLATE`.
const ROUTES_TEMPLATE: &str = r"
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
    config_trees: ExtensionConfigTrees,
}

impl PhpConfigReferenceDumpPass {
    /// `new PhpConfigReferenceDumpPass($referenceFile, $configTrees)`.
    pub fn new(reference_file: impl Into<String>, config_trees: ExtensionConfigTrees) -> Self {
        Self {
            reference_file: reference_file.into(),
            config_trees,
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

/// `getShapeForExtensions($extensions, $indent)`.
fn shape_for_extensions(extensions: &Extensions, indent: &str) -> String {
    let mut shape = String::new();
    for (_, extension) in extensions {
        let alias = extension.get_alias();
        let type_ = format!("{}Config", camel_case(&alias));
        let _ = write!(shape, "\n *     {indent}{alias}?: {type_},");
    }
    shape
}

/// The part of the file for `RoutesReference`, from its class metadata.
fn routes_reference(container: &ContainerBuilder, known_envs: &[String]) -> Result<String> {
    let Some(class) = container.class_registry().class(ROUTES_REFERENCE) else {
        return Ok(String::new());
    };
    let phpdoc = class.doc_comment.clone().unwrap_or_default();
    let Some(i) = phpdoc.find("\n * @psalm-type RoutesConfig = ") else {
        return Err(cannot_insert(ROUTES_REFERENCE));
    };
    let mut routes_types = String::new();
    for env in known_envs {
        routes_types.push_str(&strtr(WHEN_ENV_ROUTES_TEMPLATE, &[("{ENV}", env)]));
    }
    if !routes_types.is_empty() {
        routes_types = strtr(ROUTES_TYPES_TEMPLATE, &[("{SHAPE}", &routes_types)]);
        // substr_replace($phpdoc, $routesTypes, $i): the rest is replaced
        routes_types = format!("{}{routes_types}", &phpdoc[..i]);
    }
    let routes_param = class
        .declared_method("config")
        .and_then(|m| m.doc_comment.clone())
        .unwrap_or_default();

    Ok(strtr(
        ROUTES_TEMPLATE,
        &[
            ("{ROUTES_TYPES}", &routes_types),
            ("{ROUTES_PARAM}", &routes_param),
        ],
    ))
}

fn cannot_insert(class: &str) -> Error {
    Error::new(
        ErrorKind::Other("LogicException".to_owned()),
        format!("Cannot insert config shape in \"{class}\"."),
    )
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

impl CompilerPassInterface for PhpConfigReferenceDumpPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\PhpConfigReferenceDumpPass"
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
        let mut any_env_extensions: Extensions = Vec::new();
        let trees = self.config_trees.get(container)?;
        for tree in &trees {
            set(
                &mut any_env_extensions,
                &tree.alias,
                Arc::clone(&tree.extension),
            );

            let Some(envs) = &tree.envs else {
                continue;
            };

            for env in &known_envs {
                // `$envs[$env] ?? $envs['all'] ?? false`
                let enabled = envs
                    .get(&Key::from(env.as_str()))
                    .filter(|v| !v.is_null())
                    .or_else(|| envs.get(&Key::from("all")).filter(|v| !v.is_null()))
                    .is_some_and(Value::is_truthy);
                if enabled {
                    let entry = (tree.alias.clone(), Arc::clone(&tree.extension));
                    match extensions_per_env.iter_mut().find(|(e, _)| e == env) {
                        Some((_, list)) => list.push(entry),
                        None => extensions_per_env.push((env.clone(), vec![entry])),
                    }
                } else {
                    any_env_extensions.retain(|(alias, _)| *alias != tree.alias);
                }
            }
        }
        // krsort($extensionsPerEnv)
        extensions_per_env
            .sort_by(|(a, _), (b, _)| compare(&Value::from(b.as_str()), &Value::from(a.as_str())));

        let resolve_alias = |alias: &[u8]| {
            trees
                .iter()
                .find(|tree| tree.alias.as_bytes() == alias)
                .map(|tree| format!("{}Config", camel_case(&tree.alias)).into_bytes())
        };
        let mut app_types = String::new();
        for tree in &trees {
            let shape =
                ArrayShapeGenerator::generate_with_aliases(&tree.tree, Some(&resolve_alias))
                    .map_err(|e| from_config_error(&e))?;
            let _ = write!(
                app_types,
                "\n * @psalm-type {}Config = {}",
                camel_case(&tree.alias),
                String::from_utf8_lossy(&shape)
            );
        }

        let phpdoc = AppReference::DOC_COMMENT;
        let Some(i) = phpdoc.find("\n * @psalm-type ConfigType = ") else {
            return Err(cannot_insert(AppReference::CLASS));
        };
        let app_types = format!("{}{app_types}{}", &phpdoc[..i], &phpdoc[i..]);

        let phpdoc = app_types;
        let Some(i) = phpdoc.rfind("\n *     ...<string, ExtensionType|array{") else {
            return Err(cannot_insert(AppReference::CLASS));
        };
        let any_env_shape = shape_for_extensions(&any_env_extensions, "");
        let mut app_types = format!("{}{any_env_shape}{}", &phpdoc[..i], &phpdoc[i..]);
        let i = i + app_types.len() - phpdoc.len();

        for (env, extensions) in &extensions_per_env {
            let shape = shape_for_extensions(extensions, "    ");
            let when = strtr(
                WHEN_ENV_APP_TEMPLATE,
                &[("{ENV}", env), ("{SHAPE}", &shape)],
            );
            app_types.insert_str(i, &when);
        }
        let app_param = AppReference::CONFIG_DOC_COMMENT;

        let routes_reference = routes_reference(container, &known_envs)?;

        let mut app_types = app_types.replace(&format!("\\{PARAM_CONFIGURATOR}"), "Param");

        let registry = container.class_registry();
        if registry.class(EXPRESSION).is_none() {
            app_types = app_types.replace("|ExpressionConfigurator", "");
        }

        let mut config_reference = strtr(
            REFERENCE_TEMPLATE,
            &[("{APP_TYPES}", &app_types), ("{APP_PARAM}", app_param)],
        );
        config_reference.push_str(&routes_reference);

        let dir = dirname_str(&self.reference_file);
        if is_writable_dir(&dir) {
            let current = std::fs::read(&self.reference_file).ok();
            if current.as_deref() != Some(config_reference.as_bytes()) {
                // file_put_contents() warns and returns false on failure
                let _ = std::fs::write(&self.reference_file, config_reference.as_bytes());
            }
            let resource = FileResource::new(self.reference_file.as_bytes())
                .map_err(|e| Error::runtime(e.to_string()))?;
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
        assert_eq!("/tmp/x", dirname_str("/tmp/x/reference.php"));
        assert_eq!(".", dirname_str("reference.php"));
        assert_eq!("/", dirname_str("/reference.php"));
    }
}

//! Port of AppReference.php: `App::config([...])`, which adds the
//! `_defaults` of autowired and autoconfigured services to an array
//! configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/AppReference.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `AppReference` (and its alias `App`).
pub struct AppReference;

impl AppReference {
    /// `AppReference::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\AppReference";

    /// `(new \ReflectionClass(AppReference::class))->getDocComment()`.
    pub const DOC_COMMENT: &'static str = r"/**
 * This class provides array-shapes for configuring the services and bundles of an application.
 *
 * Services declared with the config() method below are autowired and autoconfigured by default.
 *
 * This is for apps only. Bundles SHOULD NOT use it.
 *
 * Example:
 *
 *     ```php
 *     // config/services.php
 *     namespace Symfony\Component\DependencyInjection\Loader\Configurator;
 *
 *     return App::config([
 *         'services' => [
 *             'App\\' => [
 *                 'resource' => '../src/',
 *             ],
 *         ],
 *     ]);
 *     ```
 *
 * @psalm-type ImportsConfig = list<string|array{
 *     resource: string,
 *     type?: string|null,
 *     ignore_errors?: bool|'not_found',
 * }>
 * @psalm-type ParametersConfig = array<string, scalar|\UnitEnum|array<scalar|\UnitEnum|array<mixed>|\Symfony\Component\Config\Loader\ParamConfigurator|null>|\Symfony\Component\Config\Loader\ParamConfigurator|null>
 * @psalm-type ArgumentsType = list<mixed>|array<string, mixed>
 * @psalm-type CallType = array<string, ArgumentsType>|array{0:string, 1?:ArgumentsType, 2?:bool}|array{method:string, arguments?:ArgumentsType, returns_clone?:bool}
 * @psalm-type TagsType = list<string|array<string, array<string, mixed>>> // arrays inside the list must have only one element, with the tag name as the key
 * @psalm-type CallbackType = string|array{0:string|ReferenceConfigurator,1:string}|\Closure|ReferenceConfigurator|ExpressionConfigurator
 * @psalm-type DeprecationType = array{package: string, version: string, message?: string}
 * @psalm-type DefaultsType = array{
 *     public?: bool,
 *     tags?: TagsType,
 *     resource_tags?: TagsType,
 *     autowire?: bool,
 *     autoconfigure?: bool,
 *     bind?: array<string, mixed>,
 * }
 * @psalm-type InstanceofType = array{
 *     shared?: bool,
 *     lazy?: bool|string,
 *     public?: bool,
 *     factory?: CallbackType,
 *     properties?: array<string, mixed>,
 *     configurator?: CallbackType,
 *     calls?: list<CallType>,
 *     tags?: TagsType,
 *     resource_tags?: TagsType,
 *     autowire?: bool,
 *     bind?: array<string, mixed>,
 *     constructor?: string,
 * }
 * @psalm-type DefinitionType = array{
 *     class?: string,
 *     file?: string,
 *     parent?: string,
 *     shared?: bool,
 *     synthetic?: bool,
 *     lazy?: bool|string,
 *     public?: bool,
 *     abstract?: bool,
 *     deprecated?: DeprecationType,
 *     factory?: CallbackType,
 *     configurator?: CallbackType,
 *     arguments?: ArgumentsType,
 *     properties?: array<string, mixed>,
 *     calls?: list<CallType>,
 *     tags?: TagsType,
 *     resource_tags?: TagsType,
 *     decorates?: string,
 *     decorates_tag?: string,
 *     decoration_within?: string|list<string>,
 *     decoration_around?: string|list<string>,
 *     decoration_inner_name?: string,
 *     decoration_priority?: int,
 *     decoration_on_invalid?: 'exception'|'ignore'|null,
 *     autowire?: bool,
 *     autoconfigure?: bool,
 *     bind?: array<string, mixed>,
 *     constructor?: string,
 *     from_callable?: CallbackType,
 * }
 * @psalm-type AliasType = string|ReferenceConfigurator|array{
 *     alias: string,
 *     public?: bool,
 *     deprecated?: DeprecationType,
 * }
 * @psalm-type PrototypeType = array{
 *     resource: string,
 *     namespace?: string,
 *     exclude?: string|list<string>,
 *     parent?: string,
 *     shared?: bool,
 *     lazy?: bool|string,
 *     public?: bool,
 *     abstract?: bool,
 *     deprecated?: DeprecationType,
 *     factory?: CallbackType,
 *     arguments?: ArgumentsType,
 *     properties?: array<string, mixed>,
 *     configurator?: CallbackType,
 *     calls?: list<CallType>,
 *     tags?: TagsType,
 *     resource_tags?: TagsType,
 *     autowire?: bool,
 *     autoconfigure?: bool,
 *     bind?: array<string, mixed>,
 *     constructor?: string,
 * }
 * @psalm-type StackType = array{
 *     stack: list<DefinitionType|AliasType|PrototypeType|array<class-string, ArgumentsType|null>>,
 *     public?: bool,
 *     deprecated?: DeprecationType,
 *     decorates?: string,
 *     decorates_tag?: string,
 *     decoration_within?: string|list<string>,
 *     decoration_around?: string|list<string>,
 *     decoration_inner_name?: string,
 *     decoration_priority?: int,
 *     decoration_on_invalid?: 'exception'|'ignore'|null,
 * }
 * @psalm-type ServicesConfig = array{
 *     _defaults?: DefaultsType,
 *     _instanceof?: array<class-string, InstanceofType>,
 *     ...<string, DefinitionType|AliasType|PrototypeType|StackType|ArgumentsType|null>
 * }
 * @psalm-type ExtensionType = array<mixed>|scalar|\UnitEnum|\Symfony\Component\Config\Loader\ParamConfigurator|null
 * @psalm-type ConfigType = array{
 *     imports?: ImportsConfig,
 *     parameters?: ParametersConfig,
 *     services?: ServicesConfig,
 *     ...<string, ExtensionType|array{ // extra keys must follow the when@%env% pattern or match an extension alias
 *         imports?: ImportsConfig,
 *         parameters?: ParametersConfig,
 *         services?: ServicesConfig,
 *         ...<string, ExtensionType>,
 *     }>
 * }
 */";

    /// `getMethod('config')->getDocComment()`.
    pub const CONFIG_DOC_COMMENT: &'static str = r"/**
     * @param ConfigType $config
     *
     * @psalm-return ConfigType
     */";

    /// `AppReference::config($config)`.
    pub fn config(mut config: PhpArray) -> PhpArray {
        let mut defaults_inner = PhpArray::new();
        defaults_inner.insert("autowire", Value::Bool(true));
        defaults_inner.insert("autoconfigure", Value::Bool(true));
        let mut defaults = PhpArray::new();
        defaults.insert("_defaults", Value::Array(defaults_inner));

        let services = Key::from("services");
        if let Some(Value::Array(s)) = config.get(&services) {
            let merged = array_replace_recursive(&defaults, s);
            config.insert(services.clone(), Value::Array(merged));
        }

        let keys: Vec<Key> = config.keys().cloned().collect();
        for key in keys {
            let is_when = matches!(&key, Key::Str(s) if s.as_bytes().starts_with(b"when@"));
            if !is_when {
                continue;
            }
            let Some(Value::Array(value)) = config.get(&key).cloned() else {
                continue;
            };
            if let Some(Value::Array(s)) = value.get(&services) {
                let merged = array_replace_recursive(&defaults, s);
                let mut value = value.clone();
                value.insert(services.clone(), Value::Array(merged));
                config.insert(key, Value::Array(value));
            }
        }

        config
    }
}

/// `array_replace_recursive($base, $replacement)`.
pub(crate) fn array_replace_recursive(base: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut out = base.clone();
    for (k, v) in replacement.iter() {
        let merged = match (out.get(k), v) {
            (Some(Value::Array(a)), Value::Array(b)) => Value::Array(array_replace_recursive(a, b)),
            _ => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    out
}

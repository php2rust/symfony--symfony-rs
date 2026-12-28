//! Port of Symfony\Component\Routing\Loader\Configurator\RoutesReference.php:
//! `Routes::config([...])`, whose doc comment gives the array shapes of
//! an application's route configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/RoutesReference.php

use php2rs_compatibility_tools::value::PhpArray;

/// `class RoutesReference`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoutesReference;

impl RoutesReference {
    /// `RoutesReference::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\Loader\\Configurator\\RoutesReference";

    /// `(new \ReflectionClass(RoutesReference::class))->getDocComment()`.
    pub const DOC_COMMENT: &'static str = r"/**
 * This class provides array-shapes for configuring the routes of an application.
 *
 * Example:
 *
 *     ```php
 *     // config/routes.php
 *     namespace Symfony\Component\Routing\Loader\Configurator;
 *
 *     return Routes::config([
 *         'controllers' => [
 *             'resource' => 'routing.controllers',
 *         ],
 *     ]);
 *     ```
 *
 * @psalm-type RouteConfig = array{
 *     path: string|array<string,string>,
 *     controller?: string,
 *     template?: string,
 *     redirect_to_route?: string,
 *     redirect_to?: string,
 *     methods?: string|list<string>,
 *     requirements?: array<string,string>,
 *     defaults?: array<string,mixed>,
 *     options?: array<string,mixed>,
 *     host?: string|array<string,string>,
 *     schemes?: string|list<string>,
 *     condition?: string,
 *     add_condition?: string,
 *     locale?: string,
 *     format?: string,
 *     utf8?: bool,
 *     stateless?: bool,
 *     firewall?: string,
 * }
 * @psalm-type ImportConfig = array{
 *     resource: string,
 *     type?: string,
 *     exclude?: string|list<string>,
 *     prefix?: string|array<string,string>,
 *     name_prefix?: string,
 *     trailing_slash_on_root?: bool,
 *     controller?: string,
 *     methods?: string|list<string>,
 *     requirements?: array<string,string>,
 *     defaults?: array<string,mixed>,
 *     options?: array<string,mixed>,
 *     host?: string|array<string,string>,
 *     schemes?: string|list<string>,
 *     condition?: string,
 *     add_condition?: string,
 *     locale?: string,
 *     format?: string,
 *     utf8?: bool,
 *     stateless?: bool,
 *     firewall?: string,
 * }
 * @psalm-type AliasConfig = array{
 *     alias: string,
 *     deprecated?: array{package:string, version:string, message?:string},
 * }
 * @psalm-type RoutesConfig = array<string, RouteConfig|ImportConfig|AliasConfig|array<string, RouteConfig|ImportConfig|AliasConfig>>
 */";

    /// `getMethod('config')->getDocComment()`.
    pub const CONFIG_DOC_COMMENT: &'static str = r"/**
     * @param RoutesConfig $config
     *
     * @psalm-return RoutesConfig
     */";

    /// `RoutesReference::config($config)`: the configuration as is.
    pub fn config(config: PhpArray) -> PhpArray {
        config
    }
}

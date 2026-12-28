//! The service definitions of `Resources/config/fragment_renderer.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/fragment_renderer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

const ESI_FRAGMENT_RENDERER: &str = "Symfony\\Component\\HttpKernel\\Fragment\\EsiFragmentRenderer";
const FRAGMENT_URI_GENERATOR: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGenerator";
const FRAGMENT_URI_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface";
const H_INCLUDE_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\HIncludeFragmentRenderer";
const INLINE_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\InlineFragmentRenderer";
const LAZY_LOADING_FRAGMENT_HANDLER: &str =
    "Symfony\\Component\\HttpKernel\\DependencyInjection\\LazyLoadingFragmentHandler";
const SSI_FRAGMENT_RENDERER: &str = "Symfony\\Component\\HttpKernel\\Fragment\\SsiFragmentRenderer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("fragment.renderer.hinclude.global_template", Value::Null)?
        .set("fragment.path", "/_fragment")?;
    services
        .set(
            Some("fragment.handler"),
            Some(LAZY_LOADING_FRAGMENT_HANDLER),
        )?
        .args(php_array![
            abstract_arg("fragment renderer locator"),
            service("request_stack"),
            param("kernel.debug")
        ])?;
    services
        .set(Some("fragment.uri_generator"), Some(FRAGMENT_URI_GENERATOR))?
        .args(php_array![
            param("fragment.path"),
            service("uri_signer"),
            service("request_stack")
        ])?;
    services.alias(FRAGMENT_URI_GENERATOR_INTERFACE, "fragment.uri_generator")?;
    services
        .set(
            Some("fragment.renderer.inline"),
            Some(INLINE_FRAGMENT_RENDERER),
        )?
        .args(php_array![
            service("http_kernel"),
            service("event_dispatcher"),
            service("logger").null_on_invalid()
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "inline"])?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .set(
            Some("fragment.renderer.hinclude"),
            Some(H_INCLUDE_FRAGMENT_RENDERER),
        )?
        .args(php_array![
            service("twig").null_on_invalid(),
            service("uri_signer"),
            abstract_arg("hinclude global template")
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?;
    services
        .set(Some("fragment.renderer.esi"), Some(ESI_FRAGMENT_RENDERER))?
        .args(php_array![
            service("esi").null_on_invalid(),
            service("fragment.renderer.inline"),
            service("uri_signer")
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "esi"])?;
    services
        .set(Some("fragment.renderer.ssi"), Some(SSI_FRAGMENT_RENDERER))?
        .args(php_array![
            service("ssi").null_on_invalid(),
            service("fragment.renderer.inline"),
            service("uri_signer")
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "ssi"])?;

    Ok(())
}

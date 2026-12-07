//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\fragment_renderer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/fragment_renderer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("fragment.renderer.hinclude.global_template", Value::Null)?
        .set("fragment.path", "/_fragment")?;
    let services = container.services()?;
    services
        .set(
            Some("fragment.handler"),
            Some("Symfony\\Component\\HttpKernel\\DependencyInjection\\LazyLoadingFragmentHandler"),
        )?
        .args(php_array![
            abstract_arg("fragment renderer locator"),
            service("request_stack"),
            param("kernel.debug"),
        ])?;
    services
        .set(
            Some("fragment.uri_generator"),
            Some("Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGenerator"),
        )?
        .args(php_array![
            param("fragment.path"),
            service("uri_signer"),
            service("request_stack"),
        ])?;
    services.alias(
        "Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface",
        "fragment.uri_generator",
    )?;
    services
        .set(
            Some("fragment.renderer.inline"),
            Some("Symfony\\Component\\HttpKernel\\Fragment\\InlineFragmentRenderer"),
        )?
        .args(php_array![
            service("http_kernel"),
            service("event_dispatcher"),
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "inline"])?;
    services
        .set(
            Some("fragment.renderer.hinclude"),
            Some("Symfony\\Component\\HttpKernel\\Fragment\\HIncludeFragmentRenderer"),
        )?
        .args(php_array![
            service("twig").null_on_invalid(),
            service("uri_signer"),
            param("fragment.renderer.hinclude.global_template"),
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?;
    services
        .set(
            Some("fragment.renderer.esi"),
            Some("Symfony\\Component\\HttpKernel\\Fragment\\EsiFragmentRenderer"),
        )?
        .args(php_array![
            service("esi").null_on_invalid(),
            service("fragment.renderer.inline"),
            service("uri_signer"),
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "esi"])?;
    services
        .set(
            Some("fragment.renderer.ssi"),
            Some("Symfony\\Component\\HttpKernel\\Fragment\\SsiFragmentRenderer"),
        )?
        .args(php_array![
            service("ssi").null_on_invalid(),
            service("fragment.renderer.inline"),
            service("uri_signer"),
        ])?
        .call("setFragmentPath", php_array![param("fragment.path")], false)?
        .tag("kernel.fragment_renderer", php_array!["alias" => "ssi"])?;

    Ok(())
}

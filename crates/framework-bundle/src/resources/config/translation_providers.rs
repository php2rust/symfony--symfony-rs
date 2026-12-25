//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\translation_providers.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/translation_providers.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, param, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("translation.provider_collection"),
            Some("Symfony\\Component\\Translation\\Provider\\TranslationProviderCollection"),
        )?
        .factory(php_array![
            service("translation.provider_collection_factory"),
            "fromConfig",
        ])?
        .args(php_array![
            PhpArray::new(), // Providers
        ])?;
    services
        .set(
            Some("translation.provider_collection_factory"),
            Some("Symfony\\Component\\Translation\\Provider\\TranslationProviderCollectionFactory"),
        )?
        .args(php_array![
            tagged_iterator("translation.provider_factory", None, PhpArray::new(), true),
            PhpArray::new(), // Enabled locales
        ])?;
    services
        .set(
            Some("translation.provider_factory.null"),
            Some("Symfony\\Component\\Translation\\Provider\\NullProviderFactory"),
        )?
        .tag("translation.provider_factory", PhpArray::new())?;
    services
        .set(
            Some("translation.provider_factory.crowdin"),
            Some("Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory"),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff"),
            service("translation.dumper.xliff"),
        ])?
        .tag("translation.provider_factory", PhpArray::new())?;
    services
        .set(
            Some("translation.provider_factory.loco.http_client"),
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )?
        .factory(php_array![
            "Symfony\\Component\\HttpClient\\HttpClient",
            "create",
        ])?
        .args(php_array![
            // default options: HTTP/2 multiplexing would bypass the max host connections limit
            php_array!["http_version" => "1.1"],
            10, // max host connections
        ])?
        .call("setLogger", php_array![service("logger")], false)?
        .tag("http_client.client", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "http_client"])?;
    services
        .set(
            Some("translation.provider_factory.loco"),
            Some("Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory"),
        )?
        .args(php_array![
            service("translation.provider_factory.loco.http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff"),
            service("translator"),
        ])?
        .tag("translation.provider_factory", PhpArray::new())?;
    services
        .set(
            Some("translation.provider_factory.lokalise"),
            Some("Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory"),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff"),
        ])?
        .tag("translation.provider_factory", PhpArray::new())?;
    services
        .set(
            Some("translation.provider_factory.phrase"),
            Some("Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory"),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            service("translation.loader.xliff"),
            service("translation.dumper.xliff"),
            service("cache.app"),
            param("kernel.default_locale"),
        ])?
        .tag("translation.provider_factory", PhpArray::new())?;

    Ok(())
}

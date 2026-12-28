//! The service definitions of `Resources/config/translation_providers.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/translation_providers.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, param, service, tagged_iterator,
};

const CROWDIN_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory";
const HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\HttpClient";
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";
const LOCO_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory";
const LOKALISE_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory";
const NULL_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Provider\\NullProviderFactory";
const PHRASE_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory";
const PO_EDITOR_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorProviderFactory";
const TRANSLATION_PROVIDER_COLLECTION: &str =
    "Symfony\\Component\\Translation\\Provider\\TranslationProviderCollection";
const TRANSLATION_PROVIDER_COLLECTION_FACTORY: &str =
    "Symfony\\Component\\Translation\\Provider\\TranslationProviderCollectionFactory";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("translation.provider_collection"),
            Some(TRANSLATION_PROVIDER_COLLECTION),
        )?
        .factory(php_array![
            service("translation.provider_collection_factory"),
            "fromConfig"
        ])?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("translation.provider_collection_factory"),
            Some(TRANSLATION_PROVIDER_COLLECTION_FACTORY),
        )?
        .args(php_array![
            tagged_iterator("translation.provider_factory", None, PhpArray::new(), true),
            PhpArray::new()
        ])?;
    services
        .set(
            Some("translation.provider_factory.null"),
            Some(NULL_PROVIDER_FACTORY),
        )?
        .tag("translation.provider_factory", PhpArray::new())?;
    services
        .set(
            Some("translation.provider_factory.crowdin.http_client"),
            Some(HTTP_CLIENT_INTERFACE),
        )?
        .factory(php_array![HTTP_CLIENT, "create"])?
        .args(php_array![php_array!["http_version" => "1.1"], 20])?
        .call("setLogger", php_array![service("logger")], false)?
        .tag("http_client.client", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "http_client"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(
            Some("translation.provider_factory.crowdin"),
            Some(CROWDIN_PROVIDER_FACTORY),
        )?
        .args(php_array![
            service("translation.provider_factory.crowdin.http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff"),
            service("translation.dumper.xliff")
        ])?
        .tag("translation.provider_factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(
            Some("translation.provider_factory.loco.http_client"),
            Some(HTTP_CLIENT_INTERFACE),
        )?
        .factory(php_array![HTTP_CLIENT, "create"])?
        .args(php_array![php_array!["http_version" => "1.1"], 10])?
        .call("setLogger", php_array![service("logger")], false)?
        .tag("http_client.client", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "http_client"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(
            Some("translation.provider_factory.loco"),
            Some(LOCO_PROVIDER_FACTORY),
        )?
        .args(php_array![
            service("translation.provider_factory.loco.http_client"),
            service("logger"),
            service("translation.loader.xliff"),
            service("translator"),
            service("translation.dumper.xliff")
        ])?
        .tag("translation.provider_factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(
            Some("translation.provider_factory.lokalise"),
            Some(LOKALISE_PROVIDER_FACTORY),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff")
        ])?
        .tag("translation.provider_factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(
            Some("translation.provider_factory.phrase"),
            Some(PHRASE_PROVIDER_FACTORY),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            service("translation.loader.xliff"),
            service("translation.dumper.xliff"),
            service("cache.translation.providers"),
            param("kernel.default_locale")
        ])?
        .tag("translation.provider_factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;
    services
        .set(Some("cache.translation.providers"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(
            Some("translation.provider_factory.poeditor"),
            Some(PO_EDITOR_PROVIDER_FACTORY),
        )?
        .args(php_array![
            service("http_client"),
            service("logger"),
            param("kernel.default_locale"),
            service("translation.loader.xliff")
        ])?
        .tag("translation.provider_factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "http_client"],
        )?;

    Ok(())
}

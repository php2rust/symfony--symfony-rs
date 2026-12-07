//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\http_client.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/http_client.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.http_client.pool"), None)?
        .parent("cache.app")?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("cache.http_client"),
            Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter"),
        )?
        .args(php_array![service("cache.http_client.pool")])?
        .tag(
            "cache.taggable",
            php_array!["pool" => "cache.http_client.pool"],
        )?;
    services
        .set(
            Some("http_client.transport"),
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )?
        .factory(php_array![
            "Symfony\\Component\\HttpClient\\HttpClient",
            "create",
        ])?
        .args(php_array![
            PhpArray::new(), // default options
            abstract_arg("max host connections"),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "http_client"])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(
            Some("http_client.mock_transport"),
            Some("Symfony\\Component\\HttpClient\\MockHttpClient"),
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("http_client"),
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )?
        .factory("current")?
        .args(php_array![php_array![service("http_client.transport")]])?
        .tag("http_client.client", PhpArray::new())?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services.alias(
        "Symfony\\Contracts\\HttpClient\\HttpClientInterface",
        "http_client",
    )?;
    services
        .set(
            Some("psr18.http_client"),
            Some("Symfony\\Component\\HttpClient\\Psr18Client"),
        )?
        .args(php_array![
            service("http_client"),
            service("Psr\\Http\\Message\\ResponseFactoryInterface").ignore_on_invalid(),
            service("Psr\\Http\\Message\\StreamFactoryInterface").ignore_on_invalid(),
        ])?;
    services.alias("Psr\\Http\\Client\\ClientInterface", "psr18.http_client")?;
    services
        .set(
            Some("httplug.http_client"),
            Some("Symfony\\Component\\HttpClient\\HttplugClient"),
        )?
        .args(php_array![
            service("http_client"),
            service("Psr\\Http\\Message\\ResponseFactoryInterface").ignore_on_invalid(),
            service("Psr\\Http\\Message\\StreamFactoryInterface").ignore_on_invalid(),
        ])?;
    services.alias("Http\\Client\\HttpAsyncClient", "httplug.http_client")?;
    services
        .set(
            Some("http_client.abstract_retry_strategy"),
            Some("Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("http codes"),
            abstract_arg("delay ms"),
            abstract_arg("multiplier"),
            abstract_arg("max delay ms"),
            abstract_arg("jitter"),
        ])?;
    services
        .set(
            Some("http_client.uri_template"),
            Some("Symfony\\Component\\HttpClient\\UriTemplateHttpClient"),
        )?
        .decorate(Some("http_client"), None, 7, InvalidBehavior::Exception)?
        // Between TraceableHttpClient (5) and RetryableHttpClient (10)
        .args(php_array![
            service(".inner"),
            service("http_client.uri_template_expander").null_on_invalid(),
            abstract_arg("default vars"),
        ])?;
    services
        .set(
            Some("http_client.uri_template_expander.guzzle"),
            Some("Closure"),
        )?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            "GuzzleHttp\\UriTemplate\\UriTemplate",
            "expand",
        ],])?;
    services
        .set(
            Some("http_client.uri_template_expander.rize"),
            Some("Closure"),
        )?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            inline_service(Some("Rize\\UriTemplate")),
            "expand",
        ],])?;
    services
        .set(
            Some("http_client.messenger.ping_webhook_handler"),
            Some("Symfony\\Component\\HttpClient\\Messenger\\PingWebhookMessageHandler"),
        )?
        .args(php_array![service("http_client")])?
        .tag("messenger.message_handler", PhpArray::new())?;

    Ok(())
}

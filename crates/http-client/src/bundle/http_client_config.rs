//! The service definitions of `Resources/config/http_client.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Resources/config/http_client.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const CLIENT_INTERFACE: &str = "Psr\\Http\\Client\\ClientInterface";
const GENERIC_RETRY_STRATEGY: &str = "Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy";
const HTTPLUG_CLIENT: &str = "Symfony\\Component\\HttpClient\\HttplugClient";
const HTTP_ASYNC_CLIENT: &str = "Http\\Client\\HttpAsyncClient";
const HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\HttpClient";
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";
const MOCK_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\MockHttpClient";
const PING_WEBHOOK_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\HttpClient\\Messenger\\PingWebhookMessageHandler";
const PSR18_CLIENT: &str = "Symfony\\Component\\HttpClient\\Psr18Client";
const RESPONSE_FACTORY_INTERFACE: &str = "Psr\\Http\\Message\\ResponseFactoryInterface";
const RIZE_URI_TEMPLATE: &str = "Rize\\UriTemplate";
const STREAM_FACTORY_INTERFACE: &str = "Psr\\Http\\Message\\StreamFactoryInterface";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const URI_TEMPLATE: &str = "GuzzleHttp\\UriTemplate\\UriTemplate";
const URI_TEMPLATE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\UriTemplateHttpClient";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.http_client.pool"), None)?
        .parent("cache.app")?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(Some("cache.http_client"), Some(TAG_AWARE_ADAPTER))?
        .args(php_array![service("cache.http_client.pool")])?
        .tag(
            "cache.taggable",
            php_array!["pool" => "cache.http_client.pool"],
        )?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.http_client.pool"],
        )?;
    services
        .set(Some("http_client.transport"), Some(HTTP_CLIENT_INTERFACE))?
        .factory(php_array![HTTP_CLIENT, "create"])?
        .args(php_array![
            PhpArray::new(),
            abstract_arg("max host connections")
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "http_client"])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore", "on_shutdown" => "flag"],
        )?;
    services
        .set(Some("http_client.mock_transport"), Some(MOCK_HTTP_CLIENT))?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("http_client"), Some(HTTP_CLIENT_INTERFACE))?
        .factory("current")?
        .args(php_array![php_array![service("http_client.transport")]])?
        .tag("http_client.client", PhpArray::new())?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore", "on_shutdown" => "flag"],
        )?;
    services.alias(HTTP_CLIENT_INTERFACE, "http_client")?;
    services
        .set(Some("psr18.http_client"), Some(PSR18_CLIENT))?
        .args(php_array![
            service("http_client"),
            service(RESPONSE_FACTORY_INTERFACE).ignore_on_invalid(),
            service(STREAM_FACTORY_INTERFACE).ignore_on_invalid()
        ])?;
    services.alias(CLIENT_INTERFACE, "psr18.http_client")?;
    services
        .set(Some("httplug.http_client"), Some(HTTPLUG_CLIENT))?
        .args(php_array![
            service("http_client"),
            service(RESPONSE_FACTORY_INTERFACE).ignore_on_invalid(),
            service(STREAM_FACTORY_INTERFACE).ignore_on_invalid()
        ])?;
    services.alias(HTTP_ASYNC_CLIENT, "httplug.http_client")?;
    services
        .set(
            Some("http_client.abstract_retry_strategy"),
            Some(GENERIC_RETRY_STRATEGY),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("http codes"),
            abstract_arg("delay ms"),
            abstract_arg("multiplier"),
            abstract_arg("max delay ms"),
            abstract_arg("jitter")
        ])?;
    services
        .set(
            Some("http_client.uri_template"),
            Some(URI_TEMPLATE_HTTP_CLIENT),
        )?
        .decorate(Some("http_client"), None, 7, InvalidBehavior::Exception)?
        .tag(
            "container.decoration_order",
            php_array!["around" => "http_client.retryable"],
        )?
        .args(php_array![
            service(".inner"),
            service("http_client.uri_template_expander").null_on_invalid(),
            abstract_arg("default vars")
        ])?;
    services
        .set(
            Some("http_client.uri_template_expander.guzzle"),
            Some("Closure"),
        )?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![URI_TEMPLATE, "expand"]])?;
    services
        .set(
            Some("http_client.uri_template_expander.rize"),
            Some("Closure"),
        )?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            inline_service(Some(RIZE_URI_TEMPLATE)),
            "expand"
        ]])?;
    services
        .set(
            Some("http_client.messenger.ping_webhook_handler"),
            Some(PING_WEBHOOK_MESSAGE_HANDLER),
        )?
        .args(php_array![service("http_client")])?
        .tag("messenger.message_handler", PhpArray::new())?;

    Ok(())
}

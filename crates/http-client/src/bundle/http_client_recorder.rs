//! The service definitions of `Resources/config/http_client_recorder.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Resources/config/http_client_recorder.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::bundle_support::config::Classes;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};
use symfony_dependency_injection::loader::lock;
use symfony_dependency_injection::{InvalidBehavior, Result};

const DEFAULT_REDACTOR: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\Redactor\\DefaultRedactor";
const HTTP_RECORDER: &str = "Symfony\\Bridge\\PhpUnit\\HttpRecorder";
const RECORDER_CONFIGURATION: &str =
    "Symfony\\Component\\HttpClient\\Recorder\\RecorderConfiguration";
const RECORDER_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\RecorderHttpClient";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let configuration = {
        let container = lock(container.container());
        if Classes(container.class_registry()).class_exists(HTTP_RECORDER) {
            HTTP_RECORDER
        } else {
            RECORDER_CONFIGURATION
        }
    };
    let services = container.services()?;
    services.set(
        Some("http_client.recorder.configuration"),
        Some(configuration),
    )?;
    services.set(
        Some("http_client.recorder.redactor"),
        Some(DEFAULT_REDACTOR),
    )?;
    services
        .set(Some("http_client.recorder"), Some(RECORDER_HTTP_CLIENT))?
        .decorate(
            Some("http_client.transport"),
            None,
            100,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("http_client.recorder.configuration"),
            service("http_client.recorder.redactor"),
            abstract_arg("default options")
        ])?;

    Ok(())
}

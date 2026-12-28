//! Port of Symfony\Component\HttpClient\DependencyInjection\HttpClientPass.php:
//! with the HTTP client data collector defined, decorates each
//! `http_client.client` service with a `TraceableHttpClient` and
//! registers it to the collector.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client DependencyInjection/HttpClientPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `TraceableHttpClient::class`.
const TRACEABLE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\TraceableHttpClient";

/// `final class HttpClientPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpClientPass;

impl HttpClientPass {
    /// `HttpClientPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpClient\\DependencyInjection\\HttpClientPass";

    /// `new HttpClientPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for HttpClientPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("data_collector.http_client") {
            return Ok(());
        }

        let tagged = container.find_tagged_service_ids("http_client.client", false)?;
        for (id, _) in tagged.iter() {
            let id = id.to_string();
            let debug_id = format!(".debug.{id}");
            let definition = container.register(&debug_id, Some(TRACEABLE_HTTP_CLIENT))?;
            definition.set_decorated_service(Some(&id), None, 100, InvalidBehavior::Exception)?;
            definition.set_arguments(PhpArray::list([
                Value::from(Reference::new(".inner")),
                Value::from(Reference::with_behavior(
                    "debug.stopwatch",
                    InvalidBehavior::Ignore,
                )),
                Value::from(Reference::with_behavior(
                    "profiler.is_disabled_state_checker",
                    InvalidBehavior::Ignore,
                )),
            ]));
            definition.add_tag(
                "kernel.reset",
                php_array!["method" => "reset", "on_shutdown" => "flag"],
            );
            container
                .get_definition("data_collector.http_client")?
                .add_method_call(
                    "registerClient",
                    PhpArray::list([
                        Value::from(id.as_str()),
                        Value::from(Reference::new(&debug_id)),
                    ]),
                    false,
                )?;
        }
        Ok(())
    }
}

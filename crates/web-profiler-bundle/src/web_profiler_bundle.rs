//! Port of Symfony\Bundle\WebProfilerBundle\WebProfilerBundle.php: the
//! bundle, which warns when it boots in the `prod` environment.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\Bundle\WebProfilerBundle\DependencyInjection\WebProfilerExtension`
//! by name; here [`WebProfilerBundle`] returns it. The bundle's directory
//! is the embedded `vendor://symfony/web-profiler-bundle`: `new()` embeds
//! its views (with their compiled templates) and routing files there, so
//! `TwigBundle` finds `Resources/views` for the `@WebProfiler` namespace and
//! an application can import `Resources/config/routing/*.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle WebProfilerBundle.php

use std::sync::Arc;

use symfony_dependency_injection::exception::{Result, from_thrown};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_error_handler::engine::{E_USER_WARNING, silence, trigger_error};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::WebProfilerExtension;

/// `class WebProfilerBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebProfilerBundle;

impl WebProfilerBundle {
    /// `WebProfilerBundle::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\WebProfilerBundle\\WebProfilerBundle";

    /// `new WebProfilerBundle()`.
    pub fn new() -> Bundle<Self> {
        crate::views::install();
        crate::resources::config::routing::install();
        Bundle::new(Self::CLASS, Self)
    }
}

impl BundleSubclass for WebProfilerBundle {
    fn file_name(&self) -> String {
        "vendor://symfony/web-profiler-bundle/WebProfilerBundle.php".to_owned()
    }

    fn boot(bundle: &Bundle<Self>) -> Result<()> {
        let Some(container) = bundle.container() else {
            return Ok(());
        };
        let environment = container.get_parameter("kernel.environment")?;
        if environment
            .to_php_string()
            .is_some_and(|e| e.as_bytes() == b"prod")
        {
            silence(|| {
                trigger_error(
                    "Using WebProfilerBundle in production is not supported and puts your project at risk, disable it.",
                    E_USER_WARNING,
                )
            })
            .map_err(|e| from_thrown(&e.class, &e.message.to_string_lossy()))?;
        }
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(WebProfilerExtension::new())))
    }
}

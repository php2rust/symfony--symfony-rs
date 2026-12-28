//! Port of Symfony\Bundle\WebProfilerBundle\DependencyInjection\Configuration.php:
//! the `web_profiler` configuration tree.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle DependencyInjection/Configuration.php

use php2rs_compatibility_tools::value::Value;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error};

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl Configuration {
    /// `Configuration::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\WebProfilerBundle\\DependencyInjection\\Configuration";

    /// `new Configuration()`.
    pub const fn new() -> Self {
        Self
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("web_profiler")?;

        tree_builder
            .get_root_node()
            .doc_url(
                "https://symfony.com/doc/{version:major}.{version:minor}/reference/configuration/web_profiler.html",
                Some("symfony/web-profiler-bundle"),
            )?
            .children()
            .array_node("toolbar", None)?
            .info("Profiler toolbar configuration")
            .can_be_enabled(None)?
            .children()
            .boolean_node("ajax_replace")?
            .default_false()?
            .info("Replace toolbar on AJAX requests")
            .end()
            .end()
            .end()
            .boolean_node("intercept_redirects")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .scalar_node("excluded_ajax_paths")?
            .default_value(Value::from(r"^/((index|app(_[\w]+)?)\.php/)?_wdt"))?
            .end()
            .end();

        Ok(tree_builder)
    }
}

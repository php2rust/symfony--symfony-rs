//! Port of Symfony\Bundle\DebugBundle\DependencyInjection\Configuration.php:
//! the `debug` configuration tree.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle DependencyInjection/Configuration.php

use php2rs_compatibility_tools::value::Value;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error};

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl Configuration {
    /// `Configuration::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\DebugBundle\\DependencyInjection\\Configuration";

    /// `new Configuration()`.
    pub const fn new() -> Self {
        Self
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("debug")?;

        tree_builder
            .get_root_node()
            .doc_url(
                "https://symfony.com/doc/{version:major}.{version:minor}/reference/configuration/debug.html",
                Some("symfony/debug-bundle"),
            )?
            .children()
            .integer_node("max_items")?
            .info("Max number of displayed items past the first level, -1 means no limit.")
            .min(-1)?
            .default_value(Value::Int(2500))?
            .end()
            .integer_node("min_depth")?
            .info("Minimum tree depth to clone all the items, 1 is default.")
            .min(0)?
            .default_value(Value::Int(1))?
            .end()
            .integer_node("max_string_length")?
            .info("Max length of displayed strings, -1 means no limit.")
            .min(-1)?
            .default_value(Value::Int(-1))?
            .end()
            .scalar_node("dump_destination")?
            .resolves_at_compile_time(true)
            .info("A stream URL where dumps should be written to.")
            .example(
                "php://stderr, or tcp://%env(VAR_DUMPER_SERVER)% when using the \"server:dump\" command",
            )?
            .default_null()?
            .end()
            .enum_node("theme")?
            .info("Changes the color of the dump() output when rendered directly on the templating. \"dark\" (default) or \"light\".")
            .example("dark")?
            .values(vec![Value::from("dark"), Value::from("light")])?
            .default_value(Value::from("dark"))?
            .end();

        Ok(tree_builder)
    }
}

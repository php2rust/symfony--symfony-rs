//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ContainerBuilderDebugDumpPass.php:
//! dumps the container builder as XML to `debug.container.dump`, for
//! debugging tools such as `debug:container`.
//!
//! The `.ser` file next to an `.xml` dump is PHP's `serialize()` of a
//! copy of the builder; a Rust `ContainerBuilder` has no serialized form,
//! so this takes upstream's error branch: the failure is logged and a
//! stale `.ser` file is removed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/ContainerBuilderDebugDumpPass.php

use std::path::Path;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::config_cache::{ConfigCache, ConfigCacheInterface};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};

/// `class ContainerBuilderDebugDumpPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ContainerBuilderDebugDumpPass;

impl ContainerBuilderDebugDumpPass {
    /// `ContainerBuilderDebugDumpPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\ContainerBuilderDebugDumpPass";

    /// The parameter of the serialized container that lists the
    /// autoconfiguration rules.
    pub const AUTOCONFIGURATION: &'static str = ".debug.container.autoconfiguration";

    /// `getAutoconfiguration($container)`: the autoconfiguration rules of
    /// a container as strings.
    pub fn get_autoconfiguration(container: &ContainerBuilder) -> PhpArray {
        let keys = |array: &PhpArray| Value::Array(PhpArray::list(array.keys().map(Key::to_value)));
        let mut instanceof = PhpArray::new();
        for (class, definition) in container.get_autoconfigured_instanceof().iter() {
            let calls = definition.method_calls();
            // `array_column($definition->getMethodCalls(), 0)`
            let calls = calls.values().filter_map(|call| {
                call.as_array()
                    .and_then(|call| call.get(&Key::Int(0)))
                    .cloned()
            });
            instanceof.insert(
                class,
                Value::Array(php_array![
                    "tags" => keys(&definition.tags()),
                    "calls" => Value::Array(PhpArray::list(calls)),
                    "bindings" => keys(&definition.bindings()),
                ]),
            );
        }

        php_array![
            "instanceof" => Value::Array(instanceof),
            "attributes" => Value::Array(PhpArray::list(
                container
                    .get_attribute_autoconfigurators()
                    .keys()
                    .map(Value::from)
            )),
        ]
    }

    /// `new ContainerBuilderDebugDumpPass()`.
    pub const fn new() -> Self {
        Self
    }
}

fn config_error(e: &impl std::fmt::Display) -> Error {
    Error::runtime(e.to_string())
}

impl CompilerPassInterface for ContainerBuilderDebugDumpPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let file = container.get_parameter("debug.container.dump")?;
        if !file.is_truthy() {
            return Ok(());
        }

        // the compiler knows which variables are referenced; the dump below cannot be asked,
        // since the serialized one has its placeholders already resolved
        let env_vars = container.get_env_counters();
        container.set_parameter(
            ".debug.container.env_vars",
            PhpArray::list(env_vars.keys().map(Value::from)),
        )?;
        let inlined = PhpArray::list(
            container
                .get_inlined_env_vars()
                .iter()
                .map(|name| Value::from(name.as_str())),
        );
        container.set_parameter(".debug.container.inlined_env_vars", inlined)?;

        let file = file
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec());

        let mut cache = ConfigCache::new(&file, true, None, None);
        if cache.is_fresh().map_err(|e| config_error(&e))? {
            return Ok(());
        }
        let xml = XmlDumper::new(container).dump_xml()?;
        let resources = container.get_resources();
        cache
            .write(xml.as_bytes(), Some(&resources))
            .map_err(|e| config_error(&e))?;

        let Some(stem) = file.strip_suffix(b".xml") else {
            return Ok(());
        };

        let mut file = stem.to_vec();
        file.extend_from_slice(b".ser");

        container.log(
            Self::CLASS,
            "Serialization of 'Symfony\\Component\\DependencyInjection\\ContainerBuilder' is not supported",
        )?;
        // ignore serialization and file-system errors
        let path = String::from_utf8_lossy(&file).into_owned();
        if Path::new(&path).exists() {
            let _ = std::fs::remove_file(&path);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dumps_the_builder_as_xml_and_logs_the_serialization() {
        let dir = std::env::temp_dir().join(format!(
            "container_builder_debug_dump_pass_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let xml = dir.join("container.xml");
        let ser = dir.join("container.ser");
        std::fs::write(&ser, b"stale").unwrap();

        let mut container = ContainerBuilder::new();
        container
            // PHP's dirname() splits on `/`.
            .set_parameter(
                "debug.container.dump",
                xml.to_string_lossy().replace('\\', "/"),
            )
            .unwrap();
        container.register("foo", Some("stdClass")).unwrap();

        ContainerBuilderDebugDumpPass::new()
            .process(&mut container)
            .unwrap();

        let dumped = std::fs::read_to_string(&xml).unwrap();
        assert!(
            dumped.contains("<service id=\"foo\" class=\"stdClass\"/>"),
            "{dumped}"
        );
        assert!(!ser.exists());
        assert_eq!(1, container.get_compiler().get_log().len());

        // fresh: nothing is written again
        std::fs::write(&xml, b"kept").unwrap();
        ContainerBuilderDebugDumpPass::new()
            .process(&mut container)
            .unwrap();
        assert_eq!("kept", std::fs::read_to_string(&xml).unwrap());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn does_nothing_without_a_dump_file() {
        let mut container = ContainerBuilder::new();
        container
            .set_parameter("debug.container.dump", false)
            .unwrap();
        ContainerBuilderDebugDumpPass::new()
            .process(&mut container)
            .unwrap();
        assert_eq!(0, container.get_compiler().get_log().len());
    }
}

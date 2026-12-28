//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterMappingsPass:
//! registers a metadata driver for some namespaces with the metadata
//! chain driver of a manager.
//!
//! The abstract class is a struct here; a "subclass" (`DoctrineBundle`'s
//! `DoctrineOrmMappingsPass`) builds it with its own arguments. The
//! deprecated `$configurationPattern`, `$registerAliasMethodName` and
//! `$aliasMap` arguments (namespace aliases, removed in 9.0) are not
//! ported: no caller of the ported packages passes them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterMappingsPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};

/// `abstract class RegisterMappingsPass implements CompilerPassInterface`.
#[derive(Debug, Clone)]
pub struct RegisterMappingsPass {
    class: String,
    driver: Value,
    namespaces: Vec<String>,
    manager_parameters: Vec<String>,
    driver_pattern: String,
    enabled_parameter: Option<String>,
}

impl RegisterMappingsPass {
    /// `RegisterMappingsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\DependencyInjection\\CompilerPass\\RegisterMappingsPass";

    /// `new $class($driver, $namespaces, $managerParameters,
    /// $driverPattern, $enabledParameter)`: `class` is the concrete
    /// subclass's name, `driver` a `Definition` or `Reference` value,
    /// `enabled_parameter` `None` for `false`.
    pub fn new(
        class: &str,
        driver: Value,
        namespaces: Vec<String>,
        manager_parameters: Vec<String>,
        driver_pattern: &str,
        enabled_parameter: Option<&str>,
    ) -> Self {
        Self {
            class: class.to_owned(),
            driver,
            namespaces,
            manager_parameters,
            driver_pattern: driver_pattern.to_owned(),
            enabled_parameter: enabled_parameter.map(str::to_owned),
        }
    }

    /// `getChainDriverServiceName($container)`.
    fn get_chain_driver_service_name(&self, container: &ContainerBuilder) -> Result<String> {
        Ok(self
            .driver_pattern
            .replacen("%s", &self.get_manager_name(container)?, 1))
    }

    /// `getManagerName($container)`: the first non-empty manager
    /// parameter.
    fn get_manager_name(&self, container: &ContainerBuilder) -> Result<String> {
        for param in &self.manager_parameters {
            if container.has_parameter(param) {
                let name = container.get_parameter(param)?;
                if name.is_truthy() {
                    return Ok(name
                        .to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()));
                }
            }
        }

        Err(Error::invalid_argument(format!(
            "Could not find the manager name parameter in the container. Tried the following parameter names: \"{}\".",
            self.manager_parameters.join("\", \"")
        )))
    }

    /// `enabled($container)`.
    fn enabled(&self, container: &ContainerBuilder) -> bool {
        self.enabled_parameter
            .as_deref()
            .is_none_or(|p| p.is_empty() || container.has_parameter(p))
    }
}

impl CompilerPassInterface for RegisterMappingsPass {
    fn class(&self) -> &str {
        &self.class
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !self.enabled(container) {
            return Ok(());
        }

        let mapping_driver_def = self.driver.clone();
        let chain_driver_def_service = self.get_chain_driver_service_name(container)?;
        // Definition for a Doctrine\Persistence\Mapping\Driver\MappingDriverChain
        let chain_driver_def = container.get_definition(&chain_driver_def_service)?;
        for namespace in &self.namespaces {
            chain_driver_def.add_method_call(
                "addDriver",
                PhpArray::list([mapping_driver_def.clone(), Value::from(namespace.as_str())]),
                false,
            )?;
        }
        Ok(())
    }
}

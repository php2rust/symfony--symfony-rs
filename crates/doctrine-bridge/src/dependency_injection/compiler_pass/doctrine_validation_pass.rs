//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\DoctrineValidationPass:
//! adds the bundles' `validation.<manager>.xml` and `.yml` files to the
//! validator's mapping files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/DoctrineValidationPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `class DoctrineValidationPass implements CompilerPassInterface`.
#[derive(Debug, Clone)]
pub struct DoctrineValidationPass {
    manager_type: String,
}

impl DoctrineValidationPass {
    /// `DoctrineValidationPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\DependencyInjection\\CompilerPass\\DoctrineValidationPass";

    /// `new DoctrineValidationPass($managerType)`.
    pub fn new(manager_type: &str) -> Self {
        Self {
            manager_type: manager_type.to_owned(),
        }
    }

    /// `updateValidatorMappingFiles($container, $mapping, $extension)`:
    /// the mapping files for the format, extended with the files that
    /// match the Doctrine search pattern
    /// (`Resources/config/validation.orm.xml`).
    fn update_validator_mapping_files(
        &self,
        container: &mut ContainerBuilder,
        mapping: &str,
        extension: &str,
    ) -> Result<()> {
        let parameter = format!("validator.mapping.loader.{mapping}_files_loader.mapping_files");
        if !container.has_parameter(&parameter) {
            return Ok(());
        }

        let mut files = container
            .get_parameter(&parameter)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let validation_path = format!("/config/validation.{}.{extension}", self.manager_type);

        let bundles = container.get_parameter("kernel.bundles_metadata")?;
        for bundle in bundles.as_array().into_iter().flat_map(PhpArray::values) {
            let path = bundle
                .as_array()
                .and_then(|b| b.get(&Key::from("path")))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned());
            let resources = format!("{path}/Resources{validation_path}");
            let file = if container.file_exists(&resources, &TrackContents::Yes)? {
                Some(resources)
            } else {
                let file = format!("{path}{validation_path}");
                container
                    .file_exists(&file, &TrackContents::Yes)?
                    .then_some(file)
            };
            if let Some(file) = file {
                let _ = files.push(Value::from(file));
            }
        }

        container.set_parameter(&parameter, Value::Array(files))?;
        Ok(())
    }
}

impl CompilerPassInterface for DoctrineValidationPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        self.update_validator_mapping_files(container, "xml", "xml")?;
        self.update_validator_mapping_files(container, "yaml", "yml")?;
        Ok(())
    }
}

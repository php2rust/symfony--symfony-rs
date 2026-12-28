//! Port of DependencyInjection/RegisterFlysystemStoragesPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/flysystem-key-management DependencyInjection/RegisterFlysystemStoragesPass.php

use php2rs_compatibility_tools::value::{Key, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `final class RegisterFlysystemStoragesPass`: gives each storage of
/// `league/flysystem-bundle` (tag `flysystem.storage`) the tag
/// `key_management.flysystem`, so that a `...+fly://` DSN can name it. A
/// service that has the tag already does not change.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterFlysystemStoragesPass;

impl RegisterFlysystemStoragesPass {
    /// `RegisterFlysystemStoragesPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\Flysystem\\DependencyInjection\\RegisterFlysystemStoragesPass";
}

impl CompilerPassInterface for RegisterFlysystemStoragesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let storages = container.find_tagged_service_ids("flysystem.storage", false)?;
        for (id, tags) in storages.iter() {
            let definition = container.get_definition(id)?;
            if definition.has_tag("key_management.flysystem") {
                continue;
            }
            for tag in tags.values().filter_map(Value::as_array) {
                // the bundle gives the name in the attribute; another
                // producer of the tag can leave it out
                let storage = tag.get(&Key::from("storage"));
                let key = storage
                    .filter(|storage| !storage.is_null())
                    .map_or_else(|| Value::from(id), Clone::clone);
                definition.add_tag("key_management.flysystem", php_array!["key" => key]);
            }
        }
        Ok(())
    }
}

//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_locator,
};

const DECRYPT_COMMAND: &str = "Symfony\\Component\\KeyManagement\\Command\\DecryptCommand";
const ENCRYPT_COMMAND: &str = "Symfony\\Component\\KeyManagement\\Command\\EncryptCommand";
const GENERATE_DATA_KEY_COMMAND: &str =
    "Symfony\\Component\\KeyManagement\\Command\\GenerateDataKeyCommand";
const REWRAP_DATA_KEYS_COMMAND: &str =
    "Symfony\\Component\\KeyManagement\\Command\\RewrapDataKeysCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.command.key_management_encrypt"),
            Some(ENCRYPT_COMMAND),
        )?
        .args(php_array![tagged_locator(
            "key_management.client",
            Some("key"),
            PhpArray::new(),
            true
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.key_management_decrypt"),
            Some(DECRYPT_COMMAND),
        )?
        .args(php_array![tagged_locator(
            "key_management.client",
            Some("key"),
            PhpArray::new(),
            true
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.key_management_generate_data_key"),
            Some(GENERATE_DATA_KEY_COMMAND),
        )?
        .args(php_array![tagged_locator(
            "key_management.client",
            Some("key"),
            PhpArray::new(),
            true
        )])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.key_management_rewrap_data_keys"),
            Some(REWRAP_DATA_KEYS_COMMAND),
        )?
        .args(php_array![
            service("key_management.store").null_on_invalid(),
            service(".key_management.store.clients").null_on_invalid()
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}

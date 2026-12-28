//! The service definitions of `Resources/config/key_management.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Resources/config/key_management.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, service_locator, tagged_iterator, tagged_locator,
};

const AWS_KMS_FACTORY: &str = "Symfony\\Component\\KeyManagement\\Bridge\\AwsKms\\AwsKmsFactory";
const AZURE_KEY_VAULT_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\AzureKeyVault\\AzureKeyVaultFactory";
const BLIND_INDEX_LISTENER: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\EventListener\\BlindIndexListener";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const ENCRYPTED_COLUMN_LISTENER: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\EventListener\\EncryptedColumnListener";
const ENVELOPE_NORMALIZER: &str =
    "Symfony\\Component\\KeyManagement\\Serializer\\EnvelopeNormalizer";
const FACTORY_REGISTRY: &str = "Symfony\\Component\\KeyManagement\\Factory\\FactoryRegistry";
const FLYSYSTEM_KMS_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\Flysystem\\FlysystemKmsFactory";
const GOOGLE_CLOUD_KMS_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\GoogleCloudKms\\GoogleCloudKmsFactory";
const KMIP_KMS_FACTORY: &str = "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\KmipKmsFactory";
const OPEN_SSL_KMS_FACTORY: &str = "Symfony\\Component\\KeyManagement\\Local\\OpenSslKmsFactory";
const SCALEWAY_KMS_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\Scaleway\\ScalewayKmsFactory";
const SEALED_BOX_KMS_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Local\\SealedBoxKmsFactory";
const SODIUM_KMS_FACTORY: &str = "Symfony\\Component\\KeyManagement\\Local\\SodiumKmsFactory";
const TRANSIT_KMS_FACTORY: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\HashiCorpVault\\TransitKmsFactory";

/// The tag `container.remove_if_missing` of a service of the bridge
/// `package`.
fn if_missing(class: &str, package: &str) -> PhpArray {
    php_array![
        "class" => class,
        "package" => package,
        "parent_packages" => php_array!["symfony/key-management"],
    ]
}

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream file, kept in its order"
)]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("key_management.factory"), Some(FACTORY_REGISTRY))?
        .args(php_array![tagged_iterator(
            "key_management.factory",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("key_management.factory.sodium"),
            Some(SODIUM_KMS_FACTORY),
        )?
        .tag("key_management.factory", PhpArray::new())?;
    services
        .set(
            Some("key_management.factory.openssl"),
            Some(OPEN_SSL_KMS_FACTORY),
        )?
        .tag("key_management.factory", PhpArray::new())?;
    services
        .set(
            Some("key_management.factory.sealed_box"),
            Some(SEALED_BOX_KMS_FACTORY),
        )?
        .tag("key_management.factory", PhpArray::new())?;
    services
        .set(
            Some("key_management.factory.flysystem"),
            Some(FLYSYSTEM_KMS_FACTORY),
        )?
        .args(php_array![tagged_locator(
            "key_management.flysystem",
            Some("key"),
            PhpArray::new(),
            true
        )])?
        .tag("key_management.factory", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag(
            "container.remove_if_missing",
            if_missing(FLYSYSTEM_KMS_FACTORY, "symfony/flysystem-key-management"),
        )?;
    services
        .set(
            Some("key_management.factory.hashicorp_vault_transit"),
            Some(TRANSIT_KMS_FACTORY),
        )?
        .args(php_array![service("http_client").null_on_invalid()])?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(
                TRANSIT_KMS_FACTORY,
                "symfony/hashicorp-vault-key-management",
            ),
        )?;
    services
        .set(
            Some("key_management.factory.aws_kms"),
            Some(AWS_KMS_FACTORY),
        )?
        .args(php_array![service("http_client").null_on_invalid()])?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(AWS_KMS_FACTORY, "symfony/aws-key-management"),
        )?;
    services
        .set(
            Some("key_management.factory.azure_key_vault"),
            Some(AZURE_KEY_VAULT_FACTORY),
        )?
        .args(php_array![service("http_client").null_on_invalid()])?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(
                AZURE_KEY_VAULT_FACTORY,
                "symfony/azure-keyvault-key-management",
            ),
        )?;
    services
        .set(
            Some("key_management.factory.google_cloud_kms"),
            Some(GOOGLE_CLOUD_KMS_FACTORY),
        )?
        .args(php_array![service("http_client").null_on_invalid()])?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(
                GOOGLE_CLOUD_KMS_FACTORY,
                "symfony/google-cloud-key-management",
            ),
        )?;
    services
        .set(
            Some("key_management.factory.scaleway"),
            Some(SCALEWAY_KMS_FACTORY),
        )?
        .args(php_array![service("http_client").null_on_invalid()])?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(SCALEWAY_KMS_FACTORY, "symfony/scaleway-key-management"),
        )?;
    services
        .set(Some("key_management.factory.kmip"), Some(KMIP_KMS_FACTORY))?
        .tag("key_management.factory", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            if_missing(KMIP_KMS_FACTORY, "symfony/kmip-key-management"),
        )?;
    services
        .set(
            Some("serializer.normalizer.key_management_envelope"),
            Some(ENVELOPE_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => DENORMALIZER_INTERFACE],
        )?;
    services
        .set(
            Some("key_management.blind_index_listener"),
            Some(BLIND_INDEX_LISTENER),
        )?
        .args(php_array![service_locator(PhpArray::new())?])?
        .tag("doctrine.event_listener", php_array!["event" => "onFlush"])?
        .tag(
            "container.remove_if_missing",
            if_missing(BLIND_INDEX_LISTENER, "symfony/doctrine-orm-key-management"),
        )?;
    services
        .set(
            Some("key_management.encrypted_column_listener"),
            Some(ENCRYPTED_COLUMN_LISTENER),
        )?
        .args(php_array![PhpArray::new()])?
        .tag(
            "doctrine.event_listener",
            php_array!["event" => "loadClassMetadata", "priority" => -1024],
        )?
        .tag(
            "container.remove_if_missing",
            if_missing(
                ENCRYPTED_COLUMN_LISTENER,
                "symfony/doctrine-orm-key-management",
            ),
        )?;
    services
        .set(Some("cache.key_management.encrypted_columns"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?
        .tag(
            "container.remove_if_missing",
            if_missing(
                ENCRYPTED_COLUMN_LISTENER,
                "symfony/doctrine-orm-key-management",
            ),
        )?;

    Ok(())
}

//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\AzureKeyVaultFactory.php.
//!
//! `azure-keyvault://<clientId>:<clientSecret>@<vault-name>.vault.azure.net?tenant=<tenantId>[&algorithm=...&wrap_algorithm=...&api_version=...&audience=...&timeout=...&max_duration=...]`
//!
//! The host is the full name of the vault or of the Managed HSM
//! (`<name>.managedhsm.azure.net`), and it gives the audience. The
//! authority is always the public one of Microsoft Entra: for a sovereign
//! cloud, or for another way to get a token, make the
//! [`AzureKeyVault`](crate::AzureKeyVault) in the application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-keyvault-key-management AzureKeyVaultFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::http::scoped_client;
use symfony_key_management::{Dsn, KmsInterface, dsn_options};

use crate::azure_key_vault::{ENCRYPT_ALGORITHMS, WRAP_ALGORITHMS};
use crate::{AzureKeyVault, ClientCredentialsTokenProvider};

const SCHEME: &str = "azure-keyvault";
const MANAGED_HSM_HOST_SUFFIXES: [&[u8]; 3] = [
    b".managedhsm.azure.net",
    b".managedhsm.usgovcloudapi.net",
    b".managedhsm.azure.cn",
];

/// `final class AzureKeyVaultFactory implements KmsFactoryInterface`.
#[derive(Default, Clone)]
pub struct AzureKeyVaultFactory {
    client: Option<Arc<dyn ConfigurableClient>>,
}

/// `algorithmOption($dsn, $option)`.
fn algorithm(dsn: &Dsn, option: &str, supported: &'static [&'static str]) -> Result<&'static str> {
    let given = dsn_options::string(dsn, option);
    let given = given
        .as_ref()
        .map_or(&b"RSA-OAEP-256"[..], PhpString::as_bytes);
    let algorithm = supported.iter().find(|name| name.as_bytes() == given);
    algorithm.copied().ok_or_else(|| {
        invalid_argument(text(&[
            format!(
                "The \"{option}\" option of the \"{SCHEME}://\" DSN must be one of \"{}\", \"",
                supported.join("\", \"")
            )
            .as_bytes(),
            given,
            b"\" given.",
        ]))
    })
}

/// `inferAudience($host)`.
fn infer_audience(host: &[u8]) -> PhpString {
    let is_managed_hsm = MANAGED_HSM_HOST_SUFFIXES
        .iter()
        .any(|suffix| host.ends_with(suffix));
    PhpString::from(if is_managed_hsm {
        "https://managedhsm.azure.net/.default"
    } else {
        "https://vault.azure.net/.default"
    })
}

impl AzureKeyVaultFactory {
    /// `AzureKeyVaultFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\AzureKeyVault\\AzureKeyVaultFactory";

    /// `new AzureKeyVaultFactory($client)`: `client` is the one that the
    /// URL of the DSN is applied to; `None` makes a new one.
    pub const fn new(client: Option<Arc<dyn ConfigurableClient>>) -> Self {
        Self { client }
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_kms(&self, dsn: &Dsn) -> Result<AzureKeyVault> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        dsn_options::validate(
            dsn,
            &[
                "tenant",
                "algorithm",
                "wrap_algorithm",
                "api_version",
                "audience",
                "timeout",
                "max_duration",
            ],
        )?;
        let timeouts = dsn_options::timeouts(dsn)?;

        let required = |value: &Option<PhpString>, message: &str| {
            value
                .clone()
                .filter(|value| !value.as_bytes().is_empty())
                .ok_or_else(|| {
                    invalid_argument(format!(
                        "The \"azure-keyvault://\" DSN must include the {message}."
                    ))
                })
        };
        let host = required(
            &dsn.host,
            "vault host (e.g. \"azure-keyvault://<id>:<secret>@<name>.vault.azure.net?tenant=<tenant>\")",
        )?;
        let client_id = required(&dsn.user, "Azure AD client id in the user component")?;
        let secret = required(
            &dsn.password,
            "Azure AD client secret in the password component",
        )?;
        let tenant = dsn.get_required_option("tenant")?;
        let tenant = php2rs_compatibility_tools::value::ops::to_string(tenant)?;

        let port = dsn_options::port_suffix(dsn);
        let host = host.as_bytes();
        let base_uri = [b"https://", host, port.as_bytes(), b"/"].concat();
        let audience = dsn_options::string(dsn, "audience").unwrap_or_else(|| infer_audience(host));
        let client = scoped_client(self.client.as_ref(), Some(&base_uri), &timeouts)?;
        let tokens = ClientCredentialsTokenProvider::new(
            Arc::clone(&client) as _,
            tenant,
            client_id,
            secret,
        )
        .with_audience(audience);

        let api_version =
            dsn_options::string(dsn, "api_version").unwrap_or_else(|| PhpString::from("7.4"));
        let kms = AzureKeyVault::new(client, Arc::new(tokens)).with_algorithms(
            algorithm(dsn, "algorithm", &ENCRYPT_ALGORITHMS)?,
            algorithm(dsn, "wrap_algorithm", &WRAP_ALGORITHMS)?,
        )?;
        Ok(kms.with_api_version(api_version))
    }
}

impl KmsFactoryInterface for AzureKeyVaultFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

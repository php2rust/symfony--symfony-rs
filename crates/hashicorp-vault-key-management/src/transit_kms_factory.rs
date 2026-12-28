//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\TransitKmsFactory.php.
//!
//! `hashicorp-vault-transit://<token>@<host>[:<port>][/<path>]?[mount=...&namespace=...&scheme=http&timeout=...&max_duration=...]`:
//! the path is `/v1/` when it is absent. `scheme=http` is for a local
//! Vault for development.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/hashicorp-vault-key-management TransitKmsFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::http::scoped_client;
use symfony_key_management::{Dsn, KmsInterface, dsn_options};

use crate::{StaticTokenProvider, TransitKms};

const SCHEME: &str = "hashicorp-vault-transit";

/// `final class TransitKmsFactory implements KmsFactoryInterface`.
#[derive(Default, Clone)]
pub struct TransitKmsFactory {
    client: Option<Arc<dyn ConfigurableClient>>,
}

impl TransitKmsFactory {
    /// `TransitKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\HashiCorpVault\\TransitKmsFactory";

    /// `new TransitKmsFactory($client)`: `client` is the one that the URL
    /// of the DSN is applied to; `None` makes a new one.
    pub const fn new(client: Option<Arc<dyn ConfigurableClient>>) -> Self {
        Self { client }
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_kms(&self, dsn: &Dsn) -> Result<TransitKms> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        dsn_options::validate(
            dsn,
            &["mount", "namespace", "scheme", "timeout", "max_duration"],
        )?;
        let timeouts = dsn_options::timeouts(dsn)?;

        let host = dsn.host.as_ref().filter(|host| !host.as_bytes().is_empty());
        let host = host.ok_or_else(|| {
            invalid_argument("The \"hashicorp-vault-transit://\" DSN must include the Vault host (e.g. \"hashicorp-vault-transit://<token>@vault.example.com:8200/v1/\").")
        })?;
        let token = dsn.user.as_ref().filter(|user| !user.as_bytes().is_empty());
        let token = token.ok_or_else(|| {
            invalid_argument("The \"hashicorp-vault-transit://\" DSN must include the Vault token in the user component.")
        })?;
        let scheme = dsn_options::string(dsn, "scheme").unwrap_or_else(|| PhpString::from("https"));
        let scheme = scheme.as_bytes();
        if !matches!(scheme, b"http" | b"https") {
            return Err(invalid_argument(text(&[
                b"The \"hashicorp-vault-transit://\" DSN \"scheme\" option must be either \"http\" or \"https\", \"",
                scheme,
                b"\" given.",
            ])));
        }

        let port = dsn_options::port_suffix(dsn);
        let path = match dsn.path.as_bytes() {
            b"" => b"/v1",
            mut path => {
                while let Some(rest) = path.strip_suffix(b"/") {
                    path = rest;
                }
                path
            }
        };
        let base_uri = [scheme, b"://", host.as_bytes(), port.as_bytes(), path, b"/"].concat();
        let client = scoped_client(self.client.as_ref(), Some(&base_uri), &timeouts)?;
        let tokens = Arc::new(StaticTokenProvider::new(token.clone()));
        let mount = dsn_options::string(dsn, "mount").unwrap_or_else(|| PhpString::from("transit"));
        Ok(TransitKms::new(client, tokens)
            .with_mount_point(mount)
            .with_namespace(dsn_options::string(dsn, "namespace")))
    }
}

impl KmsFactoryInterface for TransitKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

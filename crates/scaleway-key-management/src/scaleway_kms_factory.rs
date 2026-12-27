//! Port of Symfony\Component\KeyManagement\Bridge\Scaleway\ScalewayKmsFactory.php.
//!
//! `scaleway-kms://<secretKey>@<host>[:<port>]?region=fr-par[&timeout=...&max_duration=...]`:
//! the host `default` is the public API, any other one is an HTTPS
//! endpoint.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-key-management ScalewayKmsFactory.php

use std::sync::Arc;

use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::http::scoped_client;
use symfony_key_management::{Dsn, KmsInterface, dsn_options};

use crate::ScalewayKms;

const SCHEME: &str = "scaleway-kms";
const DEFAULT_ENDPOINT: &[u8] = b"https://api.scaleway.com";

/// `final class ScalewayKmsFactory implements KmsFactoryInterface`.
#[derive(Default, Clone)]
pub struct ScalewayKmsFactory {
    client: Option<Arc<dyn ConfigurableClient>>,
}

/// `preg_match('/^[a-z]{2}-[a-z]{3}$/D', $region)`.
fn is_region(region: &[u8]) -> bool {
    region.len() == 6
        && region.iter().enumerate().all(|(i, byte)| {
            if i == 2 {
                *byte == b'-'
            } else {
                byte.is_ascii_lowercase()
            }
        })
}

impl ScalewayKmsFactory {
    /// `ScalewayKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Scaleway\\ScalewayKmsFactory";

    /// `new ScalewayKmsFactory($client)`: `client` is the one that the URL
    /// of the region is applied to; `None` makes a new one.
    pub const fn new(client: Option<Arc<dyn ConfigurableClient>>) -> Self {
        Self { client }
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_kms(&self, dsn: &Dsn) -> Result<ScalewayKms> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        dsn_options::validate(dsn, &["region", "timeout", "max_duration"])?;
        let timeouts = dsn_options::timeouts(dsn)?;

        let host = dsn.host.as_ref().filter(|host| !host.as_bytes().is_empty());
        let host = host.ok_or_else(|| {
            invalid_argument("The \"scaleway-kms://\" DSN must include a host (use \"default\" for the public Scaleway API).")
        })?;
        let user = dsn.user.as_ref().filter(|user| !user.as_bytes().is_empty());
        let user = user.ok_or_else(|| {
            invalid_argument("The \"scaleway-kms://\" DSN must include the Scaleway secret key in the user component.")
        })?;
        if dsn.password.is_some() {
            return Err(invalid_argument(
                "The \"scaleway-kms://\" DSN must not include a password: put the Scaleway secret key in the user component (e.g. \"scaleway-kms://<secret_key>@default?region=fr-par\"); the project id is not needed.",
            ));
        }
        let region = dsn_options::string(dsn, "region")
            .filter(|region| is_region(region.as_bytes()))
            .ok_or_else(|| {
                invalid_argument("The \"scaleway-kms://\" DSN must include a valid \"region\" option (e.g. \"?region=fr-par\").")
            })?;

        let endpoint = if host.as_bytes() == b"default" {
            DEFAULT_ENDPOINT.to_vec()
        } else {
            let port = dsn_options::port_suffix(dsn);
            [b"https://", host.as_bytes(), port.as_bytes()].concat()
        };
        let base_uri = text(&[
            &endpoint,
            b"/key-manager/v1alpha1/regions/",
            region.as_bytes(),
            b"/",
        ]);
        let client = scoped_client(self.client.as_ref(), Some(base_uri.as_bytes()), &timeouts)?;
        Ok(ScalewayKms::new(client, user.clone()))
    }
}

impl KmsFactoryInterface for ScalewayKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

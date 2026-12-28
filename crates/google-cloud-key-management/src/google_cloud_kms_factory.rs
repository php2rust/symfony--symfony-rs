//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\GoogleCloudKmsFactory.php.
//!
//! `gcp-kms://default?credentials=/path/to/service-account.json[&timeout=...&max_duration=...]`:
//! the host `default` is the public endpoint of Cloud KMS, and another host
//! is a private or regional one. `credentials` is the JSON key file of a
//! service account. For another way to get a token, make the
//! [`GoogleCloudKms`](crate::GoogleCloudKms) in the application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-cloud-key-management GoogleCloudKmsFactory.php

use std::sync::Arc;

use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{Result, invalid_argument, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::http::scoped_client;
use symfony_key_management::{Dsn, KmsInterface, dsn_options};

use crate::{GoogleCloudKms, ServiceAccountTokenProvider};

const SCHEME: &str = "gcp-kms";

/// `final class GoogleCloudKmsFactory implements KmsFactoryInterface`.
#[derive(Default, Clone)]
pub struct GoogleCloudKmsFactory {
    client: Option<Arc<dyn ConfigurableClient>>,
}

impl GoogleCloudKmsFactory {
    /// `GoogleCloudKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\GoogleCloudKms\\GoogleCloudKmsFactory";

    /// `new GoogleCloudKmsFactory($client)`: `client` is the one that the
    /// URL of the DSN is applied to; `None` makes a new one.
    pub const fn new(client: Option<Arc<dyn ConfigurableClient>>) -> Self {
        Self { client }
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete or whose
    /// file cannot be read.
    pub fn create_kms(&self, dsn: &Dsn) -> Result<GoogleCloudKms> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        dsn_options::validate(dsn, &["credentials", "timeout", "max_duration"])?;
        let timeouts = dsn_options::timeouts(dsn)?;

        let host = dsn.host.as_ref().filter(|host| !host.as_bytes().is_empty());
        let host = host.ok_or_else(|| {
            invalid_argument("The \"gcp-kms://\" DSN must include a host (use \"default\" for the public Cloud KMS endpoint).")
        })?;
        let credentials = php2rs_compatibility_tools::value::ops::to_string(
            dsn.get_required_option("credentials")?,
        )?;

        let base_uri = if host.as_bytes() == b"default" {
            b"https://cloudkms.googleapis.com/v1/".to_vec()
        } else {
            let mut path = dsn.path.as_bytes();
            if path.is_empty() {
                path = b"/v1";
            }
            while let Some(rest) = path.strip_suffix(b"/") {
                path = rest;
            }
            let port = dsn_options::port_suffix(dsn);
            [b"https://", host.as_bytes(), port.as_bytes(), path, b"/"].concat()
        };
        let client = scoped_client(self.client.as_ref(), Some(&base_uri), &timeouts)?;
        let tokens = ServiceAccountTokenProvider::from_json_file(
            Arc::clone(&client) as _,
            credentials.as_bytes(),
        )?;
        Ok(GoogleCloudKms::new(client, Arc::new(tokens)))
    }
}

impl KmsFactoryInterface for GoogleCloudKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

//! Port of Symfony\Component\KeyManagement\Bridge\AwsKms\AwsKmsFactory.php.
//!
//! `aws-kms://[<accessKeyId>:<secretKey>@]<host>[:<port>]?region=eu-west-1[&session_token=...&scheme=http&timeout=...&max_duration=...]`:
//! the host `default` is the public AWS endpoint of the region. Without
//! keys, the credentials come from the usual AWS places.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aws-key-management AwsKmsFactory.php

use std::sync::Arc;

use php2rs_async_aws_core::exception::Error as AwsError;
use php2rs_async_aws_core::http_client::create_retryable_client;
use php2rs_async_aws_core::{Configuration, SharedHttpClient};
use php2rs_async_aws_kms::KmsClient;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_http_client::Exception;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::http::scoped_client;
use symfony_key_management::{Dsn, KmsInterface, dsn_options};

use crate::AwsKms;

const SCHEME: &str = "aws-kms";

/// `final class AwsKmsFactory implements KmsFactoryInterface`.
#[derive(Default, Clone)]
pub struct AwsKmsFactory {
    client: Option<Arc<dyn ConfigurableClient>>,
}

/// An exception of `AsyncAws` that the factory does not catch.
fn uncaught(error: &AwsError) -> Thrown {
    Thrown::new(error.class(), error.get_message(), error.get_code())
}

/// The options of the configuration that a DSN gives.
fn configuration(dsn: &Dsn) -> Result<PhpArray> {
    let host = dsn.host.as_ref().filter(|host| !host.as_bytes().is_empty());
    let host = host.ok_or_else(|| {
        invalid_argument("The \"aws-kms://\" DSN must include a host (use \"default\" for the public AWS endpoint).")
    })?;
    match (&dsn.user, &dsn.password) {
        (None, Some(_)) => {
            return Err(invalid_argument(
                "The \"aws-kms://\" DSN defines a secret key without an access key id; provide both or neither.",
            ));
        }
        (Some(_), None) => {
            return Err(invalid_argument(
                "The \"aws-kms://\" DSN defines an access key id without a secret key; provide both or neither.",
            ));
        }
        _ => {}
    }
    let region = dsn_options::string(dsn, "region")
        .filter(|region| !region.as_bytes().is_empty())
        .ok_or_else(|| {
            invalid_argument(
                "The \"aws-kms://\" DSN must include a \"region\" option (e.g. \"?region=eu-west-1\").",
            )
        })?;

    let mut options = PhpArray::new();
    options.insert("region", Value::String(region));
    for (name, value) in [
        ("accessKeyId", dsn.user.clone()),
        ("accessKeySecret", dsn.password.clone()),
        ("sessionToken", dsn_options::string(dsn, "session_token")),
    ] {
        if let Some(value) = value {
            options.insert(name, Value::String(value));
        }
    }

    let scheme = dsn_options::string(dsn, "scheme");
    if host.as_bytes() == b"default" {
        if scheme.is_some() {
            return Err(invalid_argument(
                "The \"aws-kms://\" DSN \"scheme\" option is only meaningful with a custom host; the \"default\" host always uses the public AWS endpoint over HTTPS.",
            ));
        }
        return Ok(options);
    }
    let scheme = scheme.unwrap_or_else(|| "https".into());
    if !matches!(scheme.as_bytes(), b"http" | b"https") {
        return Err(invalid_argument(text(&[
            b"The \"aws-kms://\" DSN \"scheme\" option must be either \"http\" or \"https\", \"",
            scheme.as_bytes(),
            b"\" given.",
        ])));
    }
    let port = dsn_options::port_suffix(dsn);
    let endpoint = [scheme.as_bytes(), b"://", host.as_bytes(), port.as_bytes()].concat();
    options.insert("endpoint", Value::string(endpoint));
    Ok(options)
}

impl AwsKmsFactory {
    /// `AwsKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\AwsKms\\AwsKmsFactory";

    /// `new AwsKmsFactory($client)`: `client` is the one that the client of
    /// AWS uses, so that the timeouts, the certificates and the profiler of
    /// the application's client stay; `None` makes a new one.
    pub const fn new(client: Option<Arc<dyn ConfigurableClient>>) -> Self {
        Self { client }
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_kms(&self, dsn: &Dsn) -> Result<AwsKms> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        dsn_options::validate(
            dsn,
            &[
                "region",
                "session_token",
                "scheme",
                "timeout",
                "max_duration",
            ],
        )?;
        let timeouts = dsn_options::timeouts(dsn)?;
        let options = configuration(dsn)?;

        let configuration = Configuration::create(&options).map_err(|e| uncaught(&e))?;
        let client = self.http_client(timeouts)?;
        let client = KmsClient::new(configuration, None, Some(client), None);
        Ok(AwsKms::new(client.map_err(|e| uncaught(&e))?))
    }

    /// `httpClient($timeouts)`.
    fn http_client(&self, mut timeouts: PhpArray) -> Result<SharedHttpClient> {
        let Some(client) = &self.client else {
            let client: SharedHttpClient = scoped_client(None, None, &timeouts)?;
            return create_retryable_client(Some(client), None).map_err(|e| uncaught(&e));
        };
        timeouts.insert("max_redirects", Value::Int(0));
        let client = client
            .with_options_shared(timeouts)
            .map_err(Exception::into_thrown)?;
        Ok(client)
    }
}

impl KmsFactoryInterface for AwsKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

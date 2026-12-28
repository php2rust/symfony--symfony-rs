//! Port of Symfony\Component\Validator\Constraints\NotCompromisedPassword.php
//! and NotCompromisedPasswordValidator.php: a password that the Have I Been
//! Pwned API (or another range endpoint) does not list as leaked.
//!
//! The validator asks the endpoint with the first five characters of the
//! password's upper-case SHA-1 hash and looks for the rest of the hash in the
//! answer, as upstream does. The HTTP client is symfony-http-client's
//! (feature `http-client`; upstream has symfony/http-client in require-dev
//! only). Without the feature, validating a password gives the
//! `LogicException` upstream's constructor gives when the component is
//! missing.
//!
//! A charset other than UTF-8 is converted as `mb_convert_encoding()` does
//! for single-byte charsets: `ISO-8859-1` maps each byte to the code point of
//! the same number, and other names are WHATWG labels (`encoding_rs`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/NotCompromisedPassword.php Constraints/NotCompromisedPasswordValidator.php

#[cfg(feature = "http-client")]
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
#[cfg(feature = "http-client")]
use symfony_http_client::contracts::HttpClientInterface;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The endpoint of the Have I Been Pwned range API; `%s` is the hash prefix.
pub const DEFAULT_API_ENDPOINT: &str = "https://api.pwnedpasswords.com/range/%s";

/// The named arguments of `new NotCompromisedPassword(...)`.
#[derive(Debug, Clone, Default)]
pub struct NotCompromisedPasswordOptions {
    pub message: Option<String>,
    pub threshold: Option<i64>,
    pub skip_on_error: Option<bool>,
    pub common: Common,
}

/// `NotCompromisedPassword`.
#[derive(Debug, Clone, PartialEq)]
pub struct NotCompromisedPassword {
    pub base: ConstraintBase,
    pub message: String,
    /// How many times the password must have leaked to be compromised.
    pub threshold: i64,
    /// Whether an HTTP error makes the password valid.
    pub skip_on_error: bool,
}

impl NotCompromisedPassword {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Constraints\\NotCompromisedPassword";

    pub const COMPROMISED_PASSWORD_ERROR: &'static str = "d9bcdbfe-a9d6-4bfa-a8ff-da5fd93e0f6d";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[(
        Self::COMPROMISED_PASSWORD_ERROR,
        "COMPROMISED_PASSWORD_ERROR",
    )];

    /// `new NotCompromisedPassword(...)`.
    pub fn new(options: NotCompromisedPasswordOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options.message.unwrap_or_else(|| {
                "This password has been leaked in a data breach, it must not be used. Please use another password."
                    .to_owned()
            }),
            threshold: options.threshold.unwrap_or(1),
            skip_on_error: options.skip_on_error.unwrap_or(false),
        }
    }

    /// `new NotCompromisedPassword()`.
    pub fn default_constraint() -> Self {
        Self::new(NotCompromisedPasswordOptions::default())
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("threshold", Value::Int(self.threshold));
        properties.insert("skipOnError", Value::Bool(self.skip_on_error));
        properties
    }
}

impl ClassName for NotCompromisedPassword {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(NotCompromisedPassword {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `mb_convert_encoding($value, 'UTF-8', $charset)` for the charsets this
/// port knows (see the module documentation).
///
/// # Errors
///
/// The `ValueError` PHP gives for a charset it does not know.
pub fn convert_to_utf8(value: &[u8], charset: &str) -> Result<Vec<u8>, Error> {
    let latin1 = ["iso-8859-1", "iso8859-1", "latin1"];
    if latin1.contains(&charset.to_ascii_lowercase().as_str()) {
        return Ok(value
            .iter()
            .map(|&b| char::from(b))
            .collect::<String>()
            .into_bytes());
    }
    let encoding = encoding_rs::Encoding::for_label_no_replacement(charset.as_bytes())
        .ok_or_else(|| {
            Error::php(Thrown::new(
                "ValueError",
                format!(
                    "mb_convert_encoding(): Argument #3 ($from_encoding) contains invalid encoding \"{charset}\""
                ),
                0,
            ))
        })?;
    let (decoded, _) = encoding.decode_without_bom_handling(value);
    Ok(decoded.into_owned().into_bytes())
}

/// `strtoupper(sha1($value))`.
fn sha1_upper(value: &[u8]) -> String {
    use sha1::{Digest, Sha1};

    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    Sha1::digest(value)
        .iter()
        .flat_map(|b| {
            [
                char::from(HEX[usize::from(b >> 4)]),
                char::from(HEX[usize::from(b & 0xf)]),
            ]
        })
        .collect()
}

/// Whether the endpoint's answer lists `hash` (with its first five
/// characters `prefix`) at least `threshold` times: each `SUFFIX:COUNT`
/// line, lines without `:` skipped.
fn is_listed(answer: &[u8], prefix: &str, hash: &str, threshold: i64) -> bool {
    let answer = String::from_utf8_lossy(answer);
    answer.split("\r\n").any(|line| {
        if !line.contains(':') {
            return false;
        }
        let mut parts = line.split(':');
        let suffix = parts.next().unwrap_or_default();
        let count = parts.next().unwrap_or_default();
        format!("{prefix}{suffix}") == hash
            && threshold
                <= php2rs_compatibility_tools::value::numeric::string_to_int(count.as_bytes())
    })
}

/// `NotCompromisedPasswordValidator`.
pub struct NotCompromisedPasswordValidator {
    #[cfg(feature = "http-client")]
    http_client: OnceLock<Arc<dyn HttpClientInterface>>,
    charset: String,
    enabled: bool,
    endpoint: String,
}

impl Default for NotCompromisedPasswordValidator {
    fn default() -> Self {
        Self::with_options("UTF-8", true, None)
    }
}

impl std::fmt::Debug for NotCompromisedPasswordValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotCompromisedPasswordValidator")
            .field("charset", &self.charset)
            .field("enabled", &self.enabled)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl NotCompromisedPasswordValidator {
    /// `new NotCompromisedPasswordValidator(null, $charset, $enabled,
    /// $endpoint)`: the client is `HttpClient::create()`, made on the first
    /// request.
    pub fn with_options(charset: &str, enabled: bool, endpoint: Option<&str>) -> Self {
        Self {
            #[cfg(feature = "http-client")]
            http_client: OnceLock::new(),
            charset: charset.to_owned(),
            enabled,
            endpoint: endpoint.unwrap_or(DEFAULT_API_ENDPOINT).to_owned(),
        }
    }

    /// `new NotCompromisedPasswordValidator($httpClient, $charset,
    /// $enabled, $endpoint)`.
    #[cfg(feature = "http-client")]
    pub fn new(
        http_client: Arc<dyn HttpClientInterface>,
        charset: &str,
        enabled: bool,
        endpoint: Option<&str>,
    ) -> Self {
        let validator = Self::with_options(charset, enabled, endpoint);
        let _ = validator.http_client.set(http_client);
        validator
    }

    /// `$this->httpClient->request('GET', $url, ['headers' => ['Add-Padding'
    /// => 'true']])->getContent()`; `Ok(None)` when the error is skipped.
    #[cfg(feature = "http-client")]
    fn fetch(&self, url: &str, skip_on_error: bool) -> Result<Option<PhpString>, Error> {
        let client = if let Some(client) = self.http_client.get() {
            Arc::clone(client)
        } else {
            let client: Arc<dyn HttpClientInterface> = Arc::new(
                symfony_http_client::http_client::HttpClient::create(PhpArray::new(), 6, 50)
                    .map_err(|e| http_error(&e))?,
            );
            Arc::clone(self.http_client.get_or_init(|| client))
        };
        let mut headers = PhpArray::new();
        headers.insert("Add-Padding", Value::from("true"));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        let result = client
            .request("GET", url.as_bytes(), options)
            .and_then(|response| response.get_content(true));
        match result {
            Ok(content) => Ok(Some(content)),
            Err(e) if e.interface().is_some() => {
                if skip_on_error {
                    Ok(None)
                } else {
                    Err(http_error(&e))
                }
            }
            Err(e) => Err(http_error(&e)),
        }
    }

    #[cfg(not(feature = "http-client"))]
    #[expect(
        clippy::unused_self,
        reason = "the same signature as with the http-client feature"
    )]
    fn fetch(&self, _url: &str, _skip_on_error: bool) -> Result<Option<PhpString>, Error> {
        Err(Error::new(
            Class::Logic,
            "The \"Symfony\\Component\\Validator\\Constraints\\NotCompromisedPasswordValidator\" class requires the \"HttpClient\" component. Try running \"composer require symfony/http-client\".",
        ))
    }
}

/// An exception of symfony/http-client, as this component lets it pass.
#[cfg(feature = "http-client")]
fn http_error(e: &symfony_http_client::exception::Exception) -> Error {
    const CANDIDATES: [&str; 8] = [
        "Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\HttpExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\RedirectionExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\ClientExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\ServerExceptionInterface",
        "Symfony\\Contracts\\HttpClient\\Exception\\TimeoutExceptionInterface",
    ];
    let thrown = Thrown::new(e.class(), e.message().clone(), e.code());
    let message = thrown.message.to_string_lossy().into_owned();
    let instance_of = CANDIDATES
        .iter()
        .filter(|class| e.is_a(class))
        .map(|class| (*class).to_owned())
        .collect();
    Error::new(Class::Foreign(Box::new(thrown), instance_of), message)
}

impl ConstraintValidatorInterface for NotCompromisedPasswordValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<NotCompromisedPassword>(constraint)?;

        if !self.enabled {
            return Ok(());
        }

        if !value.is_null() && !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        if value.is_empty() {
            return Ok(());
        }

        let value = if self.charset == "UTF-8" {
            value.as_bytes().to_vec()
        } else {
            convert_to_utf8(value.as_bytes(), &self.charset)?
        };

        let hash = sha1_upper(&value);
        let hash_prefix = &hash[..5];
        let url = self.endpoint.replacen("%s", hash_prefix, 1);

        let Some(result) = self.fetch(&url, constraint.skip_on_error)? else {
            return Ok(());
        };

        if is_listed(result.as_bytes(), hash_prefix, &hash, constraint.threshold) {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(NotCompromisedPassword::COMPROMISED_PASSWORD_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}

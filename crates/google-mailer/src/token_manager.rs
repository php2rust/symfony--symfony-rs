//! Port of Symfony\Component\Mailer\Bridge\Google\TokenManager.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-mailer TokenManager.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::numeric::is_numeric;
use php2rs_compatibility_tools::value::{PhpArray, Value, base64, json};
use rsa::PrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::signature::{RandomizedSigner as _, SignatureEncoding as _};
use symfony_clock::DatePoint;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{at, text};

/// `TOKEN_ENDPOINT`.
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";

/// `GMAIL_SEND_SCOPE`.
const GMAIL_SEND_SCOPE: &str = "https://www.googleapis.com/auth/gmail.send";

/// `final class TokenManager`: the `OAuth2` access token of a Google service
/// account that acts as a user (domain-wide delegation).
pub struct TokenManager {
    service_account_email: String,
    private_key: Vec<u8>,
    user_email: String,
    client: SharedHttpClient,
    /// `$token` and `$tokenExpires`.
    token: Mutex<Option<(String, DatePoint)>>,
}

impl fmt::Debug for TokenManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $privateKey
        f.debug_struct("TokenManager")
            .field("service_account_email", &self.service_account_email)
            .field("user_email", &self.user_email)
            .finish_non_exhaustive()
    }
}

/// `new DatePoint($modifier)`.
fn date_point(modifier: &str) -> Result<DatePoint> {
    symfony_clock::now(modifier).map_err(|e| Error::from_throwable(Box::new(e)))
}

impl TokenManager {
    /// `new TokenManager($serviceAccountEmail, $privateKey, $userEmail,
    /// $client)`: the key is an RSA key in PEM format, and `$userEmail` the
    /// user to act as.
    #[must_use]
    pub fn new(
        service_account_email: impl Into<String>,
        private_key: impl Into<Vec<u8>>,
        user_email: impl Into<String>,
        client: SharedHttpClient,
    ) -> Self {
        Self {
            service_account_email: service_account_email.into(),
            private_key: private_key.into(),
            user_email: user_email.into(),
            client,
            token: Mutex::new(None),
        }
    }

    /// `getToken()`: the token of the last request until one minute before
    /// it expires, to absorb clock skew and request latency.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of a bad private key, and the
    /// `HttpTransportException` of a server that gives no token.
    pub fn get_token(&self) -> Result<String> {
        let mut current = self.token.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((token, expires)) = &*current
            && *expires > date_point("+60 seconds")?
        {
            return Ok(token.clone());
        }

        let mut body = PhpArray::new();
        body.insert(
            "grant_type",
            Value::from("urn:ietf:params:oauth:grant-type:jwt-bearer"),
        );
        body.insert("assertion", Value::from(self.create_jwt()?));
        let mut options = PhpArray::new();
        options.insert("body", Value::Array(body));

        let response = self
            .client
            .request("POST", TOKEN_ENDPOINT.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the Google OAuth2 server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let content = response
                .get_content(false)
                .map_err(|e| Error::from_throwable(Box::new(e)))?;
            return Err(Error::http_transport(
                format!(
                    "Unable to authenticate with Google: {} (code {status_code}).",
                    content.to_string_lossy()
                ),
                response,
            ));
        }

        let token_data = response
            .to_array(true)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let expires_in = at(&token_data, "expires_in");
        let numeric = match expires_in {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(expires_in) => is_numeric(expires_in.as_bytes()),
            _ => false,
        };
        let access_token = at(&token_data, "access_token");
        if !matches!(access_token, Value::String(_)) || !numeric {
            return Err(Error::http_transport(
                "The Google OAuth2 server response misses the \"access_token\" or \"expires_in\" key.",
                response,
            ));
        }

        let token = text(access_token);
        *current = Some((
            token.clone(),
            date_point(&format!("+{} seconds", text(expires_in)))?,
        ));

        Ok(token)
    }

    /// `createJwt()`.
    fn create_jwt(&self) -> Result<String> {
        let now = date_point("now")?.get_timestamp();

        let mut header = PhpArray::new();
        header.insert("alg", Value::from("RS256"));
        header.insert("typ", Value::from("JWT"));

        let mut claims = PhpArray::new();
        claims.insert("iss", Value::from(self.service_account_email.as_str()));
        claims.insert("sub", Value::from(self.user_email.as_str()));
        claims.insert("scope", Value::from(GMAIL_SEND_SCOPE));
        claims.insert("aud", Value::from(TOKEN_ENDPOINT));
        claims.insert("iat", Value::Int(now));
        claims.insert("exp", Value::Int(now + 3600));

        let signature_input = format!("{}.{}", encoded(header), encoded(claims));
        let signature = self.sign(signature_input.as_bytes())?;

        Ok(format!(
            "{signature_input}.{}",
            base64_url_encode(&signature)
        ))
    }

    /// `sign($data)`: RSASSA-PKCS1-v1_5 with SHA-256.
    fn sign(&self, data: &[u8]) -> Result<Vec<u8>> {
        let key = std::str::from_utf8(&self.private_key)
            .ok()
            .and_then(|pem| {
                PrivateKey::from_pkcs8_pem(pem)
                    .ok()
                    .or_else(|| PrivateKey::from_pkcs1_pem(pem).ok())
            })
            .ok_or_else(|| {
                Error::invalid_argument(
                    "Invalid private key provided for Google service account authentication.",
                )
            })?;

        // the random numbers only blind the private key operation
        rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key)
            .try_sign_with_rng(&mut getrandom::SysRng, data)
            .map(|signature| signature.to_vec())
            .map_err(|_| {
                Error::invalid_argument(
                    "Failed to sign JWT for Google service account authentication.",
                )
            })
    }
}

/// `$this->base64UrlEncode(json_encode($data))`.
fn encoded(data: PhpArray) -> String {
    let encoded = json::encode(&Value::Array(data), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default();
    base64_url_encode(encoded.as_bytes())
}

/// `base64UrlEncode($data)`.
pub(crate) fn base64_url_encode(data: &[u8]) -> String {
    base64::encode(data)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

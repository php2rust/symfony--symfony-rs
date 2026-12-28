//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\ServiceAccountTokenProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-cloud-key-management ServiceAccountTokenProvider.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::{
    PhpArray, PhpObject, PhpString, Thrown, Value, clock, json,
};
use rsa::PrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::pkcs8::{DecodePrivateKey as _, PrivateKeyInfoRef, SecretDocument};
use rsa::signature::{RandomizedSigner as _, SignatureEncoding as _};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::base64_url_safe;
use symfony_key_management::exception::{
    Result, invalid_argument, invalid_argument_from, runtime, text,
};
use symfony_key_management::http::{
    CachedToken, TokenProviderInterface, TokenRequest, at, string_at,
};
use symfony_key_management::key_material::{KeyMaterial, not_serializable};

const GRANT_TYPE: &[u8] = b"urn:ietf:params:oauth:grant-type:jwt-bearer";
/// The claim `iat` is this far in the past, so that a clock that is a
/// little ahead of the one of Google makes no assertion of the future.
const IAT_CLOCK_SKEW_SECONDS: i64 = 10;
/// Google refuses an assertion that is valid for more than one hour.
const ASSERTION_LIFETIME_SECONDS: i64 = 3600;

/// `final class ServiceAccountTokenProvider`: signs a JWT with the RSA key
/// of a service account (RS256) and exchanges it for an access token. The
/// token is kept until 60 seconds before it expires.
pub struct ServiceAccountTokenProvider {
    client: Arc<dyn HttpClientInterface>,
    client_email: PhpString,
    private_key: KeyMaterial,
    token_uri: PhpString,
    scope: PhpString,
    token: CachedToken,
}

impl fmt::Debug for ServiceAccountTokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceAccountTokenProvider")
            .field("client_email", &self.client_email)
            .field("token_uri", &self.token_uri)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

impl ServiceAccountTokenProvider {
    /// `ServiceAccountTokenProvider::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\GoogleCloudKms\\ServiceAccountTokenProvider";

    /// `new ServiceAccountTokenProvider($client, $clientEmail, $privateKeyPem)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        client_email: impl Into<PhpString>,
        private_key_pem: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            client,
            client_email: client_email.into(),
            private_key: KeyMaterial::new(private_key_pem.into()),
            token_uri: PhpString::from("https://oauth2.googleapis.com/token"),
            scope: PhpString::from("https://www.googleapis.com/auth/cloudkms"),
            token: CachedToken::default(),
        }
    }

    /// `$tokenUri`.
    #[must_use]
    pub fn with_token_uri(mut self, token_uri: impl Into<PhpString>) -> Self {
        self.token_uri = token_uri.into();
        self
    }

    /// `$scope`.
    #[must_use]
    pub fn with_scope(mut self, scope: impl Into<PhpString>) -> Self {
        self.scope = scope.into();
        self
    }

    /// `ServiceAccountTokenProvider::fromJsonFile($client, $path)`: the
    /// JSON key file that the console of Google Cloud gives.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a file that cannot be read, and what
    /// [`Self::from_json_string`] throws.
    pub fn from_json_file(client: Arc<dyn HttpClientInterface>, path: &[u8]) -> Result<Self> {
        let contents = to_path(path).and_then(|file| std::fs::read(file).ok());
        let contents = contents.ok_or_else(|| {
            invalid_argument(text(&[
                b"Cannot read service-account JSON file \"",
                path,
                b"\".",
            ]))
        })?;
        Self::from_json_string(client, &contents)
    }

    /// `ServiceAccountTokenProvider::fromJsonString($client, $json)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a text that is not JSON or has not
    /// the needed fields.
    pub fn from_json_string(client: Arc<dyn HttpClientInterface>, json: &[u8]) -> Result<Self> {
        let payload = json::decode_assoc(json, 512, false).map_err(|e| {
            invalid_argument_from(
                "Service-account JSON is not valid JSON.",
                Thrown::new("JsonException", e.to_string(), 0),
            )
        })?;
        let payload = payload
            .as_array()
            .ok_or_else(|| invalid_argument("Service-account JSON must decode to an object."))?;
        let required = |name: &str| {
            string_at(payload, name)
                .filter(|value| !value.as_bytes().is_empty())
                .ok_or_else(|| {
                    invalid_argument(format!(
                        "Service-account JSON is missing the \"{name}\" field."
                    ))
                })
        };
        let client_email = required("client_email")?.clone();
        let private_key = required("private_key")?.as_bytes().to_vec();
        let provider = Self::new(client, client_email, private_key);

        let Some(token_uri) = at(payload, &["token_uri"]) else {
            return Ok(provider);
        };
        let token_uri = token_uri.to_php_string().ok_or_else(|| {
            let given = token_uri.debug_type();
            let message = format!(
                "{}::__construct(): Argument #4 ($tokenUri) must be of type string, {given} given",
                Self::CLASS
            );
            Thrown::new("TypeError", message, 0)
        })?;
        Ok(provider.with_token_uri(token_uri))
    }

    /// `buildAssertion($now)`.
    fn build_assertion(&self, now: i64) -> Result<String> {
        let mut header = PhpArray::new();
        header.insert("alg", Value::from("RS256"));
        header.insert("typ", Value::from("JWT"));
        let issued_at = now - IAT_CLOCK_SKEW_SECONDS;
        let mut claims = PhpArray::new();
        claims.insert("iss", Value::String(self.client_email.clone()));
        claims.insert("scope", Value::String(self.scope.clone()));
        claims.insert("aud", Value::String(self.token_uri.clone()));
        claims.insert("iat", Value::Int(issued_at));
        claims.insert("exp", Value::Int(issued_at + ASSERTION_LIFETIME_SECONDS));

        let input = format!("{}.{}", encoded(header)?, encoded(claims)?);
        let signature = self.sign(input.as_bytes())?;
        Ok(format!("{input}.{}", base64_url_safe::encode(&signature)))
    }

    /// `openssl_sign($data, $signature, $key, \OPENSSL_ALGO_SHA256)`.
    fn sign(&self, data: &[u8]) -> Result<Vec<u8>> {
        let material = self.private_key.get();
        let pem = material
            .as_ref()
            .and_then(|pem| std::str::from_utf8(pem).ok())
            .unwrap_or_default();
        let key = PrivateKey::from_pkcs8_pem(pem)
            .ok()
            .or_else(|| PrivateKey::from_pkcs1_pem(pem).ok())
            .ok_or_else(|| {
                invalid_argument(if is_other_key(pem) {
                    "The service-account private key must be an RSA private key."
                } else {
                    "The service-account private key is not a valid PEM-encoded RSA key."
                })
            })?;

        // the random numbers only blind the private key operation
        rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key)
            .try_sign_with_rng(&mut getrandom::SysRng, data)
            .map(|signature| signature.to_vec())
            .map_err(|e| runtime(format!("Failed to RS256-sign the JWT assertion: {e}")))
    }
}

/// `json_encode($data, \JSON_THROW_ON_ERROR)`, in the alphabet of a JWT.
fn encoded(data: PhpArray) -> Result<String> {
    let encoded = json::encode(&Value::Array(data), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json);
    let encoded = encoded.ok_or_else(|| {
        let message = "Malformed UTF-8 characters, possibly incorrectly encoded";
        Thrown::new("JsonException", message, 5)
    })?;
    Ok(base64_url_safe::encode(encoded.as_bytes()))
}

/// If the text is a private key of another type.
fn is_other_key(pem: &str) -> bool {
    let Ok((label, document)) = SecretDocument::from_pem(pem) else {
        return false;
    };
    label == "EC PRIVATE KEY"
        || PrivateKeyInfoRef::try_from(document.as_bytes())
            .is_ok_and(|info| info.algorithm.oid != rsa::pkcs1::ALGORITHM_OID)
}

impl TokenProviderInterface for ServiceAccountTokenProvider {
    fn get_token(&self) -> Result<PhpString> {
        if let Some(token) = self.token.get() {
            return Ok(token);
        }
        let now = clock::time();
        let assertion = self.build_assertion(now)?;
        let request = TokenRequest {
            service: "Google",
            url: self.token_uri.as_bytes(),
        };
        request.send(
            &*self.client,
            &[
                ("grant_type", GRANT_TYPE),
                ("assertion", assertion.as_bytes()),
            ],
            &self.token,
            || now,
        )
    }

    fn invalidate_token(&self, token: &[u8]) {
        self.token.invalidate(token);
    }
}

/// The PHP view of the provider: it shows neither the private key nor the
/// access token.
impl PhpObject for ServiceAccountTokenProvider {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("clientEmail", Value::String(self.client_email.clone()));
        properties.insert("tokenUri", Value::String(self.token_uri.clone()));
        properties.insert("scope", Value::String(self.scope.clone()));
        properties
    }

    fn serialize_exception(&self) -> Option<Thrown> {
        Some(not_serializable(Self::CLASS))
    }
}

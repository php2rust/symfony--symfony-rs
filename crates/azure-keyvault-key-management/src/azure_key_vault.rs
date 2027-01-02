//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\AzureKeyVault.php.
//!
//! The algorithms:
//!
//! - RSA keys: `RSA-OAEP-256` (the default), for small payloads. RSA has no
//!   associated data (AAD), so an AAD that is not empty is refused.
//! - AES keys (Managed HSM, Key Vault Premium): `A128GCM`, `A192GCM` and
//!   `A256GCM` accept an AAD. `A128KW`, `A192KW` and `A256KW` only wrap data
//!   keys, without an AAD.
//!
//! A key id is `<name>` or `<name>/<version>`. A write without a version uses
//! the newest one. The key id of a ciphertext always has the version, so
//! that older data stays readable after a rotation.
//!
//! Azure cannot generate a data key: the port draws it and has it wrapped.
//!
//! A decryption that gives HTTP 400 or 404 is a
//! `DecryptionFailedException` that does not say why. A 401 replaces the
//! token once. Other errors keep their message, for the operator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-keyvault-key-management AzureKeyVault.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{parse_url, rawurlencode};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{
    Result, decryption_failed, invalid_argument, key_not_found, runtime, text,
    unsupported_operation,
};
use symfony_key_management::http::{
    TokenProviderInterface, at, read, request_failed, send, send_with_token, string_at,
};
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface,
    EncrypterInterface, KmsInterface, base64_url_safe,
};

const RSA: &str = "RSA-OAEP-256";
const AEAD_ALGORITHMS: [&str; 3] = ["A128GCM", "A192GCM", "A256GCM"];
pub(crate) const ENCRYPT_ALGORITHMS: [&str; 4] = [RSA, "A128GCM", "A192GCM", "A256GCM"];
pub(crate) const WRAP_ALGORITHMS: [&str; 7] = [
    RSA, "A128GCM", "A192GCM", "A256GCM", "A128KW", "A192KW", "A256KW",
];
const UNREACHABLE: &str = "Failed to reach Azure Key Vault.";
const FAILED: &str = "Azure Key Vault request failed";

/// `final class AzureKeyVault`: the master key never leaves the vault.
pub struct AzureKeyVault {
    client: Arc<dyn HttpClientInterface>,
    tokens: Arc<dyn TokenProviderInterface>,
    encrypt_algorithm: String,
    wrap_algorithm: String,
    api_version: PhpString,
}

impl fmt::Debug for AzureKeyVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AzureKeyVault")
            .field("encrypt_algorithm", &self.encrypt_algorithm)
            .field("wrap_algorithm", &self.wrap_algorithm)
            .field("api_version", &self.api_version)
            .finish_non_exhaustive()
    }
}

fn is_aead(algorithm: &str) -> bool {
    AEAD_ALGORITHMS.contains(&algorithm)
}

/// `validateAlgorithm($algorithm, $supported, $operation)`.
fn validate_algorithm(algorithm: &str, supported: &[&str], operation: &str) -> Result<()> {
    if supported.contains(&algorithm) {
        return Ok(());
    }
    Err(invalid_argument(format!(
        "The \"{operation}\" algorithm must be one of \"{}\", \"{algorithm}\" given.",
        supported.join("\", \"")
    )))
}

/// The name and the version of a key id, `None` when it is not
/// `<name>` or `<name>/<version>`.
fn split_key_id(key_id: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    let mut segments = key_id.split(|byte| *byte == b'/');
    let name = segments.next()?;
    let version = segments.next();
    let is_segment = |segment: &[u8]| {
        (1..=127).contains(&segment.len())
            && segment
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
    };
    (segments.next().is_none() && is_segment(name) && version.is_none_or(is_segment))
        .then_some((name, version))
}

/// `resolvedKeyId($data, $requestedKeyId)`: the key id for a ciphertext,
/// with the version that Azure used.
///
/// Azure gives the version in `kid`. A request that named a version needs
/// nothing from it, so an unusable `kid` is no error there.
fn resolved_key_id(data: &PhpArray, requested: &[u8]) -> Result<PhpString> {
    let (requested_name, requested_version) = match requested.iter().position(|b| *b == b'/') {
        Some(slash) => (&requested[..slash], Some(&requested[slash + 1..])),
        None => (requested, None),
    };
    let path = string_at(data, "kid")
        .and_then(|kid| parse_url(kid.as_bytes()))
        .and_then(|url| url.path);
    let key_id = path.as_deref().and_then(|path| {
        path.get(..6)
            .filter(|prefix| prefix.eq_ignore_ascii_case(b"/keys/"))
            .map(|_| &path[6..])
    });

    let Some((name, Some(version))) = key_id.and_then(split_key_id) else {
        if requested_version.is_some() {
            return Ok(PhpString::from(requested));
        }
        return Err(runtime(
            "Azure Key Vault did not report the version of the key it used.",
        ));
    };
    if !name.eq_ignore_ascii_case(requested_name)
        || requested_version.is_some_and(|requested| !version.eq_ignore_ascii_case(requested))
    {
        return Err(runtime(
            "Azure Key Vault returned an unexpected key identifier.",
        ));
    }
    if requested_version.is_some() {
        return Ok(PhpString::from(requested));
    }
    Ok(text(&[requested_name, b"/", version]))
}

/// `buildDecryptBody($blob, $aad, $supported)`: the body for a decryption
/// with the algorithm that the blob names.
fn decrypt_body(blob: &[u8], aad: &[u8], supported: &[&str]) -> Result<PhpArray> {
    let mut parts = blob.splitn(5, |byte| *byte == b'.');
    let algorithm = parts.next().unwrap_or_default();
    let algorithm = supported
        .iter()
        .find(|supported| supported.as_bytes() == algorithm)
        .ok_or_else(|| decryption_failed(None))?;
    let parts: Vec<&[u8]> = parts.collect();

    let mut body = PhpArray::new();
    body.insert("alg", Value::from(*algorithm));
    if is_aead(algorithm) {
        let [iv @ [_, ..], tag @ [_, ..], value] = parts[..] else {
            return Err(decryption_failed(None));
        };
        body.insert("iv", Value::string(iv));
        body.insert("tag", Value::string(tag));
        body.insert("value", Value::string(value));
        if !aad.is_empty() {
            body.insert("aad", Value::from(base64_url_safe::encode(aad)));
        }
        return Ok(body);
    }

    let [value @ [_, ..]] = parts[..] else {
        return Err(decryption_failed(None));
    };
    if !aad.is_empty() {
        return Err(aad_not_supported(algorithm));
    }
    body.insert("value", Value::string(value));
    Ok(body)
}

fn aad_not_supported(algorithm: &str) -> php2rs_compatibility_tools::value::Thrown {
    unsupported_operation(format!(
        "Algorithm \"{algorithm}\" cannot enforce AAD; configure an AEAD algorithm (A128GCM, A192GCM, A256GCM) to use AAD with Azure Key Vault."
    ))
}

/// The words of the messages that an encryption and a wrapping do not
/// share.
struct Write<'a> {
    operation: &'static str,
    algorithm: &'a str,
    malformed_aead: &'static str,
    empty: &'static str,
}

impl AzureKeyVault {
    /// `AzureKeyVault::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\AzureKeyVault\\AzureKeyVault";

    /// `new AzureKeyVault($client, $tokens)`: `client` is scoped to the URL
    /// of the vault or the Managed HSM, and `tokens` gives a token for its
    /// audience.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        tokens: Arc<dyn TokenProviderInterface>,
    ) -> Self {
        Self {
            client,
            tokens,
            encrypt_algorithm: RSA.to_owned(),
            wrap_algorithm: RSA.to_owned(),
            api_version: PhpString::from("7.4"),
        }
    }

    /// `$encryptAlgorithm` and `$wrapAlgorithm`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an algorithm that is not supported.
    pub fn with_algorithms(
        mut self,
        encrypt_algorithm: &str,
        wrap_algorithm: &str,
    ) -> Result<Self> {
        validate_algorithm(encrypt_algorithm, &ENCRYPT_ALGORITHMS, "encryption")?;
        validate_algorithm(wrap_algorithm, &WRAP_ALGORITHMS, "wrapping")?;
        encrypt_algorithm.clone_into(&mut self.encrypt_algorithm);
        wrap_algorithm.clone_into(&mut self.wrap_algorithm);
        Ok(self)
    }

    /// `$apiVersion`.
    #[must_use]
    pub fn with_api_version(mut self, api_version: impl Into<PhpString>) -> Self {
        self.api_version = api_version.into();
        self
    }

    /// The HTTP client.
    pub fn client(&self) -> &dyn HttpClientInterface {
        &*self.client
    }

    /// `keyPath($keyId, $operation)`.
    fn key_path(&self, key_id: &[u8], operation: &str) -> Result<Vec<u8>> {
        if split_key_id(key_id).is_none() {
            return Err(invalid_argument(text(&[
                b"Azure Key Vault key id \"",
                key_id,
                b"\" must be either \"<name>\" or \"<name>/<version>\".",
            ])));
        }
        // the characters of a key id need no encoding
        Ok([
            b"keys/",
            key_id,
            b"/",
            operation.as_bytes(),
            b"?api-version=",
            &rawurlencode(self.api_version.as_bytes()),
        ]
        .concat())
    }

    /// `encrypt()` and `wrapDataKey()`, after the check of the AAD.
    fn write(
        &self,
        write: &Write<'_>,
        key_id: &[u8],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Ciphertext> {
        let algorithm = write.algorithm;
        let mut body = PhpArray::new();
        body.insert("alg", Value::from(algorithm));
        body.insert("value", Value::from(base64_url_safe::encode(plaintext)));
        if !aad.is_empty() {
            body.insert("aad", Value::from(base64_url_safe::encode(aad)));
        }
        let path = self.key_path(key_id, write.operation)?;
        let data = self.request(&path, &body, key_id, false)?;

        let value = value_of(&data)?.as_bytes();
        let blob = if is_aead(algorithm) {
            let part = |name| {
                string_at(&data, name)
                    .map(PhpString::as_bytes)
                    .filter(|part| !part.is_empty())
                    .ok_or_else(|| runtime(write.malformed_aead))
            };
            let (iv, tag) = (part("iv")?, part("tag")?);
            text(&[algorithm.as_bytes(), b".", iv, b".", tag, b".", value])
        } else if value.is_empty() {
            return Err(runtime(write.empty));
        } else {
            text(&[algorithm.as_bytes(), b".", value])
        };
        Ok(Ciphertext::new(blob, resolved_key_id(&data, key_id)?))
    }

    /// `decrypt()` and `unwrapDataKey()`.
    fn read(
        &self,
        operation: &str,
        supported: &[&str],
        ciphertext: &Ciphertext,
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        let key_id = ciphertext.key_id.as_bytes();
        if split_key_id(key_id).is_none() {
            return Err(decryption_failed(None));
        }
        let body = decrypt_body(ciphertext.blob.as_bytes(), aad, supported)?;
        let path = self.key_path(key_id, operation)?;
        let data = self.request(&path, &body, key_id, true)?;
        base64_url_safe::decode(value_of(&data)?.as_bytes())
            .ok_or_else(|| runtime("Azure Key Vault returned a non-base64url plaintext."))
    }

    /// `request('POST', $path, $body, $keyId, …)`.
    fn request(
        &self,
        path: &[u8],
        body: &PhpArray,
        key_id: &[u8],
        is_decryption: bool,
    ) -> Result<PhpArray> {
        let send = |token: &[u8]| {
            let mut headers = PhpArray::new();
            let authorization = [b"Bearer ", token].concat();
            headers.insert("Authorization", Value::string(authorization));
            headers.insert("Content-Type", Value::from("application/json"));
            let mut options = PhpArray::new();
            options.insert("headers", Value::Array(headers));
            options.insert("json", Value::Array(body.clone()));
            send(&*self.client, "POST", path, options, UNREACHABLE)
        };
        let (response, status) = send_with_token(&*self.tokens, UNREACHABLE, send, |_, status| {
            Ok(status == 401)
        })?;

        if is_decryption && matches!(status, 400 | 404) {
            return Err(decryption_failed(None));
        }
        if status == 404 {
            return Err(key_not_found(key_id, None));
        }
        let answer = (&response, status);
        if status >= 300 {
            let payload = read(answer, false, FAILED, FAILED)?;
            let reason = at(&payload, &["error", "message"])
                .or_else(|| at(&payload, &["error", "code"]))
                .and_then(Value::as_string);
            return Err(request_failed(
                FAILED,
                status,
                reason.map(PhpString::as_bytes),
            ));
        }
        read(
            answer,
            true,
            "Azure Key Vault returned a non-JSON response",
            "Failed to read the Azure Key Vault response",
        )
    }
}

fn value_of(data: &PhpArray) -> Result<&PhpString> {
    string_at(data, "value").ok_or_else(|| {
        runtime("Azure Key Vault returned a malformed response (missing \"value\").")
    })
}

impl EncrypterInterface for AzureKeyVault {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let algorithm = &*self.encrypt_algorithm;
        if !aad.is_empty() && !is_aead(algorithm) {
            return Err(aad_not_supported(algorithm));
        }
        let write = Write {
            operation: "encrypt",
            algorithm,
            malformed_aead: "Azure Key Vault returned a malformed AEAD response (missing \"iv\"/\"tag\").",
            empty: "Azure Key Vault returned an empty ciphertext.",
        };
        self.write(&write, key_id, plaintext, aad)
    }
}

impl DecrypterInterface for AzureKeyVault {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.read("decrypt", &ENCRYPT_ALGORITHMS, ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for AzureKeyVault {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        let Some(size) = usize::try_from(length).ok().filter(|size| *size >= 16) else {
            return Err(invalid_argument(format!(
                "Data key length must be at least 16 bytes, {length} given."
            )));
        };
        let plaintext = random_bytes(size)?;
        let wrapped = self.wrap_data_key(key_id, &plaintext, aad)?;
        Ok(DataKey::new(plaintext, wrapped))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let algorithm = &*self.wrap_algorithm;
        if !aad.is_empty() && !is_aead(algorithm) {
            return Err(unsupported_operation(format!(
                "Wrap algorithm \"{algorithm}\" cannot enforce AAD; configure an AEAD wrap algorithm to use AAD with Azure Key Vault."
            )));
        }
        let write = Write {
            operation: "wrapkey",
            algorithm,
            malformed_aead: "Azure Key Vault returned a malformed AEAD wrap response (missing \"iv\"/\"tag\").",
            empty: "Azure Key Vault returned an empty wrapped data key.",
        };
        self.write(&write, key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        let plaintext = self.read("unwrapkey", &WRAP_ALGORITHMS, wrapped, aad)?;
        Ok(DataKey::new(plaintext, wrapped.clone()))
    }
}

impl KmsInterface for AzureKeyVault {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

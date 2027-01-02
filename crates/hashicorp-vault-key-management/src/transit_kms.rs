//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\TransitKms.php.
//!
//! The associated data (AAD) becomes Vault's `context`, with a prefix.
//! Vault uses the context only for a key that was made with
//! `derived=true` and ignores it for another one, so an AAD that is not
//! empty is refused for such a key.
//!
//! A decryption that gives HTTP 400 or 404 is a
//! `DecryptionFailedException` that does not say why. Other errors keep
//! their message, for the operator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/hashicorp-vault-key-management TransitKms.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use symfony_http_client::{HttpClientInterface, Response};
use symfony_key_management::exception::{
    Result, decryption_failed, invalid_argument, key_not_found, runtime, text,
    unsupported_operation,
};
use symfony_key_management::http::{
    TokenProviderInterface, at, read, request_failed, send, send_with_token, string_at,
};
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface,
    EncrypterInterface, KmsInterface,
};

const CONTEXT_PREFIX: &[u8] = b"symfony/key-management/hashicorp-vault/transit/v1\0";
const UNREACHABLE: &str = "Failed to reach Vault.";
const FAILED: &str = "Vault request failed";

/// `final class TransitKms`: the master key never leaves Vault.
pub struct TransitKms {
    client: Arc<dyn HttpClientInterface>,
    tokens: Arc<dyn TokenProviderInterface>,
    mount_point: PhpString,
    namespace: Option<PhpString>,
    /// If a key was made with `derived=true`, for each key that was read.
    is_derived: Mutex<HashMap<Vec<u8>, bool>>,
}

impl fmt::Debug for TransitKms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransitKms")
            .field("mount_point", &self.mount_point)
            .field("namespace", &self.namespace)
            .finish_non_exhaustive()
    }
}

/// `encodePath($path)`: the slashes of a nested mount point stay.
pub(crate) fn encode_path(path: &[u8]) -> Vec<u8> {
    let segments: Vec<Vec<u8>> = path.split(|byte| *byte == b'/').map(rawurlencode).collect();
    segments.join(&b'/')
}

/// The strings of `errors` in an answer of Vault, joined; `None` for none.
pub(crate) fn join_strings(payload: &PhpArray) -> Option<Vec<u8>> {
    let errors = at(payload, &["errors"])?.as_array()?;
    let errors: Vec<&[u8]> = errors
        .values()
        .filter_map(Value::as_string)
        .map(PhpString::as_bytes)
        .collect();
    let message = errors.join(&b"; "[..]);
    (!matches!(&*message, b"" | b"0")).then_some(message)
}

/// `isInvalidToken($errors)`: the answer to an expired or revoked token. A
/// new token would not help with another 403, such as a policy that does
/// not permit the operation.
fn is_invalid_token(payload: &PhpArray) -> bool {
    const INVALID: &[u8] = b"invalid token";
    let errors = at(payload, &["errors"]).and_then(Value::as_array);
    errors.is_some_and(|errors| {
        errors.values().filter_map(Value::as_string).any(|error| {
            error
                .as_bytes()
                .windows(INVALID.len())
                .any(|part| part == INVALID)
        })
    })
}

/// `base64_decode($data['plaintext'], true)`.
fn decode_plaintext(plaintext: &PhpString) -> Result<Vec<u8>> {
    base64::decode_strict(plaintext.as_bytes())
        .ok_or_else(|| runtime("Vault returned a non-base64 plaintext."))
}

impl TransitKms {
    /// `TransitKms::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\HashiCorpVault\\TransitKms";

    /// `new TransitKms($client, $tokens)`: `client` is scoped to the URL
    /// of Vault (`https://vault.example.com:8200/v1/`).
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        tokens: Arc<dyn TokenProviderInterface>,
    ) -> Self {
        Self {
            client,
            tokens,
            mount_point: PhpString::from("transit"),
            namespace: None,
            is_derived: Mutex::default(),
        }
    }

    /// `$mountPoint`: where the engine is enabled.
    #[must_use]
    pub fn with_mount_point(mut self, mount_point: impl Into<PhpString>) -> Self {
        self.mount_point = mount_point.into();
        self
    }

    /// `$namespace`.
    #[must_use]
    pub fn with_namespace(mut self, namespace: Option<PhpString>) -> Self {
        self.namespace = namespace;
        self
    }

    /// The HTTP client.
    pub fn client(&self) -> &dyn HttpClientInterface {
        &*self.client
    }

    /// `contextFor($keyId, $aad, $treatClientErrorAsDecryptionFailure)`,
    /// in base64. It is never empty, because a derived key needs one.
    fn context(&self, key_id: &[u8], aad: &[u8], is_decryption: bool) -> Result<Value> {
        if !aad.is_empty() {
            self.assert_aad_is_enforceable(key_id, is_decryption)?;
        }
        Ok(Value::from(base64::encode(&[CONTEXT_PREFIX, aad].concat())))
    }

    /// `assertAadIsEnforceable(…)`: the configuration of a key is read
    /// once.
    fn assert_aad_is_enforceable(&self, key_id: &[u8], is_decryption: bool) -> Result<()> {
        let lock = || {
            self.is_derived
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        let known = lock().get(key_id).copied();
        let is_derived = if let Some(is_derived) = known {
            is_derived
        } else {
            let key = self.request("GET", "keys", None, key_id, is_decryption)?;
            let is_derived = matches!(at(&key, &["derived"]), Some(Value::Bool(true)));
            lock().insert(key_id.to_vec(), is_derived);
            is_derived
        };
        if is_derived {
            return Ok(());
        }
        Err(unsupported_operation(text(&[
            b"Vault Transit silently ignores the context parameter on non-derived keys, so AAD cannot be enforced for key \"",
            key_id,
            b"\"; recreate the key with \"derived=true\" or pass an empty AAD.",
        ])))
    }

    /// `request(…)`: the field `data` of the answer.
    fn request(
        &self,
        method: &str,
        operation: &str,
        body: Option<&PhpArray>,
        key_id: &[u8],
        is_decryption: bool,
    ) -> Result<PhpArray> {
        let url = [
            &*encode_path(self.mount_point.as_bytes()),
            b"/",
            operation.as_bytes(),
            b"/",
            &rawurlencode(key_id),
        ]
        .concat();
        let send = |token: &[u8]| {
            let mut headers = PhpArray::new();
            headers.insert("X-Vault-Token", Value::string(token));
            if let Some(namespace) = &self.namespace {
                headers.insert("X-Vault-Namespace", Value::String(namespace.clone()));
            }
            let mut options = PhpArray::new();
            options.insert("headers", Value::Array(headers));
            if let Some(body) = body {
                options.insert("json", Value::Array(body.clone()));
            }
            send(&*self.client, method, &url, options, UNREACHABLE)
        };
        // The errors of a 403 are read once: they tell whether the token is
        // invalid, and an unbuffered response cannot be read twice.
        let forbidden = RefCell::new(None);
        let is_rejected = |response: &Response, status| {
            let payload = (status == 403)
                .then(|| read((response, status), false, FAILED, FAILED))
                .transpose()?;
            let is_invalid = payload.as_ref().is_some_and(is_invalid_token);
            forbidden.replace(payload);
            Ok(is_invalid)
        };
        let (response, status) = send_with_token(&*self.tokens, UNREACHABLE, send, is_rejected)?;

        if is_decryption && matches!(status, 400 | 404) {
            return Err(decryption_failed(None));
        }
        if status == 404 {
            return Err(key_not_found(key_id, None));
        }
        let answer = (&response, status);
        if status >= 300 {
            let payload = match forbidden.into_inner() {
                Some(payload) => payload,
                None => read(answer, false, FAILED, FAILED)?,
            };
            let reason = join_strings(&payload);
            return Err(request_failed(FAILED, status, reason.as_deref()));
        }

        let payload = read(
            answer,
            true,
            "Vault returned a non-JSON response",
            "Failed to read the Vault response",
        )?;
        at(&payload, &["data"])
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| {
                runtime("Vault returned a malformed response (missing \"data\" object).")
            })
    }
}

impl EncrypterInterface for TransitKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let mut body = PhpArray::new();
        body.insert("plaintext", Value::from(base64::encode(plaintext)));
        body.insert("context", self.context(key_id, aad, false)?);
        let data = self.request("POST", "encrypt", Some(&body), key_id, false)?;

        let blob = string_at(&data, "ciphertext").ok_or_else(|| {
            runtime("Vault returned a malformed response (missing \"ciphertext\").")
        })?;
        Ok(Ciphertext::new(blob.clone(), key_id))
    }
}

impl DecrypterInterface for TransitKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let key_id = ciphertext.key_id.as_bytes();
        let mut body = PhpArray::new();
        body.insert("ciphertext", Value::String(ciphertext.blob.clone()));
        body.insert("context", self.context(key_id, aad, true)?);
        let data = self.request("POST", "decrypt", Some(&body), key_id, true)?;

        let plaintext = string_at(&data, "plaintext").ok_or_else(|| {
            runtime("Vault returned a malformed response (missing \"plaintext\").")
        })?;
        decode_plaintext(plaintext)
    }
}

impl DataKeyGeneratorInterface for TransitKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        if !matches!(length, 16 | 32 | 64) {
            return Err(invalid_argument(format!(
                "Vault Transit can only generate data keys of 16, 32 or 64 bytes, {length} given."
            )));
        }
        let mut body = PhpArray::new();
        body.insert("bits", Value::Int(length * 8));
        body.insert("context", self.context(key_id, aad, false)?);
        let data = self.request("POST", "datakey/plaintext", Some(&body), key_id, false)?;

        let (Some(plaintext), Some(blob)) = (
            string_at(&data, "plaintext"),
            string_at(&data, "ciphertext"),
        ) else {
            return Err(runtime("Vault returned a malformed datakey response."));
        };
        let wrapped = Ciphertext::new(blob.clone(), key_id);
        Ok(DataKey::new(decode_plaintext(plaintext)?, wrapped))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.encrypt(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
    }
}

impl KmsInterface for TransitKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

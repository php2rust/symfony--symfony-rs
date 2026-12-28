//! Port of Symfony\Component\KeyManagement\Bridge\Scaleway\ScalewayKms.php.
//!
//! The associated data (AAD) goes to Scaleway's `associated_data`, which
//! AES-256-GCM protects. Data keys are made here and wrapped with the
//! `encrypt` operation: Scaleway's own `generate-data-key` makes only
//! keys of 32 bytes, cannot bind associated data and refuses asymmetric
//! keys.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-key-management ScalewayKms.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::exception::{Result, decryption_failed, key_not_found, runtime};
use symfony_key_management::http::{at, read, request_failed, send, string_at};
use symfony_key_management::kms::generate_locally;
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface,
    EncrypterInterface, KmsInterface,
};

/// `final class ScalewayKms`: the key never leaves Scaleway.
pub struct ScalewayKms {
    client: Arc<dyn HttpClientInterface>,
    secret_key: PhpString,
}

impl fmt::Debug for ScalewayKms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $secretKey
        f.debug_struct("ScalewayKms").finish_non_exhaustive()
    }
}

/// `associatedData($aad)`, added to `body`.
fn with_associated_data(mut body: PhpArray, aad: &[u8]) -> PhpArray {
    if !aad.is_empty() {
        body.insert("associated_data", Value::from(base64::encode(aad)));
    }
    body
}

/// `decodePlaintext($data)`.
fn decode_plaintext(data: &PhpArray) -> Result<Vec<u8>> {
    let plaintext = string_at(data, "plaintext").ok_or_else(|| {
        runtime("Scaleway Key Manager returned a malformed response (missing \"plaintext\").")
    })?;
    base64::decode_strict(plaintext.as_bytes())
        .ok_or_else(|| runtime("Scaleway Key Manager returned a non-base64 plaintext."))
}

impl ScalewayKms {
    /// `ScalewayKms::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Scaleway\\ScalewayKms";

    /// `new ScalewayKms($client, $secretKey)`: `client` is scoped to the
    /// URL of the region
    /// (`https://api.scaleway.com/key-manager/v1alpha1/regions/<region>/`),
    /// and `secret_key` is the one of an IAM API key.
    pub fn new(client: Arc<dyn HttpClientInterface>, secret_key: impl Into<PhpString>) -> Self {
        Self {
            client,
            secret_key: secret_key.into(),
        }
    }

    /// The HTTP client.
    pub fn client(&self) -> &dyn HttpClientInterface {
        &*self.client
    }

    /// `request($keyId, $operation, $body,
    /// $treatClientErrorAsDecryptionFailure)`.
    fn request(
        &self,
        key_id: &[u8],
        operation: &str,
        body: PhpArray,
        is_decryption: bool,
    ) -> Result<PhpArray> {
        let mut headers = PhpArray::new();
        headers.insert("X-Auth-Token", Value::String(self.secret_key.clone()));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(body));
        let url = [b"keys/", &*rawurlencode(key_id), b"/", operation.as_bytes()].concat();
        let (response, status) = send(
            &*self.client,
            "POST",
            &url,
            options,
            "Failed to reach Scaleway Key Manager.",
        )?;

        if is_decryption && matches!(status, 400 | 404) {
            return Err(decryption_failed(None));
        }
        if status == 404 {
            return Err(key_not_found(key_id, None));
        }
        if status >= 300 {
            let failed = "Scaleway Key Manager request failed";
            let error = read((&response, status), false, failed, failed)?;
            // the message is generic for a precondition failure, the help
            // message tells which one
            let parts: Vec<&[u8]> = ["message", "help_message"]
                .into_iter()
                .filter_map(|key| at(&error, &[key])?.as_string())
                .map(PhpString::as_bytes)
                .filter(|part| !part.is_empty())
                .collect();
            let message = parts.join(&b": "[..]);
            let message = (!matches!(&*message, b"" | b"0")).then_some(&*message);
            return Err(request_failed(failed, status, message));
        }

        read(
            (&response, status),
            true,
            "Scaleway Key Manager returned a non-JSON response",
            "Failed to read the Scaleway Key Manager response",
        )
    }
}

impl EncrypterInterface for ScalewayKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let mut body = PhpArray::new();
        body.insert("plaintext", Value::from(base64::encode(plaintext)));
        let data = self.request(key_id, "encrypt", with_associated_data(body, aad), false)?;

        let blob = string_at(&data, "ciphertext").ok_or_else(|| {
            runtime("Scaleway Key Manager returned a malformed response (missing \"ciphertext\").")
        })?;
        Ok(Ciphertext::new(blob.clone(), key_id))
    }
}

impl DecrypterInterface for ScalewayKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let mut body = PhpArray::new();
        body.insert("ciphertext", Value::String(ciphertext.blob.clone()));
        let data = self.request(
            ciphertext.key_id.as_bytes(),
            "decrypt",
            with_associated_data(body, aad),
            true,
        )?;
        decode_plaintext(&data)
    }
}

impl DataKeyGeneratorInterface for ScalewayKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        generate_locally(self, key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.encrypt(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
    }
}

impl KmsInterface for ScalewayKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

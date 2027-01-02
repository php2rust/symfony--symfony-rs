//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\GoogleCloudKms.php.
//!
//! A key id is the resource name of a key
//! (`projects/<p>/locations/<l>/keyRings/<r>/cryptoKeys/<k>`), with an
//! optional `/cryptoKeyVersions/<v>` for one version of it.
//!
//! The associated data (AAD) is the `additionalAuthenticatedData` of Cloud
//! KMS. Each request and each answer has CRC32C checksums, and an operation
//! whose checksum is wrong is tried three times.
//!
//! Cloud KMS cannot generate a data key: the port draws it and encrypts it.
//!
//! A decryption that gives HTTP 400 or 404 is a
//! `DecryptionFailedException` that does not say why. A 401 replaces the
//! token once. Other errors keep their message, for the operator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-cloud-key-management GoogleCloudKms.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::crypto::{hash_equals, random_bytes};
use symfony_key_management::exception::{
    Result, decryption_failed, invalid_argument, key_not_found, runtime, text,
};
use symfony_key_management::http::{
    TokenProviderInterface, at, read, request_failed, send, send_with_token, string_at,
};
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface,
    EncrypterInterface, KmsInterface,
};

const MAX_INTEGRITY_ATTEMPTS: usize = 3;
const VERSIONS: &[u8] = b"/cryptoKeyVersions/";
const UNREACHABLE: &str = "Failed to reach Google Cloud KMS.";
const FAILED: &str = "Google Cloud KMS request failed";

/// `final class GoogleCloudKms`: the master key never leaves Google Cloud.
pub struct GoogleCloudKms {
    client: Arc<dyn HttpClientInterface>,
    tokens: Arc<dyn TokenProviderInterface>,
}

impl fmt::Debug for GoogleCloudKms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GoogleCloudKms").finish_non_exhaustive()
    }
}

/// `\w`.
const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `isResourceName($keyId)`: the key id becomes a part of the URL, so only
/// a resource name is accepted.
fn is_resource_name(key_id: &[u8]) -> bool {
    const COLLECTIONS: [&[u8]; 5] = [
        b"projects",
        b"locations",
        b"keyRings",
        b"cryptoKeys",
        b"cryptoKeyVersions",
    ];
    let segments: Vec<&[u8]> = key_id.split(|byte| *byte == b'/').collect();
    matches!(segments.len(), 8 | 10)
        && segments
            .chunks(2)
            .zip(COLLECTIONS)
            .all(|(pair, collection)| {
                pair[0] == collection
                    && !pair[1].is_empty()
                    && pair[1].iter().all(|byte| is_word(*byte) || *byte == b'-')
            })
}

/// `stripVersion($keyId)`.
fn strip_version(key_id: &[u8]) -> &[u8] {
    let position = key_id
        .windows(VERSIONS.len())
        .position(|part| part == VERSIONS);
    position.map_or(key_id, |position| &key_id[..position])
}

fn assert_resource_name(key_id: &[u8]) -> Result<()> {
    if is_resource_name(key_id) {
        return Ok(());
    }
    Err(invalid_argument(text(&[
        b"Google Cloud KMS key id \"",
        key_id,
        b"\" must be a resource name of the form \"projects/<project>/locations/<location>/keyRings/<ring>/cryptoKeys/<key>\", optionally followed by \"/cryptoKeyVersions/<version>\".",
    ])))
}

/// `crc32c($bytes)`: as a decimal number.
fn crc32c(bytes: &[u8]) -> String {
    // Castagnoli's polynomial, with its bits in the reverse order.
    const POLYNOMIAL: u32 = 0x82f6_3b78;
    let checksum = bytes.iter().fold(u32::MAX, |checksum, byte| {
        (0..8).fold(checksum ^ u32::from(*byte), |checksum, _| {
            (checksum >> 1) ^ (POLYNOMIAL * (checksum & 1))
        })
    });
    (!checksum).to_string()
}

/// `matchesChecksum($bytes, $checksum)`.
fn matches_checksum(bytes: &[u8], checksum: Option<&Value>) -> bool {
    let Some(checksum @ (Value::String(_) | Value::Int(_))) = checksum else {
        return false;
    };
    let checksum = checksum.to_php_string().unwrap_or_default();
    hash_equals(crc32c(bytes).as_bytes(), checksum.as_bytes())
}

/// `isChecksumError($payload)`: the server found that a checksum of the
/// request is wrong.
fn is_checksum_error(payload: &PhpArray) -> bool {
    const FIELDS: [&[u8]; 3] = [
        b"plaintext_crc32c",
        b"ciphertext_crc32c",
        b"additional_authenticated_data_crc32c",
    ];
    let contains = |message: &[u8], word: &[u8]| {
        message
            .windows(word.len())
            .enumerate()
            .any(|(start, part)| {
                let before = start.checked_sub(1).map(|index| message[index]);
                let after = message.get(start + word.len()).copied();
                part == word && !before.is_some_and(is_word) && !after.is_some_and(is_word)
            })
    };

    let Some(error) = at(payload, &["error"]).and_then(Value::as_array) else {
        return false;
    };
    let is_invalid =
        string_at(error, "status").is_some_and(|status| status.as_bytes() == b"INVALID_ARGUMENT");
    let Some(message) = string_at(error, "message").filter(|_| is_invalid) else {
        return false;
    };
    let message = message.as_bytes();
    message.windows(8).any(|part| part == b"checksum")
        && FIELDS.iter().any(|field| contains(message, field))
}

/// Adds a field in base64, and the checksum of its bytes.
fn add_field(body: &mut PhpArray, name: &str, bytes: &[u8]) {
    body.insert(name, Value::from(base64::encode(bytes)));
    body.insert(format!("{name}Crc32c").as_str(), Value::from(crc32c(bytes)));
}

/// If the checksums of a request are the ones of its fields.
fn has_valid_checksums(body: &PhpArray) -> bool {
    for name in ["plaintext", "ciphertext", "additionalAuthenticatedData"] {
        let Some(field) = string_at(body, name) else {
            continue;
        };
        let checksum = body.get(&Key::from(format!("{name}Crc32c").as_str()));
        let is_valid = match base64::decode_strict(field.as_bytes()) {
            Some(bytes) => matches_checksum(&bytes, checksum),
            None => false,
        };
        if !is_valid {
            return false;
        }
    }
    true
}

/// If `name` is a version of the key, and the requested one when the
/// request named a version.
fn is_expected_version(name: Option<&PhpString>, key_id: &[u8]) -> bool {
    let key = strip_version(key_id);
    let Some(name) = name.map(PhpString::as_bytes) else {
        return false;
    };
    let version = name
        .strip_prefix(key)
        .and_then(|rest| rest.strip_prefix(VERSIONS));
    version.is_some_and(|version| {
        matches!(version, [b'1'..=b'9', rest @ ..] if rest.iter().all(u8::is_ascii_digit))
    }) && (key == key_id || name == key_id)
}

impl GoogleCloudKms {
    /// `GoogleCloudKms::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\GoogleCloudKms\\GoogleCloudKms";

    /// `new GoogleCloudKms($client, $tokens)`: `client` is scoped to the
    /// URL of Cloud KMS (`https://cloudkms.googleapis.com/v1/`).
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        tokens: Arc<dyn TokenProviderInterface>,
    ) -> Self {
        Self { client, tokens }
    }

    /// The HTTP client.
    pub fn client(&self) -> &dyn HttpClientInterface {
        &*self.client
    }

    /// `request('POST', $path, $body, $keyId, …)`: `None` when the server
    /// says that a checksum is wrong.
    fn request(
        &self,
        path: &[u8],
        body: &PhpArray,
        key_id: &[u8],
        is_decryption: bool,
    ) -> Result<Option<PhpArray>> {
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

        let answer = (&response, status);
        // The body of a 400 is read once: it tells whether a checksum
        // failed, and an unbuffered response cannot be read twice.
        let client_error = (status == 400)
            .then(|| read(answer, false, FAILED, FAILED).ok())
            .flatten();

        if client_error.as_ref().is_some_and(is_checksum_error) {
            return if has_valid_checksums(body) {
                Ok(None)
            } else {
                Err(runtime(
                    "Google Cloud KMS request integrity verification failed.",
                ))
            };
        }
        if is_decryption && matches!(status, 400 | 404) {
            return Err(decryption_failed(None));
        }
        if status == 404 {
            return Err(key_not_found(key_id, None));
        }
        if status >= 300 {
            let payload = match client_error {
                Some(payload) => payload,
                None => read(answer, false, FAILED, FAILED)?,
            };
            let reason = at(&payload, &["error", "message"])
                .or_else(|| at(&payload, &["error", "status"]))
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
            "Google Cloud KMS returned a non-JSON response",
            "Failed to read the Google Cloud KMS response",
        )
        .map(Some)
    }
}

impl EncrypterInterface for GoogleCloudKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        assert_resource_name(key_id)?;
        let mut body = PhpArray::new();
        add_field(&mut body, "plaintext", plaintext);
        if !aad.is_empty() {
            add_field(&mut body, "additionalAuthenticatedData", aad);
        }

        let path = [key_id, b":encrypt"].concat();
        for _ in 0..MAX_INTEGRITY_ATTEMPTS {
            let Some(data) = self.request(&path, &body, key_id, false)? else {
                continue;
            };
            if !is_expected_version(string_at(&data, "name"), key_id) {
                return Err(runtime(
                    "Google Cloud KMS returned an unexpected key version.",
                ));
            }
            let ciphertext = string_at(&data, "ciphertext").ok_or_else(|| {
                runtime("Google Cloud KMS returned a malformed response (missing \"ciphertext\").")
            })?;
            let encrypted = base64::decode_strict(ciphertext.as_bytes())
                .ok_or_else(|| runtime("Google Cloud KMS returned a non-base64 ciphertext."))?;
            let is_verified = |name: &str| matches!(at(&data, &[name]), Some(Value::Bool(true)));
            if is_verified("verifiedPlaintextCrc32c")
                && (aad.is_empty() || is_verified("verifiedAdditionalAuthenticatedDataCrc32c"))
                && matches_checksum(&encrypted, at(&data, &["ciphertextCrc32c"]))
            {
                return Ok(Ciphertext::new(ciphertext.clone(), key_id));
            }
        }
        Err(runtime(
            "Google Cloud KMS encryption integrity verification failed.",
        ))
    }
}

impl DecrypterInterface for GoogleCloudKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let key_id = ciphertext.key_id.as_bytes();
        if !is_resource_name(key_id) {
            return Err(decryption_failed(None));
        }
        let encrypted = base64::decode_strict(ciphertext.blob.as_bytes())
            .ok_or_else(|| decryption_failed(None))?;
        let mut body = PhpArray::new();
        body.insert("ciphertext", Value::String(ciphertext.blob.clone()));
        body.insert("ciphertextCrc32c", Value::from(crc32c(&encrypted)));
        if !aad.is_empty() {
            add_field(&mut body, "additionalAuthenticatedData", aad);
        }

        let path = [strip_version(key_id), b":decrypt"].concat();
        for _ in 0..MAX_INTEGRITY_ATTEMPTS {
            let Some(data) = self.request(&path, &body, key_id, true)? else {
                continue;
            };
            // the JSON of proto3 leaves out an empty field, but its
            // checksum still has to be right
            let encoded = match at(&data, &["plaintext"]) {
                None => &b""[..],
                Some(Value::String(encoded)) => encoded.as_bytes(),
                Some(_) => {
                    return Err(runtime(
                        "Google Cloud KMS returned a malformed response (invalid \"plaintext\").",
                    ));
                }
            };
            let plaintext = base64::decode_strict(encoded)
                .ok_or_else(|| runtime("Google Cloud KMS returned a non-base64 plaintext."))?;
            if matches_checksum(&plaintext, at(&data, &["plaintextCrc32c"])) {
                return Ok(plaintext);
            }
        }
        Err(runtime(
            "Google Cloud KMS decryption integrity verification failed.",
        ))
    }
}

impl DataKeyGeneratorInterface for GoogleCloudKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        let Some(size) = usize::try_from(length).ok().filter(|size| *size >= 16) else {
            return Err(invalid_argument(format!(
                "Data key length must be at least 16 bytes, {length} given."
            )));
        };
        assert_resource_name(key_id)?;
        let plaintext = random_bytes(size)?;
        let wrapped = self.encrypt(key_id, &plaintext, aad)?;
        Ok(DataKey::new(plaintext, wrapped))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.encrypt(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
    }
}

impl KmsInterface for GoogleCloudKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

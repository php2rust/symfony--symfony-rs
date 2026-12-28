//! Port of Symfony\Component\KeyManagement\Bridge\AwsKms\AwsKms.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aws-key-management AwsKms.php

use std::fmt;
use std::sync::Arc;

use php2rs_async_aws_core::exception::{Error as AwsError, HttpExceptionClass, Previous};
use php2rs_async_aws_kms::KmsClient;
use php2rs_async_aws_kms::exception::{INCORRECT_KEY, INVALID_CIPHERTEXT, NOT_FOUND};
use php2rs_async_aws_kms::input::{DecryptRequest, EncryptRequest, GenerateDataKeyRequest};
use php2rs_compatibility_tools::value::{Thrown, base64};
use symfony_key_management::exception::{
    Result, decryption_failed, invalid_argument, key_not_found, runtime, runtime_from,
};
use symfony_key_management::kms::DataKeyKms;
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DecrypterInterface, EncrypterInterface,
    KmsInterface,
};

const AAD_CONTEXT_KEY: &str = "aad";

/// `final class AwsKms implements DecrypterInterface, EncrypterInterface,
/// DataKeyGeneratorInterface`.
///
/// A key id is a key id, a key ARN, an alias name or an alias ARN. The
/// ciphertext names the ARN of the key that encrypted it. The associated
/// data is the entry `aad` of the encryption context, in base64.
#[derive(Clone)]
pub struct AwsKms {
    client: KmsClient,
}

/// An exception of `AsyncAws`, with those that it wraps.
fn thrown(error: &AwsError) -> Thrown {
    let mut e = Thrown::new(error.class(), error.get_message(), error.get_code());
    e.previous = error.get_previous().map(|previous| {
        Box::new(match previous {
            Previous::Aws(error) => thrown(error),
            Previous::HttpClient(error) => error.to_thrown(),
            Previous::Other { class, message } => Thrown::new(class.as_str(), message.as_str(), 0),
        })
    });
    e
}

/// The exception for an error that has no exception of its own.
fn failed(operation: &str, error: &AwsError) -> Thrown {
    runtime_from(
        format!("AWS KMS {operation} failed: \"{}\".", error.get_message()),
        thrown(error),
    )
}

fn is(error: &AwsError, classes: &[HttpExceptionClass]) -> bool {
    classes.iter().any(|class| error.is_a(class.class))
}

/// A text of the request. The request is JSON: PHP's encoder refuses bytes
/// that are not UTF-8.
fn json_text(text: &[u8]) -> Result<String> {
    String::from_utf8(text.to_vec()).map_err(|_| {
        Thrown::new(
            "JsonException",
            "Malformed UTF-8 characters, possibly incorrectly encoded",
            5,
        )
    })
}

/// `encodeAad($aad)`, or no context for empty associated data.
fn encryption_context(aad: &[u8]) -> Option<Vec<(String, String)>> {
    (!aad.is_empty()).then(|| vec![(AAD_CONTEXT_KEY.to_owned(), base64::encode(aad))])
}

/// `keyArn($keyArn)`.
fn key_arn(key_arn: Option<String>) -> Result<String> {
    key_arn
        .filter(|key_arn| !key_arn.is_empty())
        .ok_or_else(|| runtime("AWS KMS did not return the ARN of the key it used."))
}

impl fmt::Debug for AwsKms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwsKms").finish_non_exhaustive()
    }
}

impl AwsKms {
    /// `AwsKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\AwsKms\\AwsKms";

    /// `new AwsKms($client)`.
    pub const fn new(client: KmsClient) -> Self {
        Self { client }
    }

    /// The client of AWS KMS.
    pub const fn client(&self) -> &KmsClient {
        &self.client
    }
}

impl EncrypterInterface for AwsKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        let input = EncryptRequest {
            key_id: Some(json_text(key_id)?),
            plaintext: Some(plaintext.to_vec()),
            encryption_context: encryption_context(aad),
            ..EncryptRequest::default()
        };
        let answer = self
            .client
            .encrypt(&input)
            .and_then(|response| Ok((response.get_ciphertext_blob()?, response.get_key_id()?)));
        let (blob, arn) = answer.map_err(|error| {
            if is(&error, &[NOT_FOUND]) {
                key_not_found(key_id, Some(thrown(&error)))
            } else {
                failed("encrypt", &error)
            }
        })?;
        let blob = blob.ok_or_else(|| runtime("AWS KMS returned an empty ciphertext blob."))?;

        Ok(Ciphertext::new(blob, key_arn(arn)?))
    }
}

impl DecrypterInterface for AwsKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        let input = DecryptRequest {
            key_id: Some(json_text(ciphertext.key_id.as_bytes())?),
            ciphertext_blob: Some(ciphertext.blob.as_bytes().to_vec()),
            encryption_context: encryption_context(aad),
            ..DecryptRequest::default()
        };
        let plaintext = self
            .client
            .decrypt(&input)
            .and_then(|response| response.get_plaintext())
            .map_err(|error| {
                if is(&error, &[NOT_FOUND, INVALID_CIPHERTEXT, INCORRECT_KEY]) {
                    decryption_failed(Some(thrown(&error)))
                } else {
                    failed("decrypt", &error)
                }
            })?;

        plaintext.ok_or_else(|| runtime("AWS KMS returned an empty plaintext."))
    }
}

impl DataKeyGeneratorInterface for AwsKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        if length < 16 {
            return Err(invalid_argument(format!(
                "Data key length must be at least 16 bytes, {length} given."
            )));
        }
        let input = GenerateDataKeyRequest {
            key_id: Some(json_text(key_id)?),
            number_of_bytes: Some(length),
            encryption_context: encryption_context(aad),
            ..GenerateDataKeyRequest::default()
        };
        let answer = self.client.generate_data_key(&input).and_then(|response| {
            Ok((
                response.get_plaintext()?,
                response.get_ciphertext_blob()?,
                response.get_key_id()?,
            ))
        });
        let (plaintext, blob, arn) = answer.map_err(|error| {
            if is(&error, &[NOT_FOUND]) {
                key_not_found(key_id, Some(thrown(&error)))
            } else {
                failed("GenerateDataKey", &error)
            }
        })?;
        let (Some(plaintext), Some(blob)) = (plaintext, blob) else {
            return Err(runtime(
                "AWS KMS returned a malformed GenerateDataKey response.",
            ));
        };

        Ok(DataKey::new(
            plaintext,
            Ciphertext::new(blob, key_arn(arn)?),
        ))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.encrypt(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
    }
}

impl KmsInterface for AwsKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\Tests\AzureKeyVaultAlgorithmsTest.php.
//!
//! Upstream: symfony/azure-keyvault-key-management Tests/AzureKeyVaultAlgorithmsTest.php

use std::sync::Arc;

use php2rs_rustfony_azure_keyvault_key_management::{AzureKeyVault, AzureKeyVaultFactory};
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, RUNTIME, Result, UNSUPPORTED_OPERATION,
};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, Dsn,
    EncrypterInterface as _, base64_url_safe,
};

use crate::support::{StaticToken, assert_throws, decoded, mock, never, ok, plaintext, single};

const VAULT: &str = "https://my-vault.vault.azure.net/";
const RSA: &str = "RSA-OAEP-256";
const AAD: &[u8] = b"tenant=acme";

fn kms(client: Arc<MockHttpClient>) -> AzureKeyVault {
    AzureKeyVault::new(client, Arc::new(StaticToken("TOKEN")))
}

/// A client whose encryption or wrapping uses `algorithm`.
fn with_algorithm(
    client: Arc<MockHttpClient>,
    algorithm: &str,
    wrapping: bool,
) -> Result<AzureKeyVault> {
    let (encrypt, wrap) = if wrapping {
        (RSA, algorithm)
    } else {
        (algorithm, RSA)
    };
    kms(client).with_algorithms(encrypt, wrap)
}

const UNSUPPORTED: [&str; 9] = [
    "RSA-OAEP",
    "RSA1_5",
    "A128CBC",
    "A192CBC",
    "A256CBC",
    "A128CBCPAD",
    "A192CBCPAD",
    "A256CBCPAD",
    "unknown",
];
const KEY_WRAP: [&str; 3] = ["A128KW", "A192KW", "A256KW"];

/// `provideUnsupportedAlgorithms()`.
fn unsupported_algorithms() -> impl Iterator<Item = (&'static str, bool)> {
    let both = UNSUPPORTED
        .into_iter()
        .flat_map(|algorithm| [(algorithm, false), (algorithm, true)]);
    both.chain(KEY_WRAP.map(|algorithm| (algorithm, false)))
}

#[test]
fn testConstructorRejectsUnsupportedAlgorithms() {
    for (algorithm, wrapping) in unsupported_algorithms() {
        let result = with_algorithm(never(VAULT), algorithm, wrapping);
        assert_throws(INVALID_ARGUMENT, result);
    }
}

#[test]
fn testFactoryRejectsUnsupportedAlgorithms() {
    for (algorithm, wrapping) in unsupported_algorithms() {
        let option = if wrapping {
            "wrap_algorithm"
        } else {
            "algorithm"
        };
        let dsn = format!(
            "azure-keyvault://id:secret@my-vault.vault.azure.net?tenant=t&{option}={algorithm}"
        );
        let dsn = Dsn::from_string(dsn.as_bytes()).unwrap();
        let result = AzureKeyVaultFactory::default().create(&dsn);
        assert_throws(INVALID_ARGUMENT, result);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Operation {
    Encrypt,
    WrapDataKey,
    GenerateDataKey,
}

use Operation::{Encrypt, GenerateDataKey, WrapDataKey};

impl Operation {
    /// The ciphertext, and what it was made from.
    fn write(
        self,
        kms: &AzureKeyVault,
        content: &[u8],
        aad: &[u8],
    ) -> Result<(Ciphertext, Vec<u8>)> {
        Ok(match self {
            Encrypt => (kms.encrypt(b"app", content, aad)?, content.to_vec()),
            WrapDataKey => (kms.wrap_data_key(b"app", content, aad)?, content.to_vec()),
            GenerateDataKey => {
                let data_key = kms.generate_data_key(b"app", 32, aad)?;
                (data_key.wrapped.clone(), plaintext(&data_key))
            }
        })
    }

    fn read(self, kms: &AzureKeyVault, ciphertext: &Ciphertext, aad: &[u8]) -> Vec<u8> {
        if self == Encrypt {
            return kms.decrypt(ciphertext, aad).unwrap();
        }
        plaintext(&kms.unwrap_data_key(ciphertext, aad).unwrap())
    }

    fn is_wrapping(self) -> bool {
        self != Encrypt
    }
}

/// `provideNonAeadWrites()`.
fn non_aead_writes() -> Vec<(Operation, &'static str)> {
    let mut writes = vec![(Encrypt, RSA)];
    for operation in [WrapDataKey, GenerateDataKey] {
        writes.push((operation, RSA));
        writes.extend(KEY_WRAP.map(|algorithm| (operation, algorithm)));
    }
    writes
}

fn encoded(content: &[u8]) -> String {
    base64_url_safe::encode(content)
}

#[test]
fn testNonAeadWritesRecordTheirAlgorithmAndSurviveConfigurationChanges() {
    for (operation, algorithm) in non_aead_writes() {
        // Azure gives back what the first request had
        let first = Arc::new(std::sync::Mutex::new(String::new()));
        let opaque = encoded(b"opaque ciphertext");
        let answer = opaque.clone();
        let (client, requests) = mock(VAULT, move |request, count| {
            let mut first = first.lock().unwrap();
            if count == 1 {
                *first = request.field("value").unwrap();
                ok(format!(
                    r#"{{"kid":"{VAULT}keys/app/v1","value":"{answer}"}}"#
                ))
            } else {
                ok(format!(r#"{{"value":"{first}"}}"#))
            }
        });
        let wrapping = operation.is_wrapping();
        let writer = with_algorithm(Arc::clone(&client), algorithm, wrapping).unwrap();
        let content = b"a data key or payload of 32 bytes";
        let (ciphertext, content) = operation.write(&writer, content, b"").unwrap();
        assert_eq!(
            format!("{algorithm}.{opaque}"),
            ciphertext.blob.to_string_lossy()
        );

        let reader = kms(client).with_algorithms("A256GCM", "A256GCM").unwrap();
        assert_eq!(content, operation.read(&reader, &ciphertext, b""));

        let (write, read) = if wrapping {
            ("wrapkey", "unwrapkey")
        } else {
            ("encrypt", "decrypt")
        };
        let requests = requests.all();
        assert_eq!(
            format!("{VAULT}keys/app/{write}?api-version=7.4"),
            requests[0].url
        );
        let body = format!(r#"{{"alg":"{algorithm}","value":"{}"}}"#, encoded(&content));
        assert_eq!(decoded(&body), requests[0].json());
        assert_eq!(
            format!("{VAULT}keys/app/v1/{read}?api-version=7.4"),
            requests[1].url
        );
        let body = format!(r#"{{"alg":"{algorithm}","value":"{opaque}"}}"#);
        assert_eq!(decoded(&body), requests[1].json());
    }
}

#[rstest]
fn testAeadRoundTripsKeepTheirParametersAfterAConfigurationChange(
    #[values("A128GCM", "A192GCM", "A256GCM")] algorithm: &str,
    #[values(
        (Encrypt, &[b'K'; 32][..]),
        (WrapDataKey, &[b'K'; 32][..]),
        (GenerateDataKey, &[b'K'; 32][..]),
        (Encrypt, &[][..])
    )]
    (operation, content): (Operation, &[u8]),
) {
    let (iv, tag) = (encoded(&[b'I'; 12]), encoded(&[b'T'; 16]));
    let (sent_iv, sent_tag) = (iv.clone(), tag.clone());
    let (client, requests) = mock(VAULT, move |request, count| {
        let value = request.field("value").unwrap();
        ok(if count == 1 {
            format!(
                r#"{{"kid":"{VAULT}keys/app/v1","value":"{value}","iv":"{sent_iv}","tag":"{sent_tag}"}}"#
            )
        } else {
            format!(r#"{{"value":"{value}"}}"#)
        })
    });
    let writer = kms(Arc::clone(&client))
        .with_algorithms(algorithm, algorithm)
        .unwrap();
    let (ciphertext, content) = operation.write(&writer, content, AAD).unwrap();
    let value = encoded(&content);
    assert_eq!(
        format!("{algorithm}.{iv}.{tag}.{value}"),
        ciphertext.blob.to_string_lossy()
    );

    let reader = kms(client);
    assert_eq!(content, operation.read(&reader, &ciphertext, AAD));

    let requests = requests.all();
    let aad = encoded(AAD);
    let body = format!(r#"{{"alg":"{algorithm}","value":"{value}","aad":"{aad}"}}"#);
    assert_eq!(decoded(&body), requests[0].json());
    let body = format!(
        r#"{{"alg":"{algorithm}","iv":"{iv}","tag":"{tag}","value":"{value}","aad":"{aad}"}}"#
    );
    assert_eq!(decoded(&body), requests[1].json());
}

#[test]
fn testNonAeadWritesRejectAnEmptyResponse() {
    for (operation, algorithm) in non_aead_writes() {
        let answer = ok(format!(r#"{{"kid":"{VAULT}keys/app/v1","value":""}}"#));
        let client = single(VAULT, answer);
        let kms = with_algorithm(client, algorithm, operation.is_wrapping()).unwrap();
        assert_throws(RUNTIME, operation.write(&kms, &[b'K'; 32], b""));
    }
}

#[rstest]
fn testAeadWritesRejectAnEmptyIvOrTag(
    #[values(Encrypt, WrapDataKey, GenerateDataKey)] operation: Operation,
    #[values(("", "TAG"), ("IV", ""))] (iv, tag): (&str, &str),
) {
    let answer = ok(format!(
        r#"{{"kid":"{VAULT}keys/app/v1","value":"VALUE","iv":"{iv}","tag":"{tag}"}}"#
    ));
    let kms = kms(single(VAULT, answer))
        .with_algorithms("A256GCM", "A256GCM")
        .unwrap();
    assert_throws(RUNTIME, operation.write(&kms, &[b'K'; 32], b""));
}

/// `decrypt()` or `unwrapDataKey()`, without the result.
fn try_read(kms: &AzureKeyVault, blob: &str, wrapping: bool, aad: &[u8]) -> Result<()> {
    let ciphertext = Ciphertext::new(blob, "app/v1");
    if wrapping {
        kms.unwrap_data_key(&ciphertext, aad).map(drop)
    } else {
        kms.decrypt(&ciphertext, aad).map(drop)
    }
}

#[test]
fn testMalformedBlobsAreRejectedBeforeContactingAzure() {
    let mut blobs: Vec<(String, bool)> = [
        "",
        "unprefixed",
        "unknown.VALUE",
        "RSA-OAEP.VALUE",
        "RSA1_5.VALUE",
        "A256CBC.IV.VALUE",
        "RSA-OAEP-256",
        "RSA-OAEP-256.",
        "RSA-OAEP-256.VALUE.EXTRA",
        "A256GCM.IV.TAG",
        "A256GCM..TAG.VALUE",
        "A256GCM.IV..VALUE",
        "A256GCM.IV.TAG.VALUE.EXTRA",
    ]
    .iter()
    .flat_map(|blob| [(String::from(*blob), false), (String::from(*blob), true)])
    .collect();
    for algorithm in KEY_WRAP {
        blobs.push((format!("{algorithm}.VALUE"), false));
        blobs.push((format!("{algorithm}."), true));
        blobs.push((format!("{algorithm}.VALUE.EXTRA"), true));
    }
    let kms = kms(never(VAULT));
    for (blob, wrapping) in blobs {
        assert_throws(DECRYPTION_FAILED, try_read(&kms, &blob, wrapping, b""));
    }
}

#[rstest]
#[case(RSA, false)]
#[case(RSA, true)]
#[case("A128KW", true)]
#[case("A192KW", true)]
#[case("A256KW", true)]
fn testNonAeadReadsRejectAad(#[case] algorithm: &str, #[case] wrapping: bool) {
    let kms = kms(never(VAULT))
        .with_algorithms("A256GCM", "A256GCM")
        .unwrap();
    let blob = format!("{algorithm}.VALUE");
    let result = try_read(&kms, &blob, wrapping, b"context");
    assert_throws(UNSUPPORTED_OPERATION, result);
}

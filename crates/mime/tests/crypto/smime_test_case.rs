//! SMimeTestCase.php at symfony/mime v8.2.3: the helpers of the S/MIME
//! tests. `$this->samplesDir` is upstream's `Tests/_data`, copied to
//! `tests/fixtures/_data`. PHP's `openssl_pkcs7_verify()` and
//! `openssl_pkcs7_decrypt()` are OpenSSL's `SMIME_read_PKCS7()`,
//! `PKCS7_verify()` and `PKCS7_decrypt()`; here they are done with the
//! crate's DER reader and the `RustCrypto` crates `rsa`, `sha2` and `aes`: the S/MIME
//! parts are split, the signer's signature of the signed attributes and
//! the message digest of the canonical content are checked, and the
//! signer's certificate chain is checked up to `ca.crt` (the chain is
//! what the tests vary; validity dates and key usages are not checked).
//!
//! Upstream: symfony/mime Tests/Crypto/SMimeTestCase.php

use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockModeDecrypt, KeyIvInit};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_rustfony_mime::crypto::MessageRef;
use php2rs_rustfony_mime::crypto::der::{self, Certificate, Element};
use php2rs_rustfony_mime::crypto::pkcs7::crlf_copy;
use php2rs_rustfony_mime::{Email, Message};
use rsa::pkcs1v15::{Pkcs1v15Encrypt, Signature, VerifyingKey};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey};
use rsa::signature::Verifier;
use rsa::{PrivateKey, PublicKey};
use sha2::{Digest, Sha256};

use crate::common::fixtures;

/// `$this->samplesDir.$name`.
pub fn sample(name: &str) -> String {
    format!("{}/_data/{name}", fixtures())
}

/// `new \DateTimeImmutable('2019-04-07 10:36:30', new
/// \DateTimeZone('Europe/Paris'))`.
pub fn date() -> DateTimeImmutable {
    let zone = DateTimeZone::new("Europe/Paris").unwrap();
    DateTimeImmutable::new("2019-04-07 10:36:30", Some(&zone)).unwrap()
}

/// `(new Email())->date(...)->to($to)->subject('Testing')
/// ->from('noreply@example.com')->text('El Barto was not here')`.
pub fn testing_email(to: &str) -> Email {
    let mut e = Email::default();
    e.date(date())
        .unwrap()
        .to([to])
        .unwrap()
        .subject("Testing")
        .unwrap()
        .from(["noreply@example.com"])
        .unwrap()
        .text(Some("El Barto was not here".into()), "utf-8")
        .unwrap();
    e
}

/// `$message->getHeaders()->addIdHeader('Message-ID', $id)`.
pub fn add_message_id(e: &mut Email, id: &str) {
    e.get_headers_mut()
        .add_id_header("Message-ID", [id])
        .unwrap();
}

/// `assertMessageHeaders()`.
pub fn assert_message_headers<'a>(message: &Message, original: impl Into<MessageRef<'a>>) {
    let original = original.into();
    let message_string = String::from_utf8_lossy(&message.to_string().unwrap()).into_owned();
    assert!(!message_string.to_lowercase().contains("bcc: "));
    if original.get_headers().has("Bcc") {
        assert_eq!(
            original.get_headers().get("Bcc"),
            message.get_headers().get("Bcc")
        );
    }
    if original.get_headers().has("Subject") {
        assert_eq!(
            original.get_headers().get("Subject"),
            message.get_prepared_headers().unwrap().get("Subject")
        );
        assert!(message_string.to_lowercase().contains("subject:"));
    }
}

/// `SMIME_read_PKCS7()`: the DER of the PKCS #7 structure and, for a
/// `multipart/signed` message, the signed content.
fn smime_read(message: &[u8]) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let (headers, body) = split_headers(message)?;
    let content_type = header_value(headers, "content-type")?;
    if content_type
        .to_ascii_lowercase()
        .starts_with("multipart/signed")
    {
        let boundary = parameter(&content_type, "boundary")?;
        let parts = multipart_parts(body, &boundary);
        let [content, signature] = parts.as_slice() else {
            return None;
        };
        let (_, signature_body) = split_headers(signature)?;
        let der = php2rs_compatibility_tools::value::base64::decode(signature_body);
        return Some((der, Some(content.clone())));
    }
    Some((
        php2rs_compatibility_tools::value::base64::decode(body),
        None,
    ))
}

/// The headers and the body of a MIME entity.
fn split_headers(entity: &[u8]) -> Option<(&[u8], &[u8])> {
    let crlf = entity.windows(4).position(|w| w == b"\r\n\r\n");
    let lf = entity.windows(2).position(|w| w == b"\n\n");
    match (crlf, lf) {
        (Some(c), Some(l)) if c < l => Some((&entity[..c], &entity[c + 4..])),
        (_, Some(l)) => Some((&entity[..l], &entity[l + 2..])),
        (Some(c), None) => Some((&entity[..c], &entity[c + 4..])),
        (None, None) => None,
    }
}

/// The unfolded value of a header.
fn header_value(headers: &[u8], name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(headers).replace("\r\n", "\n");
    let mut value: Option<String> = None;
    for line in text.split('\n') {
        if line.starts_with([' ', '\t']) {
            if let Some(v) = value.as_mut() {
                v.push(' ');
                v.push_str(line.trim());
            }
            continue;
        }
        if value.is_some() {
            break;
        }
        if let Some((n, v)) = line.split_once(':')
            && n.trim().eq_ignore_ascii_case(name)
        {
            value = Some(v.trim().to_owned());
        }
    }
    value
}

/// A parameter of a header value (`boundary="..."`).
fn parameter(value: &str, name: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|p| {
        let (n, v) = p.split_once('=')?;
        n.trim()
            .eq_ignore_ascii_case(name)
            .then(|| v.trim().trim_matches('"').to_owned())
    })
}

/// The parts of a multipart body: each one without the line end before
/// the next delimiter.
fn multipart_parts(body: &[u8], boundary: &str) -> Vec<Vec<u8>> {
    let delimiter = format!("--{boundary}");
    let mut parts = Vec::new();
    let mut current: Option<Vec<u8>> = None;
    for line in body.split_inclusive(|&b| b == b'\n') {
        let trimmed = line.strip_suffix(b"\n").unwrap_or(line);
        let trimmed = trimmed.strip_suffix(b"\r").unwrap_or(trimmed);
        if trimmed.starts_with(delimiter.as_bytes()) {
            if let Some(mut part) = current.take() {
                // the line end before the delimiter belongs to it
                if part.ends_with(b"\r\n") {
                    part.truncate(part.len() - 2);
                } else if part.ends_with(b"\n") {
                    part.truncate(part.len() - 1);
                }
                parts.push(part);
            }
            if trimmed[delimiter.len()..].starts_with(b"--") {
                break;
            }
            current = Some(Vec::new());
        } else if let Some(part) = current.as_mut() {
            part.extend_from_slice(line);
        }
    }
    parts
}

/// The fields of the `[0] EXPLICIT` content of a `ContentInfo`.
fn content_fields(der: &[u8]) -> Option<Vec<Element<'_>>> {
    let (content_info, _) = der::read(der)?;
    let fields = der::children(content_info.content);
    let explicit = fields.get(1)?;
    let (inner, _) = der::read(explicit.content)?;
    Some(der::children(inner.content))
}

fn certificate(name: &str) -> Certificate {
    Certificate::from_pem(&std::fs::read(sample(name)).unwrap())
        .into_iter()
        .next()
        .unwrap()
}

fn public_key(certificate: &Certificate) -> Option<PublicKey> {
    PublicKey::from_public_key_der(&certificate.public_key_info()?).ok()
}

/// An RSA PKCS #1 v1.5 signature of SHA-256.
fn verify_sha256(key: &PublicKey, data: &[u8], signature: &[u8]) -> bool {
    let Ok(signature) = Signature::try_from(signature) else {
        return false;
    };
    VerifyingKey::<Sha256>::new(key.clone())
        .verify(data, &signature)
        .is_ok()
}

/// The chain of `certificate` up to the trusted `ca`, with `pool` as the
/// intermediate certificates.
fn chain_is_trusted(certificate: &Certificate, pool: &[Certificate], ca: &Certificate) -> bool {
    // sha256WithRSAEncryption
    let sha256_with_rsa = der::oid("1.2.840.113549.1.1.11");
    let mut current = certificate.clone();
    for _ in 0..10 {
        if current == *ca {
            return true;
        }
        let Some(issuer) = std::iter::once(ca)
            .chain(pool)
            .find(|c| c.subject().is_some() && c.subject() == current.issuer())
        else {
            return false;
        };
        let (Some(tbs), Some((algorithm, signature)), Some(key)) =
            (current.tbs(), current.signature(), public_key(issuer))
        else {
            return false;
        };
        if algorithm != sha256_with_rsa.as_slice() || !verify_sha256(&key, tbs, signature) {
            return false;
        }
        current = issuer.clone();
    }
    false
}

/// `openssl_pkcs7_verify($file, 0, $signers, [$this->samplesDir.'ca.crt'])`.
pub fn pkcs7_verify(message: &[u8]) -> bool {
    let Some((der, detached)) = smime_read(message) else {
        return false;
    };
    let Some(fields) = content_fields(&der) else {
        return false;
    };
    // version, digestAlgorithms, contentInfo, [0] certificates, signerInfos
    let certificates: Vec<Certificate> = fields
        .iter()
        .find(|f| f.tag == der::tag::CONTEXT_0)
        .map_or_else(Vec::new, |f| {
            der::children(f.content)
                .iter()
                .map(|c| Certificate {
                    der: c.encoded.to_vec(),
                })
                .collect()
        });
    let content = if let Some(content) = detached {
        crlf_copy(&content, 0)
    } else {
        let embedded = fields.get(2).and_then(|info| {
            der::children(info.content)
                .get(1)
                .and_then(|explicit| der::read(explicit.content))
                .map(|(octets, _)| octets.content.to_vec())
        });
        let Some(embedded) = embedded else {
            return false;
        };
        embedded
    };
    let Some(signer_infos) = fields.last() else {
        return false;
    };
    let ca = certificate("ca.crt");
    let signer_infos = der::children(signer_infos.content);
    !signer_infos.is_empty()
        && signer_infos.iter().all(|signer_info| {
            let info = der::children(signer_info.content);
            // version, issuerAndSerialNumber, digestAlgorithm,
            // [0] signedAttrs, signatureAlgorithm, signature
            let (Some(issuer_and_serial), Some(attributes), Some(signature)) =
                (info.get(1), info.get(3), info.get(5))
            else {
                return false;
            };
            let Some(signer) = certificates
                .iter()
                .find(|c| c.issuer_and_serial().as_deref() == Some(issuer_and_serial.encoded))
            else {
                return false;
            };
            let Some(key) = public_key(signer) else {
                return false;
            };
            let mut attribute_set = attributes.encoded.to_vec();
            attribute_set[0] = der::tag::SET;
            if !verify_sha256(&key, &attribute_set, signature.content) {
                return false;
            }
            let message_digest = der::oid("1.2.840.113549.1.9.4");
            let digest = der::children(attributes.content)
                .iter()
                .find_map(|attribute| {
                    let parts = der::children(attribute.content);
                    (parts.first()?.encoded == message_digest.as_slice())
                        .then(|| der::children(parts.get(1)?.content).first().copied())
                        .flatten()
                })
                .map(|octets| octets.content.to_vec());
            digest.as_deref() == Some(Sha256::digest(&content).as_slice())
                && chain_is_trusted(signer, &certificates, &ca)
        })
}

/// `openssl_pkcs7_decrypt($file, $output, 'file://'.encrypt.crt,
/// 'file://'.encrypt.key)`: the output, or `None` (PHP's `false`).
pub fn pkcs7_decrypt(message: &[u8]) -> Option<Vec<u8>> {
    let (der, _) = smime_read(message)?;
    let fields = content_fields(&der)?;
    // version, recipientInfos, encryptedContentInfo
    let recipient = certificate("encrypt.crt");
    let key =
        PrivateKey::from_pkcs8_pem(&std::fs::read_to_string(sample("encrypt.key")).ok()?).ok()?;
    let wanted = recipient.issuer_and_serial()?;
    let encrypted_key = der::children(fields.get(1)?.content)
        .iter()
        .find_map(|info| {
            let parts = der::children(info.content);
            (parts.get(1)?.encoded == wanted.as_slice()).then(|| parts.get(3).map(|k| k.content))
        })
        .flatten()?;
    let content_key = key.decrypt(Pkcs1v15Encrypt, encrypted_key).ok()?;
    let encrypted_content_info = der::children(fields.get(2)?.content);
    let algorithm = der::children(encrypted_content_info.get(1)?.content);
    let iv = algorithm.get(1)?.content;
    let encrypted = encrypted_content_info.get(2)?.content;
    let oid = algorithm.first()?.encoded;
    let decrypted = if oid == der::oid("2.16.840.1.101.3.4.1.42").as_slice() {
        cbc::Decryptor::<aes::Aes256>::new_from_slices(&content_key, iv)
            .ok()?
            .decrypt_padded_vec::<Pkcs7>(encrypted)
            .ok()?
    } else {
        return None;
    };
    Some(decrypted)
}

/// `str_replace("\r", '', $s)`.
pub fn without_cr(s: &[u8]) -> Vec<u8> {
    s.iter().copied().filter(|&b| b != b'\r').collect()
}

//! What PHP's `openssl_pkcs7_sign()` and `openssl_pkcs7_encrypt()` do
//! with OpenSSL (`PKCS7_sign()`, `PKCS7_encrypt()`, `SMIME_write_PKCS7()`),
//! in Rust: the content canonicalized as `SMIME_crlf_copy()` does, a
//! PKCS #7 `SignedData` or `EnvelopedData` with the attributes and
//! algorithms OpenSSL 3 uses, written as OpenSSL writes S/MIME (its
//! headers, `----` and 32 hex digits for a boundary, base64 in lines of
//! 64). RSA keys are read with the `rsa` crate; the ciphers are
//! the `RustCrypto` ones (`aes`, `des`, `rc2` in CBC mode).
//!
//! The errors are the text `openssl_error_string()` gives for the same
//! failure with OpenSSL 3, for the failures the port can tell apart.
//!
//! Upstream: none

use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeEncrypt, InnerIvInit, KeyIvInit};
use php2rs_compatibility_tools::value::base64;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::{Pkcs1v15Encrypt, SigningKey};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey};
use rsa::signature::{SignatureEncoding, Signer};
use rsa::{PrivateKey as RsaPrivateKey, PublicKey as RsaPublicKey};
use sha2::{Digest, Sha256};

use super::der::{self, Certificate, tag};

/// `PKCS7_TEXT`.
pub const PKCS7_TEXT: i64 = 0x1;
/// `PKCS7_NOCERTS`.
pub const PKCS7_NOCERTS: i64 = 0x2;
/// `PKCS7_DETACHED`.
pub const PKCS7_DETACHED: i64 = 0x40;
/// `PKCS7_BINARY`.
pub const PKCS7_BINARY: i64 = 0x80;
/// `PKCS7_NOATTR`.
pub const PKCS7_NOATTR: i64 = 0x100;
/// `PKCS7_NOSMIMECAP`.
pub const PKCS7_NOSMIMECAP: i64 = 0x200;
/// `SMIME_OLDMIME`: toggled for PKCS #7, so it selects the
/// `application/pkcs7-` types.
pub const SMIME_OLDMIME: i64 = 0x400;
/// `SMIME_CRLFEOL`: the S/MIME headers end with CRLF.
pub const SMIME_CRLFEOL: i64 = 0x800;

const OID_DATA: &str = "1.2.840.113549.1.7.1";
const OID_SIGNED_DATA: &str = "1.2.840.113549.1.7.2";
const OID_ENVELOPED_DATA: &str = "1.2.840.113549.1.7.3";
const OID_SHA256: &str = "2.16.840.1.101.3.4.2.1";
const OID_RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";
const OID_CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
const OID_MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
const OID_SIGNING_TIME: &str = "1.2.840.113549.1.9.5";
const OID_SMIME_CAPABILITIES: &str = "1.2.840.113549.1.9.15";
const OID_AES_128_CBC: &str = "2.16.840.1.101.3.4.1.2";
const OID_AES_192_CBC: &str = "2.16.840.1.101.3.4.1.22";
const OID_AES_256_CBC: &str = "2.16.840.1.101.3.4.1.42";
const OID_DES_EDE3_CBC: &str = "1.2.840.113549.3.7";
const OID_RC2_CBC: &str = "1.2.840.113549.3.2";
const OID_DES_CBC: &str = "1.3.14.3.2.7";

/// `ERR_error_string_n()` of the error OpenSSL 3 queues when a PEM file
/// holds no key or certificate it can decode.
pub const DECODER_UNSUPPORTED: &str = "error:1E08010C:DECODER routines::unsupported";
/// ... when the passphrase of an encrypted key is wrong.
pub const BAD_DECRYPT: &str = "error:1C800064:Provider routines::bad decrypt";
/// ... when a PEM file has no block of the expected type.
pub const NO_START_LINE: &str = "error:0480006C:PEM routines::no start line";
/// ... when the RSA operation fails.
pub const RSA_LIB: &str = "error:1C880004:Provider routines::RSA lib";

/// A cipher of `openssl_pkcs7_encrypt()` (`OPENSSL_CIPHER_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cipher {
    Rc2_40,
    Rc2_64,
    Rc2_128,
    Des,
    Des3,
    Aes128,
    Aes192,
    Aes256,
}

impl Cipher {
    /// The key length in bytes.
    const fn key_len(self) -> usize {
        match self {
            Self::Rc2_40 => 5,
            Self::Rc2_64 | Self::Des => 8,
            Self::Rc2_128 | Self::Aes128 => 16,
            Self::Des3 | Self::Aes192 => 24,
            Self::Aes256 => 32,
        }
    }

    /// The IV (block) length in bytes.
    const fn iv_len(self) -> usize {
        match self {
            Self::Aes128 | Self::Aes192 | Self::Aes256 => 16,
            _ => 8,
        }
    }

    /// The `AlgorithmIdentifier` with the IV (RC2's parameters carry the
    /// effective key bits as RFC 2268's version).
    fn algorithm(self, iv: &[u8]) -> Vec<u8> {
        let rc2 = |version: u64| {
            der::sequence(&[
                &der::oid(OID_RC2_CBC),
                &der::sequence(&[&der::integer(version), &der::octet_string(iv)]),
            ])
        };
        let with_iv = |oid: &str| der::sequence(&[&der::oid(oid), &der::octet_string(iv)]);
        match self {
            Self::Rc2_40 => rc2(160),
            Self::Rc2_64 => rc2(120),
            Self::Rc2_128 => rc2(58),
            Self::Des => with_iv(OID_DES_CBC),
            Self::Des3 => with_iv(OID_DES_EDE3_CBC),
            Self::Aes128 => with_iv(OID_AES_128_CBC),
            Self::Aes192 => with_iv(OID_AES_192_CBC),
            Self::Aes256 => with_iv(OID_AES_256_CBC),
        }
    }

    /// CBC encryption with PKCS #7 padding.
    fn encrypt(self, key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
        fn run<C>(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>>
        where
            cbc::Encryptor<C>: KeyIvInit + BlockModeEncrypt,
            C: cbc::cipher::BlockCipherEncrypt,
        {
            let encryptor = cbc::Encryptor::<C>::new_from_slices(key, iv).ok()?;
            Some(encryptor.encrypt_padded_vec::<Pkcs7>(data))
        }
        match self {
            Self::Rc2_40 | Self::Rc2_64 | Self::Rc2_128 => {
                let bits = key.len() * 8;
                let cipher = rc2::Rc2::new_with_eff_key_len(key, bits);
                let encryptor = cbc::Encryptor::inner_iv_slice_init(cipher, iv).ok()?;
                Some(encryptor.encrypt_padded_vec::<Pkcs7>(data))
            }
            Self::Des => run::<des::Des>(key, iv, data),
            Self::Des3 => run::<des::TdesEde3>(key, iv, data),
            Self::Aes128 => run::<aes::Aes128>(key, iv, data),
            Self::Aes192 => run::<aes::Aes192>(key, iv, data),
            Self::Aes256 => run::<aes::Aes256>(key, iv, data),
        }
    }
}

/// Random bytes from the operating system.
fn random(len: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0; len];
    getrandom::fill(&mut bytes).map_err(|_| RSA_LIB.to_owned())?;
    Ok(bytes)
}

/// A private key from PEM (`PRIVATE KEY`, `ENCRYPTED PRIVATE KEY` with
/// `passphrase`, or `RSA PRIVATE KEY`), as `openssl_pkey_get_private()`
/// reads it; the error is `openssl_error_string()`'s.
///
/// # Errors
///
/// No RSA key, or a wrong passphrase.
pub fn private_key_from_pem(pem: &[u8], passphrase: &[u8]) -> Result<RsaPrivateKey, String> {
    if der::has_legacy_encryption(pem) {
        // A traditional encrypted key (`Proc-Type: 4,ENCRYPTED`): OpenSSL
        // decrypts it with MD5 and the PEM cipher, which this port does
        // not read.
        return Err(DECODER_UNSUPPORTED.to_owned());
    }
    for (label, der) in der::pem_blocks(pem) {
        let key = match label.as_str() {
            "PRIVATE KEY" => RsaPrivateKey::from_pkcs8_der(&der).ok(),
            "RSA PRIVATE KEY" => RsaPrivateKey::from_pkcs1_der(&der).ok(),
            "ENCRYPTED PRIVATE KEY" => {
                let info = rsa::pkcs8::EncryptedPrivateKeyInfoRef::try_from(der.as_slice())
                    .map_err(|_| DECODER_UNSUPPORTED.to_owned())?;
                let document = info
                    .decrypt(passphrase)
                    .map_err(|_| BAD_DECRYPT.to_owned())?;
                Some(
                    RsaPrivateKey::from_pkcs8_der(document.as_bytes())
                        .map_err(|_| DECODER_UNSUPPORTED.to_owned())?,
                )
            }
            _ => None,
        };
        if let Some(key) = key {
            return Ok(key);
        }
    }
    Err(DECODER_UNSUPPORTED.to_owned())
}

/// The RSA public key of a certificate.
fn public_key(certificate: &Certificate) -> Result<RsaPublicKey, String> {
    certificate
        .public_key_info()
        .and_then(|spki| RsaPublicKey::from_public_key_der(&spki).ok())
        .ok_or_else(|| DECODER_UNSUPPORTED.to_owned())
}

/// `RSA_PKCS1_PADDING` signature of SHA-256 (`EVP_PKEY_sign()` of the
/// `sha256WithRSAEncryption` digest info).
///
/// # Errors
///
/// The RSA operation failed.
pub fn sign_sha256(key: &RsaPrivateKey, data: &[u8]) -> Result<Vec<u8>, String> {
    let signing_key = SigningKey::<Sha256>::new(key.clone());
    signing_key
        .try_sign(data)
        .map(|signature| signature.to_vec())
        .map_err(|_| RSA_LIB.to_owned())
}

/// `SMIME_crlf_copy()`: each line ends with CRLF (`PKCS7_TEXT` adds a
/// `text/plain` header; `PKCS7_BINARY` copies as is).
#[must_use]
pub fn crlf_copy(data: &[u8], flags: i64) -> Vec<u8> {
    if flags & PKCS7_BINARY != 0 {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(data.len() + data.len() / 32);
    if flags & PKCS7_TEXT != 0 {
        out.extend_from_slice(b"Content-Type: text/plain\r\n\r\n");
    }
    // BIO_gets() with MAX_SMLEN (1024): a line, at most 1023 bytes.
    let mut rest = data;
    while !rest.is_empty() {
        let end = rest
            .iter()
            .take(1023)
            .position(|&b| b == b'\n')
            .map_or_else(|| rest.len().min(1023), |i| i + 1);
        let (line, next) = rest.split_at(end);
        rest = next;
        // strip_eol(): trailing CRs and LFs
        let mut len = line.len();
        let mut is_eol = false;
        while len > 0 {
            match line[len - 1] {
                b'\n' => is_eol = true,
                b'\r' => {}
                _ => break,
            }
            len -= 1;
        }
        if len > 0 {
            out.extend_from_slice(&line[..len]);
            if is_eol {
                out.extend_from_slice(b"\r\n");
            }
        } else if is_eol {
            out.extend_from_slice(b"\r\n");
        }
    }
    out
}

/// The S/MIME capabilities OpenSSL 3 adds to a signature: AES 256, 192
/// and 128, Triple DES, RC2 128 and 64, DES and RC2 40, in that order.
fn smime_capabilities() -> Vec<u8> {
    let cap = |oid: &str| der::sequence(&[&der::oid(oid)]);
    let rc2 = |bits: u64| der::sequence(&[&der::oid(OID_RC2_CBC), &der::integer(bits)]);
    der::sequence(&[
        &cap(OID_AES_256_CBC),
        &cap(OID_AES_192_CBC),
        &cap(OID_AES_128_CBC),
        &cap(OID_DES_EDE3_CBC),
        &rc2(128),
        &rc2(64),
        &cap(OID_DES_CBC),
        &rc2(40),
    ])
}

/// An `Attribute` with one value.
fn attribute(oid: &str, value: &[u8]) -> Vec<u8> {
    der::sequence(&[&der::oid(oid), &der::set_of(&[value.to_vec()])])
}

/// `PKCS7_sign($signcert, $pkey, $certs, $data, $flags)`: the DER of the
/// `ContentInfo`.
///
/// # Errors
///
/// The certificate has no issuer or serial number, or the RSA operation
/// failed.
pub fn sign(
    certificate: &Certificate,
    key: &RsaPrivateKey,
    extra_certs: &[Certificate],
    data: &[u8],
    flags: i64,
    time: i64,
) -> Result<Vec<u8>, String> {
    let content = crlf_copy(data, flags);
    let digest = Sha256::digest(&content).to_vec();

    let (signed_attributes, signature) = if flags & PKCS7_NOATTR == 0 {
        let mut attributes = vec![
            attribute(OID_CONTENT_TYPE, &der::oid(OID_DATA)),
            attribute(OID_SIGNING_TIME, &der::utc_time(time)),
            attribute(OID_MESSAGE_DIGEST, &der::octet_string(&digest)),
        ];
        if flags & PKCS7_NOSMIMECAP == 0 {
            attributes.push(attribute(OID_SMIME_CAPABILITIES, &smime_capabilities()));
        }
        let set = der::set_of(&attributes);
        let signature = sign_sha256(key, &set)?;
        // [0] IMPLICIT SET OF Attribute
        let mut implicit = set;
        implicit[0] = tag::CONTEXT_0;
        (implicit, signature)
    } else {
        (Vec::new(), sign_sha256(key, &content)?)
    };

    let issuer_and_serial = certificate
        .issuer_and_serial()
        .ok_or_else(|| DECODER_UNSUPPORTED.to_owned())?;
    let signer_info = der::sequence(&[
        &der::integer(1),
        &issuer_and_serial,
        &der::algorithm_null(OID_SHA256),
        &signed_attributes,
        &der::algorithm_null(OID_RSA_ENCRYPTION),
        &der::octet_string(&signature),
    ]);

    let content_info = if flags & PKCS7_DETACHED == 0 {
        der::sequence(&[
            &der::oid(OID_DATA),
            &der::tlv(tag::CONTEXT_0, &der::octet_string(&content)),
        ])
    } else {
        der::sequence(&[&der::oid(OID_DATA)])
    };
    let certificates = if flags & PKCS7_NOCERTS == 0 {
        let mut certs = certificate.der.clone();
        for extra in extra_certs {
            certs.extend_from_slice(&extra.der);
        }
        der::tlv(tag::CONTEXT_0, &certs)
    } else {
        Vec::new()
    };
    let signed_data = der::sequence(&[
        &der::integer(1),
        &der::set_of(&[der::algorithm_null(OID_SHA256)]),
        &content_info,
        &certificates,
        &der::set_of(&[signer_info]),
    ]);
    Ok(der::sequence(&[
        &der::oid(OID_SIGNED_DATA),
        &der::tlv(tag::CONTEXT_0, &signed_data),
    ]))
}

/// `PKCS7_encrypt($certs, $data, $cipher, $flags)`: the DER of the
/// `ContentInfo`.
///
/// # Errors
///
/// A certificate without an RSA key, or the RSA operation failed.
pub fn encrypt(
    certificates: &[Certificate],
    data: &[u8],
    cipher: Cipher,
    flags: i64,
) -> Result<Vec<u8>, String> {
    let content = crlf_copy(data, flags);
    let key = random(cipher.key_len())?;
    let iv = random(cipher.iv_len())?;
    let encrypted = cipher
        .encrypt(&key, &iv, &content)
        .ok_or_else(|| RSA_LIB.to_owned())?;

    let mut rng = rsa::rand_core::UnwrapErr(getrandom::SysRng);
    let mut recipients = Vec::with_capacity(certificates.len());
    for certificate in certificates {
        let public_key = public_key(certificate)?;
        let encrypted_key = public_key
            .encrypt(&mut rng, Pkcs1v15Encrypt, &key)
            .map_err(|_| RSA_LIB.to_owned())?;
        let issuer_and_serial = certificate
            .issuer_and_serial()
            .ok_or_else(|| DECODER_UNSUPPORTED.to_owned())?;
        recipients.push(der::sequence(&[
            &der::integer(0),
            &issuer_and_serial,
            &der::algorithm_null(OID_RSA_ENCRYPTION),
            &der::octet_string(&encrypted_key),
        ]));
    }

    let encrypted_content_info = der::sequence(&[
        &der::oid(OID_DATA),
        &cipher.algorithm(&iv),
        &der::tlv(tag::CONTEXT_0_PRIMITIVE, &encrypted),
    ]);
    let enveloped_data = der::sequence(&[
        &der::integer(0),
        &der::set_of(&recipients),
        &encrypted_content_info,
    ]);
    Ok(der::sequence(&[
        &der::oid(OID_ENVELOPED_DATA),
        &der::tlv(tag::CONTEXT_0, &enveloped_data),
    ]))
}

/// `B64_write_ASN1()`: base64 in lines of 64 characters, each ended by
/// a newline.
fn base64_lines(der: &[u8]) -> Vec<u8> {
    let encoded = base64::encode(der);
    let mut out = Vec::with_capacity(encoded.len() + encoded.len() / 64 + 1);
    for line in encoded.as_bytes().chunks(64) {
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    out
}

/// `SMIME_write_PKCS7($bio, $p7, $data, $flags)`: a detached signature as
/// `multipart/signed` with the canonical `data`, anything else as
/// `pkcs7-mime` of `smime_type`.
///
/// # Errors
///
/// The random generator failed.
pub fn smime_write(
    der: &[u8],
    data: Option<&[u8]>,
    smime_type: &str,
    flags: i64,
) -> Result<Vec<u8>, String> {
    let eol: &[u8] = if flags & SMIME_CRLFEOL != 0 {
        b"\r\n"
    } else {
        b"\n"
    };
    let eol_text = String::from_utf8_lossy(eol).into_owned();
    // PKCS #7 toggles SMIME_OLDMIME: the old types by default
    let prefix = if flags & SMIME_OLDMIME != 0 {
        "application/pkcs7-"
    } else {
        "application/x-pkcs7-"
    };
    let mut out = Vec::new();
    if let (Some(data), true) = (data, flags & PKCS7_DETACHED != 0) {
        let boundary: String = random(32)?
            .iter()
            .map(|b| {
                let c = b & 0xf;
                char::from(if c < 10 { b'0' + c } else { b'A' + c - 10 })
            })
            .collect();
        out.extend_from_slice(format!("MIME-Version: 1.0{eol_text}").as_bytes());
        out.extend_from_slice(
            format!(
                "Content-Type: multipart/signed; protocol=\"{prefix}signature\"; micalg=\"sha-256\"; boundary=\"----{boundary}\"{eol_text}{eol_text}"
            )
            .as_bytes(),
        );
        out.extend_from_slice(
            format!("This is an S/MIME signed message{eol_text}{eol_text}").as_bytes(),
        );
        out.extend_from_slice(format!("------{boundary}{eol_text}").as_bytes());
        out.extend_from_slice(&crlf_copy(data, flags));
        out.extend_from_slice(format!("{eol_text}------{boundary}{eol_text}").as_bytes());
        out.extend_from_slice(
            format!("Content-Type: {prefix}signature; name=\"smime.p7s\"{eol_text}").as_bytes(),
        );
        out.extend_from_slice(format!("Content-Transfer-Encoding: base64{eol_text}").as_bytes());
        out.extend_from_slice(
            format!("Content-Disposition: attachment; filename=\"smime.p7s\"{eol_text}{eol_text}")
                .as_bytes(),
        );
        out.extend_from_slice(&base64_lines(der));
        out.extend_from_slice(
            format!("{eol_text}------{boundary}--{eol_text}{eol_text}").as_bytes(),
        );
        return Ok(out);
    }
    out.extend_from_slice(format!("MIME-Version: 1.0{eol_text}").as_bytes());
    out.extend_from_slice(
        format!("Content-Disposition: attachment; filename=\"smime.p7m\"{eol_text}").as_bytes(),
    );
    out.extend_from_slice(
        format!(
            "Content-Type: {prefix}mime; smime-type={smime_type}; name=\"smime.p7m\"{eol_text}"
        )
        .as_bytes(),
    );
    out.extend_from_slice(
        format!("Content-Transfer-Encoding: base64{eol_text}{eol_text}").as_bytes(),
    );
    out.extend_from_slice(&base64_lines(der));
    out.extend_from_slice(eol);
    Ok(out)
}

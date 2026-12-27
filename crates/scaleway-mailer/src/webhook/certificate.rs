//! The certificate checks of `ScalewayRequestParser::verify()`: the parts
//! of ext/openssl it calls (`openssl_x509_read()`,
//! `openssl_x509_checkpurpose()` with `X509_PURPOSE_ANY`,
//! `openssl_pkey_get_public()` and `openssl_verify()`).
//!
//! Written from the PHP manual and RFC 5280. It accepts less than OpenSSL
//! does: only RSA keys and signatures, and only authorities of the given
//! file (PHP also trusts the system's authorities).
//!
//! Upstream: none

use std::time::SystemTime;

use rsa::PublicKey;
use rsa::signature::Verifier as _;
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};
use x509_cert::Certificate;
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::der::referenced::OwnedToRef as _;
use x509_cert::der::{DecodePem as _, Encode as _};
use x509_cert::ext::pkix::{BasicConstraints, KeyUsage};

/// The longest chain that is followed (OpenSSL's default depth).
const MAX_DEPTH: usize = 100;

/// The extensions whose meaning is checked here, or that say nothing about
/// a chain's validity: another one that is marked critical refuses the
/// certificate (RFC 5280, 4.2).
const KNOWN_EXTENSIONS: [&str; 6] = [
    // basicConstraints, keyUsage
    "2.5.29.19",
    "2.5.29.15",
    // extKeyUsage: every purpose is accepted (X509_PURPOSE_ANY)
    "2.5.29.37",
    // subjectAltName, subjectKeyIdentifier, authorityKeyIdentifier
    "2.5.29.17",
    "2.5.29.14",
    "2.5.29.35",
];

const SHA1_WITH_RSA: &str = "1.2.840.113549.1.1.5";
const SHA256_WITH_RSA: &str = "1.2.840.113549.1.1.11";
const SHA384_WITH_RSA: &str = "1.2.840.113549.1.1.12";
const SHA512_WITH_RSA: &str = "1.2.840.113549.1.1.13";

/// The digest of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Algorithm {
    /// `OPENSSL_ALGO_SHA1`.
    Sha1,
    /// `OPENSSL_ALGO_SHA256`.
    Sha256,
    /// SHA-384, of a certificate's signature.
    Sha384,
    /// SHA-512, of a certificate's signature.
    Sha512,
}

/// `1 === openssl_verify($data, $signature, $key, $algorithm)`.
fn verify_signature(key: &PublicKey, data: &[u8], signature: &[u8], algorithm: Algorithm) -> bool {
    use rsa::pkcs1v15::{Signature, VerifyingKey};

    let Ok(signature) = Signature::try_from(signature) else {
        return false;
    };
    match algorithm {
        Algorithm::Sha1 => VerifyingKey::<Sha1>::new(key.clone()).verify(data, &signature),
        Algorithm::Sha256 => VerifyingKey::<Sha256>::new(key.clone()).verify(data, &signature),
        Algorithm::Sha384 => VerifyingKey::<Sha384>::new(key.clone()).verify(data, &signature),
        Algorithm::Sha512 => VerifyingKey::<Sha512>::new(key.clone()).verify(data, &signature),
    }
    .is_ok()
}

/// The certificate's RSA public key.
fn public_key(certificate: &Certificate) -> Option<PublicKey> {
    PublicKey::try_from(
        certificate
            .tbs_certificate()
            .subject_public_key_info()
            .owned_to_ref(),
    )
    .ok()
}

/// Whether `issuer` signed `certificate`.
fn is_signed_by(certificate: &Certificate, issuer: &Certificate) -> bool {
    let algorithm = certificate.signature_algorithm();
    if algorithm != certificate.tbs_certificate().signature() {
        return false;
    }
    let is = |oid: &str| algorithm.oid == ObjectIdentifier::new_unwrap(oid);
    let digest = if is(SHA256_WITH_RSA) {
        Algorithm::Sha256
    } else if is(SHA384_WITH_RSA) {
        Algorithm::Sha384
    } else if is(SHA512_WITH_RSA) {
        Algorithm::Sha512
    } else if is(SHA1_WITH_RSA) {
        Algorithm::Sha1
    } else {
        return false;
    };
    let (Ok(signed), Some(signature), Some(key)) = (
        certificate.tbs_certificate().to_der(),
        certificate.signature().as_bytes(),
        public_key(issuer),
    ) else {
        return false;
    };
    verify_signature(&key, &signed, signature, digest)
}

/// Whether the certificate is in its validity period at `now` and has no
/// critical extension that is not checked.
fn is_acceptable(certificate: &Certificate, now: SystemTime) -> bool {
    let tbs = certificate.tbs_certificate();
    let validity = tbs.validity();
    validity.not_before.to_system_time() <= now
        && now <= validity.not_after.to_system_time()
        && tbs.extensions().is_none_or(|extensions| {
            extensions.iter().all(|extension| {
                !extension.critical
                    || KNOWN_EXTENSIONS
                        .iter()
                        .any(|oid| extension.extn_id == ObjectIdentifier::new_unwrap(oid))
            })
        })
}

/// Whether the certificate is an authority that may sign certificates with
/// `below` intermediate authorities under it.
fn may_issue(certificate: &Certificate, below: usize) -> bool {
    let tbs = certificate.tbs_certificate();
    let Ok(Some((_, constraints))) = tbs.get_extension::<BasicConstraints>() else {
        return false;
    };
    let Ok(usage) = tbs.get_extension::<KeyUsage>() else {
        return false;
    };
    constraints.ca
        && constraints
            .path_len_constraint
            .is_none_or(|max| below <= usize::from(max))
        && usage.is_none_or(|(_, usage)| usage.key_cert_sign())
}

/// Whether an authority of `trusted` issued `certificate`, up to a
/// self-signed one, with `below` intermediate authorities under the issuer.
fn is_issued_by_trusted(
    certificate: &Certificate,
    trusted: &[Certificate],
    now: SystemTime,
    below: usize,
) -> bool {
    below < MAX_DEPTH.min(trusted.len())
        && trusted.iter().any(|issuer| {
            let tbs = issuer.tbs_certificate();
            tbs.subject() == certificate.tbs_certificate().issuer()
                && is_acceptable(issuer, now)
                && may_issue(issuer, below)
                && is_signed_by(certificate, issuer)
                && if tbs.issuer() == tbs.subject() {
                    is_signed_by(issuer, issuer)
                } else {
                    is_issued_by_trusted(issuer, trusted, now, below + 1)
                }
        })
}

/// The first certificate of a PEM text (`openssl_x509_read()`).
fn read(pem: &[u8]) -> Option<Certificate> {
    const BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
    const END: &[u8] = b"-----END CERTIFICATE-----";
    let find = |text: &[u8], part: &[u8]| text.windows(part.len()).position(|w| w == part);

    let pem = pem.get(find(pem, BEGIN)?..)?;
    let pem = pem.get(..find(pem, END)? + END.len())?;
    Certificate::from_pem(pem).ok()
}

/// `ScalewayRequestParser::verify()`: whether `signature` is the one of
/// `data` by the key of the PEM certificate `certificate`, which an
/// authority of the PEM file `trust_chain` issued and which is valid at
/// `now`.
pub(super) fn verify(
    certificate: &[u8],
    trust_chain: &[u8],
    now: SystemTime,
    data: &[u8],
    signature: &[u8],
    algorithm: Algorithm,
) -> bool {
    let (Some(certificate), Ok(trusted)) =
        (read(certificate), Certificate::load_pem_chain(trust_chain))
    else {
        return false;
    };
    is_acceptable(&certificate, now)
        && is_issued_by_trusted(&certificate, &trusted, now, 0)
        && public_key(&certificate)
            .is_some_and(|key| verify_signature(&key, data, signature, algorithm))
}

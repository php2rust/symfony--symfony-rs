//! The TLS client of `SocketStream`: what PHP's OpenSSL streams do for
//! `ssl://` and `stream_socket_enable_crypto()` with the context's `ssl`
//! options, on rustls with the `ring` provider (pure Rust), set up as
//! symfony-http-client's `NativeHttpClient` wrapper sets it up.
//!
//! - TLS 1.2 or 1.3 (PHP's OpenSSL also offers older versions;
//!   `crypto_method` only chooses between these two).
//! - The trusted roots are `cafile` and `capath` when given, else the
//!   system's store, as OpenSSL's default paths are. A `cafile` without a
//!   certificate fails with PHP's warning.
//! - `verify_peer`, `verify_peer_name`, `peer_name`, `allow_self_signed`
//!   (a single self-signed certificate, OpenSSL's
//!   `X509_V_ERR_DEPTH_ZERO_SELF_SIGNED_CERT`), `local_cert`, `local_pk`
//!   and `passphrase` (an encrypted PKCS #8 key), `peer_fingerprint`.
//! - `ciphers`: an OpenSSL cipher list chooses among rustls's TLS 1.2
//!   suites (by their OpenSSL names, or all of them for a keyword such as
//!   `DEFAULT` or `HIGH`); a list that names none fails as OpenSSL does
//!   (`Failed setting cipher list`). TLS 1.3 suites are not chosen by
//!   `ciphers` in OpenSSL either.
//! - A failed handshake is PHP's warning with OpenSSL's error text for a
//!   certificate that does not verify; other failures give rustls's text.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::io;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use md5::Md5;
use php_value::array::Key;
use php_value::{PhpArray, Value};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore,
    SignatureScheme, StreamOwned,
};
use sha1::Sha1;
use sha2::{Digest, Sha256};

/// A TLS connection.
pub type TlsStream = StreamOwned<ClientConnection, TcpStream>;

/// `$options['ssl'][$name]`.
pub fn ssl_option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    match options.get(&Key::from("ssl")) {
        Some(Value::Array(ssl)) => ssl.get(&Key::from(name)).filter(|v| !v.is_null()),
        _ => None,
    }
}

fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    ssl_option(options, name)
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

fn flag(options: &PhpArray, name: &str, default: bool) -> bool {
    ssl_option(options, name).map_or(default, Value::is_truthy)
}

/// TLS over `socket` for `peer_name`, checked as the `ssl` options say.
///
/// # Errors
///
/// The text of PHP's warning.
pub fn handshake(socket: TcpStream, host: &str, options: &PhpArray) -> Result<TlsStream, String> {
    let config = client_config(options)?;
    let peer_name = string_option(options, "peer_name")
        .unwrap_or_else(|| host.trim_matches(['[', ']']).to_owned());
    let server_name = ServerName::try_from(peer_name)
        .map_err(|e| format!("SSL operation failed with code 1. OpenSSL Error messages:\n{e}"))?;
    let connection =
        ClientConnection::new(Arc::new(config), server_name).map_err(|e| e.to_string())?;
    let mut stream = StreamOwned::new(connection, socket);
    while stream.conn.is_handshaking() {
        stream
            .conn
            .complete_io(&mut stream.sock)
            .map_err(|e| handshake_error(&e))?;
    }
    if let Some(expected) = ssl_option(options, "peer_fingerprint") {
        let leaf = stream
            .conn
            .peer_certificates()
            .and_then(|certs| certs.first())
            .map(|c| c.as_ref().to_vec())
            .ok_or_else(|| "peer_fingerprint match failure".to_owned())?;
        check_fingerprint(&leaf, expected)?;
    }
    Ok(stream)
}

/// PHP's warning for a failed handshake.
fn handshake_error(error: &io::Error) -> String {
    let text = match error
        .get_ref()
        .and_then(|e| e.downcast_ref::<rustls::Error>())
    {
        Some(rustls::Error::InvalidCertificate(_)) => {
            "error:0A000086:SSL routines::certificate verify failed".to_owned()
        }
        Some(error) => error.to_string(),
        None => error.to_string(),
    };
    format!("SSL operation failed with code 1. OpenSSL Error messages:\n{text}")
}

/// `peer_fingerprint`: a hash (`md5` for 32 digits, `sha1` for 40) or an
/// array of algorithm and hash.
fn check_fingerprint(leaf: &[u8], expected: &Value) -> Result<(), String> {
    let matches = |algorithm: &str, hash: &[u8]| {
        let digest = match algorithm {
            "md5" => Md5::digest(leaf).to_vec(),
            "sha1" => Sha1::digest(leaf).to_vec(),
            "sha256" => Sha256::digest(leaf).to_vec(),
            _ => return false,
        };
        let hex = digest.iter().fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
        hex.as_bytes().eq_ignore_ascii_case(hash)
    };
    let ok = match expected {
        Value::Array(hashes) => hashes.iter().all(|(algorithm, hash)| {
            hash.to_php_string().is_some_and(|h| {
                matches(&String::from_utf8_lossy(&algorithm.bytes()), h.as_bytes())
            })
        }),
        value => value.to_php_string().is_some_and(|hash| {
            let hash = hash.as_bytes();
            match hash.len() {
                32 => matches("md5", hash),
                40 => matches("sha1", hash),
                _ => false,
            }
        }),
    };
    if ok {
        Ok(())
    } else {
        Err("peer_fingerprint match failure".to_owned())
    }
}

/// The OpenSSL names of rustls's TLS 1.2 suites.
const TLS12_SUITES: &[(&str, rustls::CipherSuite)] = &[
    (
        "ECDHE-ECDSA-AES256-GCM-SHA384",
        rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384,
    ),
    (
        "ECDHE-ECDSA-AES128-GCM-SHA256",
        rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256,
    ),
    (
        "ECDHE-ECDSA-CHACHA20-POLY1305",
        rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256,
    ),
    (
        "ECDHE-RSA-AES256-GCM-SHA384",
        rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384,
    ),
    (
        "ECDHE-RSA-AES128-GCM-SHA256",
        rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256,
    ),
    (
        "ECDHE-RSA-CHACHA20-POLY1305",
        rustls::CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256,
    ),
];

/// OpenSSL cipher-list keywords that take in all of the suites above.
const CIPHER_KEYWORDS: &[&str] = &[
    "DEFAULT",
    "ALL",
    "COMPLEMENTOFDEFAULT",
    "HIGH",
    "SECURE128",
    "SECURE192",
    "SUITEB128",
    "SUITEB192",
    "TLSv1.2",
    "kECDHE",
    "kEECDH",
    "ECDHE",
    "EECDH",
    "AESGCM",
    "AES",
    "AES128",
    "AES256",
    "CHACHA20",
    "ECDSA",
    "aECDSA",
    "RSA",
    "aRSA",
    "SHA256",
    "SHA384",
    "AEAD",
];

/// The TLS 1.2 suites a `ciphers` list chooses, or `None` when it
/// chooses none.
fn chosen_suites(list: &str) -> Option<Vec<rustls::CipherSuite>> {
    let mut chosen: Vec<rustls::CipherSuite> = Vec::new();
    for item in list.split([':', ',', ' ']).filter(|s| !s.is_empty()) {
        if item.starts_with(['!', '-', '@']) {
            continue;
        }
        let item = item.trim_start_matches('+');
        for part in item.split('+') {
            if CIPHER_KEYWORDS.contains(&part) {
                chosen.extend(TLS12_SUITES.iter().map(|(_, suite)| *suite));
            } else if let Some((_, suite)) = TLS12_SUITES.iter().find(|(name, _)| *name == part) {
                chosen.push(*suite);
            }
        }
    }
    (!chosen.is_empty()).then_some(chosen)
}

#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn client_config(options: &PhpArray) -> Result<ClientConfig, String> {
    let mut provider = rustls::crypto::ring::default_provider();
    if let Some(ciphers) = string_option(options, "ciphers") {
        let chosen =
            chosen_suites(&ciphers).ok_or_else(|| "Failed setting cipher list".to_owned())?;
        provider.cipher_suites.retain(|suite| {
            suite.version() == &rustls::version::TLS13 || chosen.contains(&suite.suite())
        });
    }
    let provider = Arc::new(provider);
    // TLS 1.3 alone when only its bit is set; else 1.2 and 1.3.
    let crypto_method = ssl_option(options, "crypto_method").map_or(0, php_value::ops::to_int);
    let versions: &[&rustls::SupportedProtocolVersion] =
        if crypto_method != 0 && crypto_method & !0x41 == 0 {
            &[&rustls::version::TLS13]
        } else {
            rustls::DEFAULT_VERSIONS
        };
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_protocol_versions(versions)
        .map_err(|e| e.to_string())?;

    let verify_peer = flag(options, "verify_peer", true);
    let verifier = if verify_peer {
        let roots = Arc::new(roots(options)?);
        let webpki = WebPkiServerVerifier::builder_with_provider(roots, Arc::clone(&provider))
            .build()
            .map_err(|e| e.to_string())?;
        Verifier {
            inner: Some(webpki),
            check_name: flag(options, "verify_peer_name", true),
            allow_self_signed: flag(options, "allow_self_signed", false),
            provider,
        }
    } else {
        Verifier {
            inner: None,
            check_name: false,
            allow_self_signed: false,
            provider,
        }
    };
    let builder = builder
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier));

    match string_option(options, "local_cert") {
        Some(cert) => {
            let chain_error = || {
                format!(
                    "Unable to set local cert chain file `{cert}'; Check that your cafile/capath settings include details of your certificate and its issuer"
                )
            };
            let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&cert)
                .map_err(|_| chain_error())?
                .filter_map(Result::ok)
                .collect();
            if certs.is_empty() {
                return Err(chain_error());
            }
            let key_file = string_option(options, "local_pk").unwrap_or_else(|| cert.clone());
            let passphrase = string_option(options, "passphrase").unwrap_or_default();
            let key = private_key(Path::new(&key_file), &passphrase)
                .ok_or_else(|| format!("Unable to set private key file `{key_file}'"))?;
            builder
                .with_client_auth_cert(certs, key)
                .map_err(|e| e.to_string())
        }
        None => Ok(builder.with_no_client_auth()),
    }
}

/// The private key of a PEM file: an encrypted PKCS #8 key is decrypted
/// with `passphrase`.
fn private_key(path: &Path, passphrase: &str) -> Option<PrivateKeyDer<'static>> {
    if let Ok(key) = PrivateKeyDer::from_pem_file(path) {
        return Some(key);
    }
    let pem = std::fs::read_to_string(path).ok()?;
    let (label, der) = pkcs8::der::pem::decode_vec(pem.as_bytes()).ok()?;
    if label != "ENCRYPTED PRIVATE KEY" {
        return None;
    }
    let info = pkcs8::EncryptedPrivateKeyInfoRef::try_from(der.as_slice()).ok()?;
    let document = info.decrypt(passphrase.as_bytes()).ok()?;
    Some(PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        document.as_bytes().to_vec(),
    )))
}

/// `cafile` and `capath`, else the system's store.
fn roots(options: &PhpArray) -> Result<RootCertStore, String> {
    let mut store = RootCertStore::empty();
    let cafile = string_option(options, "cafile");
    let capath = string_option(options, "capath");
    if let Some(cafile) = &cafile {
        let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cafile)
            .map_or_else(
                |_| Vec::new(),
                |certs| certs.filter_map(Result::ok).collect(),
            );
        let (added, _) = store.add_parsable_certificates(certs);
        if added == 0 {
            return Err(format!("no valid certs found cafile stream: `{cafile}'"));
        }
    }
    if let Some(capath) = &capath
        && let Ok(entries) = std::fs::read_dir(capath)
    {
        let files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        for file in files {
            if let Ok(certs) = CertificateDer::pem_file_iter(&file) {
                store.add_parsable_certificates(certs.filter_map(Result::ok));
            }
        }
    }
    if cafile.is_none() && capath.is_none() {
        store.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    }
    Ok(store)
}

/// `verify_peer`, `verify_peer_name` and `allow_self_signed`.
#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "PHP's ssl context options")]
struct Verifier {
    inner: Option<Arc<WebPkiServerVerifier>>,
    check_name: bool,
    allow_self_signed: bool,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl Verifier {
    /// A single self-signed certificate, checked against itself.
    fn verify_self_signed(
        &self,
        end_entity: &CertificateDer<'_>,
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mut store = RootCertStore::empty();
        store.add(end_entity.clone().into_owned())?;
        let webpki = WebPkiServerVerifier::builder_with_provider(
            Arc::new(store),
            Arc::clone(&self.provider),
        )
        .build()
        .map_err(|e| rustls::Error::General(e.to_string()))?;
        match webpki.verify_server_cert(end_entity, &[], server_name, &[], now) {
            // A self-signed certificate is often a CA one.
            Err(rustls::Error::InvalidCertificate(CertificateError::Other(_))) | Ok(_) => {
                Ok(ServerCertVerified::assertion())
            }
            other => other,
        }
    }

    /// The handshake signature, checked with the certificate's public key
    /// alone: with `verify_peer` off, OpenSSL takes any certificate but
    /// still checks that the server holds its key.
    fn verify_with_key(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let bad = || rustls::Error::InvalidCertificate(CertificateError::BadEncoding);
        let (algorithm, key) = subject_public_key(cert.as_ref()).ok_or_else(bad)?;
        let candidates = self
            .provider
            .signature_verification_algorithms
            .mapping
            .iter()
            .filter(|(scheme, _)| *scheme == dss.scheme)
            .flat_map(|(_, algorithms)| algorithms.iter());
        let mut error = rustls::Error::InvalidCertificate(
            CertificateError::UnsupportedSignatureAlgorithmForPublicKeyContext {
                signature_algorithm_id: Vec::new(),
                public_key_algorithm_id: algorithm.to_vec(),
            },
        );
        for candidate in candidates {
            if candidate.public_key_alg_id().as_ref() != algorithm {
                continue;
            }
            match candidate.verify_signature(key, message, dss.signature()) {
                Ok(()) => return Ok(HandshakeSignatureValid::assertion()),
                Err(_) => {
                    error = rustls::Error::InvalidCertificate(CertificateError::BadSignature);
                }
            }
        }
        Err(error)
    }
}

/// One DER element: its tag, its contents and what follows it.
fn der_element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > size_of::<usize>() || rest.len() < count {
            return None;
        }
        let (bytes, rest) = rest.split_at(count);
        let length = bytes
            .iter()
            .fold(0_usize, |length, b| (length << 8) | usize::from(*b));
        (length, rest)
    };
    if rest.len() < length {
        return None;
    }
    let (contents, rest) = rest.split_at(length);
    Some((tag, contents, rest))
}

/// The contents of the certificate's `AlgorithmIdentifier` (without its
/// SEQUENCE header, as webpki compares them) and its public key bits.
fn subject_public_key(cert: &[u8]) -> Option<(&[u8], &[u8])> {
    const SEQUENCE: u8 = 0x30;
    let (SEQUENCE, certificate, _) = der_element(cert)? else {
        return None;
    };
    let (SEQUENCE, mut tbs, _) = der_element(certificate)? else {
        return None;
    };
    // [0] version, absent in a v1 certificate.
    if tbs.first() == Some(&0xa0) {
        tbs = der_element(tbs)?.2;
    }
    // serialNumber, signature, issuer, validity, subject.
    for _ in 0..5 {
        tbs = der_element(tbs)?.2;
    }
    let (SEQUENCE, spki, _) = der_element(tbs)? else {
        return None;
    };
    let (SEQUENCE, algorithm, rest) = der_element(spki)? else {
        return None;
    };
    let (0x03, bits, _) = der_element(rest)? else {
        return None;
    };
    // The bit string's count of unused bits is 0 for a key.
    let (0, key) = bits.split_first()? else {
        return None;
    };
    Some((algorithm, key))
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let Some(inner) = &self.inner else {
            return Ok(ServerCertVerified::assertion());
        };
        let result = match inner.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Err(rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer))
                if self.allow_self_signed && intermediates.is_empty() =>
            {
                self.verify_self_signed(end_entity, server_name, now)
            }
            other => other,
        };
        match result {
            Err(rustls::Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) if !self.check_name => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        if self.inner.is_none() {
            return self.verify_with_key(message, cert, dss);
        }
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        if self.inner.is_none() {
            return self.verify_with_key(message, cert, dss);
        }
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::chosen_suites;

    #[test]
    fn cipher_lists() {
        assert_eq!(chosen_suites("HIGH:!aNULL:!MD5").map(|s| s.len()), Some(6));
        assert_eq!(
            chosen_suites("ECDHE-RSA-AES128-GCM-SHA256").map(|s| s.len()),
            Some(1)
        );
        assert_eq!(chosen_suites("RC4-MD5:!ALL"), None);
        assert_eq!(chosen_suites("nonsense"), None);
    }
}

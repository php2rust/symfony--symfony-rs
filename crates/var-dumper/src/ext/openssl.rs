//! `ext/openssl`'s `OpenSSLAsymmetricKey` and
//! `OpenSSLCertificateSigningRequest` on the `rsa` and `x509-cert` crates:
//! `openssl_pkey_new()` (RSA only), `openssl_pkey_get_details()`,
//! `openssl_csr_new()` and `openssl_csr_get_subject()`.
//!
//! Without a configuration, a key has 2048 bits (OpenSSL's default
//! `default_bits`) and a CSR is signed with SHA-1, as PHP 8.4.27 does with
//! its stock `openssl.cnf`. The subject's strings are encoded as OpenSSL
//! encodes them: `countryName` as a `PrintableString`, `emailAddress` as an
//! `IA5String`, the others as `UTF8String`s. Only the subject fields below are
//! known; other key types (DSA, DH, EC) are refused.
//!
//! Upstream: none

use std::sync::LazyLock;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::traits::{PrivateKeyParts, PublicKeyParts};
use rsa::{PrivateKey, PublicKey};
use x509_cert::attr::AttributeTypeAndValue;
use x509_cert::builder::{Builder, RequestBuilder};
use x509_cert::der::asn1::{Any, SetOfVec};
use x509_cert::der::oid::ObjectIdentifier;
use x509_cert::der::{Decode, Encode, Tag};
use x509_cert::name::{Name, RdnSequence, RelativeDistinguishedName};
use x509_cert::request::CertReq;

/// `OPENSSL_KEYTYPE_RSA`.
pub const KEYTYPE_RSA: i64 = 0;

/// The subject fields: OID, long name, short name, string tag.
const FIELDS: &[(&str, &str, &str, Tag)] = &[
    ("2.5.4.6", "countryName", "C", Tag::PrintableString),
    ("2.5.4.8", "stateOrProvinceName", "ST", Tag::Utf8String),
    ("2.5.4.7", "localityName", "L", Tag::Utf8String),
    ("2.5.4.10", "organizationName", "O", Tag::Utf8String),
    ("2.5.4.11", "organizationalUnitName", "OU", Tag::Utf8String),
    ("2.5.4.3", "commonName", "CN", Tag::Utf8String),
    (
        "1.2.840.113549.1.9.1",
        "emailAddress",
        "emailAddress",
        Tag::Ia5String,
    ),
];

fn internal(name: &str) -> ClassInfo {
    let mut info = ClassInfo::new(name);
    info.internal = true;
    info
}

static KEY: LazyLock<ClassInfo> = LazyLock::new(|| internal("OpenSSLAsymmetricKey"));
static CSR: LazyLock<ClassInfo> = LazyLock::new(|| internal("OpenSSLCertificateSigningRequest"));

fn error(message: impl std::fmt::Display) -> Thrown {
    Thrown::new("Error", format!("openssl: {message}"), 0)
}

/// A big number as `BN_bn2bin()` writes it: big-endian, no leading zeros.
fn bin(bytes: &[u8]) -> Value {
    let start = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());
    Value::String(bytes[start..].into())
}

/// `OpenSSLAsymmetricKey`: an RSA key pair or public key.
#[derive(Debug)]
pub struct OpenSslAsymmetricKey {
    private: Option<PrivateKey>,
    public: PublicKey,
}

impl OpenSslAsymmetricKey {
    /// `openssl_pkey_new($options)`: `private_key_bits` (2048) and
    /// `private_key_type` (RSA).
    ///
    /// # Errors
    ///
    /// An `Error` for another key type or a size RSA refuses.
    pub fn new(options: &PhpArray) -> Result<Self, Thrown> {
        let bits = options
            .get(&Key::from("private_key_bits"))
            .map_or(2048, php_value::ops::to_int);
        let key_type = options
            .get(&Key::from("private_key_type"))
            .map_or(KEYTYPE_RSA, php_value::ops::to_int);
        if key_type != KEYTYPE_RSA {
            return Err(error(format!("not supported: key type {key_type}")));
        }
        let bits = usize::try_from(bits).map_err(error)?;
        let private = PrivateKey::new(&mut getrandom::SysRng, bits).map_err(error)?;
        Ok(Self {
            public: private.to_public_key(),
            private: Some(private),
        })
    }

    /// `openssl_pkey_get_details($key)`: `bits`, `key` (the public key in
    /// PEM), `rsa` (its numbers) and `type`.
    ///
    /// # Errors
    ///
    /// An `Error` when the public key cannot be encoded.
    pub fn get_details(&self) -> Result<PhpArray, Thrown> {
        let mut details = PhpArray::new();
        details.insert("bits", Value::Int(i64::from(self.public.n().bit_width())));
        let pem = self
            .public
            .to_public_key_pem(LineEnding::LF)
            .map_err(error)?;
        details.insert("key", Value::from(pem.as_str()));
        let mut rsa = PhpArray::new();
        rsa.insert("n", bin(&self.public.n().to_be_bytes()));
        rsa.insert("e", bin(&self.public.e().to_be_bytes()));
        if let Some(private) = &self.private {
            rsa.insert("d", bin(&private.d().to_be_bytes()));
            for (name, prime) in ["p", "q"].iter().zip(private.primes()) {
                rsa.insert(*name, bin(&prime.to_be_bytes()));
            }
            if let Some(dp) = private.dp() {
                rsa.insert("dmp1", bin(&dp.to_be_bytes()));
            }
            if let Some(dq) = private.dq() {
                rsa.insert("dmq1", bin(&dq.to_be_bytes()));
            }
            if let Some(qinv) = private.crt_coefficient() {
                rsa.insert("iqmp", bin(&qinv.to_be_bytes()));
            }
        }
        details.insert("rsa", Value::Array(rsa));
        details.insert("type", Value::Int(KEYTYPE_RSA));
        Ok(details)
    }
}

impl PhpObject for OpenSslAsymmetricKey {
    fn class(&self) -> &'static str {
        "OpenSSLAsymmetricKey"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&KEY)
    }
}

/// `OpenSSLCertificateSigningRequest`: the request's DER.
#[derive(Debug)]
pub struct OpenSslCsr {
    der: Vec<u8>,
}

impl OpenSslCsr {
    /// `openssl_csr_new($distinguishedNames, $privateKey)`, signed with
    /// SHA-1.
    ///
    /// # Errors
    ///
    /// An `Error` for a field this port does not know, a key without its
    /// private part, or an encoding failure.
    pub fn new(distinguished_names: &PhpArray, key: &OpenSslAsymmetricKey) -> Result<Self, Thrown> {
        let private = key
            .private
            .clone()
            .ok_or_else(|| error("a CSR needs a private key"))?;
        let mut rdns = Vec::new();
        for (name, value) in distinguished_names.iter() {
            let name =
                String::from_utf8_lossy(crate::string(&Value::from(name.clone())).as_bytes())
                    .into_owned();
            let (oid, _, _, tag) = FIELDS
                .iter()
                .find(|(_, long, short, _)| *long == name || *short == name)
                .ok_or_else(|| error(format!("not supported: subject field {name}")))?;
            let value = crate::string(value);
            let attribute = AttributeTypeAndValue {
                oid: ObjectIdentifier::new(oid).map_err(error)?,
                value: Any::new(*tag, value.as_bytes()).map_err(error)?,
            };
            let set = SetOfVec::try_from(vec![attribute]).map_err(error)?;
            rdns.push(RelativeDistinguishedName::from(set));
        }
        // a Name is made from its DER: x509-cert checks the strings
        let subject =
            Name::from_der(&RdnSequence::from(rdns).to_der().map_err(error)?).map_err(error)?;
        let signer = rsa::pkcs1v15::SigningKey::<sha1::Sha1>::new(private);
        let request = RequestBuilder::new(subject)
            .map_err(error)?
            .build::<_, rsa::pkcs1v15::Signature>(&signer)
            .map_err(error)?;
        Ok(Self {
            der: request.to_der().map_err(error)?,
        })
    }

    /// The request in DER (`openssl_csr_export()` without the PEM
    /// armour).
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// `openssl_csr_get_subject($csr, $shortNames)`.
    ///
    /// # Errors
    ///
    /// An `Error` when the request cannot be read.
    pub fn get_subject(&self, short_names: bool) -> Result<PhpArray, Thrown> {
        let request = CertReq::from_der(&self.der).map_err(error)?;
        let mut subject = PhpArray::new();
        for rdn in request.info.subject.as_ref().iter() {
            for attribute in rdn.as_ref().iter() {
                let oid = attribute.oid.to_string();
                let names = FIELDS.iter().find(|(o, ..)| *o == oid);
                let name = match names {
                    Some((_, long, short, _)) => {
                        if short_names {
                            (*short).to_owned()
                        } else {
                            (*long).to_owned()
                        }
                    }
                    None => oid,
                };
                subject.insert(name.as_str(), Value::String(attribute.value.value().into()));
            }
        }
        Ok(subject)
    }
}

impl PhpObject for OpenSslCsr {
    fn class(&self) -> &'static str {
        "OpenSSLCertificateSigningRequest"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CSR)
    }
}

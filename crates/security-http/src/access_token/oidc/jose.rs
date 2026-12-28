//! The subset of web-token/jwt-library (`Jose\Component\...`) that the OIDC
//! token handlers and generator use: JWKs and key sets, the algorithm
//! manager with the ECDSA, RSA and HMAC algorithms, compact JWS (build,
//! serialize, unserialize, verify) and the header and claim checkers.
//! Written from the library's documented behaviour (MIT); the arithmetic is
//! in the `RustCrypto` crates `p256`, `p384`, `p521`, `rsa` and `hmac`
//! (PLAN.md row "OIDC's JOSE").
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, decode_assoc, encode,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_security_core::Error;

/// `Jose\Component\Checker\InvalidClaimException`.
pub const INVALID_CLAIM_EXCEPTION: &str = "Jose\\Component\\Checker\\InvalidClaimException";
/// `Jose\Component\Checker\MissingMandatoryClaimException`.
pub const MISSING_MANDATORY_CLAIM_EXCEPTION: &str =
    "Jose\\Component\\Checker\\MissingMandatoryClaimException";
/// `Jose\Component\Checker\MissingMandatoryHeaderParameterException`.
pub const MISSING_MANDATORY_HEADER_EXCEPTION: &str =
    "Jose\\Component\\Checker\\MissingMandatoryHeaderParameterException";
/// `Jose\Component\Checker\InvalidHeaderException`.
pub const INVALID_HEADER_EXCEPTION: &str = "Jose\\Component\\Checker\\InvalidHeaderException";

pub(crate) fn invalid_argument(message: impl Into<String>) -> Error {
    Error::php("InvalidArgumentException", message)
}

/// `Base64UrlSafe::encodeUnpadded()`.
pub fn base64url_encode(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// `Base64UrlSafe::decodeNoPadding()`: `None` for padding or a character
/// outside the URL-safe alphabet.
pub fn base64url_decode(text: &[u8]) -> Option<Vec<u8>> {
    if !text
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_')
        || text.len() % 4 == 1
    {
        return None;
    }
    let mut standard: Vec<u8> = text
        .iter()
        .map(|c| match c {
            b'-' => b'+',
            b'_' => b'/',
            c => *c,
        })
        .collect();
    while !standard.len().is_multiple_of(4) {
        standard.push(b'=');
    }
    php2rs_compatibility_tools::value::base64::decode_strict(&standard)
}

/// `JsonConverter::encode()`: `json_encode()` with
/// `JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR`.
///
/// # Errors
///
/// `\JsonException` for a value `json_encode()` refuses.
pub fn json_encode(value: &Value) -> Result<String, Error> {
    let encoded = encode(value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE, 512)
        .map_err(|e| Error::php("JsonException", format!("{e:?}")))?;
    match (encoded.json, encoded.error) {
        (Some(json), None) => Ok(json),
        (_, error) => Err(Error::php("JsonException", format!("{error:?}"))),
    }
}

/// `$array[$key] ?? null`.
pub(crate) fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `Jose\Component\Core\JWK`: a JSON Web Key, its parameters as given.
#[derive(Debug, Clone, PartialEq)]
pub struct Jwk {
    values: PhpArray,
}

impl Jwk {
    /// `new JWK($values)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a `kty` parameter.
    pub fn new(values: PhpArray) -> Result<Self, Error> {
        if get(&values, "kty").is_none() {
            return Err(invalid_argument("The parameter \"kty\" is mandatory."));
        }
        Ok(Self { values })
    }

    /// `all()`.
    pub const fn all(&self) -> &PhpArray {
        &self.values
    }

    /// `has($key)`.
    pub fn has(&self, key: &str) -> bool {
        get(&self.values, key).is_some()
    }

    /// `get($key)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the key has no such parameter.
    pub fn get(&self, key: &str) -> Result<&Value, Error> {
        get(&self.values, key).ok_or_else(|| {
            invalid_argument(format!("The value identified by \"{key}\" does not exist."))
        })
    }

    /// `thumbprint('sha256')`: the thumbprint of RFC 7638 (of RFC 9964 for
    /// an `AKP` key).
    ///
    /// # Errors
    ///
    /// `InvalidKeyException` for an `AKP` key without `alg`, or members
    /// that JSON cannot hold.
    pub fn thumbprint(&self) -> Result<String, Error> {
        use sha2::Digest as _;

        let members: &[&str] = if self.string("kty").as_deref() == Some("AKP") {
            if !self.has("alg") {
                return Err(invalid_argument(
                    "Unable to compute the thumbprint of an AKP key without \"alg\".",
                ));
            }
            &["alg", "kty", "pub"]
        } else {
            &["crv", "e", "k", "kty", "n", "x", "y"]
        };
        let mut values = PhpArray::new();
        for member in members {
            if let Some(value) = get(&self.values, member) {
                values.insert(*member, value.clone());
            }
        }
        let input = json_encode(&Value::Array(values))
            .map_err(|_| invalid_argument("Unable to compute the key thumbprint"))?;

        Ok(base64url_encode(&sha2::Sha256::digest(input.as_bytes())))
    }

    pub(crate) fn string(&self, key: &str) -> Option<String> {
        match get(&self.values, key) {
            Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }
    }
}

/// `Jose\Component\Core\JWKSet`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JwkSet {
    keys: Vec<Jwk>,
}

impl JwkSet {
    /// `new JWKSet($keys)`.
    pub const fn new(keys: Vec<Jwk>) -> Self {
        Self { keys }
    }

    /// `JWKSet::createFromKeyData($data)`: the keys of `$data['keys']`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a `keys` array, or for a key
    /// without a `kty`; `\TypeError` for an entry that is not an array.
    pub fn create_from_key_data(data: &PhpArray) -> Result<Self, Error> {
        let Some(Value::Array(keys)) = get(data, "keys") else {
            return Err(invalid_argument("Invalid data."));
        };
        let keys = keys
            .iter()
            .map(|(_, value)| match value {
                Value::Array(values) => Jwk::new(values.clone()),
                other => Err(Error::php(
                    "TypeError",
                    format!(
                        "Jose\\Component\\Core\\JWK::__construct(): Argument #1 ($values) must be of type array, {} given",
                        other.debug_type()
                    ),
                )),
            })
            .collect::<Result<_, _>>()?;

        Ok(Self { keys })
    }

    /// `JWKSet::createFromJson($json)`.
    ///
    /// # Errors
    ///
    /// `\JsonException` for invalid JSON; `InvalidKeySetException` for
    /// JSON that is not an object with a `keys` array.
    pub fn create_from_json(json: &[u8]) -> Result<Self, Error> {
        let data = decode_assoc(json, 512, false)
            .map_err(|e| Error::php("JsonException", e.to_string()))?;
        let Value::Array(data) = data else {
            return Err(invalid_argument("Invalid argument."));
        };
        Self::create_from_key_data(&data)
    }

    /// `all()`.
    pub fn all(&self) -> &[Jwk] {
        &self.keys
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.keys.len()
    }

    /// `selectKey($type, $algorithm)`: the key that fits the use (`sig`
    /// or `enc`) and the algorithm best: one that names them ranks
    /// first.
    pub fn select_key(&self, use_: &str, algorithm: &dyn SignatureAlgorithm) -> Option<&Jwk> {
        let mut best: Option<(&Jwk, i32)> = None;
        for key in &self.keys {
            let mut score = 0;
            if let Some(key_use) = key.string("use") {
                if key_use != use_ {
                    continue;
                }
                score += 1;
            } else if let Some(Value::Array(ops)) = get(&key.values, "key_ops") {
                let wanted: &[&str] = if use_ == "sig" {
                    &["sign"]
                } else {
                    &["encrypt", "wrapKey", "deriveKey"]
                };
                if !ops.iter().any(|(_, op)| {
                    matches!(op, Value::String(s) if wanted.contains(&s.to_string_lossy().as_ref()))
                }) {
                    continue;
                }
                score += 1;
            }
            if let Some(alg) = key.string("alg") {
                if alg != algorithm.name() {
                    continue;
                }
                score += 2;
            }
            if !key
                .string("kty")
                .is_some_and(|kty| algorithm.allowed_key_types().contains(&kty.as_str()))
            {
                continue;
            }
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((key, score));
            }
        }
        best.map(|(key, _)| key)
    }
}

/// `Jose\Component\Signature\Algorithm\SignatureAlgorithm`, and
/// `MacAlgorithm`, whose `hash()` is `sign()` here.
pub trait SignatureAlgorithm: Send + Sync {
    /// `name()`.
    fn name(&self) -> &'static str;

    /// `allowedKeyTypes()`.
    fn allowed_key_types(&self) -> &'static [&'static str];

    /// `sign($key, $input)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a key of another type or without its
    /// private part.
    fn sign(&self, key: &Jwk, input: &[u8]) -> Result<Vec<u8>, Error>;

    /// `verify($key, $input, $signature)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a key of another type.
    fn verify(&self, key: &Jwk, input: &[u8], signature: &[u8]) -> Result<bool, Error>;
}

/// `checkKey($key)` of the ECDSA algorithms: an `EC` key with `x`, `y`
/// and `crv`, on the algorithm's curve.
fn check_ec_key(key: &Jwk, curve: &str) -> Result<(), Error> {
    if key.string("kty").as_deref() != Some("EC") {
        return Err(invalid_argument("Wrong key type."));
    }
    for k in ["x", "y", "crv"] {
        if !key.has(k) {
            return Err(invalid_argument(format!(
                "The key parameter \"{k}\" is missing."
            )));
        }
    }
    if key.string("crv").as_deref() != Some(curve) {
        return Err(invalid_argument("Unsupported curve."));
    }
    Ok(())
}

/// A base64url key parameter.
pub(crate) fn key_parameter(key: &Jwk, name: &str) -> Result<Vec<u8>, Error> {
    key.string(name)
        .and_then(|value| base64url_decode(value.as_bytes()))
        .ok_or_else(|| invalid_argument(format!("Invalid key parameter \"{name}\".")))
}

/// The uncompressed SEC1 point of a key's `x` and `y`, each `size` bytes
/// (left-padded); `None` for a longer coordinate.
pub(crate) fn ec_point(key: &Jwk, size: usize) -> Result<Option<Vec<u8>>, Error> {
    let mut point = vec![0x04];
    for name in ["x", "y"] {
        let coordinate = key_parameter(key, name)?;
        if coordinate.len() > size {
            return Ok(None);
        }
        point.resize(point.len() + size - coordinate.len(), 0);
        point.extend(coordinate);
    }
    Ok(Some(point))
}

/// An ECDSA algorithm of web-token/jwt-library: the signature is `R || S`,
/// each the curve's size.
macro_rules! ecdsa_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal, $curve:literal, $krate:ident, $size:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl SignatureAlgorithm for $name {
            fn name(&self) -> &'static str {
                $alg
            }

            fn allowed_key_types(&self) -> &'static [&'static str] {
                &["EC"]
            }

            fn sign(&self, key: &Jwk, input: &[u8]) -> Result<Vec<u8>, Error> {
                use $krate::ecdsa::signature::Signer as _;

                check_ec_key(key, $curve)?;
                if !key.has("d") {
                    return Err(invalid_argument("The EC key is not private"));
                }
                let d = key_parameter(key, "d")?;
                let signing_key = $krate::ecdsa::SigningKey::from_slice(&d)
                    .map_err(|_| invalid_argument("Unable to sign the input."))?;
                let signature: $krate::ecdsa::Signature = signing_key.sign(input);
                Ok(signature.to_bytes().to_vec())
            }

            fn verify(&self, key: &Jwk, input: &[u8], signature: &[u8]) -> Result<bool, Error> {
                use $krate::ecdsa::signature::Verifier as _;

                check_ec_key(key, $curve)?;
                if signature.len() != 2 * $size {
                    return Ok(false);
                }
                let Some(point) = ec_point(key, $size)? else {
                    return Ok(false);
                };
                let Ok(verifying_key) = $krate::ecdsa::VerifyingKey::from_sec1_bytes(&point) else {
                    return Ok(false);
                };
                let Ok(signature) = $krate::ecdsa::Signature::from_slice(signature) else {
                    return Ok(false);
                };
                Ok(verifying_key.verify(input, &signature).is_ok())
            }
        }
    };
}

ecdsa_algorithm!(
    /// `Jose\Component\Signature\Algorithm\ES256`: ECDSA on P-256 with
    /// SHA-256.
    Es256,
    "ES256",
    "P-256",
    p256,
    32
);
ecdsa_algorithm!(
    /// `Jose\Component\Signature\Algorithm\ES384`: ECDSA on P-384 with
    /// SHA-384.
    Es384,
    "ES384",
    "P-384",
    p384,
    48
);
ecdsa_algorithm!(
    /// `Jose\Component\Signature\Algorithm\ES512`: ECDSA on P-521 with
    /// SHA-512.
    Es512,
    "ES512",
    "P-521",
    p521,
    66
);

/// A member of an RSA key as a number, without its leading zero bytes.
fn rsa_number(key: &Jwk, name: &str) -> Result<rsa::BoxedUint, Error> {
    let bytes = key
        .string(name)
        .and_then(|value| base64url_decode(value.as_bytes()))
        .ok_or_else(|| invalid_argument(format!("The key parameter \"{name}\" is invalid.")))?;
    let start = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());

    Ok(rsa::BoxedUint::from_be_slice_vartime(&bytes[start..]))
}

/// `checkKey($key)` of the RSA algorithms: an `RSA` key with `n` and `e`.
fn check_rsa_key(key: &Jwk) -> Result<(), Error> {
    if key.string("kty").as_deref() != Some("RSA") {
        return Err(invalid_argument("Wrong key type."));
    }
    for k in ["n", "e"] {
        if !key.has(k) {
            return Err(invalid_argument(format!(
                "The key parameter \"{k}\" is missing."
            )));
        }
    }
    Ok(())
}

/// The largest modulus that a signature is verified with, in bits.
const MAX_RSA_MODULUS_BITS: usize = 16384;

/// The public key of a checked RSA key; `None` when its numbers make no key.
fn rsa_public_key(key: &Jwk) -> Result<Option<rsa::PublicKey>, Error> {
    Ok(rsa::PublicKey::new_with_size_limits(
        rsa_number(key, "n")?,
        rsa_number(key, "e")?,
        0..=MAX_RSA_MODULUS_BITS,
    )
    .ok())
}

/// The private key of a checked RSA key, its primes recovered when the key
/// does not carry them: only RSASSA-PSS signs with such a key
/// (`openssl_sign()` refuses it).
fn rsa_private_key(key: &Jwk, primes_required: bool) -> Result<rsa::PrivateKey, Error> {
    if !key.has("d") {
        return Err(invalid_argument("The key is not a private key."));
    }
    if primes_required && !(key.has("p") && key.has("q")) {
        return Err(Error::php("RuntimeException", "Unable to sign"));
    }
    let primes = if key.has("p") && key.has("q") {
        vec![rsa_number(key, "p")?, rsa_number(key, "q")?]
    } else {
        Vec::new()
    };

    rsa::PrivateKey::from_components(
        rsa_number(key, "n")?,
        rsa_number(key, "e")?,
        rsa_number(key, "d")?,
        primes,
    )
    .map_err(|_| Error::php("RuntimeException", "Unable to sign"))
}

/// An RSA signature algorithm of web-token/jwt-library: RSASSA-PKCS1-v1_5
/// or RSASSA-PSS, whose salt is as long as the hash.
macro_rules! rsa_signature_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal, $scheme:ident, $hash:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl SignatureAlgorithm for $name {
            fn name(&self) -> &'static str {
                $alg
            }

            fn allowed_key_types(&self) -> &'static [&'static str] {
                &["RSA"]
            }

            fn sign(&self, key: &Jwk, input: &[u8]) -> Result<Vec<u8>, Error> {
                use rsa::signature::{RandomizedSigner as _, SignatureEncoding as _};

                check_rsa_key(key)?;
                rsa::$scheme::SigningKey::<$hash>::new(rsa_private_key(key, $alg.starts_with("RS"))?)
                    .try_sign_with_rng(&mut getrandom::SysRng, input)
                    .map(|signature| signature.to_vec())
                    .map_err(|_| Error::php("RuntimeException", "Unable to sign"))
            }

            fn verify(&self, key: &Jwk, input: &[u8], signature: &[u8]) -> Result<bool, Error> {
                use rsa::signature::Verifier as _;

                check_rsa_key(key)?;
                let Some(key) = rsa_public_key(key)? else {
                    return Ok(false);
                };
                let Ok(signature) = rsa::$scheme::Signature::try_from(signature) else {
                    return Ok(false);
                };
                Ok(rsa::$scheme::VerifyingKey::<$hash>::new(key)
                    .verify(input, &signature)
                    .is_ok())
            }
        }
    };
}

rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS256`: RSASSA-PKCS1-v1_5 with
    /// SHA-256.
    Rs256,
    "RS256",
    pkcs1v15,
    sha2::Sha256
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS384`: RSASSA-PKCS1-v1_5 with
    /// SHA-384.
    Rs384,
    "RS384",
    pkcs1v15,
    sha2::Sha384
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS512`: RSASSA-PKCS1-v1_5 with
    /// SHA-512.
    Rs512,
    "RS512",
    pkcs1v15,
    sha2::Sha512
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS256`: RSASSA-PSS with
    /// SHA-256.
    Ps256,
    "PS256",
    pss,
    sha2::Sha256
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS384`: RSASSA-PSS with
    /// SHA-384.
    Ps384,
    "PS384",
    pss,
    sha2::Sha384
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS512`: RSASSA-PSS with
    /// SHA-512.
    Ps512,
    "PS512",
    pss,
    sha2::Sha512
);

/// A MAC algorithm of web-token/jwt-library: `hash_hmac()` keyed with the
/// `k` of an `oct` key, at least as long as the hash.
macro_rules! hmac_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal, $hash:ty, $size:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl $name {
            fn mac(key: &Jwk, input: &[u8]) -> Result<hmac::Hmac<$hash>, Error> {
                use hmac::{KeyInit as _, Mac as _};

                if key.string("kty").as_deref() != Some("oct") {
                    return Err(invalid_argument("Wrong key type."));
                }
                if !key.has("k") {
                    return Err(invalid_argument("The key parameter \"k\" is missing."));
                }
                let k = key
                    .string("k")
                    .and_then(|k| base64url_decode(k.as_bytes()))
                    .ok_or_else(|| invalid_argument("The key parameter \"k\" is invalid."))?;
                if k.len() < $size {
                    return Err(invalid_argument("Invalid key length."));
                }
                let mut mac = hmac::Hmac::<$hash>::new_from_slice(&k)
                    .map_err(|_| invalid_argument("Invalid key length."))?;
                mac.update(input);
                Ok(mac)
            }
        }

        impl SignatureAlgorithm for $name {
            fn name(&self) -> &'static str {
                $alg
            }

            fn allowed_key_types(&self) -> &'static [&'static str] {
                &["oct"]
            }

            fn sign(&self, key: &Jwk, input: &[u8]) -> Result<Vec<u8>, Error> {
                use hmac::Mac as _;

                Ok(Self::mac(key, input)?.finalize().into_bytes().to_vec())
            }

            fn verify(&self, key: &Jwk, input: &[u8], signature: &[u8]) -> Result<bool, Error> {
                use hmac::Mac as _;

                Ok(Self::mac(key, input)?.verify_slice(signature).is_ok())
            }
        }
    };
}

hmac_algorithm!(
    /// `Jose\Component\Signature\Algorithm\HS256`: HMAC with SHA-256.
    Hs256,
    "HS256",
    sha2::Sha256,
    32
);
hmac_algorithm!(
    /// `Jose\Component\Signature\Algorithm\HS384`: HMAC with SHA-384.
    Hs384,
    "HS384",
    sha2::Sha384,
    48
);
hmac_algorithm!(
    /// `Jose\Component\Signature\Algorithm\HS512`: HMAC with SHA-512.
    Hs512,
    "HS512",
    sha2::Sha512,
    64
);

/// `Jose\Component\Core\Algorithm`: an algorithm of a manager, by its
/// kind.
#[derive(Clone)]
pub enum Algorithm {
    /// A `SignatureAlgorithm`.
    Signature(Arc<dyn SignatureAlgorithm>),
    /// A `KeyEncryptionAlgorithm` of encrypted tokens.
    KeyEncryption(Arc<dyn super::jwe::KeyEncryptionAlgorithm>),
    /// A `ContentEncryptionAlgorithm` of encrypted tokens.
    ContentEncryption(Arc<dyn super::jwe::ContentEncryptionAlgorithm>),
}

impl Algorithm {
    /// `name()`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Signature(a) => a.name(),
            Self::KeyEncryption(a) => a.name(),
            Self::ContentEncryption(a) => a.name(),
        }
    }
}

impl std::fmt::Debug for Algorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// `Jose\Component\Core\AlgorithmManager`: the algorithms by name, a
/// later one replacing an earlier one of the same name.
#[derive(Clone, Default)]
pub struct AlgorithmManager {
    algorithms: Vec<Algorithm>,
}

impl std::fmt::Debug for AlgorithmManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.list()).finish()
    }
}

impl AlgorithmManager {
    /// `new AlgorithmManager($algorithms)` with signature algorithms.
    pub fn new(algorithms: Vec<Arc<dyn SignatureAlgorithm>>) -> Self {
        Self::from_algorithms(algorithms.into_iter().map(Algorithm::Signature).collect())
    }

    /// `new AlgorithmManager($algorithms)`.
    pub fn from_algorithms(algorithms: Vec<Algorithm>) -> Self {
        let mut manager = Self::default();
        for algorithm in algorithms {
            if let Some(slot) = manager
                .algorithms
                .iter_mut()
                .find(|a| a.name() == algorithm.name())
            {
                *slot = algorithm;
            } else {
                manager.algorithms.push(algorithm);
            }
        }
        manager
    }

    /// `has($algorithm)`.
    pub fn has(&self, algorithm: &str) -> bool {
        self.algorithms.iter().any(|a| a.name() == algorithm)
    }

    /// `all()`.
    pub fn all(&self) -> &[Algorithm] {
        &self.algorithms
    }

    /// `list()`.
    pub fn list(&self) -> Vec<&'static str> {
        self.algorithms.iter().map(Algorithm::name).collect()
    }

    /// `get($algorithm)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedAlgorithmException` for an algorithm the manager does
    /// not hold.
    pub fn get_algorithm(&self, algorithm: &str) -> Result<&Algorithm, Error> {
        self.algorithms
            .iter()
            .find(|a| a.name() == algorithm)
            .ok_or_else(|| {
                invalid_argument(format!("The algorithm \"{algorithm}\" is not supported."))
            })
    }

    /// `get($algorithm)` of a signature algorithm, as `JWSVerifier`
    /// checks it.
    ///
    /// # Errors
    ///
    /// `UnsupportedAlgorithmException` for an algorithm the manager does
    /// not hold or that does not sign.
    pub fn get(&self, algorithm: &str) -> Result<Arc<dyn SignatureAlgorithm>, Error> {
        match self.get_algorithm(algorithm)? {
            Algorithm::Signature(a) => Ok(Arc::clone(a)),
            _ => Err(invalid_argument(format!(
                "The algorithm \"{algorithm}\" is not supported or is not a signature or MAC algorithm."
            ))),
        }
    }
}

/// `KeyChecker::checkKeyUsage($key, $usage)`: `signature` or
/// `verification`.
fn check_key_usage(key: &Jwk, usage: &str) -> Result<(), Error> {
    if let Some(key_use) = get(&key.values, "use")
        && !matches!(key_use, Value::String(s) if s.as_bytes() == b"sig")
    {
        return Err(invalid_argument("Unsupported key usage."));
    }
    if let Some(ops) = get(&key.values, "key_ops") {
        let wanted = if usage == "signature" {
            "sign"
        } else {
            "verify"
        };
        let Value::Array(ops) = ops else {
            return Err(invalid_argument(
                "Invalid key parameter \"key_ops\". Should be a list of key operations",
            ));
        };
        if !ops
            .iter()
            .any(|(_, op)| matches!(op, Value::String(s) if s.as_bytes() == wanted.as_bytes()))
        {
            return Err(invalid_argument("Unsupported key usage."));
        }
    }
    Ok(())
}

/// `KeyChecker::checkKeyAlgorithm($key, $algorithm)`.
pub(crate) fn check_key_algorithm(key: &Jwk, algorithm: &str) -> Result<(), Error> {
    match key.string("alg") {
        Some(alg) if alg != algorithm => Err(invalid_argument(format!(
            "Key is only allowed for algorithm \"{alg}\"."
        ))),
        _ => Ok(()),
    }
}

/// `Jose\Component\Signature\JWS` with one signature, as the compact
/// serialization holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Jws {
    payload: Option<PhpString>,
    encoded_protected_header: String,
    protected_header: PhpArray,
    signature: Vec<u8>,
}

impl Jws {
    /// `getPayload()`.
    pub const fn get_payload(&self) -> Option<&PhpString> {
        self.payload.as_ref()
    }

    /// `getSignature(0)->getProtectedHeader()`.
    pub const fn protected_header(&self) -> &PhpArray {
        &self.protected_header
    }

    /// `isPayloadEncoded()`: the `b64` header is not `false`.
    fn is_payload_encoded(header: &PhpArray) -> bool {
        !matches!(get(header, "b64"), Some(Value::Bool(false)))
    }

    /// `getInputToSign()`.
    fn input_to_sign(&self) -> Vec<u8> {
        let mut input = self.encoded_protected_header.as_bytes().to_vec();
        input.push(b'.');
        if let Some(payload) = &self.payload {
            if Self::is_payload_encoded(&self.protected_header) {
                input.extend(base64url_encode(payload.as_bytes()).bytes());
            } else {
                input.extend_from_slice(payload.as_bytes());
            }
        }
        input
    }

    /// `(new CompactSerializer())->serialize($jws, 0)`.
    pub fn serialize(&self) -> String {
        let payload = match &self.payload {
            Some(payload) if Self::is_payload_encoded(&self.protected_header) => {
                base64url_encode(payload.as_bytes())
            }
            Some(payload) => payload.to_string_lossy().into_owned(),
            None => String::new(),
        };
        format!(
            "{}.{}.{}",
            self.encoded_protected_header,
            payload,
            base64url_encode(&self.signature)
        )
    }

    /// `(new CompactSerializer())->unserialize($input)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` (`Unsupported input`) for anything but a
    /// compact JWS.
    pub fn unserialize(input: &[u8]) -> Result<Self, Error> {
        let unsupported = || invalid_argument("Unsupported input");
        let parts: Vec<&[u8]> = input.split(|c| *c == b'.').collect();
        let [header, payload, signature] = parts[..] else {
            return Err(unsupported());
        };
        let decoded = base64url_decode(header).ok_or_else(unsupported)?;
        let Ok(Value::Array(protected_header)) = decode_assoc(&decoded, 512, true) else {
            return Err(unsupported());
        };
        let payload = if payload.is_empty() {
            None
        } else if Self::is_payload_encoded(&protected_header) {
            Some(PhpString::from(
                base64url_decode(payload).ok_or_else(unsupported)?,
            ))
        } else {
            Some(PhpString::from(payload.to_vec()))
        };
        Ok(Self {
            payload,
            encoded_protected_header: String::from_utf8_lossy(header).into_owned(),
            protected_header,
            signature: base64url_decode(signature).ok_or_else(unsupported)?,
        })
    }
}

/// `Jose\Component\Signature\JWSBuilder` for one signature.
#[derive(Debug, Clone)]
pub struct JwsBuilder {
    algorithm_manager: AlgorithmManager,
    payload: Option<PhpString>,
}

impl JwsBuilder {
    /// `new JWSBuilder($algorithmManager)`.
    pub const fn new(algorithm_manager: AlgorithmManager) -> Self {
        Self {
            algorithm_manager,
            payload: None,
        }
    }

    /// `withPayload($payload)`.
    #[must_use]
    pub fn with_payload(mut self, payload: impl Into<PhpString>) -> Self {
        self.payload = Some(payload.into());
        self
    }

    /// `addSignature($key, $protectedHeader)->build()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without an `alg` header, for an
    /// algorithm the manager does not hold, or a key that cannot sign.
    pub fn sign(&self, key: &Jwk, protected_header: PhpArray) -> Result<Jws, Error> {
        let Some(payload) = self.payload.clone() else {
            return Err(Error::php("RuntimeException", "The payload is not set."));
        };
        let Some(Value::String(alg)) = get(&protected_header, "alg") else {
            return Err(invalid_argument("No \"alg\" parameter set in the header."));
        };
        let algorithm = self.algorithm_manager.get(&alg.to_string_lossy())?;
        check_key_usage(key, "signature")?;
        check_key_algorithm(key, algorithm.name())?;
        let encoded_protected_header = if protected_header.is_empty() {
            String::new()
        } else {
            base64url_encode(json_encode(&Value::Array(protected_header.clone()))?.as_bytes())
        };
        let mut jws = Jws {
            payload: Some(payload),
            encoded_protected_header,
            protected_header,
            signature: Vec::new(),
        };
        jws.signature = algorithm.sign(key, &jws.input_to_sign())?;
        Ok(jws)
    }
}

/// `Jose\Component\Signature\JWSVerifier`.
#[derive(Debug, Clone)]
pub struct JwsVerifier {
    algorithm_manager: AlgorithmManager,
}

impl JwsVerifier {
    /// `new JWSVerifier($algorithmManager)`.
    pub const fn new(algorithm_manager: AlgorithmManager) -> Self {
        Self { algorithm_manager }
    }

    /// `verify($jws, $jwkset, 0)->isVerified()`: whether a key of the set
    /// that may verify with the signature's algorithm verifies it.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty key set, a JWS without a
    /// payload or `alg` header, or an algorithm the manager does not hold.
    pub fn verify(&self, jws: &Jws, jwkset: &JwkSet) -> Result<bool, Error> {
        if jwkset.count() == 0 {
            return Err(invalid_argument("There is no key in the key set."));
        }
        if jws.payload.is_none() {
            return Err(invalid_argument(
                "The JWS has a detached payload, but no payload is provided.",
            ));
        }
        let input = jws.input_to_sign();
        let Some(Value::String(alg)) = get(&jws.protected_header, "alg") else {
            return Err(invalid_argument("No \"alg\" parameter set in the header."));
        };
        let algorithm = self.algorithm_manager.get(&alg.to_string_lossy())?;
        for key in jwkset.all() {
            let verified = check_key_usage(key, "verification")
                .and_then(|()| check_key_algorithm(key, algorithm.name()))
                .and_then(|()| algorithm.verify(key, &input, &jws.signature));
            if matches!(verified, Ok(true)) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

pub(crate) fn invalid_header(message: &str) -> Error {
    Error::php(INVALID_HEADER_EXCEPTION, message)
}

/// `new HeaderCheckerManager([new AlgorithmChecker($algorithms)], [new
/// JWSTokenSupport()])->check($jws, 0)`.
///
/// # Errors
///
/// `InvalidHeaderException` for an `alg` that is not in the list, or a
/// `crit` header naming parameters that were not checked.
pub fn check_algorithm_header(jws: &Jws, algorithms: &[&str]) -> Result<(), Error> {
    check_header(jws, algorithms, None, &[])
}

/// `new HeaderCheckerManager([new AlgorithmChecker($algorithms), new
/// CallableChecker('typ', ...)], [new JWSTokenSupport()])->check($jws, 0,
/// $mandatory)`: with `types`, the `typ` header is one of them, in any case.
///
/// # Errors
///
/// `MissingMandatoryHeaderParameterException`, or `InvalidHeaderException`
/// for an `alg` or a `typ` that is not in its list, or a `crit` header
/// naming parameters that were not checked.
pub fn check_header(
    jws: &Jws,
    algorithms: &[&str],
    types: Option<&[&str]>,
    mandatory: &[&str],
) -> Result<(), Error> {
    let header = jws.protected_header();
    let missing: Vec<&str> = mandatory
        .iter()
        .copied()
        .filter(|name| get(header, name).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(Error::php(
            MISSING_MANDATORY_HEADER_EXCEPTION,
            format!(
                "The following header parameters are mandatory: {}.",
                missing.join(", ")
            ),
        ));
    }
    let mut checked = Vec::new();
    if let Some(alg) = get(header, "alg") {
        let Value::String(alg) = alg else {
            return Err(invalid_header("\"alg\" must be a string."));
        };
        if !algorithms.contains(&alg.to_string_lossy().as_ref()) {
            return Err(invalid_header("Unsupported algorithm."));
        }
        checked.push("alg");
    }
    if let (Some(types), Some(typ)) = (types, get(header, "typ")) {
        if !matches!(typ, Value::String(typ) if types.iter().any(|t| typ.as_bytes().eq_ignore_ascii_case(t.as_bytes())))
        {
            return Err(invalid_header("The \"typ\" header is invalid."));
        }
        checked.push("typ");
    }
    let Some(crit) = get(header, "crit") else {
        return Ok(());
    };
    let names: Option<Vec<String>> = match crit {
        Value::Array(crit) => crit
            .iter()
            .map(|(_, name)| match name {
                Value::String(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect(),
        _ => None,
    };
    let names = names.ok_or_else(|| {
        invalid_header("The header \"crit\" must be a list of header parameters.")
    })?;
    let unchecked: Vec<String> = names
        .into_iter()
        .filter(|name| !checked.contains(&name.as_str()))
        .collect();
    if !unchecked.is_empty() {
        return Err(invalid_header(&format!(
            "One or more header parameters are marked as critical, but they are missing or have not been checked: {}.",
            unchecked.join(", ")
        )));
    }
    Ok(())
}

fn invalid_claim(message: &str) -> Error {
    Error::php(INVALID_CLAIM_EXCEPTION, message)
}

/// A numeric date claim, as `is_int($value) || is_float($value)` checks it.
fn numeric_date(value: &Value, message: &str) -> Result<f64, Error> {
    match value {
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares an int to a float as floats"
        )]
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        _ => Err(invalid_claim(message)),
    }
}

/// A claim checker of `Jose\Component\Checker`.
#[derive(Debug, Clone, Copy)]
pub enum ClaimChecker<'a> {
    /// `new IssuedAtChecker($clock, $allowedTimeDrift)`.
    IssuedAt,
    /// `new NotBeforeChecker($clock, $allowedTimeDrift)`.
    NotBefore,
    /// `new ExpirationTimeChecker($clock, $allowedTimeDrift)`.
    ExpirationTime,
    /// `new AudienceChecker($audience)`.
    Audience(&'a str),
    /// `new CallableChecker('aud', ...)`: one of these audiences is named.
    AnyAudience(&'a [String]),
    /// `new IssuerChecker($issuers)`.
    Issuer(&'a [String]),
}

impl ClaimChecker<'_> {
    /// `supportedClaim()`.
    const fn claim(self) -> &'static str {
        match self {
            Self::IssuedAt => "iat",
            Self::NotBefore => "nbf",
            Self::ExpirationTime => "exp",
            Self::Audience(_) | Self::AnyAudience(_) => "aud",
            Self::Issuer(_) => "iss",
        }
    }

    /// `checkClaim($value)` at `now`, with `drift` seconds of tolerance.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP compares an int to a float as floats"
    )]
    fn check(self, value: &Value, now: i64, drift: i64) -> Result<(), Error> {
        let (now, drift) = (now as f64, drift as f64);
        let valid = |ok: bool, message: &str| {
            if ok {
                Ok(())
            } else {
                Err(invalid_claim(message))
            }
        };
        match self {
            Self::IssuedAt => valid(
                now >= numeric_date(value, "\"iat\" must be an integer.")? - drift,
                "The JWT is issued in the future.",
            ),
            Self::NotBefore => valid(
                now >= numeric_date(value, "\"nbf\" must be an integer.")? - drift,
                "The JWT can not be used yet.",
            ),
            Self::ExpirationTime => valid(
                now <= numeric_date(value, "\"exp\" must be an integer.")? + drift,
                "The token expired.",
            ),
            Self::Audience(audience) => {
                let named = match value {
                    Value::String(value) => value.as_bytes() == audience.as_bytes(),
                    Value::Array(values) => values.iter().any(
                        |(_, v)| matches!(v, Value::String(v) if v.as_bytes() == audience.as_bytes()),
                    ),
                    _ => false,
                };
                valid(named, "Bad audience.")
            }
            Self::AnyAudience(audiences) => valid(
                matches_audience(audiences, value),
                "The \"aud\" claim is invalid.",
            ),
            Self::Issuer(issuers) => {
                let Value::String(value) = value else {
                    return Err(invalid_claim("Invalid value."));
                };
                valid(
                    issuers.iter().any(|i| i.as_bytes() == value.as_bytes()),
                    "Unknown issuer.",
                )
            }
        }
    }
}

/// `matchesAudience($audience)` of the token handlers: whether an `aud`
/// claim (a string, or a list whose other values are ignored) names one of
/// the audiences.
pub(crate) fn matches_audience(audiences: &[String], value: &Value) -> bool {
    let named = |value: &Value| matches!(value, Value::String(v) if audiences.iter().any(|a| a.as_bytes() == v.as_bytes()));
    match value {
        Value::Array(values) => values.iter().any(|(_, value)| named(value)),
        value => named(value),
    }
}

/// `(new ClaimCheckerManager($checkers))->check($claims, $mandatory)`: the
/// mandatory claims first, then each checker in its order.
///
/// # Errors
///
/// `MissingMandatoryClaimException` or `InvalidClaimException`.
pub fn check_claims(
    claims: &PhpArray,
    checkers: &[ClaimChecker<'_>],
    mandatory: &[&str],
    now: i64,
    drift: i64,
) -> Result<(), Error> {
    let missing: Vec<&str> = mandatory
        .iter()
        .copied()
        .filter(|claim| get(claims, claim).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(Error::php(
            MISSING_MANDATORY_CLAIM_EXCEPTION,
            format!(
                "The following claims are mandatory: {}.",
                missing.join(", ")
            ),
        ));
    }
    for checker in checkers {
        if let Some(value) = get(claims, checker.claim()) {
            checker.check(value, now, drift)?;
        }
    }
    Ok(())
}

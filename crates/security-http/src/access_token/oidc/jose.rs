//! The subset of web-token/jwt-library (`Jose\Component\...`) that the OIDC
//! token handlers and generator use: JWKs and key sets, the algorithm
//! manager with `ES256`, `ES384` and `ES512`, compact JWS (build, serialize, unserialize,
//! verify) and the header and claim checkers. Written from the library's
//! documented behaviour (MIT); the ECDSA arithmetic is in the `RustCrypto` crates `p256`,
//! `p384` and `p521` (PLAN.md row "OIDC's JOSE").
//!
//! Upstream: none

use std::sync::Arc;

use php_value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, decode_assoc, encode};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_security_core::Error;

/// `Jose\Component\Checker\InvalidClaimException`.
pub const INVALID_CLAIM_EXCEPTION: &str = "Jose\\Component\\Checker\\InvalidClaimException";
/// `Jose\Component\Checker\MissingMandatoryClaimException`.
pub const MISSING_MANDATORY_CLAIM_EXCEPTION: &str =
    "Jose\\Component\\Checker\\MissingMandatoryClaimException";
/// `Jose\Component\Checker\InvalidHeaderException`.
pub const INVALID_HEADER_EXCEPTION: &str = "Jose\\Component\\Checker\\InvalidHeaderException";

pub(crate) fn invalid_argument(message: impl Into<String>) -> Error {
    Error::php("InvalidArgumentException", message)
}

/// `Base64UrlSafe::encodeUnpadded()`.
pub fn base64url_encode(bytes: &[u8]) -> String {
    php_value::base64::encode(bytes)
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
    php_value::base64::decode_strict(&standard)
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

    /// `JWKSet::createFromKeyData($data)`: the keys of `$data['keys']`; an
    /// entry that is not a valid key is skipped.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a `keys` array.
    pub fn create_from_key_data(data: &PhpArray) -> Result<Self, Error> {
        let Some(Value::Array(keys)) = get(data, "keys") else {
            return Err(invalid_argument("Invalid data."));
        };
        Ok(Self {
            keys: keys
                .iter()
                .filter_map(|(_, value)| match value {
                    Value::Array(values) => Jwk::new(values.clone()).ok(),
                    _ => None,
                })
                .collect(),
        })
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

/// `Jose\Component\Signature\Algorithm\SignatureAlgorithm`.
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

/// An RSA signature algorithm of web-token/jwt-library: a name for the
/// manager only. RSA has no implementation here: its keys never sign nor
/// verify (crates/security-http/README.md).
macro_rules! rsa_signature_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal) => {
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

            fn sign(&self, _key: &Jwk, _input: &[u8]) -> Result<Vec<u8>, Error> {
                Err(Error::php("RuntimeException", "Please install the OpenSSL extension"))
            }

            fn verify(&self, _key: &Jwk, _input: &[u8], _signature: &[u8]) -> Result<bool, Error> {
                Err(Error::php("RuntimeException", "Please install the OpenSSL extension"))
            }
        }
    };
}

rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS256` (no implementation).
    Rs256,
    "RS256"
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS384` (no implementation).
    Rs384,
    "RS384"
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\RS512` (no implementation).
    Rs512,
    "RS512"
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS256` (no implementation).
    Ps256,
    "PS256"
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS384` (no implementation).
    Ps384,
    "PS384"
);
rsa_signature_algorithm!(
    /// `Jose\Component\Signature\Algorithm\PS512` (no implementation).
    Ps512,
    "PS512"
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
            return Err(invalid_argument("Unsupported key operation value."));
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
    let header = jws.protected_header();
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
    if let Some(crit) = get(header, "crit") {
        let Value::Array(crit) = crit else {
            return Err(invalid_header(
                "The header \"crit\" must be a list of header parameters.",
            ));
        };
        let missing: Vec<String> = crit
            .iter()
            .map(|(_, v)| {
                php_value::ops::to_string(v).map_or_default(|s| s.to_string_lossy().into_owned())
            })
            .filter(|name| !checked.contains(&name.as_str()))
            .collect();
        if !missing.is_empty() {
            return Err(invalid_header(&format!(
                "One or more header parameters are marked as critical, but they are missing or have not been checked: {}.",
                missing.join(", ")
            )));
        }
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

/// The claim checkers of `OidcTokenHandler::verifyClaims()`: `iat`,
/// `nbf` and `exp` against `now` without drift, `aud` and `iss`, with
/// `iat`, `exp`, `aud` and `iss` mandatory.
///
/// # Errors
///
/// `MissingMandatoryClaimException` or `InvalidClaimException`.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares an int to a float as floats"
)]
pub fn check_claims(
    claims: &PhpArray,
    now: i64,
    audience: &str,
    issuers: &[String],
) -> Result<(), Error> {
    let missing: Vec<&str> = ["iat", "exp", "aud", "iss"]
        .into_iter()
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
    let now = now as f64;
    if let Some(iat) = get(claims, "iat")
        && now < numeric_date(iat, "\"iat\" must be an integer.")?
    {
        return Err(invalid_claim("The JWT is issued in the future."));
    }
    if let Some(nbf) = get(claims, "nbf")
        && now < numeric_date(nbf, "\"nbf\" must be an integer.")?
    {
        return Err(invalid_claim("The JWT can not be used yet."));
    }
    if let Some(exp) = get(claims, "exp")
        && now > numeric_date(exp, "\"exp\" must be an integer.")?
    {
        return Err(invalid_claim("The token expired."));
    }
    if let Some(aud) = get(claims, "aud") {
        let ok = match aud {
            Value::String(aud) => aud.as_bytes() == audience.as_bytes(),
            Value::Array(auds) => auds
                .iter()
                .any(|(_, a)| matches!(a, Value::String(a) if a.as_bytes() == audience.as_bytes())),
            _ => false,
        };
        if !ok {
            return Err(invalid_claim("Bad audience."));
        }
    }
    if let Some(iss) = get(claims, "iss") {
        let Value::String(iss) = iss else {
            return Err(invalid_claim("Invalid value for \"iss\" claim."));
        };
        if !issuers.iter().any(|i| i.as_bytes() == iss.as_bytes()) {
            return Err(invalid_claim("Unknown issuer."));
        }
    }
    Ok(())
}

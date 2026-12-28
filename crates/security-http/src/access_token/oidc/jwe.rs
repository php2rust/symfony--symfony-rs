//! The subset of web-token/jwt-library's encryption component
//! (`Jose\Component\Encryption\...`) that `OidcTokenHandler::enableJweSupport()`
//! uses: the compact JWE, the decrypter, the JWE header checkers, the
//! `ECDH-ES` key agreement on P-256, P-384 and P-521 with its Concat KDF,
//! and the `A128GCM`, `A192GCM`, `A256GCM`, `A128CBC-HS256`,
//! `A192CBC-HS384` and `A256CBC-HS512` content encryptions. A builder of
//! compact `ECDH-ES` tokens serves the tests. Written from the library's
//! code (MIT); the arithmetic is in the `RustCrypto` crates `p256`, `p384`,
//! `p521`, `aes-gcm`, `cbc`, `hmac` and `sha2` (PLAN.md row "OIDC's JWE").
//! `ECDH-SS` needs a sender key, which the token handler never gives; the
//! RSA, Brainpool and OKP algorithms have no implementation here
//! (crates/security-http/README.md).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_security_core::Error;

use super::jose::{
    Algorithm, AlgorithmManager, Jwk, JwkSet, base64url_decode, base64url_encode,
    check_key_algorithm, ec_point, get, invalid_argument, invalid_header, json_encode,
    key_parameter,
};

fn runtime(message: impl Into<String>) -> Error {
    Error::php("RuntimeException", message)
}

fn logic(message: impl Into<String>) -> Error {
    Error::php("LogicException", message)
}

/// `Jose\Component\Encryption\Algorithm\KeyEncryptionAlgorithm`.
pub trait KeyEncryptionAlgorithm: Send + Sync {
    /// `name()`.
    fn name(&self) -> &'static str;

    /// `allowedKeyTypes()`.
    fn allowed_key_types(&self) -> &'static [&'static str];

    /// Whether the algorithm is a `KeyAgreement` (or one with key
    /// wrapping): its keys are checked for `deriveKey`/`deriveBits` too.
    fn is_key_agreement(&self) -> bool;

    /// Whether the algorithm is a `DirectEncryption`: the key of the
    /// recipient is the content encryption key.
    fn is_direct_encryption(&self) -> bool {
        false
    }

    /// `JWEDecrypter::decryptCEK()` for this algorithm: the content
    /// encryption key of a recipient.
    ///
    /// # Errors
    ///
    /// Any reason the key cannot give the content encryption key.
    fn decrypt_cek(
        &self,
        content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        encrypted_key: Option<&[u8]>,
        complete_header: &PhpArray,
    ) -> Result<Vec<u8>, Error>;

    /// `JWEBuilder::determineCEK()` for a single recipient: the content
    /// encryption key and the header parameters to add.
    ///
    /// # Errors
    ///
    /// Any reason the key cannot give a content encryption key.
    fn agreement_key_for_encryption(
        &self,
        content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        complete_header: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray), Error>;
}

/// `Jose\Component\Encryption\Algorithm\ContentEncryptionAlgorithm`.
pub trait ContentEncryptionAlgorithm: Send + Sync {
    /// `name()`.
    fn name(&self) -> &'static str;

    /// `getCEKSize()`, in bits.
    fn cek_size(&self) -> usize;

    /// `getIVSize()`, in bits.
    fn iv_size(&self) -> usize;

    /// `encryptContent($data, $cek, $iv, $aad, $encodedProtectedHeader,
    /// $tag)`: the cipher text and the tag.
    ///
    /// # Errors
    ///
    /// `EncryptionFailedException`.
    fn encrypt_content(
        &self,
        data: &[u8],
        cek: &[u8],
        iv: &[u8],
        aad: Option<&[u8]>,
        encoded_protected_header: &str,
    ) -> Result<(Vec<u8>, Vec<u8>), Error>;

    /// `decryptContent($data, $cek, $iv, $aad, $encodedProtectedHeader,
    /// $tag)`.
    ///
    /// # Errors
    ///
    /// `DecryptionFailedException`.
    fn decrypt_content(
        &self,
        data: &[u8],
        cek: &[u8],
        iv: &[u8],
        aad: Option<&[u8]>,
        encoded_protected_header: &str,
        tag: &[u8],
    ) -> Result<Vec<u8>, Error>;
}

/// `$encoded_protected_header` and `.` with the AAD, if any.
fn calculated_aad(aad: Option<&[u8]>, encoded_protected_header: &str) -> Vec<u8> {
    let mut calculated = encoded_protected_header.as_bytes().to_vec();
    if let Some(aad) = aad {
        calculated.push(b'.');
        calculated.extend(base64url_encode(aad).bytes());
    }
    calculated
}

/// An AES-GCM content encryption of web-token/jwt-library.
macro_rules! aes_gcm_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal, $cipher:ty, $size:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl ContentEncryptionAlgorithm for $name {
            fn name(&self) -> &'static str {
                $alg
            }

            fn cek_size(&self) -> usize {
                $size
            }

            fn iv_size(&self) -> usize {
                96
            }

            fn encrypt_content(
                &self,
                data: &[u8],
                cek: &[u8],
                iv: &[u8],
                aad: Option<&[u8]>,
                encoded_protected_header: &str,
            ) -> Result<(Vec<u8>, Vec<u8>), Error> {
                use aes_gcm::{AeadInOut as _, KeyInit as _};

                let failed = || runtime("Unable to encrypt the content");
                let cipher = <$cipher>::new_from_slice(cek).map_err(|_| failed())?;
                let nonce = aes_gcm::Nonce::try_from(iv).map_err(|_| failed())?;
                let mut buffer = data.to_vec();
                let tag = cipher
                    .encrypt_inout_detached(
                        &nonce,
                        &calculated_aad(aad, encoded_protected_header),
                        buffer.as_mut_slice().into(),
                    )
                    .map_err(|_| failed())?;
                Ok((buffer, tag.to_vec()))
            }

            fn decrypt_content(
                &self,
                data: &[u8],
                cek: &[u8],
                iv: &[u8],
                aad: Option<&[u8]>,
                encoded_protected_header: &str,
                tag: &[u8],
            ) -> Result<Vec<u8>, Error> {
                use aes_gcm::{AeadInOut as _, KeyInit as _};

                let failed = || runtime("Unable to decrypt the content");
                if tag.len() != 16 {
                    return Err(failed());
                }
                let cipher = <$cipher>::new_from_slice(cek).map_err(|_| failed())?;
                let nonce = aes_gcm::Nonce::try_from(iv).map_err(|_| failed())?;
                let tag = aes_gcm::Tag::try_from(tag).map_err(|_| failed())?;
                let mut buffer = data.to_vec();
                cipher
                    .decrypt_inout_detached(
                        &nonce,
                        &calculated_aad(aad, encoded_protected_header),
                        buffer.as_mut_slice().into(),
                        &tag,
                    )
                    .map_err(|_| failed())?;
                Ok(buffer)
            }
        }
    };
}

aes_gcm_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A128GCM`.
    A128Gcm,
    "A128GCM",
    aes_gcm::Aes128Gcm,
    128
);
aes_gcm_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A192GCM`.
    A192Gcm,
    "A192GCM",
    aes_gcm::AesGcm<aes::Aes192, aes_gcm::aead::consts::U12>,
    192
);
aes_gcm_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A256GCM`.
    A256Gcm,
    "A256GCM",
    aes_gcm::Aes256Gcm,
    256
);

/// `pack('N2', ($length / 2_147_483_647) * 8, ($length % 2_147_483_647) *
/// 8)`: PHP divides as floats and `pack()` keeps the low 32 bits.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "PHP's float division, int conversion and pack('N')"
)]
fn aad_length(length: usize) -> [u8; 8] {
    let high = ((length as f64 / 2_147_483_647.0) * 8.0) as i64;
    let low = (length % 2_147_483_647) as u64 * 8;
    let mut packed = [0; 8];
    packed[..4].copy_from_slice(&(high as u32).to_be_bytes());
    packed[4..].copy_from_slice(&(low as u32).to_be_bytes());
    packed
}

/// An AES-CBC with HMAC-SHA2 content encryption of web-token/jwt-library.
macro_rules! aes_cbc_hs_algorithm {
    ($(#[$doc:meta])* $name:ident, $alg:literal, $aes:ty, $hash:ty, $size:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl $name {
            /// `computeAuthenticationTag()`: half of the HMAC.
            fn tag(
                cek: &[u8],
                iv: &[u8],
                encrypted_data: &[u8],
                calculated_aad: &[u8],
            ) -> Result<Vec<u8>, Error> {
                use hmac::{KeyInit as _, Mac as _};

                let mac_key = cek.get(..$size / 16).unwrap_or(cek);
                let mut mac = hmac::Hmac::<$hash>::new_from_slice(mac_key)
                    .map_err(|_| runtime("Unable to decrypt or to verify the tag."))?;
                mac.update(calculated_aad);
                mac.update(iv);
                mac.update(encrypted_data);
                mac.update(&aad_length(calculated_aad.len()));
                let hash = mac.finalize().into_bytes();
                Ok(hash[..hash.len() / 2].to_vec())
            }
        }

        impl ContentEncryptionAlgorithm for $name {
            fn name(&self) -> &'static str {
                $alg
            }

            fn cek_size(&self) -> usize {
                $size
            }

            fn iv_size(&self) -> usize {
                128
            }

            fn encrypt_content(
                &self,
                data: &[u8],
                cek: &[u8],
                iv: &[u8],
                aad: Option<&[u8]>,
                encoded_protected_header: &str,
            ) -> Result<(Vec<u8>, Vec<u8>), Error> {
                use aes::cipher::{BlockModeEncrypt as _, KeyIvInit as _, block_padding::Pkcs7};

                let key = cek.get($size / 16..).unwrap_or_default();
                let encryptor = cbc::Encryptor::<$aes>::new_from_slices(key, iv)
                    .map_err(|_| runtime("Unable to encrypt the content"))?;
                let result = encryptor.encrypt_padded_vec::<Pkcs7>(data);
                let tag = Self::tag(
                    cek,
                    iv,
                    &result,
                    &calculated_aad(aad, encoded_protected_header),
                )?;
                Ok((result, tag))
            }

            fn decrypt_content(
                &self,
                data: &[u8],
                cek: &[u8],
                iv: &[u8],
                aad: Option<&[u8]>,
                encoded_protected_header: &str,
                tag: &[u8],
            ) -> Result<Vec<u8>, Error> {
                use aes::cipher::{BlockModeDecrypt as _, KeyIvInit as _, block_padding::Pkcs7};
                use subtle::ConstantTimeEq as _;

                let failed = || runtime("Unable to decrypt or to verify the tag.");
                // hash_equals(): versions before 4.3.0 computed another tag
                // only for tokens with an AAD, which the compact
                // serialization cannot hold
                let expected = Self::tag(
                    cek,
                    iv,
                    data,
                    &calculated_aad(aad, encoded_protected_header),
                )?;
                if expected.len() != tag.len() || !bool::from(expected.ct_eq(tag)) {
                    return Err(failed());
                }
                let key = cek.get($size / 16..).unwrap_or_default();
                let decryptor =
                    cbc::Decryptor::<$aes>::new_from_slices(key, iv).map_err(|_| failed())?;
                decryptor
                    .decrypt_padded_vec::<Pkcs7>(data)
                    .map_err(|_| failed())
            }
        }
    };
}

aes_cbc_hs_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A128CBCHS256`.
    A128CbcHs256,
    "A128CBC-HS256",
    aes::Aes128,
    sha2::Sha256,
    256
);
aes_cbc_hs_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A192CBCHS384`.
    A192CbcHs384,
    "A192CBC-HS384",
    aes::Aes192,
    sha2::Sha384,
    384
);
aes_cbc_hs_algorithm!(
    /// `Jose\Component\Encryption\Algorithm\ContentEncryption\A256CBCHS512`.
    A256CbcHs512,
    "A256CBC-HS512",
    aes::Aes256,
    sha2::Sha512,
    512
);

/// `ConcatKDF::generate($Z, $algorithm, $encryptionKeySize, $apu, $apv)`.
///
/// # Errors
///
/// `InvalidArgumentException` for an `apu` or `apv` that is not base64url.
pub fn concat_kdf(
    z: &[u8],
    algorithm: &str,
    encryption_key_size: usize,
    apu: &str,
    apv: &str,
) -> Result<Vec<u8>, Error> {
    use sha2::Digest as _;

    let decode = |value: &str| -> Result<Vec<u8>, Error> {
        if value.is_empty() {
            return Ok(Vec::new());
        }
        base64url_decode(value.as_bytes()).ok_or_else(|| invalid_argument("Invalid data."))
    };
    let int32 = |value: usize| -> Result<[u8; 4], Error> {
        u32::try_from(value)
            .map(u32::to_be_bytes)
            .map_err(|_| invalid_argument("Invalid result"))
    };
    let (apu, apv) = (decode(apu)?, decode(apv)?);
    let mut other_info = Vec::new();
    for part in [algorithm.as_bytes(), &apu, &apv] {
        other_info.extend(int32(part.len())?);
        other_info.extend_from_slice(part);
    }
    other_info.extend(int32(encryption_key_size)?);
    let key_length = encryption_key_size / 8;
    let mut derived_key = Vec::new();
    let mut round = 1;
    while derived_key.len() < key_length {
        let mut hash = sha2::Sha256::new();
        hash.update(int32(round)?);
        hash.update(z);
        hash.update(&other_info);
        derived_key.extend(hash.finalize());
        round += 1;
    }
    derived_key.truncate(key_length);
    Ok(derived_key)
}

/// The NIST curves with an implementation here.
const NIST_CURVES: [&str; 3] = ["P-256", "P-384", "P-521"];
/// The other curves web-token/jwt-library knows: `BP-*` need a `y`.
const BRAINPOOL_CURVES: [&str; 3] = ["BP-256", "BP-384", "BP-512"];
const OKP_CURVES: [&str; 2] = ["X25519", "X448"];

fn unsupported_curve(crv: &str) -> Error {
    invalid_argument(format!("The curve \"{crv}\" is not supported"))
}

/// `AbstractECDH::checkKey($key, $isPrivate)`.
fn check_ecdh_key(key: &Jwk, is_private: bool) -> Result<(), Error> {
    if !key
        .string("kty")
        .is_some_and(|kty| kty == "EC" || kty == "OKP")
    {
        return Err(invalid_argument("Wrong key type."));
    }
    for k in ["x", "crv"] {
        if !key.has(k) {
            return Err(invalid_argument(format!(
                "The key parameter \"{k}\" is missing."
            )));
        }
    }
    let Some(crv) = key.string("crv") else {
        return Err(invalid_argument("Invalid key parameter \"crv\""));
    };
    if NIST_CURVES.contains(&crv.as_str()) || BRAINPOOL_CURVES.contains(&crv.as_str()) {
        if !key.has("y") {
            return Err(invalid_argument("The key parameter \"y\" is missing."));
        }
    } else if !OKP_CURVES.contains(&crv.as_str()) {
        return Err(unsupported_curve(&crv));
    }
    if is_private && !key.has("d") {
        return Err(invalid_argument("The key parameter \"d\" is missing."));
    }
    Ok(())
}

/// A scalar left-padded to the curve's size.
fn padded(mut bytes: Vec<u8>, size: usize) -> Option<Vec<u8>> {
    if bytes.len() > size {
        let extra = bytes.len() - size;
        if bytes[..extra].iter().any(|b| *b != 0) {
            return None;
        }
        bytes.drain(..extra);
    }
    let mut out = vec![0; size - bytes.len()];
    out.extend(bytes);
    Some(out)
}

/// The ECDH of a NIST curve: the shared x-coordinate, the curve's size.
macro_rules! nist_ecdh {
    ($krate:ident, $size:literal, $private:expr, $public:expr) => {{
        let failed = || runtime("Unable to derive the key");
        let d = padded(key_parameter($private, "d")?, $size).ok_or_else(failed)?;
        let point = ec_point($public, $size)?.ok_or_else(failed)?;
        let secret = $krate::SecretKey::from_slice(&d).map_err(|_| failed())?;
        let public = $krate::PublicKey::from_sec1_bytes(&point).map_err(|_| failed())?;
        let shared = $krate::ecdh::diffie_hellman(secret.to_nonzero_scalar(), public.as_affine());
        Ok(shared.raw_secret_bytes().to_vec())
    }};
}

/// `AbstractECDH::calculateAgreementKey($privateKey, $publicKey)`.
fn calculate_agreement_key(private_key: &Jwk, public_key: &Jwk) -> Result<Vec<u8>, Error> {
    let Some(crv) = public_key.string("crv") else {
        return Err(invalid_argument("Invalid key parameter \"crv\""));
    };
    match crv.as_str() {
        "P-256" => nist_ecdh!(p256, 32, private_key, public_key),
        "P-384" => nist_ecdh!(p384, 48, private_key, public_key),
        "P-521" => nist_ecdh!(p521, 66, private_key, public_key),
        _ => Err(unsupported_curve(&crv)),
    }
}

/// A random private key on a NIST curve (`ECKey::createECKey($crv)`):
/// `kty`, `crv`, `d`, `x` and `y`.
macro_rules! nist_random_key {
    ($krate:ident, $size:literal, $crv:expr, $top_mask:expr) => {{
        use $krate::elliptic_curve::sec1::ToSec1Point as _;

        let secret = loop {
            let mut d = [0u8; $size];
            getrandom::fill(&mut d).map_err(|e| runtime(e.to_string()))?;
            d[0] &= $top_mask;
            if let Ok(secret) = $krate::SecretKey::from_slice(&d) {
                break secret;
            }
        };
        let point = secret.public_key().to_sec1_point(false);
        let point = point.as_bytes();
        let mut values = PhpArray::new();
        values.insert("kty", Value::from("EC"));
        values.insert("crv", Value::from($crv));
        values.insert("d", Value::from(base64url_encode(&secret.to_bytes())));
        values.insert("x", Value::from(base64url_encode(&point[1..=$size])));
        values.insert("y", Value::from(base64url_encode(&point[$size + 1..])));
        Jwk::new(values)
    }};
}

fn create_ec_key(crv: &str) -> Result<Jwk, Error> {
    match crv {
        "P-256" => nist_random_key!(p256, 32, crv, 0xff),
        "P-384" => nist_random_key!(p384, 48, crv, 0xff),
        "P-521" => nist_random_key!(p521, 66, crv, 0x01),
        _ => Err(unsupported_curve(crv)),
    }
}

/// `JWK::toPublic()`.
fn to_public(key: &Jwk) -> Result<Jwk, Error> {
    let mut values = key.all().clone();
    for private in ["p", "d", "q", "dp", "dq", "qi", "priv"] {
        values.remove(&php2rs_compatibility_tools::value::Key::from(private));
    }
    Jwk::new(values)
}

/// `AbstractECDH::getAgreementKey()` from the agreed keys: the Concat KDF
/// of the shared secret with the `apu` and `apv` of the header.
fn agreement_key(
    private_key: &Jwk,
    public_key: &Jwk,
    encryption_key_length: usize,
    algorithm: &str,
    complete_header: &PhpArray,
) -> Result<Vec<u8>, Error> {
    let agreed_key = calculate_agreement_key(private_key, public_key)?;
    let party = |name: &str| -> Result<String, Error> {
        match get(complete_header, name) {
            None => Ok(String::new()),
            Some(Value::String(value)) => Ok(value.to_string_lossy().into_owned()),
            Some(_) => Err(invalid_argument("Invalid APU.")),
        }
    };
    let (apu, apv) = (party("apu")?, party("apv")?);
    concat_kdf(&agreed_key, algorithm, encryption_key_length, &apu, &apv)
}

/// `AbstractECDH::getKeysFromPrivateKeyAndHeader()`: the `epk` of the
/// header, on the recipient key's curve.
fn ephemeral_public_key(recipient_key: &Jwk, complete_header: &PhpArray) -> Result<Jwk, Error> {
    check_ecdh_key(recipient_key, true)?;
    let epk = match get(complete_header, "epk") {
        None | Some(Value::Null) => {
            return Err(invalid_argument("The header parameter \"epk\" is missing."));
        }
        Some(Value::Array(epk)) => Jwk::new(epk.clone())?,
        Some(_) => {
            return Err(invalid_argument(
                "The header parameter \"epk\" is not an array of parameters",
            ));
        }
    };
    check_ecdh_key(&epk, false)?;
    if recipient_key.get("crv")? != epk.get("crv")? {
        return Err(invalid_argument("Curves are different"));
    }
    Ok(epk)
}

/// `Jose\Component\Encryption\Algorithm\KeyEncryption\ECDHES`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EcdhEs;

impl KeyEncryptionAlgorithm for EcdhEs {
    fn name(&self) -> &'static str {
        "ECDH-ES"
    }

    fn allowed_key_types(&self) -> &'static [&'static str] {
        &["EC", "OKP"]
    }

    fn is_key_agreement(&self) -> bool {
        true
    }

    fn decrypt_cek(
        &self,
        content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        encrypted_key: Option<&[u8]>,
        complete_header: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        check_encrypted_key_is_empty(encrypted_key)?;
        if !key.has("d") {
            // the sender's side: a new ephemeral key, which cannot decrypt
            return Ok(self
                .agreement_key_for_encryption(content, key, complete_header)?
                .0);
        }
        let public_key = ephemeral_public_key(key, complete_header)?;
        agreement_key(
            key,
            &public_key,
            content.cek_size(),
            content.name(),
            complete_header,
        )
    }

    fn agreement_key_for_encryption(
        &self,
        content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        complete_header: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray), Error> {
        check_ecdh_key(key, false)?;
        let Some(crv) = key.string("crv") else {
            return Err(invalid_argument("Invalid key parameter \"crv\""));
        };
        let private_key = create_ec_key(&crv)?;
        let mut additional = PhpArray::new();
        additional.insert("epk", Value::Array(to_public(&private_key)?.all().clone()));
        let cek = agreement_key(
            &private_key,
            key,
            content.cek_size(),
            content.name(),
            complete_header,
        )?;
        Ok((cek, additional))
    }
}

/// `Jose\Component\Encryption\Algorithm\KeyEncryption\ECDHSS`: a static
/// key agreement, which needs the sender's key; `JWEDecrypter::decrypt()`
/// without one fails for every key.
#[derive(Debug, Clone, Copy, Default)]
pub struct EcdhSs;

impl KeyEncryptionAlgorithm for EcdhSs {
    fn name(&self) -> &'static str {
        "ECDH-SS"
    }

    fn allowed_key_types(&self) -> &'static [&'static str] {
        &["EC", "OKP"]
    }

    fn is_key_agreement(&self) -> bool {
        true
    }

    fn decrypt_cek(
        &self,
        _content: &dyn ContentEncryptionAlgorithm,
        _key: &Jwk,
        encrypted_key: Option<&[u8]>,
        _complete_header: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        check_encrypted_key_is_empty(encrypted_key)?;
        Err(logic("The sender key shall be set"))
    }

    fn agreement_key_for_encryption(
        &self,
        _content: &dyn ContentEncryptionAlgorithm,
        _key: &Jwk,
        _complete_header: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray), Error> {
        Err(logic("The sender key shall be set"))
    }
}

/// `Jose\Component\Encryption\Algorithm\KeyEncryption\RSAOAEP`: a name
/// for the manager only. RSA has no implementation here: its keys never
/// decrypt (crates/security-http/README.md).
#[derive(Debug, Clone, Copy, Default)]
pub struct RsaOaep;

impl KeyEncryptionAlgorithm for RsaOaep {
    fn name(&self) -> &'static str {
        "RSA-OAEP"
    }

    fn allowed_key_types(&self) -> &'static [&'static str] {
        &["RSA"]
    }

    fn is_key_agreement(&self) -> bool {
        false
    }

    fn decrypt_cek(
        &self,
        _content: &dyn ContentEncryptionAlgorithm,
        _key: &Jwk,
        _encrypted_key: Option<&[u8]>,
        _complete_header: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        Err(runtime("Please install the OpenSSL extension"))
    }

    fn agreement_key_for_encryption(
        &self,
        _content: &dyn ContentEncryptionAlgorithm,
        _key: &Jwk,
        _complete_header: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray), Error> {
        Err(runtime("Please install the OpenSSL extension"))
    }
}

/// `Jose\Component\Encryption\Algorithm\KeyEncryption\Dir`: the key of
/// the recipient is the content encryption key.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dir;

impl KeyEncryptionAlgorithm for Dir {
    fn name(&self) -> &'static str {
        "dir"
    }

    fn allowed_key_types(&self) -> &'static [&'static str] {
        &["oct"]
    }

    fn is_key_agreement(&self) -> bool {
        false
    }

    fn is_direct_encryption(&self) -> bool {
        true
    }

    fn decrypt_cek(
        &self,
        content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        encrypted_key: Option<&[u8]>,
        complete_header: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        check_encrypted_key_is_empty(encrypted_key)?;
        Ok(self
            .agreement_key_for_encryption(content, key, complete_header)?
            .0)
    }

    /// `getCEK($key)`.
    fn agreement_key_for_encryption(
        &self,
        _content: &dyn ContentEncryptionAlgorithm,
        key: &Jwk,
        _complete_header: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray), Error> {
        if key.string("kty").as_deref() != Some("oct") {
            return Err(invalid_argument("Wrong key type."));
        }
        if !key.has("k") {
            return Err(invalid_argument("The key parameter \"k\" is missing."));
        }
        let Value::String(k) = key.get("k")? else {
            return Err(invalid_argument("The key parameter \"k\" is invalid."));
        };
        let cek = base64url_decode(k.as_bytes())
            .ok_or_else(|| invalid_argument("The key parameter \"k\" is invalid."))?;
        Ok((cek, PhpArray::new()))
    }
}

/// The algorithm that the `alg` of a key must name, if it has one: the
/// content encryption algorithm with direct encryption.
fn key_algorithm_name(
    key_encryption: &dyn KeyEncryptionAlgorithm,
    content: &dyn ContentEncryptionAlgorithm,
) -> &'static str {
    if key_encryption.is_direct_encryption() {
        content.name()
    } else {
        key_encryption.name()
    }
}

/// `checkEncryptedKeyIsEmpty($recipient)`.
fn check_encrypted_key_is_empty(encrypted_key: Option<&[u8]>) -> Result<(), Error> {
    if encrypted_key.is_some_and(|key| !key.is_empty()) {
        return Err(invalid_argument(
            "The encrypted key must be empty with direct encryption or direct key agreement.",
        ));
    }
    Ok(())
}

/// `in_array($operation, $ops, true)`.
fn has_operation(ops: &PhpArray, operation: &str) -> bool {
    ops.iter()
        .any(|(_, op)| matches!(op, Value::String(s) if s.as_bytes() == operation.as_bytes()))
}

/// `KeyChecker::checkKeyAgreementKeyUsage()` (agreement) or
/// `checkKeyUsage()` for `encryption` or `decryption`.
fn check_encryption_key_usage(key: &Jwk, usage: &str, agreement: bool) -> Result<(), Error> {
    if key.has("use") && key.string("use").as_deref() != Some("enc") {
        return Err(invalid_argument(
            "Key cannot be used to encrypt or decrypt.",
        ));
    }
    if !key.has("key_ops") {
        return Ok(());
    }
    let Value::Array(ops) = key.get("key_ops")? else {
        return Err(invalid_argument(
            "Invalid key parameter \"key_ops\". Should be a list of key operations",
        ));
    };
    if agreement && (has_operation(ops, "deriveKey") || has_operation(ops, "deriveBits")) {
        return Ok(());
    }
    let (wanted, message) = if usage == "encryption" {
        (
            ["encrypt", "wrapKey", "deriveKey"],
            "Key cannot be used to encrypt",
        )
    } else {
        (
            ["decrypt", "unwrapKey", "deriveBits"],
            "Key cannot be used to decrypt",
        )
    };
    if wanted.iter().any(|op| has_operation(ops, op)) {
        Ok(())
    } else {
        Err(invalid_argument(message))
    }
}

/// `Jose\Component\Encryption\JWE` with one recipient and no shared or
/// recipient header, as the compact serialization holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Jwe {
    encoded_protected_header: String,
    protected_header: PhpArray,
    encrypted_key: Option<Vec<u8>>,
    iv: Vec<u8>,
    ciphertext: Vec<u8>,
    tag: Vec<u8>,
    payload: Option<PhpString>,
}

impl Jwe {
    /// `getPayload()`: set once decrypted.
    pub const fn get_payload(&self) -> Option<&PhpString> {
        self.payload.as_ref()
    }

    /// `getSharedProtectedHeader()`.
    pub const fn protected_header(&self) -> &PhpArray {
        &self.protected_header
    }

    /// `(new CompactSerializer())->serialize($jwe, 0)`.
    pub fn serialize(&self) -> String {
        format!(
            "{}.{}.{}.{}.{}",
            self.encoded_protected_header,
            base64url_encode(self.encrypted_key.as_deref().unwrap_or_default()),
            base64url_encode(&self.iv),
            base64url_encode(&self.ciphertext),
            base64url_encode(&self.tag)
        )
    }

    /// `(new JWESerializerManager([new CompactSerializer()]))->unserialize($input)`.
    ///
    /// # Errors
    ///
    /// `InvalidSerializationException` (`Unsupported input.`) for anything
    /// but a compact JWE.
    pub fn unserialize(input: &[u8]) -> Result<Self, Error> {
        let unsupported = || invalid_argument("Unsupported input.");
        // explode('.', $input, 6)
        let parts: Vec<&[u8]> = input.splitn(6, |c| *c == b'.').collect();
        let [header, encrypted_key, iv, ciphertext, tag] = parts[..] else {
            return Err(unsupported());
        };
        let decoded = base64url_decode(header).ok_or_else(unsupported)?;
        let Ok(Value::Array(protected_header)) = decode_assoc(&decoded, 512, true) else {
            return Err(unsupported());
        };
        let encrypted_key = if encrypted_key.is_empty() {
            None
        } else {
            Some(base64url_decode(encrypted_key).ok_or_else(unsupported)?)
        };
        Ok(Self {
            encoded_protected_header: String::from_utf8_lossy(header).into_owned(),
            protected_header,
            encrypted_key,
            iv: base64url_decode(iv).ok_or_else(unsupported)?,
            ciphertext: base64url_decode(ciphertext).ok_or_else(unsupported)?,
            tag: base64url_decode(tag).ok_or_else(unsupported)?,
            payload: None,
        })
    }
}

/// The key encryption and the content encryption algorithms of a
/// manager.
type Split = (
    Vec<Arc<dyn KeyEncryptionAlgorithm>>,
    Vec<Arc<dyn ContentEncryptionAlgorithm>>,
);

/// The key encryption and content encryption algorithms of a manager
/// (`EncryptionAlgorithmManagers::split()`).
fn split(algorithms: &AlgorithmManager) -> Split {
    let mut key_encryption = Vec::new();
    let mut content_encryption = Vec::new();
    for algorithm in algorithms.all() {
        match algorithm {
            Algorithm::KeyEncryption(a) => key_encryption.push(Arc::clone(a)),
            Algorithm::ContentEncryption(a) => content_encryption.push(Arc::clone(a)),
            Algorithm::Signature(_) => {}
        }
    }
    (key_encryption, content_encryption)
}

/// The non-empty string `$header[$name]`, or the error of
/// `getKeyEncryptionAlgorithm()`/`getContentEncryptionAlgorithm()`.
fn algorithm_name(header: &PhpArray, name: &str) -> Result<String, Error> {
    match get(header, name) {
        Some(Value::String(value)) if !value.is_empty() => Ok(value.to_string_lossy().into_owned()),
        _ => Err(invalid_argument(format!(
            "The \"{name}\" parameter must be a non-empty string set in the protected header or in the recipient header."
        ))),
    }
}

/// `Jose\Component\Encryption\JWEDecrypter`.
#[derive(Clone)]
pub struct JweDecrypter {
    key_encryption: Vec<Arc<dyn KeyEncryptionAlgorithm>>,
    content_encryption: Vec<Arc<dyn ContentEncryptionAlgorithm>>,
}

impl std::fmt::Debug for JweDecrypter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JweDecrypter")
            .field(
                "key_encryption",
                &self
                    .key_encryption
                    .iter()
                    .map(|a| a.name())
                    .collect::<Vec<_>>(),
            )
            .field(
                "content_encryption",
                &self
                    .content_encryption
                    .iter()
                    .map(|a| a.name())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl JweDecrypter {
    /// `new JWEDecrypter($algorithmManager)`.
    pub fn new(algorithms: &AlgorithmManager) -> Self {
        let (key_encryption, content_encryption) = split(algorithms);
        Self {
            key_encryption,
            content_encryption,
        }
    }

    /// `decrypt($jwe, $jwkset, 0)`: the decrypted JWE, or `None` when no
    /// key of the set decrypts it.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty key set, a header without
    /// `enc` or `alg`, an algorithm the decrypter does not hold, or an IV
    /// of another size.
    pub fn decrypt(&self, jwe: &Jwe, jwkset: &JwkSet) -> Result<Option<Jwe>, Error> {
        if jwkset.count() == 0 {
            return Err(invalid_argument("No key in the key set."));
        }
        if jwe.payload.is_some() {
            return Ok(Some(jwe.clone()));
        }
        let header = &jwe.protected_header;
        // checkCompleteHeader(): isset()
        for key in ["enc", "alg"] {
            if matches!(get(header, key), None | Some(Value::Null)) {
                return Err(invalid_argument(format!("Parameter '{key}' is missing.")));
            }
        }
        let alg = algorithm_name(header, "alg")?;
        let key_encryption = self
            .key_encryption
            .iter()
            .find(|a| a.name() == alg)
            .ok_or_else(|| {
                invalid_argument(format!("The algorithm \"{alg}\" is not supported."))
            })?;
        let enc = algorithm_name(header, "enc")?;
        let content_encryption = self
            .content_encryption
            .iter()
            .find(|a| a.name() == enc)
            .ok_or_else(|| {
                invalid_argument(format!("The algorithm \"{enc}\" is not supported."))
            })?;
        if jwe.iv.len() * 8 != content_encryption.iv_size() {
            return Err(invalid_argument("Invalid IV size"));
        }

        for key in jwkset.all() {
            let payload = (|| -> Result<Vec<u8>, Error> {
                check_encryption_key_usage(key, "decryption", key_encryption.is_key_agreement())?;
                check_key_algorithm(
                    key,
                    key_algorithm_name(key_encryption.as_ref(), content_encryption.as_ref()),
                )?;
                let cek = key_encryption.decrypt_cek(
                    content_encryption.as_ref(),
                    key,
                    jwe.encrypted_key.as_deref(),
                    header,
                )?;
                // checkCekSize()
                if cek.len() * 8 != content_encryption.cek_size() {
                    return Err(invalid_argument("Invalid CEK size"));
                }
                content_encryption.decrypt_content(
                    &jwe.ciphertext,
                    &cek,
                    &jwe.iv,
                    None,
                    &jwe.encoded_protected_header,
                    &jwe.tag,
                )
            })();
            if let Ok(payload) = payload {
                let mut decrypted = jwe.clone();
                decrypted.payload = Some(PhpString::from(payload));
                return Ok(Some(decrypted));
            }
        }
        Ok(None)
    }
}

/// `Jose\Component\Encryption\JWEBuilder` for one recipient with a key
/// agreement and a shared protected header, as the compact serialization
/// holds.
#[derive(Debug, Clone)]
pub struct JweBuilder {
    algorithm_manager: AlgorithmManager,
    payload: Option<PhpString>,
    shared_protected_header: PhpArray,
}

impl JweBuilder {
    /// `new JWEBuilder($algorithmManager)`.
    pub fn new(algorithm_manager: AlgorithmManager) -> Self {
        Self {
            algorithm_manager,
            payload: None,
            shared_protected_header: PhpArray::new(),
        }
    }

    /// `withPayload($payload)`.
    #[must_use]
    pub fn with_payload(mut self, payload: impl Into<PhpString>) -> Self {
        self.payload = Some(payload.into());
        self
    }

    /// `withSharedProtectedHeader($header)`.
    #[must_use]
    pub fn with_shared_protected_header(mut self, header: PhpArray) -> Self {
        self.shared_protected_header = header;
        self
    }

    /// `addRecipient($key)->build()`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a payload; `InvalidArgumentException` for
    /// an `alg` or `enc` the manager does not hold or a key that may not
    /// encrypt; `RuntimeException` when the encryption fails.
    pub fn build(&self, recipient_key: &Jwk) -> Result<Jwe, Error> {
        let Some(payload) = &self.payload else {
            return Err(logic("Payload not set."));
        };
        let (key_algorithms, content_algorithms) = split(&self.algorithm_manager);
        let header = &self.shared_protected_header;
        let enc = algorithm_name(header, "enc")?;
        let content = content_algorithms
            .iter()
            .find(|a| a.name() == enc)
            .ok_or_else(|| {
                invalid_argument(format!("The algorithm \"{enc}\" is not supported."))
            })?;
        let alg = algorithm_name(header, "alg")?;
        let key_algorithm = key_algorithms
            .iter()
            .find(|a| a.name() == alg)
            .ok_or_else(|| {
                invalid_argument(format!("The algorithm \"{alg}\" is not supported."))
            })?;
        if !key_algorithm.is_key_agreement() && !key_algorithm.is_direct_encryption() {
            return Err(invalid_argument(format!(
                "Unsupported key management mode \"{alg}\"."
            )));
        }
        check_encryption_key_usage(
            recipient_key,
            "encryption",
            key_algorithm.is_key_agreement(),
        )?;
        check_key_algorithm(
            recipient_key,
            key_algorithm_name(key_algorithm.as_ref(), content.as_ref()),
        )?;
        let (cek, additional) =
            key_algorithm.agreement_key_for_encryption(content.as_ref(), recipient_key, header)?;
        // array_merge($additionalHeader, $sharedProtectedHeader)
        let mut protected_header = additional;
        for (key, value) in header.iter() {
            protected_header.insert(key.clone(), value.clone());
        }
        let encoded_protected_header =
            base64url_encode(json_encode(&Value::Array(protected_header.clone()))?.as_bytes());
        let mut iv = vec![0; content.iv_size() / 8];
        getrandom::fill(&mut iv).map_err(|e| runtime(e.to_string()))?;
        let (ciphertext, tag) = content.encrypt_content(
            payload.as_bytes(),
            &cek,
            &iv,
            None,
            &encoded_protected_header,
        )?;
        Ok(Jwe {
            encoded_protected_header,
            protected_header,
            encrypted_key: None,
            iv,
            ciphertext,
            tag,
            payload: Some(payload.clone()),
        })
    }
}

/// A numeric date header, as `is_int($value) || is_float($value)` checks
/// it.
fn header_date(value: &Value, message: &str) -> Result<f64, Error> {
    match value {
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP compares an int to a float as floats"
        )]
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        _ => Err(invalid_header(message)),
    }
}

/// The `HeaderCheckerManager` of `OidcTokenHandler::decryptIfNeeded()`
/// with `JWETokenSupport`: `alg` among the algorithms, a protected `enc`
/// among them too (`in_array()`, loose), a protected `cty` of `JWT`, and
/// the protected `iat`, `nbf` and `exp` against `now` without drift; then
/// the `crit` header.
///
/// # Errors
///
/// `InvalidHeaderException`.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares an int to a float as floats"
)]
pub fn check_jwe_header(jwe: &Jwe, algorithms: &[&str], now: i64, drift: i64) -> Result<(), Error> {
    let header = jwe.protected_header();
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
    if let Some(enc) = get(header, "enc") {
        if !algorithms.iter().any(|a| {
            php2rs_compatibility_tools::value::compare::loose_equals(enc, &Value::from(*a))
        }) {
            return Err(invalid_header("The \"enc\" header is invalid."));
        }
        checked.push("enc");
    }
    if let Some(cty) = get(header, "cty") {
        if !matches!(cty, Value::String(cty) if cty.as_bytes() == b"JWT") {
            return Err(invalid_header("The \"cty\" header is invalid."));
        }
        checked.push("cty");
    }
    let (now, drift) = (now as f64, drift as f64);
    if let Some(iat) = get(header, "iat") {
        if now < header_date(iat, "The header \"iat\" must be an integer.")? - drift {
            return Err(invalid_header("The JWT is issued in the future."));
        }
        checked.push("iat");
    }
    if let Some(nbf) = get(header, "nbf") {
        if now < header_date(nbf, "\"nbf\" must be an integer.")? - drift {
            return Err(invalid_header("The JWT can not be used yet."));
        }
        checked.push("nbf");
    }
    if let Some(exp) = get(header, "exp") {
        if now > header_date(exp, "\"exp\" must be an integer.")? + drift {
            return Err(invalid_header("The token expired."));
        }
        checked.push("exp");
    }
    if let Some(crit) = get(header, "crit") {
        let Value::Array(crit) = crit else {
            return Err(invalid_header(
                "The header \"crit\" must be a list of header parameters.",
            ));
        };
        let mut names = Vec::new();
        for (_, name) in crit.iter() {
            let Value::String(name) = name else {
                return Err(invalid_header(
                    "The header \"crit\" must be a list of header parameters.",
                ));
            };
            names.push(name.to_string_lossy().into_owned());
        }
        let missing: Vec<String> = names
            .into_iter()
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

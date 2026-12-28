//! The primitives that PHP's openssl, sodium and hash extensions give the
//! component, on the `RustCrypto` crates.
//!
//! Upstream: none

use aes_gcm::aead::{Aead as _, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _};
use hmac::{Hmac, Mac as _};
use php2rs_compatibility_tools::value::Thrown;
use sha2::Sha256;

use crate::exception::Result;

/// `random_bytes($length)`.
///
/// # Errors
///
/// PHP's `Random\RandomException` when the system gives no randomness.
pub fn random_bytes(length: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|_| {
        Thrown::new(
            "Random\\RandomException",
            "Could not gather sufficient random data",
            0,
        )
    })?;
    Ok(bytes)
}

/// `hash_hmac('sha256', $data, $key, true)`.
pub fn hmac_sha256(data: &[u8], key: &[u8]) -> [u8; 32] {
    // A key longer than the block is hashed first, as RFC 2104 says; the
    // padding with zeros makes a shorter one a whole block.
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        use sha2::Digest as _;
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut mac = Hmac::<Sha256>::new(&block.into());
    zeroize::Zeroize::zeroize(&mut block);
    mac.update(data);
    mac.finalize().into_bytes().into()
}

/// `hash_hkdf('sha256', $key, 32, $info, $salt)`.
pub fn hkdf_sha256(key: &[u8], info: &[u8], salt: &[u8]) -> [u8; 32] {
    // One block of output is all that 32 bytes take: T(1) of RFC 5869.
    let pseudo_random_key = hmac_sha256(key, salt);
    hmac_sha256(&[info, &[1]].concat(), &pseudo_random_key)
}

/// `openssl_encrypt()` with `aes-256-gcm` and a 16-byte tag: the
/// ciphertext and the tag. `None` where PHP gives `false`.
pub fn aes_256_gcm_seal(
    plaintext: &[u8],
    key: &[u8],
    iv: &[u8],
    aad: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = aes_gcm::Nonce::try_from(iv).ok()?;
    let mut sealed = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .ok()?;
    let tag = sealed.split_off(sealed.len().checked_sub(16)?);
    Some((sealed, tag))
}

/// `openssl_decrypt()` with `aes-256-gcm`: `None` where PHP gives `false`.
pub fn aes_256_gcm_open(
    ciphertext: &[u8],
    key: &[u8],
    iv: &[u8],
    tag: &[u8],
    aad: &[u8],
) -> Option<Vec<u8>> {
    if tag.len() != 16 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = aes_gcm::Nonce::try_from(iv).ok()?;
    let sealed = [ciphertext, tag].concat();
    cipher.decrypt(&nonce, Payload { msg: &sealed, aad }).ok()
}

/// `hash_equals($known, $user)`.
pub fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len()
        && known.iter().zip(user).fold(0, |difference, (a, b)| {
            std::hint::black_box(difference | (a ^ b))
        }) == 0
}

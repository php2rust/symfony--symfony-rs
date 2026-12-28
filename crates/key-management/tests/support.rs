//! What the tests of several files use.
//!
//! Upstream: none

use std::path::{Path, PathBuf};

use hmac::{Hmac, KeyInit as _, Mac as _};
use php2rs_compatibility_tools::value::url::{bin2hex, hex2bin};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_key_management::crypto::random_bytes;
use php2rs_rustfony_key_management::exception::{EXCEPTION_INTERFACE, Result, is_a};
use php2rs_rustfony_key_management::{DataKey, DataKeyHandle};
use sha2::Sha256;

/// `random_bytes($length)`.
pub fn random(length: usize) -> Vec<u8> {
    random_bytes(length).unwrap()
}

/// `hex2bin($text)`.
pub fn hex(text: &str) -> Vec<u8> {
    hex2bin(text.as_bytes()).unwrap()
}

/// `expectException($class)`, with a class of the component or its parent.
#[track_caller]
pub fn assert_throws<T>(class: &str, result: Result<T>) -> Thrown {
    let Err(e) = result else {
        panic!("no exception, {class} expected");
    };
    assert!(is_a(&e, class), "{class} expected, got {e:?}");
    e
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws_message<T>(class: &str, message: &str, result: Result<T>) {
    let e = assert_throws(class, result);
    let given = e.message.to_string_lossy();
    assert!(
        given.contains(message),
        "{message:?} expected, got {given:?}"
    );
}

/// An exception that is not one of the component.
pub fn foreign(class: &str, message: &str) -> Thrown {
    let thrown = Thrown::new(class, message, 0);
    assert!(!is_a(&thrown, EXCEPTION_INTERFACE));
    thrown
}

/// `$dataKey->use(static fn (string $p): string => $p)`.
pub fn plaintext(data_key: &DataKey) -> Result<Vec<u8>> {
    data_key.use_key(|plaintext| Ok(plaintext.to_vec()))
}

/// `$handle->use(static fn (string $k): string => $k)`.
pub fn key_of(handle: &DataKeyHandle) -> Result<Vec<u8>> {
    handle.use_key(|plaintext| Ok(plaintext.to_vec()))
}

/// `hash_hmac('sha256', $data, $key, true)`.
pub fn hmac_sha256(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).unwrap();
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// `hash_hkdf('sha256', $key, 32, $info, $salt)`.
pub fn hkdf_sha256(key: &[u8], info: &[u8], salt: &[u8]) -> Vec<u8> {
    hmac_sha256(&[info, b"\x01"].concat(), &hmac_sha256(key, salt))
}

/// `$array[..][..]`, with the keys of `path` between dots.
#[track_caller]
pub fn at(array: &PhpArray, path: &str) -> Value {
    let mut value = Value::Array(array.clone());
    for key in path.split('.') {
        let next = value.as_array().and_then(|a| a.get(&Key::from(key)));
        value = next
            .unwrap_or_else(|| panic!("no {path} in {array:?}"))
            .clone();
    }
    value
}

/// `substr_replace($blob, $blob[-1] ^ "\x01", -1, 1)`.
pub fn tampered(blob: &[u8]) -> Vec<u8> {
    let mut blob = blob.to_vec();
    *blob.last_mut().unwrap() ^= 1;
    blob
}

/// A directory that is removed with its content at the end of a test.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let id = String::from_utf8(bin2hex(&random(8))).unwrap();
        let dir = std::env::temp_dir().join(format!("symfony-kms-{name}-{id}"));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The path as PHP has it.
    pub fn bytes(&self) -> Vec<u8> {
        php2rs_compatibility_tools::value::path::from_path(&self.0)
    }

    pub fn write(&self, name: &str, content: &[u8]) {
        std::fs::write(self.0.join(name), content).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

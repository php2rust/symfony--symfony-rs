//! `Ciphertext`.
//!
//! Upstream: symfony/key-management Tests/CiphertextTest.php

use php2rs_rustfony_key_management::Ciphertext;

#[test]
fn testStringableReturnsBlob() {
    let ciphertext = Ciphertext::new("raw-bytes", "app");
    assert_eq!(b"raw-bytes", ciphertext.as_php_string().as_bytes());
    assert_eq!(b"app", ciphertext.key_id.as_bytes());
}

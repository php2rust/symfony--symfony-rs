//! Port of Symfony\Bundle\FrameworkBundle\Tests\Secrets\SodiumVaultTest.php.
//! `include` of a vault file is symfony-var-exporter's reader of data-only
//! PHP files; `sodium_crypto_box_*()` are `crypto_box`'s. More tests pin
//! the derived secret env var of a key, the empty list of a vault without
//! files, and the files PHP writes (`tests/data/sodium_vault.json`, from
//! `scripts/record.sh framework-bundle-sodium-vault`): this port reads
//! them, and writes files of the same shape.
//!
//! Upstream: symfony/framework-bundle Tests/Secrets/SodiumVaultTest.php

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crypto_box::aead::OsRng;
use crypto_box::{PublicKey, SecretKey};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, SodiumVault};
use symfony_string::lazy_string::{Callable, LazyString, Returned};
use symfony_var_exporter::php_file::{self, Returned as Included};

/// `sys_get_temp_dir().'/sf_secrets/test/'`, per test (the tests run in
/// parallel), removed by `setUp()` and `tearDown()`.
struct SecretsDir(std::path::PathBuf);

impl SecretsDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("sf_secrets-{}-{name}", std::process::id()))
            .join("test");
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> String {
        format!("{}/", self.0.to_string_lossy().replace('\\', "/"))
    }

    /// `$this->secretsDir.'/'.$name`.
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// `secretPath($name)`.
    fn secret_path(&self, name: &str) -> PathBuf {
        let hash = <md5::Md5 as md5::Digest>::digest(name.as_bytes());
        let hex = hash[..3]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .concat();
        self.file(&format!("test.{name}.{hex}.php"))
    }

    /// `readFiles()`.
    fn read_files(&self) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(&path).unwrap(),
                )
            })
            .collect()
    }

    /// `new SodiumVault($this->secretsDir)`.
    fn vault(&self) -> SodiumVault {
        SodiumVault::new(&self.path(), Value::Null, None)
    }

    /// `new SodiumVault($this->secretsDir, $key)`.
    fn vault_with_key(&self, key: &[u8]) -> SodiumVault {
        SodiumVault::new(&self.path(), Value::String(PhpString::from(key)), None)
    }

    /// `interruptRotation()`: the vault as a rotation interrupted after
    /// the new keys and the new `FOO` were written; the new key pair.
    fn interrupt_rotation(&self) -> Vec<u8> {
        if !self.file("test.decrypt.private.php").is_file() {
            self.vault().generate_keys(false).unwrap();
        }

        let vault = self.vault();
        vault.seal("FOO", b"foo").unwrap();
        vault.seal("BAR", b"bar").unwrap();

        let new_key = sodium_crypto_box_keypair();
        let new_public_key = sodium_crypto_box_publickey(&new_key);
        std::fs::copy(
            self.file("test.decrypt.private.php"),
            self.file("test.decrypt.private.old.php"),
        )
        .unwrap();
        write_encoded_file(&self.file("test.decrypt.private.php"), &new_key);
        write_encoded_file(&self.file("test.encrypt.public.php"), &new_public_key);
        write_encoded_file(
            &self.secret_path("FOO"),
            &sodium_crypto_box_seal(b"foo", &new_public_key),
        );

        new_key
    }
}

/// `sodium_crypto_box_keypair()`.
fn sodium_crypto_box_keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    let mut pair = secret.to_bytes().to_vec();
    pair.extend_from_slice(secret.public_key().as_bytes());
    pair
}

/// `sodium_crypto_box_publickey($keyPair)`.
fn sodium_crypto_box_publickey(key_pair: &[u8]) -> Vec<u8> {
    key_pair[32..].to_vec()
}

/// `sodium_crypto_box_seal($message, $publicKey)`.
fn sodium_crypto_box_seal(message: &[u8], public_key: &[u8]) -> Vec<u8> {
    PublicKey::from(<[u8; 32]>::try_from(public_key).unwrap())
        .seal(&mut OsRng, message)
        .unwrap()
}

/// `writeEncodedFile($path, $raw)`.
fn write_encoded_file(path: &Path, raw: &[u8]) {
    let encoded = String::from_utf8(php2rs_compatibility_tools::value::url::rawurlencode(raw))
        .unwrap()
        .replace('%', "\\x");
    std::fs::write(path, format!("<?php\n\nreturn \"{encoded}\";\n")).unwrap();
}

/// `include $file`.
fn include(path: &Path) -> Value {
    match php_file::evaluate(&std::fs::read(path).unwrap()).unwrap() {
        Included::Value(value) => value,
        Included::Nothing => Value::Int(1),
    }
}

/// `file_get_contents($file)`.
fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

/// A PHP array of strings by name.
fn strings(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(Key::from(*name), Value::from(*value));
    }
    array
}

impl Drop for SecretsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$envVars['MY_SECRET'] = (string) $envVars['MY_SECRET']`.
fn cast_my_secret(mut env_vars: PhpArray) -> PhpArray {
    let key = php2rs_compatibility_tools::value::Key::from("MY_SECRET");
    let value = match env_vars.get(&key) {
        Some(Value::Object(object)) => match object.call_method("__toString", &[]) {
            Some(Ok(Value::String(s))) => s,
            other => panic!("(string) failed: {other:?}"),
        },
        other => panic!("not a LazyString: {other:?}"),
    };
    env_vars.insert(key, Value::String(value));
    env_vars
}

fn my_secret(value: &str) -> PhpArray {
    let mut expected = PhpArray::new();
    expected.insert("MY_SECRET", Value::from(value));
    expected
}

#[test]
fn testEmptySecretEnvVar() {
    let dir = SecretsDir::new("empty");

    let vault = SodiumVault::new(&dir.path(), Value::from(""), Some("MY_SECRET".to_owned()));
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());
    assert_eq!(env_vars, my_secret(""));

    let key = LazyString::from_callable(
        Callable::new("{closure}", |_: &[Value]| Ok(Returned::from(""))),
        Vec::new(),
    );
    let vault = SodiumVault::new(
        &dir.path(),
        Value::new_object(key),
        Some("MY_SECRET".to_owned()),
    );
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());
    assert_eq!(env_vars, my_secret(""));
}

#[test]
fn the_derived_secret_env_var_is_the_base64_sha256_of_the_key() {
    let dir = SecretsDir::new("derived");

    let vault = SodiumVault::new(
        &dir.path(),
        Value::from("abc"),
        Some("MY_SECRET".to_owned()),
    );
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());

    // base64_encode(hash('sha256', 'abc', true))
    assert_eq!(
        env_vars,
        my_secret("ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=")
    );
}

#[test]
fn a_vault_without_files_lists_no_secret() {
    let dir = SecretsDir::new("none");

    let vault = SodiumVault::new(&dir.path(), Value::Null, None);

    assert_eq!(vault.list(true).unwrap(), PhpArray::new());
    assert_eq!(vault.load_env_vars().unwrap(), PhpArray::new());
    assert_eq!(vault.get_last_message(), None);
}

#[test]
fn testGenerateKeys() {
    let dir = SecretsDir::new("generate");
    let vault = dir.vault();

    assert!(vault.generate_keys(false).unwrap());
    assert!(dir.file("test.encrypt.public.php").exists());
    assert!(dir.file("test.decrypt.private.php").exists());

    let enc_key = read(&dir.file("test.encrypt.public.php"));
    let dec_key = read(&dir.file("test.decrypt.private.php"));

    assert!(!vault.generate_keys(false).unwrap());
    assert_eq!(enc_key, read(&dir.file("test.encrypt.public.php")));
    assert_eq!(dec_key, read(&dir.file("test.decrypt.private.php")));

    assert!(vault.generate_keys(true).unwrap());
    assert_ne!(enc_key, read(&dir.file("test.encrypt.public.php")));
    assert_ne!(dec_key, read(&dir.file("test.decrypt.private.php")));
}

#[test]
fn testEncryptAndDecrypt() {
    let dir = SecretsDir::new("encrypt");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();

    let plain = "plain\ntext";

    vault.seal("foo", plain.as_bytes()).unwrap();

    let decrypted = vault.reveal("foo").unwrap();
    assert_eq!(Some(PhpString::from(plain)), decrypted);

    assert_eq!(php_array!["foo" => Value::Null], vault.list(false).unwrap());
    assert_eq!(strings(&[("foo", plain)]), vault.list(true).unwrap());

    assert!(vault.remove("foo").unwrap());
    assert!(!vault.remove("foo").unwrap());

    assert_eq!(PhpArray::new(), vault.list(false).unwrap());
}

#[test]
fn testDerivedSecretEnvVar() {
    let dir = SecretsDir::new("derived_env");
    let vault = SodiumVault::new(&dir.path(), Value::Null, Some("MY_SECRET".to_owned()));
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"bar").unwrap();

    let keys: Vec<Key> = vault
        .load_env_vars()
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(vec![Key::from("FOO"), Key::from("MY_SECRET")], keys);
}

#[test]
fn testRotateWithoutPlaintextDoesNotReplaceKeys() {
    let dir = SecretsDir::new("rotate_without");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"foo").unwrap();

    let private_key = read(&dir.file("test.decrypt.private.php"));

    assert!(!vault.rotate(&PhpArray::new()).unwrap());
    assert!(
        vault
            .get_last_message()
            .unwrap_or_default()
            .contains("could not be decrypted")
    );
    assert_eq!(private_key, read(&dir.file("test.decrypt.private.php")));
    assert_eq!(Some(PhpString::from("foo")), vault.reveal("FOO").unwrap());
    assert!(!dir.file("test.decrypt.private.old.php").exists());
}

#[test]
fn testRevealFallsBackToTheOldKeyOfAnInterruptedRotation() {
    let dir = SecretsDir::new("reveal_old");
    let new_key = dir.interrupt_rotation();
    let files = dir.read_files();

    let expected = strings(&[("BAR", "bar"), ("FOO", "foo")]);
    assert_eq!(expected, dir.vault().list(true).unwrap());
    assert_eq!(expected, dir.vault_with_key(&new_key).list(true).unwrap());
    assert_eq!(files, dir.read_files());
}

#[test]
fn testRotateResumesAnInterruptedRotationWithItsNewKey() {
    let dir = SecretsDir::new("rotate_resume");
    let new_key = dir.interrupt_rotation();

    assert!(
        dir.vault()
            .rotate(&strings(&[("BAR", "bar"), ("FOO", "foo")]))
            .unwrap()
    );
    assert_eq!(
        Value::String(PhpString::from(new_key.clone())),
        include(&dir.file("test.decrypt.private.php"))
    );
    assert!(!dir.file("test.decrypt.private.old.php").exists());
    assert_eq!(
        strings(&[("BAR", "bar"), ("FOO", "foo")]),
        dir.vault_with_key(&new_key).list(true).unwrap()
    );
}

#[test]
fn testRotateGeneratesNewKeysWhenTheInterruptedRotationDidNotWriteThem() {
    let dir = SecretsDir::new("rotate_new_keys");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"foo").unwrap();

    let private_key = read(&dir.file("test.decrypt.private.php"));
    std::fs::copy(
        dir.file("test.decrypt.private.php"),
        dir.file("test.decrypt.private.old.php"),
    )
    .unwrap();

    assert!(dir.vault().rotate(&strings(&[("FOO", "foo")])).unwrap());
    assert_ne!(private_key, read(&dir.file("test.decrypt.private.php")));
    assert!(!dir.file("test.decrypt.private.old.php").exists());
    assert_eq!(
        Some(PhpString::from("foo")),
        dir.vault().reveal("FOO").unwrap()
    );
}

#[test]
fn testRotateIgnoresAnIncompleteOldKey() {
    let dir = SecretsDir::new("rotate_incomplete");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"foo").unwrap();

    let private_key = read(&dir.file("test.decrypt.private.php"));
    // touch()
    std::fs::write(dir.file("test.decrypt.private.old.php"), b"").unwrap();

    assert_eq!(
        Some(PhpString::from("foo")),
        dir.vault().reveal("FOO").unwrap()
    );
    assert!(dir.vault().rotate(&strings(&[("FOO", "foo")])).unwrap());
    assert_ne!(private_key, read(&dir.file("test.decrypt.private.php")));
    assert!(!dir.file("test.decrypt.private.old.php").exists());
    assert_eq!(
        Some(PhpString::from("foo")),
        dir.vault().reveal("FOO").unwrap()
    );
}

#[test]
fn testProvidedDecryptionKeyStaysInUseWhenARotationIsInterrupted() {
    let dir = SecretsDir::new("provided_key");
    dir.vault().generate_keys(false).unwrap();
    let Value::String(old_key) = include(&dir.file("test.decrypt.private.php")) else {
        panic!("the private key is not a string");
    };
    dir.interrupt_rotation();

    let locked = dir.vault_with_key(old_key.as_bytes());

    assert_eq!(Some(PhpString::from("bar")), locked.reveal("BAR").unwrap());
    assert_eq!(None, locked.reveal("FOO").unwrap());
    assert!(
        locked
            .get_last_message()
            .unwrap_or_default()
            .contains("wrong decryption key")
    );
}

#[test]
fn testGenerateKeysLeavesNoPublicKeyWhenThePrivateKeyCannotBeWritten() {
    let dir = SecretsDir::new("private_unwritable");
    // A directory in place of the private key makes writing it fail
    std::fs::create_dir_all(dir.file("test.decrypt.private.php")).unwrap();

    match dir.vault().generate_keys(false) {
        Err(e) => assert_eq!("ErrorException", e.class),
        Ok(generated) => panic!("Writing the private key should have failed ({generated})."),
    }

    std::fs::remove_dir(dir.file("test.decrypt.private.php")).unwrap();

    let vault = dir.vault();
    assert!(vault.generate_keys(false).unwrap());
    vault.seal("FOO", b"foo").unwrap();
    assert_eq!(
        Some(PhpString::from("foo")),
        dir.vault().reveal("FOO").unwrap()
    );
}

#[test]
fn testOverridingKeysKeepsAMatchingPairWhenThePrivateKeyCannotBeWritten() {
    let dir = SecretsDir::new("override_unwritable");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"foo").unwrap();

    // A directory in place of the private key makes writing it fail
    std::fs::rename(
        dir.file("test.decrypt.private.php"),
        dir.file("private.php"),
    )
    .unwrap();
    std::fs::create_dir(dir.file("test.decrypt.private.php")).unwrap();

    match vault.generate_keys(true) {
        Err(e) => assert_eq!("ErrorException", e.class),
        Ok(generated) => panic!("Writing the private key should have failed ({generated})."),
    }

    std::fs::remove_dir(dir.file("test.decrypt.private.php")).unwrap();
    std::fs::rename(
        dir.file("private.php"),
        dir.file("test.decrypt.private.php"),
    )
    .unwrap();

    dir.vault().seal("BAR", b"bar").unwrap();
    assert_eq!(
        strings(&[("BAR", "bar"), ("FOO", "foo")]),
        dir.vault().list(true).unwrap()
    );
}

#[test]
fn testListIsReplacedInsteadOfRewritten() {
    if cfg!(windows) {
        eprintln!("Windows cannot replace a file that is open.");
        return;
    }

    let dir = SecretsDir::new("list_replaced");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("FOO", b"foo").unwrap();

    let file = dir.file("test.list.php");
    let list = read(&file);
    let mut handle = std::fs::File::open(&file).unwrap();
    vault.seal("BAR", b"bar").unwrap();
    let mut contents = Vec::new();
    std::io::Read::read_to_end(&mut handle, &mut contents).unwrap();
    assert_eq!(list, contents);

    let list = read(&file);
    let mut handle = std::fs::File::open(&file).unwrap();
    vault.remove("FOO").unwrap();
    let mut contents = Vec::new();
    std::io::Read::read_to_end(&mut handle, &mut contents).unwrap();
    assert_eq!(list, contents);

    assert_eq!(php_array!["BAR" => Value::Null], vault.list(false).unwrap());
}

/// `tests/data/sodium_vault.json`.
fn recorded() -> serde_json::Value {
    serde_json::from_str(include_str!("data/sodium_vault.json")).unwrap()
}

/// The files of the recorded vault, by base name.
fn recorded_files(data: &serde_json::Value) -> BTreeMap<String, Vec<u8>> {
    data["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, content)| {
            (
                name.clone(),
                php2rs_compatibility_tools::value::base64::decode(
                    content.as_str().unwrap().as_bytes(),
                ),
            )
        })
        .collect()
}

/// The vault's secrets as PHP's `list(true)` gave them.
fn recorded_list(data: &serde_json::Value) -> PhpArray {
    let mut list = PhpArray::new();
    for entry in data["list"].as_array().unwrap() {
        list.insert(
            Key::from(entry[0].as_str().unwrap()),
            Value::String(PhpString::from(
                php2rs_compatibility_tools::value::base64::decode(
                    entry[1].as_str().unwrap().as_bytes(),
                ),
            )),
        );
    }
    list
}

#[test]
fn the_files_php_writes_are_read() {
    let data = recorded();
    let dir = std::env::temp_dir()
        .join(format!("sf_secrets-{}-php", std::process::id()))
        .join("prod");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in recorded_files(&data) {
        std::fs::write(dir.join(name), content).unwrap();
    }

    let vault = SodiumVault::new(&dir.to_string_lossy(), Value::Null, None);
    let list = vault.list(true);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());

    assert_eq!(recorded_list(&data), list.unwrap());
}

/// A vault file with its date and its encoded bytes left out.
fn shape(content: &[u8]) -> String {
    let text = String::from_utf8_lossy(content);
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    if let Some(first) = lines.first_mut()
        && let Some(on) = first.find(" on ")
    {
        first.truncate(on);
    }
    for line in &mut lines {
        if line.starts_with("// SYMFONY_DECRYPTION_SECRET=") {
            "// SYMFONY_DECRYPTION_SECRET=...".clone_into(line);
        } else if line.starts_with("return \"") {
            "return \"...\";".clone_into(line);
        }
    }
    lines.join("\n")
}

#[test]
fn the_files_have_the_shape_php_writes() {
    let data = recorded();
    let dir = std::env::temp_dir()
        .join(format!("sf_secrets-{}-rust", std::process::id()))
        .join("prod");
    let _ = std::fs::remove_dir_all(&dir);

    let vault = SodiumVault::new(&dir.to_string_lossy(), Value::Null, None);
    vault.generate_keys(false).unwrap();
    let list = recorded_list(&data);
    for (name, value) in list.iter() {
        vault
            .seal(
                &String::from_utf8_lossy(&name.bytes()),
                value.to_php_string().unwrap().as_bytes(),
            )
            .unwrap();
    }
    let files: BTreeMap<String, String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                shape(&std::fs::read(&path).unwrap()),
            )
        })
        .collect();
    let revealed = SodiumVault::new(&dir.to_string_lossy(), Value::Null, None).list(true);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());

    let expected: BTreeMap<String, String> = recorded_files(&data)
        .into_iter()
        .map(|(name, content)| (name, shape(&content)))
        .collect();
    assert_eq!(expected, files);
    assert_eq!(list, revealed.unwrap());
}

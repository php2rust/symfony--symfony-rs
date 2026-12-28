//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsGenerateKeysCommandTest.php.
//!
//! The test's anonymous subclasses of `SodiumVault` that override
//! `seal()` are vaults over a `SodiumVault` whose `rotate()` seals through
//! them ([`SodiumVault::rotate_as`]); its anonymous `AbstractVault` keeps
//! the trait's own `rotate()`.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsGenerateKeysCommandTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_framework_bundle::command::Vault;
use php2rs_rustfony_framework_bundle::command::secrets_generate_keys_command::SecretsGenerateKeysCommand;
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, SodiumVault};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_var_exporter::php_file::{self, Returned};

use super::{SecretsDir, StubVault, shared};

const ENC_KEY_FILE: &str = "test.encrypt.public.php";
const DEC_KEY_FILE: &str = "test.decrypt.private.php";
const OLD_DEC_KEY_FILE: &str = "test.decrypt.private.old.php";

/// `new CommandTester(new SecretsGenerateKeysCommand($vault))`.
fn tester(vault: Vault) -> CommandTester {
    CommandTester::new(SecretsGenerateKeysCommand::command(vault, None).unwrap())
}

/// `$tester->execute($input)`.
fn execute(tester: &mut CommandTester, input: PhpArray) -> i64 {
    tester.execute(input, ExecuteOptions::default()).unwrap()
}

fn rotate() -> PhpArray {
    php2rs_compatibility_tools::value::php_array!["--rotate" => true]
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).unwrap()
}

fn read(dir: &SecretsDir, name: &str) -> Vec<u8> {
    std::fs::read(dir.file(name)).unwrap()
}

/// `include $file`.
fn include(path: &std::path::Path) -> Vec<u8> {
    match php_file::evaluate(&std::fs::read(path).unwrap()).unwrap() {
        Returned::Value(Value::String(key)) => key.as_bytes().to_vec(),
        other => panic!("not a key: {other:?}"),
    }
}

/// `secretPath($name)`.
fn secret_path(dir: &SecretsDir, name: &str) -> std::path::PathBuf {
    let hash = <md5::Md5 as md5::Digest>::digest(name.as_bytes());
    let hex = hash[..3]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .concat();
    dir.file(&format!("test.{name}.{hex}.php"))
}

/// `assertKeysExistAndReadable()`.
fn assert_keys_exist_and_readable(dir: &SecretsDir) {
    assert!(
        dir.file(ENC_KEY_FILE).exists(),
        "Encryption key file does not exist."
    );
    assert!(
        dir.file(DEC_KEY_FILE).exists(),
        "Decryption key file does not exist."
    );
    assert!(
        std::fs::read(dir.file(ENC_KEY_FILE)).is_ok(),
        "Encryption key file is not readable."
    );
    assert!(
        std::fs::read(dir.file(DEC_KEY_FILE)).is_ok(),
        "Decryption key file is not readable."
    );
}

fn secrets(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(Key::from(*name), Value::from(*value));
    }
    array
}

fn both() -> PhpArray {
    secrets(&[
        ("DATABASE_URL", "mysql://app:secret@localhost/db"),
        ("STRIPE_SECRET", "sk_live_123"),
    ])
}

fn revealed(vault: &dyn AbstractVault, name: &str) -> Option<PhpString> {
    vault.reveal(name).unwrap()
}

/// A `SodiumVault` subclass: `seal()` is the parent's, then `after_seal`.
struct SubVault<F: Fn() -> Result<(), Thrown> + Send + Sync> {
    inner: SodiumVault,
    after_seal: F,
}

impl<F: Fn() -> Result<(), Thrown> + Send + Sync> AbstractVault for SubVault<F> {
    fn get_last_message(&self) -> Option<String> {
        self.inner.get_last_message()
    }

    fn set_last_message(&self, message: Option<String>) {
        self.inner.set_last_message(message);
    }

    fn generate_keys(&self, override_keys: bool) -> Result<bool, Thrown> {
        self.inner.generate_keys(override_keys)
    }

    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown> {
        self.inner.seal(name, value)?;
        (self.after_seal)()
    }

    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown> {
        self.inner.reveal(name)
    }

    fn remove(&self, name: &str) -> Result<bool, Thrown> {
        self.inner.remove(name)
    }

    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown> {
        self.inner.list(reveal)
    }

    fn rotate(&self, secrets: &PhpArray) -> Result<bool, Thrown> {
        self.inner.rotate_as(self, secrets)
    }
}

#[test]
fn testItGeneratesSodiumKeys() {
    let dir = SecretsDir::new("generate_keys_generates", "test");
    let mut tester = tester(shared(dir.vault()));

    assert_eq!(0, execute(&mut tester, PhpArray::new()));
    assert_keys_exist_and_readable(&dir);
}

#[test]
fn testItRotatesSodiumKeysWhenRequested() {
    let dir = SecretsDir::new("generate_keys_rotates", "test");
    let mut tester = tester(shared(dir.vault()));

    assert_eq!(0, execute(&mut tester, rotate()));
    assert_keys_exist_and_readable(&dir);
}

#[test]
fn testItFailsGracefullyWhenLocalVaultIsDisabled() {
    let mut tester = tester(shared(StubVault::default()));

    assert_eq!(
        1,
        execute(
            &mut tester,
            php2rs_compatibility_tools::value::php_array!["--local" => true]
        )
    );
    assert!(display(&mut tester).contains("The local vault is disabled."));
}

#[test]
fn testFailsWhenKeysAlreadyExistAndRotateNotPassed() {
    let dir = SecretsDir::new("generate_keys_exist", "test");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();

    let mut tester = tester(shared(vault));

    assert_eq!(1, execute(&mut tester, PhpArray::new()));
    assert!(display(&mut tester).contains("Sodium keys already exist at"));
}

#[test]
fn testRotateReencryptsSecretsWithTheNewKeys() {
    let dir = SecretsDir::new("generate_keys_reencrypts", "test");
    let vault: Vault = shared(dir.vault());
    vault.generate_keys(false).unwrap();
    vault
        .seal("DATABASE_URL", b"mysql://app:secret@localhost/db")
        .unwrap();
    vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();

    let private_key = read(&dir, DEC_KEY_FILE);
    let public_key = read(&dir, ENC_KEY_FILE);
    let database_file = secret_path(&dir, "DATABASE_URL");
    let stripe_file = secret_path(&dir, "STRIPE_SECRET");
    let database = std::fs::read(&database_file).unwrap();
    let stripe = std::fs::read(&stripe_file).unwrap();

    let mut tester = tester(Arc::clone(&vault));

    assert_eq!(0, execute(&mut tester, rotate()));
    assert!(display(&mut tester).contains("Existing secrets have been rotated to the new keys."));
    assert_ne!(private_key, read(&dir, DEC_KEY_FILE));
    assert_ne!(public_key, read(&dir, ENC_KEY_FILE));
    assert_ne!(database, std::fs::read(&database_file).unwrap());
    assert_ne!(stripe, std::fs::read(&stripe_file).unwrap());
    assert!(
        String::from_utf8_lossy(&read(&dir, DEC_KEY_FILE)).contains("SYMFONY_DECRYPTION_SECRET=")
    );
    assert_eq!(
        Some(PhpString::from("mysql://app:secret@localhost/db")),
        revealed(vault.as_ref(), "DATABASE_URL")
    );
    assert_eq!(
        Some(PhpString::from("sk_live_123")),
        revealed(vault.as_ref(), "STRIPE_SECRET")
    );

    let fresh = dir.vault();
    assert_eq!(both(), fresh.list(true).unwrap());
    assert!(!dir.file(OLD_DEC_KEY_FILE).exists());
}

#[test]
fn testInterruptedRotationLeavesEverySecretDecryptable() {
    let dir = SecretsDir::new("generate_keys_interrupted", "test");
    let interrupt = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupt);
    let vault = Arc::new(SubVault {
        inner: dir.vault(),
        after_seal: move || {
            if flag.load(Ordering::SeqCst) {
                return Err(Thrown::new("RuntimeException", "interrupted", 0));
            }
            Ok(())
        },
    });
    vault.generate_keys(false).unwrap();
    vault
        .seal("DATABASE_URL", b"mysql://app:secret@localhost/db")
        .unwrap();
    vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();

    let private_key = read(&dir, DEC_KEY_FILE);
    let list = read(&dir, "test.list.php");
    interrupt.store(true, Ordering::SeqCst);

    match tester(vault.clone()).execute(rotate(), ExecuteOptions::default()) {
        Err(e) => assert_eq!("interrupted", e.to_string()),
        Ok(code) => panic!("Rotation should have been interrupted ({code})."),
    }

    assert_eq!(
        Some(PhpString::from("mysql://app:secret@localhost/db")),
        revealed(vault.as_ref(), "DATABASE_URL")
    );
    assert_eq!(
        Some(PhpString::from("sk_live_123")),
        revealed(vault.as_ref(), "STRIPE_SECRET")
    );
    assert_eq!(both(), dir.vault().list(true).unwrap());
    assert_eq!(list, read(&dir, "test.list.php"));
    assert!(dir.file(OLD_DEC_KEY_FILE).exists());

    interrupt.store(false, Ordering::SeqCst);

    assert_eq!(0, execute(&mut tester(vault), rotate()));
    assert!(!dir.file(OLD_DEC_KEY_FILE).exists());
    assert_ne!(private_key, read(&dir, DEC_KEY_FILE));

    let new_key = include(&dir.file(DEC_KEY_FILE));
    assert_eq!(
        both(),
        SodiumVault::new(&dir.path(), Value::String(PhpString::from(new_key)), None)
            .list(true)
            .unwrap()
    );
}

#[test]
fn testSecretsCanBeReadWhileRotating() {
    let dir = SecretsDir::new("generate_keys_read_while", "test");
    let reader_dir: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let read_secrets: Arc<Mutex<Option<PhpArray>>> = Arc::new(Mutex::new(None));
    let (reader, read_into) = (Arc::clone(&reader_dir), Arc::clone(&read_secrets));
    let vault = Arc::new(SubVault {
        inner: dir.vault(),
        after_seal: move || {
            let reader_dir = reader.lock().unwrap().take();
            if let Some(dir) = reader_dir {
                *read_into.lock().unwrap() =
                    Some(SodiumVault::new(&dir, Value::Null, None).list(true)?);
            }
            Ok(())
        },
    });
    vault.generate_keys(false).unwrap();
    vault
        .seal("DATABASE_URL", b"mysql://app:secret@localhost/db")
        .unwrap();
    vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();
    *reader_dir.lock().unwrap() = Some(dir.path());

    assert_eq!(0, execute(&mut tester(vault), rotate()));
    assert_eq!(Some(both()), read_secrets.lock().unwrap().clone());
}

#[test]
fn testRotateKeepsFilePermissionsAndSymlinks() {
    #[cfg(windows)]
    eprintln!("File permissions and symlinks behave differently on Windows.");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let dir = SecretsDir::new("generate_keys_permissions", "test");
        let old_key_file = Arc::new(Mutex::new(None::<std::path::PathBuf>));
        let old_key_mode = Arc::new(Mutex::new(None::<u32>));
        let (file, mode_into) = (Arc::clone(&old_key_file), Arc::clone(&old_key_mode));
        let vault = Arc::new(SubVault {
            inner: dir.vault(),
            after_seal: move || {
                if let Some(file) = file.lock().unwrap().as_ref()
                    && file.is_file()
                {
                    *mode_into.lock().unwrap() = Some(mode(file));
                }
                Ok(())
            },
        });
        vault.generate_keys(false).unwrap();
        vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();

        let key_file = dir.file("keys/private.php");
        std::fs::create_dir(key_file.parent().unwrap()).unwrap();
        std::fs::rename(dir.file(DEC_KEY_FILE), &key_file).unwrap();
        symlink(&key_file, dir.file(DEC_KEY_FILE)).unwrap();
        std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        let secret_file = secret_path(&dir, "STRIPE_SECRET");
        std::fs::set_permissions(&secret_file, std::fs::Permissions::from_mode(0o640)).unwrap();
        *old_key_file.lock().unwrap() = Some(dir.file(OLD_DEC_KEY_FILE));

        assert_eq!(0, execute(&mut tester(vault), rotate()));

        assert_eq!(Some(0o600), *old_key_mode.lock().unwrap());
        assert!(
            std::fs::symlink_metadata(dir.file(DEC_KEY_FILE))
                .unwrap()
                .is_symlink()
        );
        assert_eq!(0o600, mode(&key_file));
        assert_eq!(0o640, mode(&secret_file));
        assert_eq!(
            Some(PhpString::from("sk_live_123")),
            SodiumVault::new(
                &dir.path(),
                Value::String(PhpString::from(include(&key_file))),
                None
            )
            .reveal("STRIPE_SECRET")
            .unwrap()
        );
    }
}

/// The test's anonymous `AbstractVault`.
#[derive(Default)]
struct AnyVault {
    can_generate_keys: AtomicBool,
    sealed: Mutex<PhpArray>,
    last_message: Mutex<Option<String>>,
}

impl AbstractVault for AnyVault {
    fn get_last_message(&self) -> Option<String> {
        self.last_message.lock().unwrap().clone()
    }

    fn set_last_message(&self, message: Option<String>) {
        *self.last_message.lock().unwrap() = message;
    }

    fn generate_keys(&self, _override_keys: bool) -> Result<bool, Thrown> {
        let can = self.can_generate_keys.load(Ordering::SeqCst);
        self.set_last_message(Some(
            if can {
                "Keys generated."
            } else {
                "Keys not generated."
            }
            .to_owned(),
        ));

        Ok(can)
    }

    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown> {
        self.sealed
            .lock()
            .unwrap()
            .insert(Key::from(name), Value::String(PhpString::from(value)));
        self.set_last_message(Some("Secret sealed.".to_owned()));
        Ok(())
    }

    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown> {
        Ok(match name {
            "FOO" => Some(PhpString::from("foo")),
            "BAR" => Some(PhpString::from("bar")),
            _ => None,
        })
    }

    fn remove(&self, _name: &str) -> Result<bool, Thrown> {
        Ok(false)
    }

    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown> {
        Ok(if reveal {
            secrets(&[("FOO", "foo"), ("BAR", "bar")])
        } else {
            super::names(&["FOO", "BAR"])
        })
    }
}

#[test]
fn testRotateGeneratesKeysThenSealsSecretsWithAnyVault() {
    let vault = Arc::new(AnyVault::default());
    let mut tester = tester(vault.clone());

    assert_eq!(1, execute(&mut tester, rotate()));
    assert!(display(&mut tester).contains("Keys not generated."));
    assert_eq!(PhpArray::new(), *vault.sealed.lock().unwrap());

    vault.can_generate_keys.store(true, Ordering::SeqCst);

    assert_eq!(0, execute(&mut tester, rotate()));
    assert!(display(&mut tester).contains("Keys generated."));
    assert!(display(&mut tester).contains("Existing secrets have been rotated to the new keys."));
    assert_eq!(
        secrets(&[("FOO", "foo"), ("BAR", "bar")]),
        *vault.sealed.lock().unwrap()
    );
}

#[test]
fn testRotateWithDecryptionKeyDoesNotChangeTheVault() {
    let dir = SecretsDir::new("generate_keys_decryption_key", "test");
    let vault = dir.vault();
    vault.generate_keys(false).unwrap();
    vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();

    let private_key = read(&dir, DEC_KEY_FILE);
    let secret = std::fs::read(secret_path(&dir, "STRIPE_SECRET")).unwrap();
    let decryption_key = include(&dir.file(DEC_KEY_FILE));
    let locked = SodiumVault::new(
        &dir.path(),
        Value::String(PhpString::from(decryption_key)),
        None,
    );
    let mut tester = tester(shared(locked));

    assert_eq!(1, execute(&mut tester, rotate()));
    assert!(
        display(&mut tester)
            .contains("Cannot generate keys when a decryption key has been provided")
    );
    assert_eq!(private_key, read(&dir, DEC_KEY_FILE));
    assert_eq!(
        secret,
        std::fs::read(secret_path(&dir, "STRIPE_SECRET")).unwrap()
    );
    assert_eq!(
        Some(PhpString::from("sk_live_123")),
        dir.vault().reveal("STRIPE_SECRET").unwrap()
    );
    assert!(!dir.file(OLD_DEC_KEY_FILE).exists());
}

#[test]
fn testRotateWithEmptyDecryptionKeyStillRotates() {
    let dir = SecretsDir::new("generate_keys_empty_key", "test");
    let vault = SodiumVault::new(&dir.path(), Value::from(""), None);
    vault.generate_keys(false).unwrap();
    vault.seal("STRIPE_SECRET", b"sk_live_123").unwrap();

    let private_key = read(&dir, DEC_KEY_FILE);
    let mut tester = tester(shared(vault));

    assert_eq!(0, execute(&mut tester, rotate()));
    assert_ne!(private_key, read(&dir, DEC_KEY_FILE));
    assert_eq!(
        Some(PhpString::from("sk_live_123")),
        SodiumVault::new(&dir.path(), Value::from(""), None)
            .reveal("STRIPE_SECRET")
            .unwrap()
    );
}

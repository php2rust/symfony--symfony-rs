//! Port of Symfony\Bundle\FrameworkBundle\Secrets\SodiumVault.php: the
//! secrets vault of a project, encrypted with libsodium's sealed boxes
//! (X25519 and XSalsa20-Poly1305, `crypto_box`), each secret and key in a
//! PHP file that returns it.
//!
//! The key and secret files are read as PHP's `include` reads the files
//! this class writes (`return "...";` and `list.php`'s exported array), by
//! symfony-var-exporter's reader of data-only PHP files; other PHP code
//! in them is refused, never run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Secrets/SodiumVault.php

use std::cmp::Ordering;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crypto_box::aead::OsRng;
use crypto_box::{KEY_SIZE, PublicKey, SecretKey};
use md5::{Digest as _, Md5};
use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::path::{basename, dirname, to_path};
use php_value::value::{PhpObject, Thrown};
use php_value::{Key, PhpArray, PhpString, Value};
use sha2::Sha256;
use symfony_filesystem::filesystem::Filesystem;
use symfony_string::lazy_string::{self, Callable, LazyString, Returned};
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::php_file::{self, Returned as Included};

use super::{ABSTRACT_VAULT, AbstractVault, get_pretty_path, validate_name};

/// `EnvVarLoaderInterface::class`.
pub(super) const ENV_VAR_LOADER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarLoaderInterface";

/// `SODIUM_CRYPTO_BOX_KEYPAIRBYTES`.
const KEYPAIR_BYTES: usize = 2 * KEY_SIZE;

/// What changes as the vault is used.
#[derive(Debug)]
struct State {
    /// `$encryptionKey`.
    encryption_key: Option<Vec<u8>>,
    /// `$decryptionKey`: a string, a `\Stringable` object or null, made a
    /// string on first use.
    decryption_key: Value,
    /// `$secretsDir`, null once created.
    secrets_dir: Option<String>,
    /// `AbstractVault::$lastMessage`.
    last_message: Option<String>,
}

#[derive(Debug)]
struct Inner {
    path_prefix: String,
    derived_secret_env_var: Option<String>,
    state: Mutex<State>,
}

/// `class SodiumVault extends AbstractVault implements EnvVarLoaderInterface`.
/// Clones share the vault (`loadEnvVars()`'s values reveal through it).
#[derive(Debug, Clone)]
pub struct SodiumVault(Arc<Inner>);

/// A `SodiumException`.
fn sodium_error(message: &str) -> Thrown {
    Thrown::new("SodiumException", message, 0)
}

/// `sodium_crypto_box_keypair()`: the secret key, then the public key.
fn keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    let mut pair = secret.to_bytes().to_vec();
    pair.extend_from_slice(secret.public_key().as_bytes());
    pair
}

/// The secret and public keys of a key pair, or the `SodiumException` of
/// `function` for a pair of the wrong length.
fn split_keypair(key_pair: &[u8], message: &str) -> Result<(SecretKey, PublicKey), Thrown> {
    let (Ok(secret), Ok(public)) = (
        <[u8; KEY_SIZE]>::try_from(key_pair.get(..KEY_SIZE).unwrap_or_default()),
        <[u8; KEY_SIZE]>::try_from(key_pair.get(KEY_SIZE..).unwrap_or_default()),
    ) else {
        return Err(sodium_error(message));
    };
    Ok((SecretKey::from(secret), PublicKey::from(public)))
}

/// `sodium_crypto_box_publickey($keyPair)`.
fn publickey(key_pair: &[u8]) -> Result<Vec<u8>, Thrown> {
    let (_, public) = split_keypair(
        key_pair,
        "sodium_crypto_box_publickey(): Argument #1 ($key_pair) must be SODIUM_CRYPTO_BOX_KEYPAIRBYTES bytes long",
    )?;
    Ok(public.as_bytes().to_vec())
}

/// `sodium_crypto_box_seal($message, $publicKey)`.
fn seal(message: &[u8], public_key: &[u8]) -> Result<Vec<u8>, Thrown> {
    let Ok(public) = <[u8; KEY_SIZE]>::try_from(public_key) else {
        return Err(sodium_error(
            "sodium_crypto_box_seal(): Argument #2 ($public_key) must be SODIUM_CRYPTO_BOX_PUBLICKEYBYTES bytes long",
        ));
    };
    PublicKey::from(public)
        .seal(&mut OsRng, message)
        .map_err(|e| sodium_error(&e.to_string()))
}

/// `sodium_crypto_box_seal_open($ciphertext, $keyPair)`: `None` where
/// PHP returns `false`. libsodium derives the nonce from the pair's own
/// public key, so a pair whose halves do not match opens nothing.
fn seal_open(ciphertext: &[u8], key_pair: &[u8]) -> Result<Option<Vec<u8>>, Thrown> {
    let (secret, public) = split_keypair(
        key_pair,
        "sodium_crypto_box_seal_open(): Argument #2 ($key_pair) must be SODIUM_CRYPTO_BOX_KEYPAIRBYTES bytes long",
    )?;
    if secret.public_key() != public {
        return Ok(None);
    }
    Ok(secret.unseal(ciphertext).ok())
}

/// Whether a path names a file (`is_file()`).
fn is_file(path: &str) -> bool {
    to_path(path.as_bytes()).is_some_and(|path| path.is_file())
}

/// `include $file` of a file that returns data.
fn include(file: &str) -> Result<Value, Thrown> {
    let path = to_path(file.as_bytes()).unwrap_or_default();
    let source = std::fs::read(&path).map_err(|e| {
        Thrown::new(
            "ErrorException",
            format!("include({file}): Failed to open stream: {e}"),
            0,
        )
    })?;
    if source.is_empty() {
        // An empty file (touch()) returns 1, as a file without `return` does
        return Ok(Value::Int(1));
    }
    match php_file::evaluate(&source) {
        Ok(Included::Value(value)) => Ok(value),
        Ok(Included::Nothing) => Ok(Value::Int(1)),
        Err(e) => Err(Thrown::new(
            "LogicException",
            format!(
                "The PHP file \"{file}\" does more than return data ({} on line {}), which this port does not run.",
                e.message, e.line
            ),
            0,
        )),
    }
}

/// `(string) $value` of what a file returned.
fn string_of(value: &Value) -> Result<Vec<u8>, Thrown> {
    Ok(php_value::ops::to_string(value)?.as_bytes().to_vec())
}

/// What a `LazyString` cast threw, as PHP sees it.
fn php_thrown(e: &lazy_string::Thrown) -> Thrown {
    if let lazy_string::Thrown::Callback(error) = e
        && let Some(thrown) = error.downcast_ref::<Thrown>()
    {
        return thrown.clone();
    }
    Thrown::new(e.class().unwrap_or("Exception"), e.message(), 0)
}

/// `(string) $k` of a decryption key: a string, a `\Stringable` object or
/// null.
fn string_cast(key: &Value) -> Result<PhpString, lazy_string::Thrown> {
    match key {
        Value::Null => Ok(PhpString::from("")),
        Value::Object(object) => {
            match php_value::reflection::engine::call(object, "__toString", &[]) {
                Ok(Value::String(s)) => Ok(s),
                Ok(other) => Ok(other.to_php_string().unwrap_or_default()),
                Err(thrown) => Err(lazy_string::Thrown::callback(thrown)),
            }
        }
        other => LazyString::resolve(other),
    }
}

/// `$this->decryptionKey = (string) $this->decryptionKey`.
fn decryption_key(state: &mut State) -> Result<Vec<u8>, Thrown> {
    let key = string_cast(&state.decryption_key).map_err(|e| php_thrown(&e))?;
    state.decryption_key = Value::String(key.clone());
    Ok(key.as_bytes().to_vec())
}

/// A secret's name as an array key.
fn key_of(name: &str) -> Key {
    Key::from_bytes(name.as_bytes())
}

impl SodiumVault {
    /// `SodiumVault::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\SodiumVault";

    /// `new SodiumVault($secretsDir, $decryptionKey, $derivedSecretEnvVar)`.
    pub fn new(
        secrets_dir: &str,
        decryption_key: Value,
        derived_secret_env_var: Option<String>,
    ) -> Self {
        let separator = std::path::MAIN_SEPARATOR;
        let dir = secrets_dir.replace('/', &separator.to_string());
        let path_prefix = format!(
            "{}{separator}{}.",
            dir.trim_end_matches(separator),
            php_value::path::basename_str(secrets_dir)
        );
        Self(Arc::new(Inner {
            path_prefix,
            derived_secret_env_var,
            state: Mutex::new(State {
                encryption_key: None,
                decryption_key,
                secrets_dir: Some(secrets_dir.to_owned()),
                last_message: None,
            }),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `loadEnvVars()`: each secret as a `LazyString` revealing it, then
    /// the derived secret env var (the SHA-256 of the decryption key, in
    /// base64; `""` without a key) unless a secret has its name.
    ///
    /// # Errors
    ///
    /// What reading the list throws.
    pub fn load_env_vars(&self) -> Result<PhpArray, Thrown> {
        let mut envs = PhpArray::new();
        for (name, _) in self.list(false)?.iter() {
            let vault = self.clone();
            let reveal = Callable::new(
                "Symfony\\Bundle\\FrameworkBundle\\Secrets\\SodiumVault::reveal",
                move |arguments: &[Value]| {
                    let name = arguments
                        .first()
                        .and_then(Value::to_php_string)
                        .unwrap_or_default();
                    match vault.reveal(&name.to_string_lossy()) {
                        Ok(value) => Ok(Returned::Value(value.map_or(Value::Null, Value::String))),
                        Err(thrown) => Err(lazy_string::Thrown::callback(thrown)),
                    }
                },
            );
            envs.insert(
                name.clone(),
                Value::new_object(LazyString::from_callable(
                    reveal,
                    vec![Value::String(PhpString::from(name.bytes().into_owned()))],
                )),
            );
        }
        if let Some(derived) = self
            .0
            .derived_secret_env_var
            .as_deref()
            .filter(|d| !d.is_empty() && !envs.contains_key(&Key::from(*d)))
        {
            let key = self.state().decryption_key.clone();
            let callable = Callable::new("{closure}", move |_: &[Value]| {
                let key = string_cast(&key)?;
                if key.as_bytes().is_empty() {
                    return Ok(Returned::from(""));
                }
                Ok(Returned::from(php_value::base64::encode(
                    &<Sha256 as sha2::Digest>::digest(key.as_bytes()),
                )))
            });
            envs.insert(
                derived,
                Value::new_object(LazyString::from_callable(callable, Vec::new())),
            );
        }
        Ok(envs)
    }

    /// `$this->pathPrefix.$name`.
    fn path(&self, name: &str) -> String {
        format!("{}{name}", self.0.path_prefix)
    }

    /// `getPrettyPath(\dirname($this->pathPrefix).\DIRECTORY_SEPARATOR)`.
    fn pretty_dir(&self) -> String {
        let dir = dirname(self.0.path_prefix.as_bytes());
        get_pretty_path(&format!(
            "{}{}",
            String::from_utf8_lossy(&dir),
            std::path::MAIN_SEPARATOR
        ))
    }

    /// `loadKeys()`.
    fn load_keys(&self, state: &mut State) -> Result<(), Thrown> {
        if state.encryption_key.is_some() || !decryption_key(state)?.is_empty() {
            return Ok(());
        }

        let private = self.path("decrypt.private.php");
        if is_file(&private) {
            state.decryption_key = Value::String(PhpString::from(string_of(&include(&private)?)?));
        }

        if decryption_key(state)?.len() != KEYPAIR_BYTES
            && let Some(old_key) = self.load_old_key()?
        {
            // A rotation was interrupted while writing the new private key
            state.decryption_key = Value::String(PhpString::from(old_key));
        }

        let public = self.path("encrypt.public.php");
        let decryption = decryption_key(state)?;
        if is_file(&public) {
            state.encryption_key = Some(string_of(&include(&public)?)?);
        } else if !decryption.is_empty() {
            state.encryption_key = Some(publickey(&decryption)?);
        } else {
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Encryption key not found in \"{}\".",
                    String::from_utf8_lossy(&dirname(self.0.path_prefix.as_bytes()))
                ),
                0,
            ));
        }
        Ok(())
    }

    /// `try { $this->loadKeys(); } catch (\RuntimeException) {}`.
    fn try_load_keys(&self, state: &mut State) -> Result<(), Thrown> {
        match self.load_keys(state) {
            Err(e) if e.class == "RuntimeException" => Ok(()),
            other => other,
        }
    }

    /// `export($filename, $data, $atomic)`.
    fn export(
        &self,
        state: &mut State,
        filename: &str,
        data: &[u8],
        atomic: bool,
    ) -> Result<(), Thrown> {
        let b64 = if filename == "decrypt.private" {
            format!(
                "// SYMFONY_DECRYPTION_SECRET={}\n",
                php_value::base64::encode(data)
            )
        } else {
            String::new()
        };
        let file = self.path(filename);
        let name = String::from_utf8_lossy(basename(file.as_bytes())).into_owned();
        let encoded =
            String::from_utf8_lossy(&php_value::url::rawurlencode(data)).replace('%', "\\x");
        let now = DateTimeImmutable::now(date_default_timezone_get()).format("r");
        let content = format!("<?php // {name} on {now}\n\n{b64}return \"{encoded}\";\n");

        Self::create_secrets_dir(state)?;

        let file = format!("{file}.php");
        if atomic {
            // A secret file truncated by an interruption could not be recovered
            Filesystem::new()
                .dump_file(file.as_bytes(), content.as_bytes())
                .map_err(|e| {
                    Thrown::new(
                        "Symfony\\Component\\Filesystem\\Exception\\IOException",
                        e.to_string(),
                        0,
                    )
                })
        } else {
            std::fs::write(to_path(file.as_bytes()).unwrap_or_default(), content).map_err(|e| {
                Thrown::new(
                    "ErrorException",
                    format!("file_put_contents({file}): Failed to open stream: {e}"),
                    0,
                )
            })
        }
    }

    /// `exportKeys()`.
    fn export_keys(&self, state: &mut State) -> Result<(), Thrown> {
        // Until the public key is written again after the private key, loadKeys() derives it from the private key, so that the two always match
        let _ = std::fs::remove_file(
            to_path(self.path("encrypt.public.php").as_bytes()).unwrap_or_default(),
        );
        let decryption = decryption_key(state)?;
        self.export(state, "decrypt.private", &decryption, false)?;
        let encryption = state.encryption_key.clone().unwrap_or_default();
        self.export(state, "encrypt.public", &encryption, false)
    }

    /// `exportList($list)`.
    fn export_list(&self, list: &PhpArray) -> Result<(), Thrown> {
        let exported = VarExporter::export(&Value::Array(list.clone())).map_err(|e| {
            Thrown::new(
                "Symfony\\Component\\VarExporter\\Exception\\ExceptionInterface",
                e.to_string(),
                0,
            )
        })?;
        // An interrupted write never leaves a truncated list behind
        Filesystem::new()
            .dump_file(
                self.path("list.php").as_bytes(),
                format!("<?php\n\nreturn {exported};\n").as_bytes(),
            )
            .map_err(|e| {
                Thrown::new(
                    "Symfony\\Component\\Filesystem\\Exception\\IOException",
                    e.to_string(),
                    0,
                )
            })
    }

    /// `loadOldKey()`.
    fn load_old_key(&self) -> Result<Option<Vec<u8>>, Thrown> {
        let file = self.path("decrypt.private.old.php");
        if !is_file(&file) {
            return Ok(None);
        }

        Ok(match include(&file)? {
            Value::String(key) if key.as_bytes().len() == KEYPAIR_BYTES => {
                Some(key.as_bytes().to_vec())
            }
            _ => None,
        })
    }

    /// `createSecretsDir()`.
    fn create_secrets_dir(state: &mut State) -> Result<(), Thrown> {
        if let Some(dir) = state.secrets_dir.as_deref().filter(|dir| !dir.is_empty()) {
            let path = to_path(dir.as_bytes()).unwrap_or_default();
            if !path.is_dir() && std::fs::create_dir_all(&path).is_err() && !path.is_dir() {
                return Err(Thrown::new(
                    "RuntimeException",
                    format!("Unable to create the secrets directory ({dir})."),
                    0,
                ));
            }
        }

        state.secrets_dir = None;
        Ok(())
    }

    /// `getFilename($name)`.
    fn get_filename(name: &str) -> String {
        // The MD5 hash allows making secrets case-sensitive. The filename is not enough on Windows.
        let hash = Md5::digest(name.as_bytes());
        let hex: String = hash[..3]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .concat();
        format!("{name}.{hex}")
    }

    fn generate_keys_locked(&self, state: &mut State, override_keys: bool) -> Result<bool, Thrown> {
        state.last_message = None;

        if state.encryption_key.is_none() && !decryption_key(state)?.is_empty() {
            state.last_message = Some(
                "Cannot generate keys when a decryption key has been provided while instantiating the vault."
                    .to_owned(),
            );
            return Ok(false);
        }

        // ignore failures to load keys
        self.try_load_keys(state)?;

        if !decryption_key(state)?.is_empty() && !is_file(&self.path("encrypt.public.php")) {
            let encryption = state.encryption_key.clone().unwrap_or_default();
            self.export(state, "encrypt.public", &encryption, false)?;
        }

        if !override_keys && state.encryption_key.is_some() {
            state.last_message = Some(format!(
                "Sodium keys already exist at \"{}*.{{public,private}}\" and won't be overridden.",
                get_pretty_path(&self.0.path_prefix)
            ));
            return Ok(false);
        }

        let key_pair = keypair();
        state.encryption_key = Some(publickey(&key_pair)?);
        state.decryption_key = Value::String(PhpString::from(key_pair));

        self.export_keys(state)?;

        state.last_message = Some(format!(
            "Sodium keys have been generated at \"{}*.public/private.php\".",
            get_pretty_path(&self.0.path_prefix)
        ));

        Ok(true)
    }

    fn seal_locked(&self, state: &mut State, name: &str, value: &[u8]) -> Result<(), Thrown> {
        state.last_message = None;
        validate_name(name)?;
        self.load_keys(state)?;
        let filename = Self::get_filename(name);
        let encryption = match &state.encryption_key {
            Some(key) => key.clone(),
            None => publickey(&decryption_key(state)?)?,
        };
        let sealed = seal(value, &encryption)?;
        self.export(state, &filename, &sealed, true)?;

        let mut list = self.list_locked(state, false)?;

        if !list.contains_key(&key_of(name)) {
            list.insert(key_of(name), Value::Null);
            let mut entries: Vec<(Key, Value)> =
                list.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            entries.sort_by(|(a, _), (b, _)| -> Ordering {
                php_value::string::strnatcmp(&a.bytes(), &b.bytes())
            });
            let mut sorted = PhpArray::new();
            for (k, v) in entries {
                sorted.insert(k, v);
            }
            self.export_list(&sorted)?;
        }

        state.last_message = Some(format!(
            "Secret \"{name}\" encrypted in \"{}\"; you can commit it.",
            self.pretty_dir()
        ));
        Ok(())
    }

    fn reveal_locked(&self, state: &mut State, name: &str) -> Result<Option<PhpString>, Thrown> {
        state.last_message = None;
        validate_name(name)?;

        let filename = Self::get_filename(name);
        let file = self.path(&format!("{filename}.php"));
        if !is_file(&file) {
            state.last_message = Some(format!(
                "Secret \"{name}\" not found in \"{}\".",
                self.pretty_dir()
            ));
            return Ok(None);
        }

        self.load_keys(state)?;

        let decryption = decryption_key(state)?;
        if decryption.is_empty() {
            state.last_message = Some(format!(
                "Secret \"{name}\" cannot be revealed as no decryption key was found in \"{}\".",
                self.pretty_dir()
            ));
            return Ok(None);
        }

        let sealed = match include(&file)? {
            Value::String(sealed) => sealed,
            other => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "sodium_crypto_box_seal_open(): Argument #1 ($ciphertext) must be of type string, {} given",
                        other.debug_type()
                    ),
                    0,
                ));
            }
        };

        let mut value = seal_open(sealed.as_bytes(), &decryption)?;
        if value.is_none()
            && let Some(old_key) = self.load_old_key()?
        {
            // A rotation was interrupted before every secret was sealed with the new key
            value = seal_open(sealed.as_bytes(), &old_key)?;
        }

        let Some(value) = value else {
            state.last_message = Some(format!(
                "Secret \"{name}\" cannot be revealed as the wrong decryption key was provided for \"{}\".",
                self.pretty_dir()
            ));
            return Ok(None);
        };

        Ok(Some(PhpString::from(value)))
    }

    fn list_locked(&self, state: &mut State, reveal: bool) -> Result<PhpArray, Thrown> {
        state.last_message = None;

        let file = self.path("list.php");
        if !is_file(&file) {
            return Ok(PhpArray::new());
        }

        let secrets = match include(&file)? {
            Value::Array(secrets) => secrets,
            other => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::list(): Return value must be of type array, {} returned",
                        Self::CLASS,
                        other.debug_type()
                    ),
                    0,
                ));
            }
        };

        if !reveal {
            return Ok(secrets);
        }

        let mut revealed = PhpArray::new();
        for (name, _) in secrets.iter() {
            let value = self.reveal_locked(state, &String::from_utf8_lossy(&name.bytes()))?;
            revealed.insert(name.clone(), value.map_or(Value::Null, Value::String));
        }
        Ok(revealed)
    }

    /// `rotate()` up to the sealing: the new keys written; the plain
    /// values to seal, or `None` when the vault cannot rotate (see the
    /// last message).
    fn rotate_keys(
        &self,
        state: &mut State,
        secrets: &PhpArray,
    ) -> Result<Option<Vec<(Key, PhpString)>>, Thrown> {
        state.last_message = None;

        if state.encryption_key.is_none() && !decryption_key(state)?.is_empty() {
            state.last_message = Some(
                "Cannot generate keys when a decryption key has been provided while instantiating the vault."
                    .to_owned(),
            );
            return Ok(None);
        }

        let mut plaintexts = Vec::new();
        for (name, _) in self.list_locked(state, false)?.iter() {
            let Some(Value::String(value)) = secrets.get(name) else {
                state.last_message = Some(format!(
                    "Cannot rotate secrets because \"{}\" could not be decrypted.",
                    String::from_utf8_lossy(&name.bytes())
                ));
                return Ok(None);
            };
            plaintexts.push((name.clone(), value.clone()));
        }

        // ignore failures to load keys
        self.try_load_keys(state)?;

        let old_key_file = self.path("decrypt.private.old.php");
        let current = decryption_key(state)?;
        let current_key = (current.len() == KEYPAIR_BYTES).then_some(current);

        let mut new_key = keypair();

        match self.load_old_key()? {
            None => {
                if let Some(current_key) = &current_key
                    && !plaintexts.is_empty()
                {
                    copy_permissions(&self.path("decrypt.private.php"), &old_key_file);

                    self.export(state, "decrypt.private.old", current_key, false)?;
                }
            }
            Some(old_key) => {
                if let Some(current_key) = &current_key
                    && *current_key != old_key
                {
                    // The interrupted rotation already wrote its new key and might have sealed some secrets with it
                    new_key.clone_from(current_key);
                }
            }
        }

        state.encryption_key = Some(publickey(&new_key)?);
        state.decryption_key = Value::String(PhpString::from(new_key.clone()));

        if Some(&new_key) == current_key.as_ref() {
            let encryption = state.encryption_key.clone().unwrap_or_default();
            self.export(state, "encrypt.public", &encryption, false)?;
        } else {
            self.export_keys(state)?;
        }

        Ok(Some(plaintexts))
    }

    /// `rotate($secrets)` of a vault whose `seal()` is `this`'s (a
    /// subclass that overrides `seal()` passes itself): the new keys, then
    /// each secret sealed with `this.seal()`, then the previous key
    /// removed.
    ///
    /// # Errors
    ///
    /// What reading the vault, writing the keys or sealing throws; a
    /// `RuntimeException` when the previous key cannot be removed.
    pub fn rotate_as(&self, this: &dyn AbstractVault, secrets: &PhpArray) -> Result<bool, Thrown> {
        let Some(plaintexts) = self.rotate_keys(&mut self.state(), secrets)? else {
            return Ok(false);
        };

        for (name, value) in plaintexts {
            this.seal(&String::from_utf8_lossy(&name.bytes()), value.as_bytes())?;
        }

        let mut state = self.state();
        let old_key_file = self.path("decrypt.private.old.php");
        if is_file(&old_key_file)
            && std::fs::remove_file(to_path(old_key_file.as_bytes()).unwrap_or_default()).is_err()
        {
            return Err(Thrown::new(
                "RuntimeException",
                format!("Unable to remove the previous decryption key \"{old_key_file}\"."),
                0,
            ));
        }

        state.last_message = Some(format!(
            "Sodium keys have been generated at \"{}*.public/private.php\".",
            get_pretty_path(&self.0.path_prefix)
        ));

        Ok(true)
    }
}

/// `if (false !== $mode = @fileperms($from)) { @touch($to); @chmod($to,
/// $mode & 0o777); }`: file modes are Unix's; elsewhere the file is only
/// created.
fn copy_permissions(from: &str, to: &str) {
    let (Some(from), Some(to)) = (to_path(from.as_bytes()), to_path(to.as_bytes())) else {
        return;
    };
    let Ok(metadata) = std::fs::metadata(&from) else {
        return;
    };
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(Path::new(&to));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(
            &to,
            std::fs::Permissions::from_mode(metadata.permissions().mode() & 0o777),
        );
    }
    #[cfg(not(unix))]
    let _ = metadata;
}

impl AbstractVault for SodiumVault {
    fn get_last_message(&self) -> Option<String> {
        self.state().last_message.clone()
    }

    fn set_last_message(&self, message: Option<String>) {
        self.state().last_message = message;
    }

    fn generate_keys(&self, override_keys: bool) -> Result<bool, Thrown> {
        self.generate_keys_locked(&mut self.state(), override_keys)
    }

    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown> {
        self.seal_locked(&mut self.state(), name, value)
    }

    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown> {
        self.reveal_locked(&mut self.state(), name)
    }

    fn remove(&self, name: &str) -> Result<bool, Thrown> {
        let mut state = self.state();
        state.last_message = None;
        validate_name(name)?;

        let filename = Self::get_filename(name);
        let file = self.path(&format!("{filename}.php"));
        if !is_file(&file) {
            state.last_message = Some(format!(
                "Secret \"{name}\" not found in \"{}\".",
                self.pretty_dir()
            ));
            return Ok(false);
        }

        let mut list = self.list_locked(&mut state, false)?;
        list.remove(&key_of(name));
        self.export_list(&list)?;

        state.last_message = Some(format!(
            "Secret \"{name}\" removed from \"{}\".",
            self.pretty_dir()
        ));

        let path = to_path(file.as_bytes()).unwrap_or_default();
        Ok(std::fs::remove_file(&path).is_ok() || !path.exists())
    }

    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown> {
        self.list_locked(&mut self.state(), reveal)
    }

    fn rotate(&self, secrets: &PhpArray) -> Result<bool, Thrown> {
        self.rotate_as(self, secrets)
    }
}

/// A method's string argument.
fn string_argument(arguments: &[Value], i: usize) -> String {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl PhpObject for SodiumVault {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [Self::CLASS, ABSTRACT_VAULT, ENV_VAR_LOADER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "getLastMessage",
            "generateKeys",
            "rotate",
            "seal",
            "reveal",
            "remove",
            "list",
            "loadEnvVars",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let flag = || arguments.first().is_some_and(Value::is_truthy);
        Some(match name.to_ascii_lowercase().as_str() {
            "getlastmessage" => Ok(self.get_last_message().map_or(Value::Null, Value::from)),
            "generatekeys" => self.generate_keys(flag()).map(Value::Bool),
            "rotate" => match arguments.first() {
                Some(Value::Array(secrets)) => self.rotate(secrets).map(Value::Bool),
                _ => self.rotate(&PhpArray::new()).map(Value::Bool),
            },
            "seal" => {
                let value = arguments
                    .get(1)
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                self.seal(&string_argument(arguments, 0), value.as_bytes())
                    .map(|()| Value::Null)
            }
            "reveal" => self
                .reveal(&string_argument(arguments, 0))
                .map(|value| value.map_or(Value::Null, Value::String)),
            "remove" => self.remove(&string_argument(arguments, 0)).map(Value::Bool),
            "list" => self.list(flag()).map(Value::Array),
            "loadenvvars" => self.load_env_vars().map(Value::Array),
            _ => return None,
        })
    }
}

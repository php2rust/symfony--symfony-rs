//! PgpTestingProcess.php at symfony/mime v8.2.3: verifies and decrypts
//! with the `gpg` program, in its own `GNUPGHOME`.
//!
//! Upstream: symfony/mime Tests/Crypto/PgpTestingProcess.php

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_mime::Email;
use php2rs_rustfony_process::{Error, ExecutableFinder, Input, Process};

use crate::common::fixtures;

pub const KEY_EMAIL_ADDRESS: &str = "pgp@pulli.dev";
pub const KEY_PASSWORD: &str = "test1234";

/// A new directory only the user can open, removed when dropped.
pub struct TemporaryDir(PathBuf);

impl TemporaryDir {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("GPGMIME{}-{n}", std::process::id()));
        #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix sets a mode"))]
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryDir {
    fn drop(&mut self) {
        // gpg-agent can remove its sockets at the same time.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `setUp()`: without `gpg` the test is skipped.
pub fn skipped_without_gpg() -> bool {
    let missing = ExecutableFinder::new().find("gpg", None, &[]).is_none();
    if missing {
        eprintln!("skipped: The \"gpg\" binary is not available.");
    }
    missing
}

/// `__DIR__.'/../Fixtures/'.$name`.
pub fn key(name: &str) -> String {
    format!("{}/{name}.asc", fixtures())
}

/// An address of the tests: the key's, with its name.
pub fn pulli() -> php2rs_rustfony_mime::Address {
    php2rs_rustfony_mime::Address::new(KEY_EMAIL_ADDRESS, "PuLLi").unwrap()
}

/// `(new Email())->from(PuLLi)->text($text)->subject('PGP Mail')`.
pub fn email(text: &str) -> Email {
    let mut e = Email::default();
    e.from([pulli()])
        .unwrap()
        .text(Some(text.into()), "utf-8")
        .unwrap()
        .subject("PGP Mail")
        .unwrap();
    e
}

/// `convertToMsysPath()`: on Windows, `C:\dir` as `/c/dir`.
fn path_argument(path: &Path) -> String {
    let path = path.to_str().unwrap();
    match path.split_once(':') {
        Some((drive, rest)) if cfg!(windows) => {
            format!("/{}{}", drive.to_lowercase(), rest.replace('\\', "/"))
        }
        _ => path.to_owned(),
    }
}

/// `execute()`.
fn execute(command: &[&str], input: &[u8], home: &Path) -> Result<Vec<u8>, Error> {
    let process = Process::new([&["gpg"], command].concat());
    let mut env = PhpArray::new();
    env.insert("GNUPGHOME", path_argument(home).into());
    process.set_env(env);
    if !input.is_empty() {
        process.set_input(Some(Input::Text(input.to_vec())))?;
    }
    process.must_run()?;
    process.get_output_bytes()
}

/// `createTemporaryGnupgHome()`; the directory is removed with the value.
fn temporary_gnupg_home() -> TemporaryDir {
    TemporaryDir::new()
}

/// `verify($data, $signature, $pgpKey)`.
pub fn verify(data: &[u8], signature: &[u8], pgp_key: &str) -> bool {
    let home = temporary_gnupg_home();
    let pgp_key = path_argument(Path::new(pgp_key));
    execute(&["--batch", "--import", &pgp_key], b"", home.path()).unwrap();
    let files = TemporaryDir::new();
    let signature_file = files.path().join("signature");
    let data_file = files.path().join("data");
    fs::write(&signature_file, signature).unwrap();
    fs::write(&data_file, data).unwrap();
    let command = [
        "--auto-key-locate",
        "local",
        "--verify",
        &path_argument(&signature_file),
        &path_argument(&data_file),
    ];
    execute(&command, data, home.path()).is_ok()
}

/// `decrypt($data, $pgpKey, $passphrase)`.
pub fn decrypt(data: &[u8], pgp_key: &str, passphrase: &str) -> String {
    let home = temporary_gnupg_home();
    let passphrase = ["--pinentry-mode", "loopback", "--passphrase", passphrase];
    execute(
        &[
            &["--batch"],
            &passphrase[..],
            &["--import", &path_argument(Path::new(pgp_key))],
        ]
        .concat(),
        b"",
        home.path(),
    )
    .unwrap();
    let files = TemporaryDir::new();
    let data_file = files.path().join("data");
    fs::write(&data_file, data).unwrap();
    let data_file = path_argument(&data_file);
    let command = [
        &["--auto-key-locate", "local"],
        &passphrase[..],
        &["--decrypt", &data_file],
    ]
    .concat();
    String::from_utf8(execute(&command, data, home.path()).unwrap()).unwrap()
}

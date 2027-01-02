//! Port of Symfony\Component\Mime\Crypto\PgpProcess: the calls of the
//! `gpg` program, each in its own temporary `GNUPGHOME`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/PgpProcess.php

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_process::{Input, Process};

use crate::exception::{Class, Error, Result};
use crate::part::random_hex;

/// `DEFAULT_TIMEOUT`, in seconds.
const DEFAULT_TIMEOUT: f64 = 60.0;

/// The `$options` of `PgpEncrypter` and `PgpSigner`, with their default
/// values.
#[derive(Debug, Clone, PartialEq)]
pub struct PgpOptions {
    /// `binary`.
    pub binary: String,
    /// `temp_prefix`.
    pub temp_prefix: String,
    /// `cipher_algorithm`.
    pub cipher_algorithm: String,
    /// `digest_algorithm`.
    pub digest_algorithm: String,
    /// `timeout`, in seconds; `None` for no limit.
    pub timeout: Option<f64>,
    /// `hide_recipients` (`PgpEncrypter` only).
    pub hide_recipients: bool,
}

impl Default for PgpOptions {
    fn default() -> Self {
        Self {
            binary: "gpg".to_owned(),
            temp_prefix: "GPGMIME".to_owned(),
            cipher_algorithm: "AES256".to_owned(),
            digest_algorithm: "SHA512".to_owned(),
            timeout: Some(DEFAULT_TIMEOUT),
            hide_recipients: false,
        }
    }
}

/// A temporary `GNUPGHOME`, removed with its files when dropped.
struct GnupgHome(PathBuf);

impl Drop for GnupgHome {
    fn drop(&mut self) {
        // PHP's removeDirectory() only warns about a file it cannot remove.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The passphrase file, removed when dropped.
struct PassphraseFile(PathBuf);

impl Drop for PassphraseFile {
    fn drop(&mut self) {
        // `@unlink($passphraseFile)`.
        let _ = fs::remove_file(&self.0);
    }
}

/// A directory only the user can open.
fn make_private_dir(path: &Path) -> std::io::Result<()> {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix sets a mode"))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// A new file only the user can read.
fn make_private_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(contents)
}

/// `convertToMsysPath()`: on Windows, `C:\dir` as `/c/dir`.
fn convert_to_msys_path(path: &str) -> String {
    if cfg!(windows)
        && let [drive, b':', ..] = path.as_bytes()
        && drive.is_ascii_alphabetic()
    {
        return format!(
            "/{}{}",
            char::from(drive.to_ascii_lowercase()),
            path[2..].replace('\\', "/")
        );
    }
    path.to_owned()
}

fn path_argument(path: &Path) -> String {
    convert_to_msys_path(&path.to_string_lossy())
}

/// The arguments that give gpg the passphrase.
fn passphrase_arguments(file: &PassphraseFile) -> [String; 4] {
    [
        "--pinentry-mode".to_owned(),
        "loopback".to_owned(),
        "--passphrase-file".to_owned(),
        path_argument(&file.0),
    ]
}

/// `getUserIdMailbox()`: the address between `<` and `>` of a user id in
/// gpg's `--with-colons` output (`\x3a` is `:`), or the whole user id.
fn user_id_mailbox(user_id: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(user_id.len());
    let mut rest = user_id;
    while let Some((&byte, tail)) = rest.split_first() {
        if let [b'\\', b'x', high, low, after @ ..] = rest
            && let (Some(high), Some(low)) = (hex_digit(*high), hex_digit(*low))
        {
            decoded.push(high << 4 | low);
            rest = after;
        } else {
            decoded.push(byte);
            rest = tail;
        }
    }
    let mailbox = decoded.iter().position(|&b| b == b'<').and_then(|start| {
        let after = &decoded[start + 1..];
        let end = after.iter().position(|&b| b == b'>')?;
        Some(after[..end].to_vec())
    });
    mailbox.unwrap_or(decoded)
}

fn hex_digit(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// `PgpProcess`.
#[derive(Debug, Clone)]
pub struct PgpProcess {
    options: PgpOptions,
}

impl Default for PgpProcess {
    /// `new PgpProcess()`.
    fn default() -> Self {
        Self::from_options(PgpOptions::default())
    }
}

impl PgpProcess {
    /// `PgpProcess::fromOptions($options)`.
    pub fn from_options(options: PgpOptions) -> Self {
        Self { options }
    }

    /// `sign($data, $pgpKey, $passphrase)`: the detached signature.
    pub fn sign(&self, data: &[u8], pgp_key: &str, passphrase: Option<&str>) -> Result<Vec<u8>> {
        let home = self.create_temporary_gnupg_home()?;
        let passphrase_file = match passphrase {
            Some(passphrase) if !passphrase.is_empty() && passphrase != "0" => {
                Some(self.write_passphrase_file(passphrase)?)
            }
            _ => None,
        };
        self.store_key(pgp_key, passphrase_file.as_ref(), &home)?;

        let mut command: Vec<String> = [
            "--auto-key-locate",
            "local",
            "--armor",
            "--digest-algo",
            &self.options.digest_algorithm,
            "--detach-sign",
            "--textmode",
        ]
        .map(str::to_owned)
        .to_vec();
        if let Some(file) = &passphrase_file {
            command.extend(passphrase_arguments(file));
        }
        self.execute(command, data, &home)
    }

    /// `encrypt($data, $pgpKeys, $hiddenRecipients)`: the paths of the
    /// public keys, by email address. Each file must hold exactly one key,
    /// with a user id for its address. The key ids of the hidden
    /// recipients are not disclosed.
    pub fn encrypt(
        &self,
        data: &[u8],
        pgp_keys: &[(&str, &str)],
        hidden_recipients: &[&str],
    ) -> Result<Vec<u8>> {
        let home = self.create_temporary_gnupg_home()?;
        for (recipient, file_path) in pgp_keys {
            self.check_recipient_key(recipient, file_path, &home)?;
        }

        let mut command: Vec<String> = [
            "--auto-key-locate",
            "local",
            "--encrypt",
            "--cipher-algo",
            &self.options.cipher_algorithm,
            "--armor",
        ]
        .map(str::to_owned)
        .to_vec();
        let (hidden, visible): (Vec<_>, Vec<_>) = pgp_keys
            .iter()
            .partition(|(recipient, _)| hidden_recipients.contains(recipient));
        // gpg keeps the last flag given for a key, so a key shared with a visible recipient stays visible instead of revealing a hidden one.
        for (flag, keys) in [
            ("--hidden-recipient-file", hidden),
            ("--recipient-file", visible),
        ] {
            for (_, file_path) in keys {
                command.push(flag.to_owned());
                command.push(convert_to_msys_path(file_path));
            }
        }
        self.execute(command, data, &home)
    }

    fn execute(&self, mut command: Vec<String>, input: &[u8], home: &GnupgHome) -> Result<Vec<u8>> {
        command.insert(0, self.options.binary.clone());
        let run = || {
            let mut env = PhpArray::new();
            env.insert("GNUPGHOME", path_argument(&home.0).into());
            let process = Process::new(command);
            process.set_env(env);
            process.set_timeout(self.options.timeout)?;
            if !input.is_empty() && input != b"0" {
                process.set_input(Some(Input::Text(input.to_vec())))?;
            }
            process.must_run()?;
            process.get_output_bytes()
        };
        run().map_err(|e: php2rs_rustfony_process::Error| {
            if e.instance_of("Symfony\\Component\\Process\\Exception\\RuntimeException") {
                Error::new(Class::Runtime, e.message())
            } else {
                Error::foreign(vec![e.class_name().to_owned()], e.message())
            }
        })
    }

    /// gpg only uses the first key of a `--recipient-file`, so a file with
    /// several keys, or one keyed to another address, would silently
    /// encrypt to the wrong key.
    fn check_recipient_key(
        &self,
        recipient: &str,
        file_path: &str,
        home: &GnupgHome,
    ) -> Result<()> {
        let mut command: Vec<String> = [
            "--with-colons",
            "--import-options",
            "show-only",
            "--import",
            "--",
        ]
        .map(str::to_owned)
        .to_vec();
        command.push(convert_to_msys_path(file_path));
        let output = self.execute(command, b"", home)?;

        let mut key_count = 0;
        let mut has_recipient_user_id = false;
        for line in output.split(|&b| b == b'\n') {
            let fields: Vec<&[u8]> = line.split(|&b| b == b':').collect();
            let field = |i: usize| fields.get(i).copied().unwrap_or_default();
            if field(0) == b"pub" {
                key_count += 1;
            } else if field(0) == b"uid"
                && field(1) != b"r"
                && user_id_mailbox(field(9)).eq_ignore_ascii_case(recipient.as_bytes())
            {
                has_recipient_user_id = true;
            }
        }

        if key_count != 1 {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "The PGP public key file \"{file_path}\" must hold exactly one key, {key_count} found."
                ),
            ));
        }
        if !has_recipient_user_id {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "The PGP public key in \"{file_path}\" has no user ID for \"{recipient}\"."
                ),
            ));
        }
        Ok(())
    }

    fn store_key(
        &self,
        file_path: &str,
        passphrase_file: Option<&PassphraseFile>,
        home: &GnupgHome,
    ) -> Result<()> {
        let mut command = vec!["--batch".to_owned()];
        if let Some(file) = passphrase_file {
            command.extend(passphrase_arguments(file));
        }
        command.push("--import".to_owned());
        command.push("--".to_owned());
        command.push(convert_to_msys_path(file_path));
        self.execute(command, b"", home).map(|_| ())
    }

    fn write_passphrase_file(&self, passphrase: &str) -> Result<PassphraseFile> {
        let name = format!("{}_pass_{}", self.options.temp_prefix, random_hex(8)?);
        let file = PassphraseFile(std::env::temp_dir().join(name));
        make_private_file(&file.0, passphrase.as_bytes()).map_err(|_| {
            Error::new(
                Class::Runtime,
                "Unable to create temporary passphrase file.",
            )
        })?;
        Ok(file)
    }

    fn create_temporary_gnupg_home(&self) -> Result<GnupgHome> {
        let name = format!("{}{}", self.options.temp_prefix, random_hex(8)?);
        let path = std::env::temp_dir().join(name);
        make_private_dir(&path).map_err(|_| {
            Error::new(
                Class::Runtime,
                "Unable to create temporary GNUPGHOME directory.",
            )
        })?;
        Ok(GnupgHome(path))
    }
}

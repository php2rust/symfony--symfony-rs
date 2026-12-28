//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\KmipKmsFactory.php.
//!
//! `kmip://[<user>:<password>@]<host>[:<port>]?cert=<path>&key=<path>&version=<version>[&ca=<path>][&peer_name=<name>][&passphrase=<passphrase>][&cipher=aes-gcm][&mode=<vendor-mode>][&iv_length=12][&timeout=10]`
//!
//! The client's certificate and key are required, also with a user name and
//! a password. `ca` names a file with the authorities that the certificate
//! of the server is checked against; without it, those of the system are
//! taken. `peer_name` is the name that the certificate must have, when it
//! is not the host.
//!
//! The version is 1.4, 2.0 or 2.1. The cipher is `aes-gcm` (then
//! `iv_length` is the length of the IV of new ciphertexts),
//! `chacha20-poly1305` or `aes-gcm-siv`. The last one needs the mode of the
//! server's vendor in `mode`; with another cipher, `mode` permits to
//! decrypt what was encrypted with `aes-gcm-siv`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management KmipKmsFactory.php

use std::str;
use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{FILTER_FLAG_IPV6, FILTER_VALIDATE_IP, filter_var};
use php2rs_compatibility_tools::value::{Key, PhpString, Value, numeric};
use symfony_key_management::exception::{Result, invalid_argument, text, unsupported_scheme};
use symfony_key_management::factory::KmsFactoryInterface;
use symfony_key_management::{Dsn, KmsInterface};

use crate::KmipKms;
use crate::kmip::aead::DEFAULT_IV_LENGTH;
use crate::kmip::stream_transport::Files;
use crate::kmip::{ProtocolClient, ProtocolVersion, StreamTransport};

const SCHEME: &str = "kmip";
const DEFAULT_PORT: i64 = 5696;
const MAX_PORT: i64 = 65535;
const DEFAULT_TIMEOUT: f64 = 10.0;
const SUPPORTED_OPTIONS: [&str; 10] = [
    "cert",
    "key",
    "version",
    "cipher",
    "mode",
    "iv_length",
    "ca",
    "peer_name",
    "passphrase",
    "timeout",
];

/// `final class KmipKmsFactory implements KmsFactoryInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct KmipKmsFactory;

/// The options of a DSN, each one a string.
struct Options<'a>(&'a Dsn);

impl Options<'_> {
    fn get(&self, name: &str) -> Option<&PhpString> {
        self.0.get_option(name).and_then(Value::as_string)
    }
}

fn is_ip(host: &[u8], flags: i64) -> bool {
    let value = filter_var(&Value::string(host), FILTER_VALIDATE_IP, &Value::Int(flags));
    value.is_ok_and(|value| value.is_truthy())
}

/// The host of the DSN, without the brackets of an IPv6 address.
fn host(host: &[u8]) -> Result<&[u8]> {
    let (host, is_valid) = if let Some(address) = host.strip_prefix(b"[") {
        let address = address.strip_suffix(b"]");
        let is_valid = address.is_some_and(|address| is_ip(address, FILTER_FLAG_IPV6));
        (address.unwrap_or_default(), is_valid)
    } else {
        // Such characters are in no name of a host
        let is_name = !host.iter().any(|byte| b"/: \t\n\x0B\x0C\r".contains(byte));
        (host, is_name || is_ip(host, 0))
    };
    if is_valid {
        Ok(host)
    } else {
        Err(invalid_argument("The KMIP host is invalid."))
    }
}

/// `SUPPORTED_OPTIONS` and `is_scalar()`.
fn validate_options(dsn: &Dsn) -> Result<()> {
    for (option, value) in &dsn.options {
        let option = option.bytes();
        if !SUPPORTED_OPTIONS
            .iter()
            .any(|name| name.as_bytes() == &*option)
        {
            return Err(invalid_argument(text(&[
                b"Unknown option \"",
                &option,
                b"\" in the \"kmip://\" DSN.",
            ])));
        }
        if matches!(value, Value::Null | Value::Array(_) | Value::Object(_)) {
            return Err(invalid_argument(text(&[
                b"The \"",
                &option,
                b"\" option of the \"kmip://\" DSN must be scalar.",
            ])));
        }
    }
    Ok(())
}

/// The files of the client, and the checks that their options are strings.
fn files(dsn: &Dsn) -> Result<Files> {
    let options = Options(dsn);
    let file = |name| options.get(name).filter(|path| !path.as_bytes().is_empty());
    let (Some(certificate), Some(private_key)) = (file("cert"), file("key")) else {
        return Err(invalid_argument(
            "The \"kmip://\" DSN requires nonempty \"cert\" and \"key\" options.",
        ));
    };
    if !dsn.options.contains_key(&Key::from("version")) {
        return Err(invalid_argument(
            "The \"kmip://\" DSN requires a \"version\" option.",
        ));
    }
    for option in &SUPPORTED_OPTIONS[2..] {
        if dsn.get_option(option).is_some() && options.get(option).is_none() {
            return Err(invalid_argument(format!(
                "The \"{option}\" option of the \"kmip://\" DSN must be a string."
            )));
        }
    }
    let is_empty = |name| {
        options
            .get(name)
            .is_some_and(|value| value.as_bytes().is_empty())
    };
    if is_empty("ca") || is_empty("peer_name") {
        return Err(invalid_argument(
            "The \"ca\" and \"peer_name\" options of the \"kmip://\" DSN must be nonempty when set.",
        ));
    }
    Ok(Files {
        client_certificate: certificate.clone(),
        client_private_key: private_key.clone(),
        certificate_authority: options.get("ca").cloned(),
    })
}

fn timeout(options: &Options<'_>) -> Result<f64> {
    let Some(value) = options.get("timeout") else {
        return Ok(DEFAULT_TIMEOUT);
    };
    let seconds = numeric::float_cast(&Value::String(value.clone()));
    if !numeric::is_numeric(value.as_bytes()) || !seconds.is_finite() || seconds <= 0.0 {
        return Err(invalid_argument(
            "The \"timeout\" option of the \"kmip://\" DSN must be positive.",
        ));
    }
    Ok(seconds)
}

/// Both a user name and a password, or none.
fn check_credentials(dsn: &Dsn) -> Result<()> {
    let is_text = |value: &PhpString| {
        !value.as_bytes().is_empty() && str::from_utf8(value.as_bytes()).is_ok()
    };
    let is_valid = match (&dsn.user, &dsn.password) {
        (None, None) => true,
        (Some(user), Some(password)) => is_text(user) && is_text(password),
        _ => false,
    };
    if is_valid {
        Ok(())
    } else {
        Err(invalid_argument(
            "The \"kmip://\" DSN requires both a nonempty UTF-8 username and password when either is set.",
        ))
    }
}

impl KmipKmsFactory {
    /// `KmipKmsFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\KmipKmsFactory";

    /// The client that `create($dsn)` makes.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_protocol_client(self, dsn: &Dsn) -> Result<ProtocolClient> {
        if !self.supports(dsn) {
            return Err(unsupported_scheme(dsn, &[SCHEME]));
        }
        validate_options(dsn)?;
        let given = dsn.host.as_ref().map_or(&b""[..], PhpString::as_bytes);
        if given.is_empty() || !dsn.path.as_bytes().is_empty() {
            return Err(invalid_argument(
                "The \"kmip://\" DSN requires a host and no path.",
            ));
        }
        let host = host(given)?;
        let port = dsn.port.unwrap_or(DEFAULT_PORT);
        if !(1..=MAX_PORT).contains(&port) {
            return Err(invalid_argument(
                "The KMIP port must be between 1 and 65535.",
            ));
        }
        let files = files(dsn)?;
        let options = Options(dsn);
        let timeout = timeout(&options)?;
        check_credentials(dsn)?;
        let version = options
            .get("version")
            .and_then(|version| ProtocolVersion::try_from(version.as_bytes()))
            .ok_or_else(|| {
                let [first, second, last] = ProtocolVersion::CASES.map(ProtocolVersion::value);
                invalid_argument(format!(
                    "Supported KMIP versions are {first}, {second} and {last}."
                ))
            })?;

        let peer_name = options.get("peer_name").map_or(host, PhpString::as_bytes);
        let transport = StreamTransport::new(
            host,
            port,
            files,
            peer_name,
            options.get("passphrase"),
            timeout,
        );
        Ok(ProtocolClient::new(
            transport,
            version,
            dsn.user.clone(),
            dsn.password.as_ref(),
        ))
    }

    /// `create($dsn)`, with the type of the client.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `InvalidArgumentException` for a DSN that is not complete.
    pub fn create_kms(self, dsn: &Dsn) -> Result<KmipKms> {
        let client = self.create_protocol_client(dsn)?;
        let options = Options(dsn);
        let cipher = options
            .get("cipher")
            .map_or(&b"aes-gcm"[..], PhpString::as_bytes);
        let iv_length = options.get("iv_length");
        if cipher != b"aes-gcm" && iv_length.is_some() {
            return Err(invalid_argument(
                "The \"iv_length\" option is only supported with \"aes-gcm\".",
            ));
        }
        let iv_length = match iv_length.map(PhpString::as_bytes) {
            None => DEFAULT_IV_LENGTH,
            // `ctype_digit()`
            Some(digits) if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) => {
                numeric::int_cast(&Value::string(digits))
            }
            Some(_) => {
                return Err(invalid_argument(
                    "The \"iv_length\" option of the \"kmip://\" DSN must be an integer between 12 and 255 bytes.",
                ));
            }
        };
        let mode = options.get("mode").map(PhpString::as_bytes);
        KmipKms::new(Arc::new(client), iv_length, cipher, mode)
    }
}

impl KmsFactoryInterface for KmipKmsFactory {
    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.scheme == SCHEME
    }

    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Ok(Arc::new(self.create_kms(dsn)?))
    }
}

//! Port of Symfony\Component\KeyManagement\Local\DsnKeyLoaders.php and of
//! the three factories that use it.
//!
//! Each backend has two schemes: `openssl://?keys[id]=BASE64` has the keys
//! in the DSN, and `openssl+dir:///etc/keys?ext=.bin` reads them from a
//! directory. A key in standard base64 must be percent-encoded, as a query
//! string reads `+` as a space.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpString, Thrown, Value};

use super::{OpenSslKms, SealedBoxKms, SodiumKms};
use crate::base64_url_safe;
use crate::dsn::Dsn;
use crate::exception::{Result, invalid_argument, text, unsupported_scheme};
use crate::factory::KmsFactoryInterface;
use crate::key_loader::{FilesystemKeyLoader, InMemoryKeyLoader, KeyLoaderInterface};
use crate::kms::KmsInterface;

/// `inMemoryLoader($dsn)`.
fn in_memory_loader(dsn: &Dsn) -> Result<InMemoryKeyLoader> {
    let keys = match dsn.get_option("keys") {
        Some(Value::Array(keys)) if !keys.is_empty() => keys,
        _ => {
            return Err(invalid_argument(format!(
                "The \"{}://\" DSN must declare at least one key via the \"keys[<id>]=<base64>\" option.",
                dsn.scheme
            )));
        }
    };

    let mut decoded = Vec::with_capacity(keys.len());
    for (id, value) in keys {
        let id = Key::bytes(id).to_vec();
        let refused = |reason: &str| {
            invalid_argument(text(&[
                b"Key \"",
                &id,
                b"\" in the DSN ",
                reason.as_bytes(),
            ]))
        };
        let Value::String(value) = value else {
            return Err(refused("must be a string."));
        };
        // `\s`: the query string gives a space for "+", and the decoder
        // would skip it and lose bytes.
        if value
            .as_bytes()
            .iter()
            .any(|byte| matches!(byte, b' ' | b'\t'..=b'\r'))
        {
            return Err(refused(
                "contains whitespace: inline keys must be base64url-encoded or percent-encoded (\"+\" as \"%2B\").",
            ));
        }
        let bytes = base64_url_safe::decode(value.as_bytes())
            .ok_or_else(|| refused("must be base64- or base64url-encoded."))?;
        decoded.push((id, bytes));
    }
    Ok(InMemoryKeyLoader::new(decoded))
}

/// `filesystemLoader($dsn)`.
fn filesystem_loader(dsn: &Dsn) -> Result<FilesystemKeyLoader> {
    let scheme = &dsn.scheme;
    if dsn.path.as_bytes().is_empty() {
        return Err(invalid_argument(format!(
            "The \"{scheme}://\" DSN must include the directory path (e.g. \"{scheme}:///etc/keys\")."
        )));
    }
    let extension = match dsn.get_option("ext") {
        None => PhpString::default(),
        Some(value) => value.to_php_string().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #2 ($extension) must be of type string, {} given",
                    FilesystemKeyLoader::CLASS,
                    value.debug_type()
                ),
                0,
            )
        })?,
    };
    FilesystemKeyLoader::new(dsn.path.as_bytes(), extension)
}

macro_rules! local_factory {
    ($(#[$doc:meta])* $factory:ident, $kms:ident, $inline:literal, $directory:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $factory;

        impl $factory {
            /// `static::class`.
            pub const CLASS: &'static str = concat!(
                "Symfony\\Component\\KeyManagement\\Local\\",
                stringify!($factory)
            );
        }

        impl KmsFactoryInterface for $factory {
            fn supports(&self, dsn: &Dsn) -> bool {
                [$inline, $directory].contains(&dsn.scheme.as_str())
            }

            fn create(&self, dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
                let keys: Arc<dyn KeyLoaderInterface> = match dsn.scheme.as_str() {
                    $inline => Arc::new(in_memory_loader(dsn)?),
                    $directory => Arc::new(filesystem_loader(dsn)?),
                    _ => return Err(unsupported_scheme(dsn, &[$inline, $directory])),
                };
                Ok(Arc::new($kms::new(keys)))
            }
        }
    };
}

local_factory!(
    /// `final class OpenSslKmsFactory`: `openssl://` and `openssl+dir://`.
    OpenSslKmsFactory,
    OpenSslKms,
    "openssl",
    "openssl+dir"
);
local_factory!(
    /// `final class SodiumKmsFactory`: `sodium://` and `sodium+dir://`.
    SodiumKmsFactory,
    SodiumKms,
    "sodium",
    "sodium+dir"
);
local_factory!(
    /// `final class SealedBoxKmsFactory`: `sodium-sealed-box://` and
    /// `sodium-sealed-box+dir://`.
    SealedBoxKmsFactory,
    SealedBoxKms,
    "sodium-sealed-box",
    "sodium-sealed-box+dir"
);

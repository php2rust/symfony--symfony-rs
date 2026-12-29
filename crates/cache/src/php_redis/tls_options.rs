//! The `ssl` stream context options of a `\Redis` connection
//! (<https://php.net/context.ssl>), over the TLS of the redis crate.
//!
//! Upstream: none

use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_cache::Throwable;
use redis::{Client, ClientTlsConfig, ConnectionInfo, TlsCertificates};

use super::{error_text, redis_exception};

/// The options that a `tls://` connection uses. The default checks the
/// server with the certificate authorities of the system.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlsOptions {
    /// `cafile`: the certificate authorities, in place of the system's.
    pub cafile: Option<PathBuf>,
    /// `local_cert`: the certificate of the client.
    pub local_cert: Option<PathBuf>,
    /// `local_pk`: its private key, if it is in another file.
    pub local_pk: Option<PathBuf>,
    /// `verify_peer` and `verify_peer_name`.
    pub verification: Verification,
}

/// What a connection checks of the server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Verification {
    /// The certificate and the name in it.
    #[default]
    PeerAndName,
    /// The certificate (`verify_peer_name` is off).
    Peer,
    /// Nothing (`verify_peer` is off too).
    None,
}

impl TlsOptions {
    /// The options of an `ssl` array; `null` has none.
    ///
    /// # Errors
    ///
    /// A `RedisException` for an option that this port does not have. PHP
    /// checks the name of the server also without `verify_peer`, which the
    /// redis crate cannot: then `verify_peer_name` must be off too.
    pub fn from_php(ssl: &Value) -> Result<Self, Throwable> {
        let mut options = Self::default();
        let Value::Array(ssl) = ssl else {
            return Ok(options);
        };
        options.read(ssl)?;
        let is_on = |name: &str| ssl.get(&Key::from(name)).is_none_or(Value::is_truthy);
        options.verification = match (is_on("verify_peer"), is_on("verify_peer_name")) {
            (true, true) => Verification::PeerAndName,
            (true, false) => Verification::Peer,
            (false, false) => Verification::None,
            (false, true) => {
                return Err(redis_exception(
                    "The TLS option \"verify_peer\" can only be off together with \"verify_peer_name\"",
                ));
            }
        };
        Ok(options)
    }

    fn read(&mut self, ssl: &PhpArray) -> Result<(), Throwable> {
        for (name, value) in ssl.iter() {
            let name = name.to_value().to_php_string().unwrap_or_default();
            let path = || {
                let path = value.to_php_string().unwrap_or_default();
                Some(PathBuf::from(path.to_string_lossy().into_owned()))
            };
            match name.as_bytes() {
                b"cafile" => self.cafile = path(),
                b"local_cert" => self.local_cert = path(),
                b"local_pk" => self.local_pk = path(),
                // Compression and self-signed certificates are never used,
                // the name of the server is always sent, and nothing here
                // reads the captured certificates. The caller reads
                // `verify_peer` and `verify_peer_name`.
                b"capture_peer_cert"
                | b"capture_peer_cert_chain"
                | b"verify_peer"
                | b"verify_peer_name" => {}
                b"allow_self_signed" if !value.is_truthy() => {}
                b"disable_compression" | b"SNI_enabled" if value.is_truthy() => {}
                _ => {
                    return Err(redis_exception(format!(
                        "The TLS option \"{}\" is not supported",
                        name.to_string_lossy()
                    )));
                }
            }
        }
        Ok(())
    }

    /// Whether the connection takes any server.
    pub(super) const fn is_insecure(&self) -> bool {
        matches!(self.verification, Verification::None)
    }

    /// The client of a `tls://` address.
    pub(super) fn client(&self, info: ConnectionInfo) -> Result<Client, Throwable> {
        let read = |path: &Path| {
            std::fs::read(path).map_err(|_| {
                redis_exception(format!(
                    "Unable to read the TLS file \"{}\"",
                    path.display()
                ))
            })
        };
        install_provider();

        let client_tls = match &self.local_cert {
            Some(certificate) => Some(ClientTlsConfig {
                client_cert: read(certificate)?,
                client_key: read(self.local_pk.as_ref().unwrap_or(certificate))?,
            }),
            None => None,
        };
        let root_cert = self.cafile.as_deref().map(read).transpose()?;
        let certificates = TlsCertificates {
            client_tls,
            root_cert,
        };
        let failed = |error: redis::RedisError| redis_exception(error_text(&error));
        let client = Client::build_with_tls(info, certificates).map_err(failed)?;
        if self.verification == Verification::PeerAndName {
            return Ok(client);
        }
        let info = client.get_connection_info().clone();
        let mut address = info.addr().clone();
        address.set_danger_accept_invalid_hostnames(true);
        Client::open(info.set_addr(address)).map_err(failed)
    }
}

/// Gives the redis crate the provider that it takes from the process. An
/// error means that the program has chosen one.
#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn install_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

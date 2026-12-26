//! The transport of an LDAP session: TCP, a Unix socket (`ldapi://`),
//! and TLS on top (`ldaps://` or `StartTLS`), with the C library's
//! `LDAP_OPT_X_TLS_*` settings.
//!
//! Which servers PHP's libldap (Debian's, with `GnuTLS`) trusts is recorded in
//! symfony-mailer's `tests/data/tls_trust.json`. This port trusts no server
//! that it refuses. It refuses three that it trusts: a certificate that has
//! the host only as its common name (with or without other names), and one
//! that is for clients only.
//!
//! Upstream: none

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::{env, fmt, fs};

use php2rs_compatibility_tools::http_stream::Certificate;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{verify_server_cert_signed_by_trust_anchor, verify_server_name};
use rustls::crypto::{self, CryptoProvider};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, SignatureVerificationAlgorithm, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore,
    SignatureScheme, StreamOwned,
};

/// `LDAP_OPT_X_TLS_REQUIRE_CERT` and the CA options.
#[derive(Debug, Clone, Default)]
pub struct TlsSettings {
    /// `LDAP_OPT_X_TLS_NEVER` (0), `HARD` (1), `DEMAND` (2, the default),
    /// `ALLOW` (3), `TRY` (4).
    pub require_cert: i64,
    /// `LDAP_OPT_X_TLS_CACERTFILE`, or [`configured_ca_file`].
    pub ca_file: Option<String>,
    /// `LDAP_OPT_X_TLS_CACERTDIR`.
    pub ca_dir: Option<String>,
}

/// A connection without TLS.
pub enum Plain {
    /// TCP.
    Tcp(TcpStream),
    #[cfg(unix)]
    /// A Unix socket.
    Unix(UnixStream),
}

impl Read for Plain {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Tcp(s) => s.read(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
    }
}

impl Write for Plain {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Tcp(s) => s.write(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Tcp(s) => s.flush(),
            #[cfg(unix)]
            Self::Unix(s) => s.flush(),
        }
    }
}

/// An open connection.
pub enum Stream {
    /// No TLS.
    Plain(Plain),
    /// TLS.
    Tls(Box<StreamOwned<ClientConnection, Plain>>),
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_tls() {
            "Stream(tls)"
        } else {
            "Stream"
        })
    }
}

impl Stream {
    /// A TCP connection to the first address of `host` that answers.
    pub fn tcp(
        host: &str,
        port: u16,
        connect_timeout: Option<Duration>,
        read_timeout: Option<Duration>,
    ) -> io::Result<Self> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
        for address in (host, port).to_socket_addrs()? {
            let connected = match connect_timeout {
                Some(timeout) => TcpStream::connect_timeout(&address, timeout),
                None => TcpStream::connect(address),
            };
            match connected {
                Ok(stream) => {
                    stream.set_read_timeout(read_timeout)?;
                    stream.set_nodelay(true)?;
                    return Ok(Self::Plain(Plain::Tcp(stream)));
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// A connection to a Unix socket.
    #[cfg(unix)]
    pub fn unix(path: &str, read_timeout: Option<Duration>) -> io::Result<Self> {
        let stream = UnixStream::connect(PathBuf::from(path))?;
        stream.set_read_timeout(read_timeout)?;
        Ok(Self::Plain(Plain::Unix(stream)))
    }

    /// `ldapi://` is not available on this system.
    #[cfg(not(unix))]
    pub fn unix(path: &str, _read_timeout: Option<Duration>) -> io::Result<Self> {
        let _ = PathBuf::from(path);
        Err(io::Error::new(io::ErrorKind::Unsupported, "ldapi"))
    }

    /// Whether TLS runs on the connection.
    pub const fn is_tls(&self) -> bool {
        matches!(self, Self::Tls(_))
    }

    /// The connection with a TLS handshake done on it.
    pub fn start_tls(self, host: &str, settings: &TlsSettings) -> io::Result<Self> {
        let Self::Plain(plain) = self else {
            return Ok(self);
        };
        let config = client_config(host, settings)?;
        let name = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
        let connection = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
        let mut tls = StreamOwned::new(connection, plain);
        while tls.conn.is_handshaking() {
            tls.conn.complete_io(&mut tls.sock)?;
        }
        Ok(Self::Tls(Box::new(tls)))
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn client_config(host: &str, settings: &TlsSettings) -> io::Result<ClientConfig> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?;
    // NEVER and ALLOW go on with a certificate that does not verify; TRY
    // only with a server that shows none, which TLS does not let happen.
    let trust = match settings.require_cert {
        0 | 3 => None,
        _ => Some(Trust {
            authorities: authorities(settings)?,
            name: ServerName::try_from(expected_name(host)).map_err(io::Error::other)?,
        }),
    };
    Ok(builder
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Verifier { trust, provider }))
        .with_no_client_auth())
}

/// The name that the certificate must have: libldap takes the machine's own
/// name for `localhost`.
fn expected_name(host: &str) -> String {
    let own = || fs::read_to_string("/proc/sys/kernel/hostname").ok();
    match host {
        "localhost" => own().map_or_else(|| host.to_owned(), |name| name.trim().to_owned()),
        _ => host.to_owned(),
    }
}

/// `TLS_CACERT` of libldap's configuration: what `LDAP_OPT_X_TLS_CACERTFILE`
/// is when PHP does not set it. Debian's `ldap.conf` names the system's
/// authorities there; without that file libldap trusts none of them.
pub fn configured_ca_file() -> Option<String> {
    let files = [
        Some(OsString::from("/etc/ldap/ldap.conf")),
        env::var_os("LDAPCONF"),
    ];
    // The later file counts
    let configurations = files.into_iter().flatten().rev();
    configurations
        .filter_map(|file| fs::read_to_string(file).ok())
        .find_map(|configuration| tls_cacert(&configuration))
}

/// The last `TLS_CACERT` of an `ldap.conf`.
fn tls_cacert(configuration: &str) -> Option<String> {
    let options = configuration
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace));
    let mut files = options.filter(|(name, _)| name.eq_ignore_ascii_case("TLS_CACERT"));
    files.next_back().map(|(_, file)| file.trim().to_owned())
}

/// The certificates of `ca_file` and of every file in `ca_dir`; a directory
/// that is missing has none.
fn authorities(settings: &TlsSettings) -> io::Result<Vec<CertificateDer<'static>>> {
    let mut authorities = Vec::new();
    if let Some(file) = &settings.ca_file {
        // Without the file libldap makes no TLS session
        authorities.extend(certificates(&fs::read(file)?));
    }
    if let Some(dir) = &settings.ca_dir
        && let Ok(entries) = fs::read_dir(dir)
    {
        for entry in entries.filter_map(Result::ok) {
            if let Ok(contents) = fs::read(entry.path()) {
                authorities.extend(certificates(&contents));
            }
        }
    }
    Ok(authorities)
}

fn certificates(pem: &[u8]) -> impl Iterator<Item = CertificateDer<'static>> {
    CertificateDer::pem_slice_iter(pem).filter_map(Result::ok)
}

/// What a server's certificate is checked against.
#[derive(Debug)]
struct Trust {
    authorities: Vec<CertificateDer<'static>>,
    name: ServerName<'static>,
}

impl Trust {
    fn verify(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        now: UnixTime,
        algorithms: &[&dyn SignatureVerificationAlgorithm],
    ) -> Result<(), rustls::Error> {
        let certificate = ParsedCertificate::try_from(end_entity)?;
        // `GnuTLS` trusts a server's certificate that is one of the authorities
        if self.authorities.iter().any(|trusted| trusted == end_entity) {
            if !is_valid(end_entity, now) {
                return Err(CertificateError::Expired.into());
            }
        } else {
            let mut roots = RootCertStore::empty();
            for authority in &self.authorities {
                if is_authority(authority, now) {
                    drop(roots.add(authority.clone()));
                }
            }
            verify_server_cert_signed_by_trust_anchor(
                &certificate,
                &roots,
                intermediates,
                now,
                algorithms,
            )?;
        }
        verify_server_name(&certificate, &self.name)
    }
}

fn is_valid(certificate: &CertificateDer<'_>, now: UnixTime) -> bool {
    let now = i64::try_from(now.as_secs()).unwrap_or(i64::MAX);
    Certificate::parse(certificate).is_some_and(|certificate| certificate.is_valid_at(now))
}

/// Whether `GnuTLS` lets the certificate sign others. rustls does not ask: to
/// it every root is an authority, at any time.
fn is_authority(certificate: &CertificateDer<'_>, now: UnixTime) -> bool {
    is_valid(certificate, now)
        && Certificate::parse(certificate).is_some_and(|certificate| {
            certificate.authority() != Some(false) && certificate.may_sign()
        })
}

#[derive(Debug)]
struct Verifier {
    trust: Option<Trust>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if let Some(trust) = &self.trust {
            let algorithms = self.provider.signature_verification_algorithms.all;
            trust.verify(end_entity, intermediates, now, algorithms)?;
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests;

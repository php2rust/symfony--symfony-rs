//! The transport of an LDAP session: TCP, a Unix socket (`ldapi://`),
//! and TLS on top (`ldaps://` or `StartTLS`), with the C library's
//! `LDAP_OPT_X_TLS_*` settings.
//!
//! Upstream: none

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme,
    StreamOwned,
};

/// `LDAP_OPT_X_TLS_REQUIRE_CERT` and the CA options.
#[derive(Debug, Clone, Default)]
pub struct TlsSettings {
    /// `LDAP_OPT_X_TLS_NEVER` (0), `HARD` (1), `DEMAND` (2, the default),
    /// `ALLOW` (3), `TRY` (4).
    pub require_cert: i64,
    /// `LDAP_OPT_X_TLS_CACERTFILE`.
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
        let config = client_config(settings).map_err(io::Error::other)?;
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
fn client_config(settings: &TlsSettings) -> Result<ClientConfig, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?;
    // NEVER, ALLOW and TRY go on with a certificate that does not verify.
    let verify = matches!(settings.require_cert, 1 | 2);
    let inner = if verify {
        Some(
            WebPkiServerVerifier::builder_with_provider(
                Arc::new(roots(settings)),
                Arc::clone(&provider),
            )
            .build()
            .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    Ok(builder
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Verifier { inner, provider }))
        .with_no_client_auth())
}

fn roots(settings: &TlsSettings) -> RootCertStore {
    let mut store = RootCertStore::empty();
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(file) = &settings.ca_file {
        files.push(PathBuf::from(file));
    }
    if let Some(dir) = &settings.ca_dir
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        files.extend(
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_file()),
        );
    }
    if files.is_empty() {
        for cert in rustls_native_certs::load_native_certs().certs {
            drop(store.add(cert));
        }
    }
    for file in files {
        let Ok(certs) = CertificateDer::pem_file_iter(&file) else {
            continue;
        };
        for cert in certs.filter_map(Result::ok) {
            drop(store.add(cert));
        }
    }
    store
}

#[derive(Debug)]
struct Verifier {
    inner: Option<Arc<WebPkiServerVerifier>>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match &self.inner {
            Some(inner) => {
                inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
            }
            None => Ok(ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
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
        rustls::crypto::verify_tls13_signature(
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

//! A server for one TLS connection, which asks for the certificate of the
//! client. Its certificates are made for each test.
//!
//! Upstream: none

use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use std::{env, fs, process, thread};

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::path::from_path;
use php2rs_rustfony_kmip_key_management::kmip::StreamTransport;
use php2rs_rustfony_kmip_key_management::kmip::stream_transport::Files;
use rcgen::{BasicConstraints, Certificate, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

/// Which files the client has.
#[derive(Debug, Clone, Copy)]
pub enum Client {
    /// A certificate that the server knows.
    Known,
    /// A certificate of another authority.
    Unknown,
    /// A trusted authority that did not sign the server's certificate.
    OtherAuthority,
}

pub struct TlsServer {
    directory: PathBuf,
    port: i64,
    thread: Option<JoinHandle<Vec<u8>>>,
}

type Authority = Issuer<'static, KeyPair>;

fn authority() -> (Certificate, Authority) {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let key = KeyPair::generate().unwrap();
    let certificate = params.self_signed(&key).unwrap();
    (certificate, Issuer::new(params, key))
}

fn signed(name: &str, authority: &Authority) -> (Certificate, KeyPair) {
    let key = KeyPair::generate().unwrap();
    let params = CertificateParams::new([name.to_owned()]).unwrap();
    (params.signed_by(&key, authority).unwrap(), key)
}

/// The first bytes that the client sends.
fn first_bytes(stream: &mut StreamOwned<ServerConnection, TcpStream>) -> Vec<u8> {
    let mut buffer = [0; 1024];
    let length = stream.read(&mut buffer).unwrap_or(0);
    buffer[..length].to_vec()
}

impl TlsServer {
    /// A server that reads a request and answers.
    pub fn answering(answer: Vec<u8>) -> Self {
        Self::start(move |stream| {
            let request = first_bytes(stream);
            // The client can be gone.
            let _ = stream.write_all(&answer).and_then(|()| stream.flush());
            request
        })
    }

    /// A server that reads a request, and then waits for the client's end.
    pub fn silent() -> Self {
        Self::start(|stream| {
            let request = first_bytes(stream);
            first_bytes(stream);
            request
        })
    }

    #[expect(
        deprecated,
        reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
    )]
    fn start(
        serve: impl FnOnce(&mut StreamOwned<ServerConnection, TcpStream>) -> Vec<u8> + Send + 'static,
    ) -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let directory = env::temp_dir().join(format!("kmip-tls-{}-{number}", process::id()));
        fs::create_dir(&directory).unwrap();

        let (trusted, issuer) = authority();
        let (other, other_issuer) = authority();
        let (certificate, key) = signed("localhost", &issuer);
        let clients = [
            ("known", signed("client", &issuer)),
            ("unknown", signed("client", &other_issuer)),
        ];
        for (name, (certificate, key)) in clients {
            fs::write(directory.join(format!("{name}.crt")), certificate.pem()).unwrap();
            fs::write(directory.join(format!("{name}.key")), key.serialize_pem()).unwrap();
        }
        fs::write(directory.join("ca.crt"), trusted.pem()).unwrap();
        fs::write(directory.join("other-ca.crt"), other.pem()).unwrap();

        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut roots = RootCertStore::empty();
        roots.add(trusted.der().clone()).unwrap();
        let verifier =
            WebPkiClientVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
                .build()
                .unwrap();
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(verifier)
            .with_single_cert(vec![certificate.der().clone()], key)
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = i64::from(listener.local_addr().unwrap().port());
        let thread = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut connection = ServerConnection::new(Arc::new(config)).unwrap();
            while connection.is_handshaking() {
                // One of the two refuses the other's certificate.
                if connection.complete_io(&mut socket).is_err() {
                    return Vec::new();
                }
            }
            serve(&mut StreamOwned::new(connection, socket))
        });
        Self {
            directory,
            port,
            thread: Some(thread),
        }
    }

    /// A transport to this server.
    pub fn transport(&self, client: Client, peer_name: &str, timeout: f64) -> StreamTransport {
        let file = |name: &str| PhpString::from(from_path(&self.directory.join(name)));
        let (name, authority) = match client {
            Client::Known => ("known", "ca.crt"),
            Client::Unknown => ("unknown", "ca.crt"),
            Client::OtherAuthority => ("known", "other-ca.crt"),
        };
        let files = Files {
            client_certificate: file(&format!("{name}.crt")),
            client_private_key: file(&format!("{name}.key")),
            certificate_authority: Some(file(authority)),
        };
        StreamTransport::new("127.0.0.1", self.port, files, peer_name, None, timeout)
    }

    /// What the client sent, when the connection is over.
    pub fn request(mut self) -> Vec<u8> {
        self.thread.take().unwrap().join().unwrap()
    }
}

impl Drop for TlsServer {
    fn drop(&mut self) {
        // What stays behind is in the system's directory for such files.
        let _ = fs::remove_dir_all(&self.directory);
    }
}

//! The `ssl` options of a `rediss:` DSN with `\Redis`: which servers a
//! connection takes, as PHP's stream context decides it. The server here
//! only speaks TLS and answers `+OK` to every command.
//!
//! Upstream: none

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_cache::redis_trait;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

#[expect(
    deprecated,
    reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
)]
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Certificates in PEM files of a directory: `ca.pem`, `client.pem`
/// and `client.key`.
struct Authority {
    issuer: CertifiedIssuer<'static, KeyPair>,
}

impl Authority {
    fn new(directory: &Path) -> Self {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let issuer = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
        std::fs::write(directory.join("ca.pem"), issuer.pem()).unwrap();
        let key = KeyPair::generate().unwrap();
        let client = CertificateParams::new(vec!["client".to_owned()]).unwrap();
        let client = client.signed_by(&key, &issuer).unwrap();
        std::fs::write(directory.join("client.pem"), client.pem()).unwrap();
        std::fs::write(directory.join("client.key"), key.serialize_pem()).unwrap();
        Self { issuer }
    }

    /// A server with a certificate for `name`, on the port that it gives.
    fn serve(&self, name: &str, asks_for_client: bool) -> u16 {
        let key = KeyPair::generate().unwrap();
        let params = CertificateParams::new(vec![name.to_owned()]).unwrap();
        let certificate = params.signed_by(&key, &self.issuer).unwrap();
        let provider = ring_provider();
        let builder = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .unwrap();
        let builder = if asks_for_client {
            let mut roots = RootCertStore::empty();
            roots.add(self.issuer.der().clone()).unwrap();
            let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider);
            builder.with_client_cert_verifier(verifier.build().unwrap())
        } else {
            builder.with_no_client_auth()
        };
        let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let config = builder.with_single_cert(vec![certificate.der().clone()], key);
        let config = Arc::new(config.unwrap());

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let server = ServerConnection::new(Arc::clone(&config)).unwrap();
                let mut stream = StreamOwned::new(server, socket.unwrap());
                let mut buffer = [0; 1024];
                while let Ok(1..) = stream.read(&mut buffer) {
                    if stream.write_all(b"+OK\r\n").is_err() {
                        break;
                    }
                }
            }
        });
        port
    }
}

/// Whether `createConnection()` connects with the options.
fn connects(port: u16, ssl: &str) -> Result<(), String> {
    let dsn = format!("rediss://localhost:{port}?timeout=5&{ssl}");
    let connection = redis_trait::create_connection(&dsn, &PhpArray::new());
    connection.map(drop).map_err(|e| e.to_string())
}

#[test]
fn ssl_options_of_the_dsn() {
    let directory = tempfile::tempdir().unwrap();
    let file = |name: &str| {
        directory
            .path()
            .join(name)
            .display()
            .to_string()
            .replace('\\', "/")
    };
    let authority = Authority::new(directory.path());
    let ca = format!("ssl[cafile]={}", file("ca.pem"));

    let port = authority.serve("localhost", false);
    connects(port, &ca).unwrap();
    connects(port, "ssl[verify_peer]=0&ssl[verify_peer_name]=0").unwrap();
    // The authority is not one of the system's.
    connects(port, "").unwrap_err();
    connects(port, "ssl[verify_peer_name]=0").unwrap_err();
    let message = connects(port, "ssl[verify_peer]=0").unwrap_err();
    assert!(message.contains("verify_peer_name"), "{message}");
    let message = connects(port, "ssl[ciphers]=ALL").unwrap_err();
    assert!(
        message.contains("\"ciphers\" is not supported"),
        "{message}"
    );

    let port = authority.serve("other.example", false);
    connects(port, &ca).unwrap_err();
    connects(port, &format!("{ca}&ssl[verify_peer_name]=0")).unwrap();

    let port = authority.serve("localhost", true);
    connects(port, &ca).unwrap_err();
    let client = format!(
        "{ca}&ssl[local_cert]={}&ssl[local_pk]={}",
        file("client.pem"),
        file("client.key")
    );
    connects(port, &client).unwrap();
}

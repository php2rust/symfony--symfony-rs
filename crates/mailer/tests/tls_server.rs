//! TLS servers with the certificates of `oracle/recorders/tls_trust.php`,
//! made new for each run, and the answers recorded from PHP
//! (`tests/data/tls_trust.json`, `scripts/record.sh tls-trust`). The tests
//! of symfony-ldap and symfony-http-client use this file too.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::disallowed_types,
    dead_code,
    reason = "test helpers: a panic is a test failure, rustls takes its settings in an Arc, and each crate uses its part"
)]

use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process, thread};

use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, SanType, date_time_ymd,
};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::Value as Json;

/// The name of the servers.
pub const HOST: &str = "server.test";

/// What the server does once the client has accepted its certificate.
pub type Answer = fn(&mut StreamOwned<ServerConnection, TcpStream>);

/// What a certificate's parameters get besides its name and dates.
type Configure = fn(&mut CertificateParams);

/// The recorded cases of one kind: `stream` or `ldap`.
pub fn recorded(kind: &str) -> Vec<Json> {
    let data: Json = serde_json::from_str(include_str!("data/tls_trust.json")).unwrap();
    let cases = data["cases"].as_array().unwrap().iter();
    cases.filter(|case| case["kind"] == kind).cloned().collect()
}

/// `openssl x509 -subject_hash` of the trusted authority, recorded.
fn subject_hash() -> String {
    let data: Json = serde_json::from_str(include_str!("data/tls_trust.json")).unwrap();
    data["hash"].as_str().unwrap().to_owned()
}

struct Pair {
    certificate: Certificate,
    params: CertificateParams,
    key: KeyPair,
}

/// The directory of the certificates; it goes away with this value.
pub struct Certificates(PathBuf);

impl Certificates {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("tls-trust-{}-{count}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        let this = Self(dir);
        this.make();
        this
    }

    /// `text` with the directory in place of `{dir}`.
    pub fn path(&self, text: &str) -> String {
        text.replace("{dir}", self.0.to_str().unwrap())
    }

    fn write(&self, name: &str, contents: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn make(&self) {
        let ca = self.sign("ca", None, authority);
        self.sign("by-ca", Some(&ca), server);
        let roots: [(&str, Configure); 6] = [
            ("other-ca", authority),
            ("expired-ca", |params| {
                authority(params);
                expired(params);
            }),
            ("not-a-ca", |params| params.is_ca = IsCa::ExplicitNoCa),
            ("no-constraints-ca", |_| {}),
            ("no-sign-ca", |params| {
                authority(params);
                params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
            }),
            ("clients-ca", |params| {
                authority(params);
                params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
            }),
        ];
        for (name, make) in roots {
            let root = self.sign(name, None, make);
            self.sign(&format!("by-{name}"), Some(&root), server);
        }
        let intermediate = self.sign("intermediate", Some(&ca), authority);
        let leaf = self.sign("by-intermediate", Some(&intermediate), server);
        let chain = leaf.certificate.pem() + &intermediate.certificate.pem();
        self.write("chain.crt", &chain);
        self.write("chain.key", &leaf.key.serialize_pem());

        self.sign("other-name", Some(&ca), |params| {
            named(params, "other.test");
        });
        self.sign("common-name", Some(&ca), |params| {
            common_name(params, HOST);
            params.is_ca = IsCa::ExplicitNoCa;
        });
        self.sign("common-name-beside", Some(&ca), |params| {
            named(params, "other.test");
            common_name(params, HOST);
        });
        self.sign("expired", Some(&ca), |params| {
            server(params);
            expired(params);
        });
        self.sign("for-clients", Some(&ca), |params| {
            server(params);
            params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        });
        self.sign("self-signed", None, server);
        self.sign("self-signed-ca", None, |params| {
            server(params);
            params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        });
        self.sign("self-signed-other-name", None, |params| {
            named(params, "other.test");
        });
        self.sign("self-signed-ca-other-name", None, |params| {
            named(params, "other.test");
            params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        });
        self.sign("self-signed-expired", None, |params| {
            server(params);
            expired(params);
        });

        let hash = subject_hash();
        for file in [
            format!("hashed/{hash}.0"),
            "plain/ca.pem".to_owned(),
            "wrong-hash/00000000.0".to_owned(),
            format!("gap/{hash}.1"),
        ] {
            self.write(&file, &ca.certificate.pem());
        }
        let other = fs::read_to_string(self.0.join("other-ca.crt")).unwrap();
        self.write("other/other-ca.pem", &other);
        fs::create_dir_all(self.0.join("empty")).unwrap();
        self.write("ca.cnf", "[req]\n");
    }

    /// Writes `name`.crt and `name`.key. Without an issuer the certificate
    /// signs itself.
    fn sign(&self, name: &str, issuer: Option<&Pair>, make: Configure) -> Pair {
        // Without other dates it is valid from 1975 to 4096.
        let mut params = CertificateParams::default();
        common_name(&mut params, &format!("Test {name}"));
        make(&mut params);
        let key = KeyPair::generate().unwrap();
        let certificate = match issuer {
            None => params.self_signed(&key),
            Some(issuer) => {
                params.signed_by(&key, &Issuer::from_params(&issuer.params, &issuer.key))
            }
        };
        let pair = Pair {
            certificate: certificate.unwrap(),
            params,
            key,
        };
        self.write(&format!("{name}.crt"), &pair.certificate.pem());
        self.write(&format!("{name}.key"), &pair.key.serialize_pem());
        pair
    }

    /// Starts a server for one connection that shows the certificate
    /// `name`, and gives its port.
    #[expect(
        deprecated,
        reason = "ring's provider has no post-quantum key exchange; aws-lc-rs needs CMake (PLAN.md stack row)"
    )]
    pub fn serve(&self, name: &str, answer: Answer) -> u16 {
        let file = |extension: &str| self.0.join(format!("{name}.{extension}"));
        let chain = CertificateDer::pem_file_iter(file("crt"))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let key = PrivateKeyDer::from_pem_file(file("key")).unwrap();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut connection = ServerConnection::new(Arc::new(config)).unwrap();
            while connection.is_handshaking() {
                // The client refuses the certificate.
                if connection.complete_io(&mut socket).is_err() {
                    return;
                }
            }
            answer(&mut StreamOwned::new(connection, socket));
        });
        port
    }
}

impl Drop for Certificates {
    fn drop(&mut self) {
        // What stays behind is in the system's directory for such files.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn authority(params: &mut CertificateParams) {
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
}

fn server(params: &mut CertificateParams) {
    named(params, HOST);
}

fn named(params: &mut CertificateParams, host: &str) {
    common_name(params, host);
    params.subject_alt_names = vec![SanType::DnsName(host.try_into().unwrap())];
}

fn common_name(params: &mut CertificateParams, name: &str) {
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, name);
}

fn expired(params: &mut CertificateParams) {
    params.not_after = date_time_ymd(2020, 1, 1);
}

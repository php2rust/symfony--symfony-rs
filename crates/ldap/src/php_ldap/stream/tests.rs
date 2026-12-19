//! Which servers the TLS of [`Stream`] trusts, against the answers of PHP's
//! ext-ldap (symfony-mailer's `tests/data/tls_trust.json`).
//!
//! Upstream: none

use serde_json::Value as Json;

use self::tls_server::{Certificates, recorded};
use super::{Stream, TlsSettings};

#[path = "../../../../mailer/tests/tls_server.rs"]
mod tls_server;

/// PHP trusts these too, as the module's documentation says.
const STRICTER: [&str; 3] = [
    "common name",
    "common name beside another name",
    "for clients",
];

fn is_trusted(case: &Json, certificates: &Certificates) -> bool {
    let options = &case["options"];
    let path = |name: &str| options[name].as_str().map(|path| certificates.path(path));
    let settings = TlsSettings {
        require_cert: options["require_cert"].as_i64().unwrap_or(2),
        ca_file: path("cacertfile").or_else(|| {
            // The recorded `ldap.conf` names a bundle with this authority.
            let is_configured = case["config"] == "ldap.conf";
            is_configured.then(|| certificates.path("{dir}/ca.crt"))
        }),
        ca_dir: path("cacertdir"),
    };
    let port = certificates.serve(case["server"].as_str().unwrap(), |_| {});
    let stream = Stream::tcp("127.0.0.1", port, None, None).unwrap();
    stream
        .start_tls(case["host"].as_str().unwrap(), &settings)
        .is_ok()
}

#[test]
fn trusts_no_server_that_php_refuses() {
    let certificates = Certificates::new();
    let mut failures = Vec::new();
    for case in recorded("ldap") {
        // They depend on the name of the machine; see the test below.
        if case["host"] == "localhost" {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        let (server, level) = name.split_once(", ").unwrap_or((name, ""));
        let is_stricter = STRICTER.contains(&server) && !matches!(level, "never" | "allow");
        let expected = case["trusted"] == true && !is_stricter;
        let actual = is_trusted(&case, &certificates);
        if actual != expected {
            failures.push(format!("{name}: {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_last_tls_cacert_of_the_configuration_counts() {
    let configuration = "# TLS_CACERT /no\nBASE dc=a\nTLS_CACERT /a.crt\ntls_cacert\t/b.crt \n";
    assert_eq!(Some("/b.crt"), super::tls_cacert(configuration).as_deref());
    assert_eq!(None, super::tls_cacert("#TLS_CACERT\t/no\n"));
}

/// `localhost by that name` and `localhost by the machine's name`.
#[cfg(target_os = "linux")]
#[test]
fn localhost_has_the_name_of_the_machine() {
    let name = super::expected_name("localhost");
    assert!(!name.is_empty());
    assert_ne!("localhost", name);
    assert_eq!("server.test", super::expected_name("server.test"));
}

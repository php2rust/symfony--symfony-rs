//! Which servers `SocketStream` trusts, against PHP's answers
//! (`tests/data/tls_trust.json`): the recorded `ssl` options with the
//! recorded kinds of certificates, and PHP's first warning in the exception.
//!
//! Upstream: none

use std::io::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailer::transport::smtp::stream::{SocketStream, Stream};
use serde_json::Value as Json;

use crate::tls_server::{Certificates, HOST, recorded};

fn option(value: &Json, certificates: &Certificates) -> Value {
    match value {
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(value) => Value::Int(value.as_i64().unwrap()),
        Json::String(value) => Value::string(certificates.path(value)),
        Json::Array(values) => Value::Array(PhpArray::list(
            values.iter().map(|value| option(value, certificates)),
        )),
        other => panic!("{other}"),
    }
}

/// Connects with the options of a case; gives the port and the error.
fn connect(case: &Json, certificates: &Certificates) -> (u16, Option<String>) {
    let port = certificates.serve(case["server"].as_str().unwrap(), |stream| {
        drop(stream.write_all(b"220 ok\r\n"));
    });
    let mut ssl = PhpArray::new();
    // The name that the recorded server has in PHP's URL.
    ssl.insert("peer_name", Value::string(HOST));
    for (name, value) in case["options"].as_object().unwrap() {
        ssl.insert(name.as_str(), option(value, certificates));
    }
    let mut options = PhpArray::new();
    options.insert("ssl", Value::Array(ssl));
    let mut stream = SocketStream::new()
        .with_host("127.0.0.1")
        .with_port(i64::from(port));
    stream.set_stream_options(options);
    let error = stream.initialize().err();
    (port, error.map(|error| error.message().to_owned()))
}

#[test]
fn trusts_the_servers_that_php_trusts() {
    let certificates = Certificates::new();
    let mut failures = Vec::new();
    for case in recorded("stream") {
        let (port, error) = connect(&case, &certificates);
        let expected = (case["trusted"] == false).then(|| {
            let warning = certificates.path(case["messages"][0].as_str().unwrap());
            let url = format!("ssl://127.0.0.1:{port}");
            format!("Connection could not be established with host \"{url}\": {warning}")
        });
        if error != expected {
            failures.push(format!("{}: {error:?}, PHP: {expected:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

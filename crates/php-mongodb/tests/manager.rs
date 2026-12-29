//! The manager without a server, and with the one of `MONGODB_URI`
//! (skipped when it is not set).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_mongodb_driver::{Bson, BulkWrite, Document, Manager, WriteConcern};

/// Nothing listens on the port 1.
const CLOSED: &str = "mongodb://127.0.0.1:1/?serverSelectionTimeoutMS=200";

fn ping(manager: &Manager) -> (&'static str, String) {
    let ping = Document::new().with("ping", 1);
    let result = manager.execute_command("admin", ping);
    result.map_or_else(
        |error| (error.class, error.message),
        |reply| panic!("a reply: {reply:?}"),
    )
}

#[test]
fn invalid_uri_is_the_error_of_the_first_command() {
    let (class, message) = ping(&Manager::new("http://localhost"));
    assert_eq!("InvalidArgumentException", class);
    assert!(message.starts_with("Failed to parse"), "{message}");
}

#[test]
fn closed_port_is_a_timeout() {
    for uri in [
        CLOSED.to_owned(),
        CLOSED.replace("127", "user:password@127"),
        CLOSED.replace("/?", "/?tls=true&"),
    ] {
        let (class, message) = ping(&Manager::new(&uri));
        assert_eq!("ConnectionTimeoutException", class, "{uri}: {message}");
        assert!(!message.contains("password"), "{message}");
    }
}

#[test]
fn uri_options() {
    let options = php_array!["serverSelectionTimeoutMS" => "a"];
    let manager = Manager::with_options("mongodb://127.0.0.1:1", options, PhpArray::new());
    assert_eq!("InvalidArgumentException", ping(&manager).0);
}

#[tokio::test]
async fn manager_waits_on_a_thread_of_an_async_runtime() {
    assert_eq!("ConnectionTimeoutException", ping(&Manager::new(CLOSED)).0);
}

#[tokio::test(flavor = "multi_thread")]
async fn operations_with_a_server() {
    let Some(uri) = std::env::var("MONGODB_URI")
        .ok()
        .filter(|uri| !uri.is_empty())
    else {
        return;
    };
    let manager = Arc::new(Manager::new(&uri));
    let name = format!("driver_{}", std::process::id());
    let namespace = format!("test.{name}");
    let mut bulk = BulkWrite::new();
    for id in 0..250 {
        bulk.insert(Document::new().with("_id", id).with("n", Bson::Int64(1)));
    }
    let result = manager.execute_bulk_write(&namespace, &bulk, WriteConcern::Majority);
    assert_eq!(250, result.unwrap().inserted);

    // More than the first batch of 101 documents.
    let find = Document::new().with("find", name.as_str());
    let documents: Result<Vec<_>, _> = manager.cursor("test", find).unwrap().collect();
    let documents = documents.unwrap();
    assert_eq!(250, documents.len());
    assert_eq!(Some(&Bson::Int64(1)), documents[249].get("n"));

    let mut again = BulkWrite::unordered();
    again.insert(Document::new().with("_id", 1));
    again.insert(Document::new().with("_id", 1000));
    let error = manager.execute_bulk_write(&namespace, &again, WriteConcern::Default);
    let error = error.unwrap_err();
    assert_eq!(("BulkWriteException", 11000), (error.class, error.code));
    assert_eq!(1, error.inserted);
    assert_eq!(0, error.write_errors[0].index);

    let one = manager.execute_query(&namespace, Document::new().with("_id", 7), Some(1), None);
    assert_eq!(1, one.unwrap().len());
    let drop = Document::new().with("drop", name.as_str());
    let reply = manager.execute_command("test", drop).unwrap();
    assert_eq!(Some(1), reply.get("ok").and_then(Bson::as_i64));
}

/// A server that wants a user name and TLS, such as
/// `mongodb://root:test@localhost:27017/?tls=true&tlsCAFile=ca.pem`.
#[test]
fn authentication_and_tls() {
    let Some(uri) = std::env::var("MONGODB_TLS_URI")
        .ok()
        .filter(|uri| !uri.is_empty())
    else {
        return;
    };
    let list = || Document::new().with("listDatabases", 1);
    let reply = Manager::new(&uri).execute_command("admin", list()).unwrap();
    assert_eq!(Some(1), reply.get("ok").and_then(Bson::as_i64));

    let options = php_array!["username" => "nobody", "password" => "wrong"];
    let manager = Manager::with_options(&uri, options, PhpArray::new());
    let error = manager.execute_command("admin", list()).unwrap_err();
    assert_eq!(("AuthenticationException", 11), (error.class, error.code));

    // The certificate of the server is not one of a known authority.
    let (address, query) = uri.split_once('?').unwrap();
    let query = query
        .split('&')
        .filter(|option| !option.starts_with("tlsCAFile="));
    let query = query.collect::<Vec<_>>().join("&");
    let unknown = format!("{address}?{query}&serverSelectionTimeoutMS=500");
    assert_eq!(
        "ConnectionTimeoutException",
        ping(&Manager::new(&unknown)).0
    );
}

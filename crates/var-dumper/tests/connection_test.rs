//! Port of Symfony\Component\VarDumper\Tests\Server\ConnectionTest.php.
//!
//! The fixture server runs in a thread of this test on a free local
//! port, not in a PHP child process on port 9913.
//!
//! Upstream: symfony/var-dumper Tests/Server/ConnectionTest.php

use std::net::TcpListener;
use std::time::Instant;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_var_dumper::VarCloner;
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
use php2rs_rustfony_var_dumper::dumper::context_provider::ContextProviderInterface;
use php2rs_rustfony_var_dumper::server::connection::Connection;

use crate::common::assert_string_matches_format;
use crate::common::dump_server::dump_through_server;

/// The anonymous provider of the test: context `['foo']`.
#[derive(Debug)]
pub struct FooProvider;

impl ContextProviderInterface for FooProvider {
    fn class(&self) -> &'static str {
        "ContextProviderInterface@anonymous"
    }

    fn get_context(&self) -> Option<PhpArray> {
        let mut context = PhpArray::new();
        context.push(Value::from("foo")).unwrap();
        Some(context)
    }
}

/// A local address where no server listens.
pub fn free_host() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    format!("tcp://{addr}")
}

#[test]
fn testDump() {
    let data = VarCloner::default().clone_var(&Value::from("foo"));
    let dumped = dump_through_server(|host| {
        let connection = Connection::new(
            host,
            vec![("foo_provider".to_owned(), Box::new(FooProvider))],
        );
        assert!(connection.write(&data));
    });
    assert_string_matches_format(
        b"(3) \"foo\"\n[\n  \"timestamp\" => %d.%d\n  \"foo_provider\" => [\n    (3) \"foo\"\n  ]\n]\n%d\n",
        dumped.as_bytes(),
    );
}

#[test]
fn testNoServer() {
    let data = VarCloner::default().clone_var(&Value::from("foo"));
    let connection = Connection::new(&free_host(), Vec::new());
    let start = Instant::now();
    assert!(!connection.write(&data));
    assert!(start.elapsed().as_secs_f64() < 4.0);
}

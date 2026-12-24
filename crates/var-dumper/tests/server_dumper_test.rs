//! Port of Symfony\Component\VarDumper\Tests\Dumper\ServerDumperTest.php.
//!
//! The PHPUnit mock of the wrapped dumper is a dumper that records the
//! data it is given.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/ServerDumperTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
use php2rs_rustfony_var_dumper::dumper::abstract_dumper::DataDumperInterface;
use php2rs_rustfony_var_dumper::dumper::server_dumper::ServerDumper;
use php2rs_rustfony_var_dumper::{Data, VarCloner};

use crate::common::assert_string_matches_format;
use crate::common::dump_server::dump_through_server;
use crate::connection_test::{FooProvider, free_host};

/// The mock: the data of each `dump()` call.
#[derive(Debug, Clone, Default)]
struct RecordingDumper(Arc<Mutex<Vec<Data>>>);

impl DataDumperInterface for RecordingDumper {
    fn dump(&mut self, data: &Data, _return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        self.0.lock().unwrap().push(data.clone());
        Ok(None)
    }
}

#[test]
fn testDumpForwardsToWrappedDumperWhenServerIsUnavailable() {
    let wrapped = RecordingDumper::default();
    let mut dumper = ServerDumper::new(&free_host(), Some(Box::new(wrapped.clone())), Vec::new());
    let data = VarCloner::default().clone_var(&Value::from("foo"));
    dumper.dump(&data, false).unwrap();
    assert_eq!(*wrapped.0.lock().unwrap(), vec![data]);
}

#[test]
fn testDump() {
    let wrapped = RecordingDumper::default();
    let data = VarCloner::default().clone_var(&Value::from("foo"));
    let dumped = dump_through_server(|host| {
        let mut dumper = ServerDumper::new(
            host,
            Some(Box::new(wrapped.clone())),
            vec![("foo_provider".to_owned(), Box::new(FooProvider))],
        );
        dumper.dump(&data, false).unwrap();
    });
    assert!(wrapped.0.lock().unwrap().is_empty());
    assert_string_matches_format(
        b"(3) \"foo\"\n[\n  \"timestamp\" => %d.%d\n  \"foo_provider\" => [\n    (3) \"foo\"\n  ]\n]\n%d",
        dumped.as_bytes(),
    );
}

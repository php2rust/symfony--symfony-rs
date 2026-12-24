//! Port of Symfony\Component\VarDumper\Tests\Dumper\FunctionsTest.php.
//!
//! `ob_start()`/`ob_end_clean()` around `dump()`: the `CliDumper` of
//! `setupVarDumper()` writes to a line callback that keeps the output,
//! which is then dropped.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/FunctionsTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use php2rs_rustfony_var_dumper::dumper::abstract_dumper::DataDumperInterface;
use php2rs_rustfony_var_dumper::functions::dump;
use php2rs_rustfony_var_dumper::var_dumper::{self, Handler};
use php2rs_rustfony_var_dumper::{CliDumper, Output, VarCloner};
use rstest::{fixture, rstest};

/// `setupVarDumper()`: a `VarCloner` and a `CliDumper('php://output')`;
/// the previous handler is put back when the test ends.
struct VarDumperSetup {
    previous: Option<Handler>,
}

impl Drop for VarDumperSetup {
    fn drop(&mut self) {
        var_dumper::set_handler(self.previous.take());
    }
}

#[fixture]
fn setup_var_dumper() -> VarDumperSetup {
    let cloner = Mutex::new(VarCloner::default());
    let output = Output::Callable(Box::new(|_line: &[u8], _depth: i64, _pad: &[u8]| {}));
    let dumper = Mutex::new(CliDumper::new(Some(output), None, 0));
    let handler: Handler = Arc::new(move |var, _label| {
        let data = cloner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_var(var);
        dumper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dump(&data, false)?;
        Ok(Value::Null)
    });
    VarDumperSetup {
        previous: var_dumper::set_handler(Some(handler)),
    }
}

#[rstest]
fn testDumpWithoutArg(setup_var_dumper: VarDumperSetup) {
    let dumped = dump(&PhpArray::new()).unwrap();
    drop(setup_var_dumper);
    assert_eq!(dumped, Value::Null);
}

#[rstest]
fn testDumpReturnsFirstArg(setup_var_dumper: VarDumperSetup) {
    let dumped = dump(&php_array!["a"]).unwrap();
    drop(setup_var_dumper);
    assert_eq!(dumped, Value::from("a"));
}

#[rstest]
fn testDumpReturnsFirstNamedArgWithoutSectionName(setup_var_dumper: VarDumperSetup) {
    let dumped = dump(&php_array!["first" => "a"]).unwrap();
    drop(setup_var_dumper);
    assert_eq!(dumped, Value::from("a"));
}

#[rstest]
fn testDumpReturnsAllArgsInArray(setup_var_dumper: VarDumperSetup) {
    let dumped = dump(&php_array!["a", "b", "c"]).unwrap();
    drop(setup_var_dumper);
    assert_eq!(dumped, Value::Array(php_array!["a", "b", "c"]));
}

#[rstest]
fn testDumpReturnsAllNamedArgsInArray(setup_var_dumper: VarDumperSetup) {
    let dumped = dump(&php_array![0 => "a", "second" => "b", "third" => "c"]).unwrap();
    drop(setup_var_dumper);
    assert_eq!(
        dumped,
        Value::Array(php_array![0 => "a", "second" => "b", "third" => "c"])
    );
}

//! `CliDumperTest::testFileLinkFormat` of symfony/var-dumper: with
//! symfony/error-handler installed, `CliDumper` links a `ClassStub` with
//! the `SYMFONY_IDE` format. It is here because symfony-var-dumper cannot
//! depend on this crate.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/CliDumperTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_error_handler::error_renderer::var_dumper::install;
use symfony_console::env::{env, set_env};
use symfony_var_dumper::caster::class_stub;
use symfony_var_dumper::reflection::register_class;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use symfony_var_dumper::{CliDumper, Data, DataDumperInterface as _};

const CLASS: &str = "Symfony\\Component\\VarDumper\\Tests\\Dumper\\CliDumperTest";

#[test]
fn testFileLinkFormat() {
    install();
    register_class(CLASS, b"/app/tests/Dumper/CliDumperTest.php", 34);
    let mut row = PhpArray::new();
    row.insert(0, class_stub::new(CLASS).to_value());
    let data = Data::new(vec![row]);

    let ide = env("SYMFONY_IDE");
    set_env("SYMFONY_IDE", Some("vscode"));
    let mut dumper = CliDumper::new(None, None, 0);
    dumper.set_colors(true);
    let dump = dumper.dump(&data, true).unwrap().unwrap_or_default();
    set_env("SYMFONY_IDE", ide.as_deref());

    assert!(
        string_matches_format(b"%svscode:%sCliDumperTest%s", dump.as_bytes()),
        "{:?}",
        String::from_utf8_lossy(dump.as_bytes())
    );
}

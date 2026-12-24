//! Port of Symfony\Component\VarDumper\Tests\Dumper\ContextualizedDumperTest.php.
//!
//! The link points at this file and the line of the `dump()` call; the
//! file is the path rustc gives (`file!()`), where PHP gives `__FILE__`.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/ContextualizedDumperTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::VarCloner;
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
use php2rs_rustfony_var_dumper::dumper::abstract_dumper::DataDumperInterface as _;
use php2rs_rustfony_var_dumper::dumper::cli_dumper::CliDumper;
use php2rs_rustfony_var_dumper::dumper::context_provider::source_context_provider::SourceContextProvider;
use php2rs_rustfony_var_dumper::dumper::contextualized_dumper::ContextualizedDumper;

#[test]
fn testContextualizedCliDumper() {
    let mut wrapped = CliDumper::new(None, None, 0);
    wrapped.set_colors(true);
    wrapped.set_file_link_format(Some("file://%f#L%l"));

    let var = "example";
    let mut dumper = ContextualizedDumper::new(
        Box::new(wrapped),
        vec![Box::new(SourceContextProvider::default())],
    );
    let data = VarCloner::default().clone_var(&Value::from(var));

    let line = line!() + 1;
    let out = dumper.dump(&data, true).unwrap().unwrap_or_default();
    let out = String::from_utf8_lossy(out.as_bytes()).into_owned();

    let href = format!("file://{}#L{line}", file!());
    assert!(
        out.contains(&format!("\x1b]8;;{href}\x1b\\^\x1b]")),
        "{out:?}"
    );
    assert!(out.contains(&format!("m{var}\x1b[")), "{out:?}");
}

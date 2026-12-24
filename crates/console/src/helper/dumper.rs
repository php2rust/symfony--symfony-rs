//! Port of Symfony\Component\Console\Helper\Dumper.php: a variable as a
//! string, for command output.
//!
//! With the `var-dumper` feature it is symfony/var-dumper's `CliDumper`
//! over a `VarCloner`, as when that class exists; without it, the native
//! fallback (`null`, `true`, `false`, a quoted string, or `print_r()`).
//! [`Dumper::native`] gives the fallback even with the feature, as
//! upstream's test does with `ClassExistsMock`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/Dumper.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::output::output::OutputInterface;

/// `Dumper`.
pub struct Dumper {
    decorated: bool,
    handler: Handler,
}

enum Handler {
    #[cfg(feature = "var-dumper")]
    VarDumper {
        dumper: Option<Box<symfony_var_dumper::dumper::cli_dumper::CliDumper>>,
        cloner: Option<Box<symfony_var_dumper::cloner::var_cloner::VarCloner>>,
    },
    Native,
}

impl std::fmt::Debug for Dumper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dumper")
            .field("decorated", &self.decorated)
            .field("native", &matches!(self.handler, Handler::Native))
            .finish()
    }
}

impl Dumper {
    /// `new Dumper($output)`.
    pub fn new(output: &dyn OutputInterface) -> Self {
        Self {
            decorated: output.is_decorated(),
            #[cfg(feature = "var-dumper")]
            handler: Handler::VarDumper {
                dumper: None,
                cloner: None,
            },
            #[cfg(not(feature = "var-dumper"))]
            handler: Handler::Native,
        }
    }

    /// `new Dumper($output, null, $cloner)`: the cloner given (with its
    /// casters) instead of a new `VarCloner`.
    #[cfg(feature = "var-dumper")]
    pub fn with_cloner(
        output: &dyn OutputInterface,
        cloner: symfony_var_dumper::cloner::var_cloner::VarCloner,
    ) -> Self {
        Self {
            decorated: output.is_decorated(),
            handler: Handler::VarDumper {
                dumper: None,
                cloner: Some(Box::new(cloner)),
            },
        }
    }

    /// `new Dumper($output)` when `CliDumper` does not exist.
    pub fn native(output: &dyn OutputInterface) -> Self {
        Self {
            decorated: output.is_decorated(),
            handler: Handler::Native,
        }
    }

    /// `$dumper($var)`.
    pub fn dump(&mut self, var: &Value) -> String {
        match &mut self.handler {
            #[cfg(feature = "var-dumper")]
            Handler::VarDumper { dumper, cloner } => {
                use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
                use symfony_var_dumper::dumper::abstract_dumper::DataDumperInterface as _;
                use symfony_var_dumper::dumper::cli_dumper::CliDumper;

                let cli_dumper = dumper.get_or_insert_with(|| {
                    Box::new(CliDumper::new(
                        None,
                        None,
                        CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_COMMA_SEPARATOR,
                    ))
                });
                cli_dumper.set_colors(self.decorated);

                let data = cloner
                    .get_or_insert_with(|| {
                        Box::new(symfony_var_dumper::cloner::var_cloner::VarCloner::new(None))
                    })
                    .clone_var(var)
                    .with_ref_handles(false);
                let dumped = cli_dumper
                    .dump(&data, true)
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                String::from_utf8_lossy(dumped.as_bytes())
                    .trim_end_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                    .to_owned()
            }
            Handler::Native => native(var),
        }
    }
}

/// The handler when `CliDumper` does not exist.
fn native(var: &Value) -> String {
    match var {
        Value::Null => "null".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::String(s) => format!("\"{}\"", s.to_string_lossy()),
        other => print_r(other, 0)
            .trim_end_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
            .to_owned(),
    }
}

/// `print_r($var, true)`, nested `level` deep.
fn print_r(var: &Value, level: usize) -> String {
    match var {
        Value::Array(array) => print_r_entries("Array", array, level),
        Value::Object(object) => print_r_entries(
            &format!("{} Object", object.class()),
            &object.properties(),
            level,
        ),
        other => other
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    }
}

/// The `Array\n(\n    [key] => value\n)\n` of `print_r()`.
fn print_r_entries(head: &str, entries: &PhpArray, level: usize) -> String {
    let indent = " ".repeat(level * 8);
    let mut out = format!("{head}\n{indent}(\n");
    for (key, value) in entries {
        let key = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let _ = writeln!(out, "{indent}    [{key}] => {}", print_r(value, level + 1));
    }
    let _ = writeln!(out, "{indent})");
    if level > 0 {
        out.push('\n');
    }
    out
}

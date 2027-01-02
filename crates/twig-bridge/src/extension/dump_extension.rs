//! Port of Symfony\Bridge\Twig\Extension\DumpExtension.php: the `dump()`
//! function, which returns the HTML dump of its arguments (or of the
//! context) in debug mode, and the `dump` tag, which sends them to
//! `VarDumper::dump()`. The tag and its node are in [`definition`];
//! compiled templates call [`dump_context`] and [`dump_value`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/DumpExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Extension trait shares token parsers (Rc)"
)]

pub mod definition;
mod interpreted;

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use php2rs_compatibility_tools::value::stream::{fopen, stream_get_contents};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::dumper::abstract_dumper::Output;
use symfony_var_dumper::dumper::html_dumper::HtmlDumper;
use symfony_var_dumper::var_dumper;
use twig::compiler::Compiler;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::interpreter::{Interpreter, Statement};
use twig::runtime::{Call, Environment, R};
use twig::template::{Context, TemplateWrapper};
use twig::token_parser::TokenParser;
use twig::util::callable_arguments::Parameter;
use twig::{Node, TwigCallable, named_functions};

pub struct DumpExtension {
    cloner: RefCell<Box<dyn ClonerInterface>>,
    dumper: RefCell<Option<HtmlDumper>>,
}

impl fmt::Debug for DumpExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DumpExtension").finish_non_exhaustive()
    }
}

impl DumpExtension {
    pub const CLASS: &str = definition::CLASS;

    /// `new DumpExtension($cloner, $dumper)`.
    #[must_use]
    pub fn new(cloner: Box<dyn ClonerInterface>, dumper: Option<HtmlDumper>) -> Self {
        Self {
            cloner: RefCell::new(cloner),
            dumper: RefCell::new(dumper),
        }
    }

    /// `dump($env, $context, ...$vars)`: null when the environment is not
    /// in debug mode; else the HTML dump of each value (`vars` is `None`
    /// for a call with only the environment and the context, which dumps
    /// the context without its templates) in the environment's charset.
    ///
    /// # Errors
    ///
    /// What the dumper or its output throws.
    pub fn dump(
        &self,
        env: &Environment,
        context: &Context,
        vars: Option<Vec<Value>>,
    ) -> Result<Option<PhpString>, Thrown> {
        if !env.is_debug() {
            return Ok(None);
        }

        let vars = vars.unwrap_or_else(|| vec![Value::Array(without_templates(context))]);

        let dump = fopen(b"php://memory", b"r+")
            .ok()
            .flatten()
            .ok_or_else(|| Thrown::new("RuntimeException", "php://memory cannot be opened.", 0))?;
        let mut dumper = self.dumper.borrow_mut();
        let dumper = dumper.get_or_insert_with(HtmlDumper::default);
        dumper.set_charset(&env.charset_string().to_string_lossy());

        for value in &vars {
            let data = self.cloner.borrow_mut().clone_var(value);
            dumper.dump_to(&data, Output::Stream(dump.clone()))?;
        }

        stream_get_contents(&dump, Some(-1), 0)
    }
}

impl Extension for DumpExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::dump_extension",
            crate::extension::dump_extension,
            [dump]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("dump", Some(&format!("{}::dump", Self::CLASS)))
                .rust(
                    "::symfony_twig_bridge::extension::dump_extension::dump",
                    vec![
                        Parameter::required("env"),
                        Parameter::required("context"),
                        Parameter::variadic("vars"),
                    ],
                )
                .safe(&["html"])
                .needs_context()
                .needs_environment()
                .variadic(),
        ]
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        definition::token_parsers()
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        definition::compile_statement(compiler, node)
    }

    fn interpret_statement(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Statement, Error> {
        interpreted::statement(interpreter, node)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The context without its templates (the macros): `!$value instanceof
/// Template`.
fn without_templates(context: &Context) -> PhpArray {
    let mut vars = PhpArray::new();
    for (key, value) in context.iter() {
        if !is_template(value) {
            vars.insert(key.clone(), value.clone());
        }
    }
    vars
}

/// `$value instanceof \Twig\Template`.
fn is_template(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            let class = object.class();
            class == TemplateWrapper::CLASS
                || class == "Twig\\Template"
                || class.starts_with("__TwigTemplate_")
        }
        _ => false,
    }
}

fn thrown(e: Thrown) -> Error {
    Error::from(e)
}

/// The `dump()` function of templates.
///
/// # Errors
///
/// What the dumper throws, and a `LogicException` when the environment's
/// `dump` extension is not this port's.
pub fn dump(call: &Call<'_>, vars: Vec<Value>) -> R {
    let extension = crate::service::extension_of::<DumpExtension>(call.env, DumpExtension::CLASS)?;
    let extension = &*extension;
    let vars = if vars.is_empty() { None } else { Some(vars) };
    let dump = extension
        .dump(call.env, call.context, vars)
        .map_err(thrown)?;
    Ok(dump.map_or(Value::Null, Value::String))
}

/// The `dump` tag without values: `VarDumper::dump()` of the context
/// without its templates.
///
/// # Errors
///
/// What the `VarDumper` handler throws.
pub fn dump_context(context: &Context) -> Result<(), Error> {
    dump_value(&Value::Array(without_templates(context)))
}

/// The `dump` tag with values: `VarDumper::dump()` of the value.
///
/// # Errors
///
/// What the `VarDumper` handler throws.
pub fn dump_value(value: &Value) -> Result<(), Error> {
    var_dumper::dump(value, None).map(|_| ()).map_err(thrown)
}

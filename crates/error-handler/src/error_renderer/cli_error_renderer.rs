//! Port of Symfony\Component\ErrorHandler\ErrorRenderer\CliErrorRenderer.php:
//! the exception flattened, with the var-dumper's CLI dump of it as its
//! text.
//!
//! The exception is dumped as PHP's exception object
//! (`symfony_var_dumper::exception_object`) with its message, code, file,
//! line, trace property and previous exceptions. Upstream's dumper picks
//! colors by looking at standard output; this one dumps without colors,
//! as the dumper does for a returned dump. In its messages,
//! `composer require` gets the name of the Symfony CLI when that runs the
//! application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorRenderer/CliErrorRenderer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_var_dumper::dumper::abstract_dumper::DataDumperInterface as _;
use symfony_var_dumper::dumper::cli_dumper::CliDumper;
use symfony_var_dumper::exception_object::ExceptionObject;

use crate::command::error_dump_command::HTTP_EXCEPTION;
use crate::error_renderer::ErrorRendererInterface;
use crate::error_renderer::html_error_renderer::composer_hint;
use crate::exception::flatten_exception::FlattenException;
use crate::throwable::Throwable;
use crate::{Error, error};

/// `CliErrorRenderer`.
#[derive(Debug, Default)]
pub struct CliErrorRenderer;

impl CliErrorRenderer {
    /// `render($exception)`.
    #[expect(
        clippy::unused_self,
        reason = "upstream's render() is an instance method"
    )]
    pub fn render(&self, exception: &Thrown) -> Result<FlattenException, Error> {
        let mut flattened =
            FlattenException::create_from_throwable(exception, None, PhpArray::new());
        flattened.set_as_string(Some(dump(exception)?));
        Ok(flattened)
    }
}

/// The CLI dump of the exception.
fn dump(exception: &Thrown) -> Result<PhpString, Error> {
    let mut cloner = VarCloner::default();
    let mut dumper = CliDumper::new(None, None, 0);
    Ok(dumper
        .dump(&cloner.clone_var(&exception_value(exception)), true)
        .map_err(|thrown| Box::new(thrown) as Error)?
        .unwrap_or_default())
}

/// `render($exception)` of any `\Throwable`: the flattened exception
/// keeps what it reads of the exception (an HTTP exception's status code
/// and headers), and the dump is that of the exception's getters.
impl ErrorRendererInterface for CliErrorRenderer {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let mut flattened =
            FlattenException::create_from_throwable(exception, None, PhpArray::new());
        flattened.set_as_string(Some(dump(&thrown_of(exception))?));
        Ok(flattened)
    }
}

/// The exception as a [`Thrown`]: its class, message, code, file, line,
/// trace and previous exceptions.
fn thrown_of(exception: &dyn Throwable) -> Thrown {
    let code = exception.code();
    let mut thrown = Thrown::new(
        exception.class(),
        exception.message(),
        match code {
            Value::Int(code) => code,
            _ => 0,
        },
    )
    .with_property("file", Value::String(exception.file()))
    .with_property("line", Value::Int(exception.line()))
    .with_property(
        "trace",
        Value::Array(PhpArray::list(
            exception.trace().into_iter().map(Value::Array),
        )),
    );
    if let Value::String(_) = code {
        thrown = thrown.with_property("code", code);
    }
    for (name, value) in exception.own_properties().iter() {
        thrown.properties.insert(name.clone(), value.clone());
    }
    thrown.previous = exception
        .previous()
        .map(|previous| Box::new(thrown_of(previous.as_ref())));
    thrown
}

/// The exception as the PHP object the dumper casts.
fn exception_value(exception: &Thrown) -> Value {
    let mut object = if error::instance_of(exception, "ErrorException") {
        ExceptionObject::error_exception("")
    } else if error::is_error(exception) {
        ExceptionObject::error("")
    } else {
        ExceptionObject::exception("")
    };
    object.message = PhpString::from(composer_hint(exception.message.as_bytes()).as_slice());
    object.code = exception.code;
    object.file = error::file(exception);
    object.line = error::line(exception);
    object.trace = error::trace(exception);
    if object.severity.is_some() {
        object.severity = Some(error::severity(exception));
    }
    object.previous = exception
        .previous
        .as_deref()
        .map_or(Value::Null, exception_value);
    Value::new_object(ThrownObject {
        class: exception.class.clone(),
        object,
        fatal_error: error::instance_of(exception, error::FATAL_ERROR)
            .then(|| error::get_error(exception)),
        thrown: exception.clone(),
    })
}

/// A thrown exception as a PHP object of its own class: the properties of
/// `\Exception` or `\Error`, and `FatalError`'s private `error`.
#[derive(Debug)]
struct ThrownObject {
    class: String,
    object: ExceptionObject,
    fatal_error: Option<PhpArray>,
    thrown: Thrown,
}

impl ThrownObject {
    /// An own property's name as `(array)` writes it: the status code and
    /// the headers of an HTTP exception are private in `HttpException`.
    fn declared_name(&self, name: &Key) -> Key {
        if self.thrown.http_status().is_some()
            && matches!(&name.bytes()[..], b"statusCode" | b"headers")
        {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            return Key::from_bytes(format!("\0{HTTP_EXCEPTION}\0{name}").as_bytes());
        }
        name.clone()
    }
}

impl PhpObject for ThrownObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = self.object.properties();
        if let Some(error) = &self.fatal_error {
            properties.insert(
                Key::from_bytes(format!("\0{}\0error", error::FATAL_ERROR).as_bytes()),
                Value::Array(error.clone()),
            );
        }
        for (name, value) in self.thrown.own_properties().iter() {
            // Already there: ErrorException's and FatalError's own.
            if !matches!(&name.bytes()[..], b"severity" | b"error") {
                properties.insert(self.declared_name(name), value.clone());
            }
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        error::instance_of(&self.thrown, class) || self.object.instance_of(class)
    }
}

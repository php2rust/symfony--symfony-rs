//! Port of Symfony\Bridge\Twig\Extension\StopwatchExtension.php: the
//! `stopwatch` tag, which times its body with the Stopwatch component.
//! The tag and its node are in [`definition`]; compiled templates call
//! [`start`] and [`stop`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/StopwatchExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Extension trait shares token parsers (Rc)"
)]

pub mod definition;
mod interpreted;

use std::any::Any;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_stopwatch::Stopwatch;
use twig::Node;
use twig::compiler::Compiler;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::{Interpreter, Statement};
use twig::runtime::Environment;
use twig::token_parser::TokenParser;

/// `final class StopwatchExtension extends AbstractExtension`.
#[derive(Debug)]
pub struct StopwatchExtension {
    stopwatch: Option<Arc<Stopwatch>>,
    enabled: bool,
}

impl StopwatchExtension {
    /// `Symfony\Bridge\Twig\Extension\StopwatchExtension`.
    pub const CLASS: &str = definition::CLASS;

    /// `new StopwatchExtension($stopwatch, $enabled)`.
    #[must_use]
    pub const fn new(stopwatch: Option<Arc<Stopwatch>>, enabled: bool) -> Self {
        Self { stopwatch, enabled }
    }

    /// `getStopwatch()`.
    #[must_use]
    pub const fn get_stopwatch(&self) -> Option<&Arc<Stopwatch>> {
        self.stopwatch.as_ref()
    }
}

impl Extension for StopwatchExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        definition::token_parsers(self.stopwatch.is_some() && self.enabled)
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

/// `$this->env->getExtension(StopwatchExtension::class)->getStopwatch()`.
fn stopwatch(env: &Environment) -> Result<Arc<Stopwatch>, Error> {
    let extension =
        crate::service::extension_of::<StopwatchExtension>(env, StopwatchExtension::CLASS)?;
    let extension = &*extension;
    extension.get_stopwatch().cloned().ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "{}::getStopwatch(): Return value must be of type Symfony\\Component\\Stopwatch\\Stopwatch, null returned",
                StopwatchExtension::CLASS
            ),
        )
    })
}

/// The event name a template gives, as the `string $name` parameter of
/// `Stopwatch::start()` and `stop()` takes it.
fn event_name(name: &Value) -> Result<String, Error> {
    crate::php::string(
        name,
        "Symfony\\Component\\Stopwatch\\Stopwatch::start",
        1,
        "name",
    )
    .map(|name| name.to_string_lossy().into_owned())
}

/// `->getStopwatch()->start($var, 'template')` of a compiled
/// `StopwatchNode`.
///
/// # Errors
///
/// A missing extension or stopwatch, and a name that is not a string.
pub fn start(env: &Environment, name: &Value) -> Result<(), Error> {
    stopwatch(env)?.start(&event_name(name)?, Some("template"));
    Ok(())
}

/// `->getStopwatch()->stop($var)` of a compiled `StopwatchNode`.
///
/// # Errors
///
/// A missing extension or stopwatch, a name that is not a string, and the
/// stopwatch's `LogicException` for an event that is not started.
pub fn stop(env: &Environment, name: &Value) -> Result<(), Error> {
    stopwatch(env)?
        .stop(&event_name(name)?)
        .map(|_| ())
        .map_err(|e| Error::logic(e.to_string()))
}

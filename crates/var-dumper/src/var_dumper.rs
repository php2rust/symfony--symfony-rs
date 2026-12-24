//! Port of Symfony\Component\VarDumper\VarDumper.php: the `dump()` handler.
//!
//! The handler is a static property in PHP; here it is kept per thread, as
//! `ExceptionCaster`'s static properties are (see
//! [`crate::caster::exception_caster`]): code that sets it (a console
//! listener, a test) and the `dump()` calls it serves run on one thread.
//!
//! `$_SERVER['VAR_DUMPER_FORMAT']` is the process environment variable, as
//! PHP's CLI copies it into `$_SERVER`. The default handler
//! (`register()`) is the CLI one: a `VarCloner` and a `CliDumper` on
//! standard output. `HtmlDumper`, `ServerDumper` and the context
//! providers are not ported, so the `html`, `server` and `tcp://` formats
//! and the `ContextualizedDumper` wrapper are not either.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper VarDumper.php

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::cloner::abstract_cloner::ClonerInterface;
use crate::dumper::abstract_dumper::DataDumperInterface;
use crate::{CliDumper, VarCloner};

/// A `dump()` handler: `static function ($var, ?string $label = null)`.
pub type Handler = Arc<dyn Fn(&Value, Option<&str>) -> Result<Value, Thrown> + Send + Sync>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// `VarDumper::dump($var, $label)`: the handler's result; the default
/// handler is registered first when none is set.
///
/// # Errors
///
/// What the handler throws.
pub fn dump(var: &Value, label: Option<&str>) -> Result<Value, Thrown> {
    let handler = HANDLER.with(|h| h.borrow().clone());
    let handler = handler.unwrap_or_else(|| {
        let handler = register();
        HANDLER.with(|h| *h.borrow_mut() = Some(handler.clone()));
        handler
    });
    handler(var, label)
}

/// `VarDumper::setHandler($callable)`: the previous handler. Nothing
/// changes while `VAR_DUMPER_FORMAT` is set.
pub fn set_handler(callable: Option<Handler>) -> Option<Handler> {
    HANDLER.with(|h| {
        let previous = h.borrow().clone();
        if std::env::var_os("VAR_DUMPER_FORMAT").is_some() {
            return previous;
        }
        *h.borrow_mut() = callable;
        previous
    })
}

/// `register()`: a `VarCloner` and a `CliDumper`; a label is added to
/// the data's context.
fn register() -> Handler {
    let cloner = Mutex::new(VarCloner::default());
    let dumper = Mutex::new(CliDumper::default());
    Arc::new(move |var, label| {
        let mut data = cloner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_var(var);
        if let Some(label) = label {
            let mut context = php_value::PhpArray::new();
            context.insert("label", Value::from(label));
            data = data.with_context(context);
        }
        dumper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dump(&data, false)?;
        Ok(Value::Null)
    })
}

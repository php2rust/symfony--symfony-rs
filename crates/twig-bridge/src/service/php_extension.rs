//! An application's own extension class, a PHP object with
//! `getFunctions()`, `getFilters()`, `getTests()` and `getGlobals()`, as an
//! extension of an environment.
//!
//! Tags, node visitors and operators are code of the compiler, so an
//! extension that has some is refused. A template that is read at run time
//! calls the functions, filters and tests of the extension. A template that
//! a build compiles needs the same declarations there
//! (`TwigCallable::by_name()`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::TwigCallable;
use twig::extension::Extension;

use super::callable_object::{CallableKind, CallableObject};

const EXTENSION_INTERFACE: &str = "Twig\\Extension\\ExtensionInterface";
const GLOBALS_INTERFACE: &str = "Twig\\Extension\\GlobalsInterface";

/// The methods that give code of the compiler.
const COMPILER_METHODS: [&str; 4] = [
    "getTokenParsers",
    "getNodeVisitors",
    "getOperators",
    "getExpressionParsers",
];

/// Whether `value` is an object of a class that implements
/// `ExtensionInterface`.
pub(super) fn is_extension(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(EXTENSION_INTERFACE))
}

/// What an extension object gave to one environment.
pub(super) struct PhpExtension {
    class: String,
    functions: Vec<TwigCallable>,
    filters: Vec<TwigCallable>,
    tests: Vec<TwigCallable>,
    globals: PhpArray,
}

/// The array that a method gives; empty when the class has no such method,
/// as `AbstractExtension` does.
fn array(extension: &Value, method: &str) -> Result<PhpArray, twig::Error> {
    let answer = extension
        .as_object()
        .and_then(|object| object.call_method(method, &[]));
    match answer.transpose().map_err(twig::Error::from)? {
        Some(Value::Array(array)) => Ok(array),
        _ => Ok(PhpArray::new()),
    }
}

fn callables(
    extension: &Value,
    method: &str,
    kind: CallableKind,
) -> Result<Vec<TwigCallable>, twig::Error> {
    let given = array(extension, method)?;
    let callable = |value: &Value| {
        let callable = CallableObject::of(kind, value).ok_or_else(|| {
            twig::Error::logic(format!(
                "{}::{method}() gave \"{}\" in the place of a \"{}\".",
                extension.debug_type(),
                value.debug_type(),
                kind.class()
            ))
        })?;
        callable.twig_callable(extension)
    };
    given.values().map(callable).collect()
}

impl PhpExtension {
    /// Asks `extension` for its functions, filters, tests and globals.
    pub(super) fn new(extension: &Value) -> Result<Self, twig::Error> {
        let class = extension.debug_type();
        for method in COMPILER_METHODS {
            let given = array(extension, method)?;
            if given.values().any(Value::is_truthy) {
                return Err(twig::Error::logic(format!(
                    "{class}::{method}() gives code of the compiler, which has no Rust counterpart."
                )));
            }
        }
        let has_globals = extension
            .as_object()
            .is_some_and(|object| object.instance_of(GLOBALS_INTERFACE));
        Ok(Self {
            functions: callables(extension, "getFunctions", CallableKind::Function)?,
            filters: callables(extension, "getFilters", CallableKind::Filter)?,
            tests: callables(extension, "getTests", CallableKind::Test)?,
            globals: if has_globals {
                array(extension, "getGlobals")?
            } else {
                PhpArray::new()
            },
            class,
        })
    }
}

impl Extension for PhpExtension {
    fn name(&self) -> &str {
        &self.class
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.functions.clone()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        self.filters.clone()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        self.tests.clone()
    }

    fn globals(&self) -> PhpArray {
        self.globals.clone()
    }
}

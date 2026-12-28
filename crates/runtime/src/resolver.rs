//! Port of Symfony\Component\Runtime\Resolver\ClosureResolver.php and
//! DebugClosureResolver.php: the callable, and its arguments computed
//! when `resolve()` is called; in debug mode the callable must return an
//! object or `null`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Resolver/ClosureResolver.php Resolver/DebugClosureResolver.php

use php2rs_compatibility_tools::value::Value;

use crate::runtime_interface::{
    AppCallable, Argument, ResolverInterface, Returned, Throwable, get_debug_type, throwable,
};

/// What computes the arguments.
pub type ArgumentsFn = dyn Fn() -> Result<Vec<Argument>, Throwable>;

/// `ClosureResolver`.
pub struct ClosureResolver {
    closure: AppCallable,
    arguments: Box<ArgumentsFn>,
}

impl ClosureResolver {
    /// `new ClosureResolver($closure, $arguments)`.
    pub fn new(
        closure: AppCallable,
        arguments: impl Fn() -> Result<Vec<Argument>, Throwable> + 'static,
    ) -> Self {
        Self {
            closure,
            arguments: Box::new(arguments),
        }
    }
}

impl ResolverInterface for ClosureResolver {
    fn resolve(&self) -> Result<(AppCallable, Vec<Argument>), Throwable> {
        Ok((self.closure.clone(), (self.arguments)()?))
    }
}

/// `DebugClosureResolver`.
pub struct DebugClosureResolver(ClosureResolver);

impl DebugClosureResolver {
    /// `new DebugClosureResolver($closure, $arguments)`.
    pub fn new(
        closure: AppCallable,
        arguments: impl Fn() -> Result<Vec<Argument>, Throwable> + 'static,
    ) -> Self {
        Self(ClosureResolver::new(closure, arguments))
    }
}

impl ResolverInterface for DebugClosureResolver {
    fn resolve(&self) -> Result<(AppCallable, Vec<Argument>), Throwable> {
        let (closure, arguments) = self.0.resolve()?;
        let inner = closure.clone();
        let checked = closure.with_call(move |arguments| match inner.call(arguments)? {
            returned @ (Returned::Application(_) | Returned::Value(Value::Null | Value::Object(_))) => {
                Ok(returned)
            }
            Returned::Value(other) => Err(throwable(
                "TypeError",
                format!(
                    "Unexpected value of type \"{}\" returned, \"object\" expected from \"{}\" on line \"{}\".",
                    get_debug_type(&other),
                    inner.file,
                    inner.line
                ),
            )),
        });
        Ok((checked, arguments))
    }
}

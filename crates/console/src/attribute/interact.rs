//! Port of Symfony\Component\Console\Attribute\Interact.php and
//! Attribute\InteractiveAttributeInterface.php: `#[Interact]` marks a
//! method of an invokable command (or of a `#[MapInput]` class) that runs
//! before the command when it runs interactively; its parameters are
//! resolved as the command's are.
//!
//! PHP reflects the class's methods. Here a class declares them
//! ([`ClassMethod`]: the method as a [`Function`], its visibility, whether
//! it is static and whether it has `#[Interact]`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Interact.php Attribute/InteractiveAttributeInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::attribute::ask::Ask;
use crate::attribute::ask_choice::AskChoice;
use crate::command::invokable_command::Function;
use crate::exception::{ConsoleError, Result};

/// A method of a class, as `\ReflectionMethod` reports it.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "what reflection reports of the method"
)]
pub struct ClassMethod {
    /// The method: its name, class, parameters and code.
    pub function: Arc<Function>,
    /// `isPublic()`.
    pub public: bool,
    /// `isStatic()`.
    pub is_static: bool,
    /// Whether it has `#[Interact]`.
    pub interact: bool,
}

impl ClassMethod {
    /// A public, non-static method without `#[Interact]`.
    pub fn new(function: Function) -> Self {
        Self {
            function: Arc::new(function),
            public: true,
            is_static: false,
            interact: false,
        }
    }

    /// A public, non-static method with `#[Interact]`.
    pub fn interact(function: Function) -> Self {
        Self {
            interact: true,
            ..Self::new(function)
        }
    }
}

/// `#[Interact]`.
#[derive(Debug, Clone)]
pub struct Interact {
    method: Arc<Function>,
}

impl Interact {
    /// `Interact::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\Interact";

    /// `Interact::tryFrom($method)`: the attribute on the method, or
    /// `None`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a method that is not public, is static or is
    /// `__invoke()`.
    pub fn try_from(method: &ClassMethod) -> Result<Option<Self>> {
        if !method.interact {
            return Ok(None);
        }

        let function = &method.function;
        let class = function.source.class.as_deref().unwrap_or_default();

        if !method.public || method.is_static {
            return Err(ConsoleError::Logic(format!(
                "The interactive method \"{class}::{}()\" must be public and non-static.",
                function.source.name
            )));
        }

        if function.source.name.eq_ignore_ascii_case("__invoke") {
            return Err(ConsoleError::Logic(format!(
                "The \"{class}::__invoke()\" method cannot be used as an interactive method."
            )));
        }

        Ok(Some(Self {
            method: Arc::clone(function),
        }))
    }

    /// `getFunction($instance)`: the method bound to `$instance`.
    pub fn get_function(&self, instance: Option<&Value>) -> Function {
        let function = (*self.method).clone();
        match instance {
            Some(instance) => function.bound_to(instance.clone()),
            None => function,
        }
    }
}

/// `InteractiveAttributeInterface`: `#[Ask]`, `#[AskChoice]` or
/// `#[Interact]`.
#[derive(Debug, Clone)]
pub enum InteractiveAttribute {
    /// `#[Ask]`.
    Ask(Ask),
    /// `#[AskChoice]`.
    AskChoice(AskChoice),
    /// `#[Interact]`.
    Interact(Interact),
}

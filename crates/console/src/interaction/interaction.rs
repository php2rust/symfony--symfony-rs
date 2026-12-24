//! Port of Symfony\Component\Console\Interaction\Interaction.php: one
//! interactive attribute of an invokable command and the object it runs
//! on (the command's callable object, or a `#[MapInput]` whose object is
//! made from the input and written back to it).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Interaction/Interaction.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::attribute::interact::InteractiveAttribute;
use crate::attribute::map_input::MapInput;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::command::command::Command;
use crate::command::invokable_command::{Arg, Function, Invocation, InvokableCommand};
use crate::exception::Result;
use crate::input::input::Input;
use crate::output::output::OutputInterface;

/// `$owner`: what the attribute's function runs on.
#[derive(Debug, Clone)]
pub enum Owner {
    /// The object of the command's callable (`getClosureThis()`), if it is
    /// a PHP value.
    Invokable(Option<Value>),
    /// A `#[MapInput]`.
    MapInput(Arc<MapInput>),
}

/// `Interaction`.
#[derive(Debug, Clone)]
pub struct Interaction {
    owner: Owner,
    attribute: InteractiveAttribute,
}

impl Interaction {
    /// `new Interaction($owner, $attribute)`.
    pub fn new(owner: Owner, attribute: InteractiveAttribute) -> Self {
        Self { owner, attribute }
    }

    /// `interact($input, $output, $parameterResolver)`: the parameters of
    /// an `#[Interact]` method are resolved by `invokable` as the
    /// command's are.
    ///
    /// # Errors
    ///
    /// What the attribute's function throws, what resolving its
    /// parameters throws.
    pub fn interact(
        &self,
        invokable: &InvokableCommand,
        command: &Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if let Owner::MapInput(owner) = &self.owner {
            let instance = owner.create_instance(input)?;
            self.invoke(invokable, command, Some(&instance), input, output)?;
            return owner.set_value(input, &instance);
        }

        let Owner::Invokable(this) = &self.owner else {
            return Ok(());
        };
        let Some((function, args)) =
            self.invoke(invokable, command, this.as_ref(), input, output)?
        else {
            return Ok(());
        };
        for (parameter, arg) in function.parameters.iter().zip(&args) {
            if let Arg::Value(value @ Value::Object(_)) = arg
                && let Some(spec) =
                    MapInput::try_from(&ReflectionMember::new(parameter, &function.source))?
            {
                spec.set_value(input, value)?;
            }
        }
        Ok(())
    }

    /// `$function->invoke(...)` of the attribute's function bound to
    /// `this`; for `#[Interact]`, the function and its arguments.
    fn invoke(
        &self,
        invokable: &InvokableCommand,
        command: &Command,
        this: Option<&Value>,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<Option<(Function, Vec<Arg>)>> {
        match &self.attribute {
            InteractiveAttribute::Ask(ask) => ask.interact(this, input, output).map(|()| None),
            InteractiveAttribute::AskChoice(ask) => {
                ask.interact(this, input, output).map(|()| None)
            }
            InteractiveAttribute::Interact(interact) => {
                let function = interact.get_function(this);
                let arguments = invokable.get_parameters(&function, command, input)?;
                let mut invocation = Invocation {
                    input,
                    output,
                    command,
                    application: command.get_application().cloned(),
                    this: this.cloned(),
                    arguments: arguments.clone(),
                };
                function.call(&mut invocation)?;
                Ok(Some((function, arguments)))
            }
        }
    }
}

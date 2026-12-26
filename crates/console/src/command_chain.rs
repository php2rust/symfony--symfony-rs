//! Port of Symfony\Component\Console\CommandChain.php: the commands
//! resolved for the current invocation, from the root to the leaf, with
//! the input bound at each level.
//!
//! Implicit tree levels have no registered command and do not appear,
//! except when the invocation ends on one: the running command is always
//! the last level.
//!
//! PHP's levels hold the command and input objects. A Rust command is
//! locked while it runs, so a level also keeps what [`CommandChain`]
//! compares (the command's name and the object of its code) as they were
//! when the level was made, and the running command's input is a copy the
//! command refreshes once it is bound and validated.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console CommandChain.php

use php2rs_compatibility_tools::value::{PhpObject, Value};

use crate::application::SharedCommand;
use crate::command::command::{Code, Command};
use crate::input::input::Input;

/// The object behind the code of a command, which a container wraps in a
/// closure (`getInvokable()`).
#[derive(Debug, Clone)]
enum Invokable {
    Object(Value),
    /// Its class, when the object is not a PHP value.
    Class(String),
}

impl Invokable {
    fn of(command: &Command) -> Option<Self> {
        match command.get_code()? {
            Code::Closure(_) => None,
            Code::Method(method) => Some(Self::Class(method.class.clone())),
            Code::Function(function) => match &function.source.this {
                Some(this @ Value::Object(_)) => Some(Self::Object(this.clone())),
                _ => function.source.this_class.clone().map(Self::Class),
            },
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        match self {
            Self::Object(Value::Object(object)) => object.instance_of(class),
            Self::Object(_) => false,
            Self::Class(name) => name.eq_ignore_ascii_case(class.trim_start_matches('\\')),
        }
    }
}

/// One level: a command and the input bound at it.
#[derive(Debug, Clone)]
struct Level {
    command: SharedCommand,
    name: Option<String>,
    invokable: Option<Invokable>,
    input: Input,
}

/// `CommandChain`.
#[derive(Debug, Clone, Default)]
pub struct CommandChain {
    levels: Vec<Level>,
}

impl CommandChain {
    /// `CommandChain::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\CommandChain";

    /// `new CommandChain($levels)`.
    pub fn new(levels: Vec<(SharedCommand, Input)>) -> Self {
        Self {
            levels: levels
                .into_iter()
                .map(|(command, input)| {
                    let locked = command.try_lock();
                    let invokable = locked.as_deref().and_then(Invokable::of);
                    drop(locked);
                    Level {
                        name: command.name(),
                        invokable,
                        command,
                        input,
                    }
                })
                .collect(),
        }
    }

    /// `new CommandChain([[$command, $input]])` of a command that runs,
    /// and so is locked: `running` is the command itself.
    pub(crate) fn of_running(command: SharedCommand, running: &Command, input: Input) -> Self {
        Self {
            levels: vec![Level {
                name: running.get_name().map(str::to_owned),
                invokable: Invokable::of(running),
                command,
                input,
            }],
        }
    }

    /// `getCommands()`.
    pub fn get_commands(&self) -> Vec<SharedCommand> {
        self.levels.iter().map(|l| l.command.clone()).collect()
    }

    /// `getInputs()`.
    pub fn get_inputs(&self) -> Vec<&Input> {
        self.levels.iter().map(|l| &l.input).collect()
    }

    /// `getInput($commandNameOrClass)`: the input bound at the level named
    /// by a command name, or by the class of the command or of its
    /// invokable code.
    ///
    /// The input of an ancestor level holds the options bound at that
    /// level; the running command has the input it was given, arguments
    /// included.
    pub fn get_input(&self, command_name_or_class: &str) -> Option<&Input> {
        Some(&self.get_level(command_name_or_class)?.input)
    }

    /// `getCommand($commandNameOrClass)`: the command of the level named by
    /// a command name, or by the class of the command or of its invokable
    /// code.
    pub fn get_command(&self, command_name_or_class: &str) -> Option<SharedCommand> {
        Some(self.get_level(command_name_or_class)?.command.clone())
    }

    fn get_level(&self, command_name_or_class: &str) -> Option<&Level> {
        self.levels.iter().rev().find(|level| {
            level.name.as_deref() == Some(command_name_or_class)
                || level.command.instance_of(command_name_or_class)
                || level
                    .invokable
                    .as_ref()
                    .is_some_and(|invokable| invokable.instance_of(command_name_or_class))
        })
    }

    /// Whether the chain ends on `command`.
    pub(crate) fn ends_on(&self, command: &SharedCommand) -> bool {
        self.levels
            .last()
            .is_some_and(|level| level.command.ptr_eq(command))
    }

    /// The input of the running command, once it changed: PHP's chain
    /// holds the object itself.
    pub(crate) fn set_running_input(&mut self, input: &Input) {
        if let Some(level) = self.levels.last_mut() {
            level.input = input.clone();
        }
    }
}

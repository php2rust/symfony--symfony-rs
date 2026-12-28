//! Port of Symfony\Component\Console\Command\Command.php, with the parts
//! of InvokableCommand.php a plain callable uses.
//!
//! PHP's subclass is a `CommandHandler`: the methods a subclass overrides
//! (`configure()`, `execute()`, `interact()`, `initialize()`,
//! `isEnabled()`, `complete()`), its class name and its `#[AsCommand]`
//! attribute, stated as a value instead of reflected. A handler method
//! receives the `Command` as PHP's `$this`.
//!
//! A callable (`new Command($name, $code)`, `setCode()`) is a `Code`: a
//! closure, an object's method with the attributes found on it and its
//! class, or a declared callable whose parameters are resolved
//! (`Code::Function`, see `invokable_command`); a subclass with
//! `__invoke()` and without its own `execute()` runs its `__invoke()`
//! ([`CommandHandler::invoke`]). Signals: a subclass overrides
//! `getSubscribedSignals()` and `handleSignal()` through
//! [`CommandHandler::signalable`]; a callable on an object that
//! implements `SignalableCommandInterface` (and is not a command) answers
//! for the plain command. PHP binds an unbound closure to the command
//! (`$this`); a Rust closure captures what it uses instead.
//!
//! The process title is kept (`get_process_title()`) but the process is
//! not renamed: PHP's `cli_set_process_title()` has no safe Rust
//! equivalent.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/Command.php Command/InvokableCommand.php

use std::sync::Arc;

use crate::application::{Application, ApplicationHandle, SharedCommand, SharedInner};
use crate::attribute::as_command::AsCommand;
use crate::command::invokable_command::{Function, InvokableCommand};
use crate::command::signalable_command_interface::SignalableCommandInterface;
use crate::completion::completion_input::{
    CompletionInput, TYPE_ARGUMENT_VALUE, TYPE_OPTION_VALUE,
};
use crate::completion::suggestion::CompletionSuggestions;
use crate::descriptor::descriptor::{Describable, DescribeOptions};
use crate::env::server;
use crate::exception::{ConsoleError, Result};
use crate::helper::command_invocation::{self, Invoked};
use crate::helper::descriptor_helper::DescriptorHelper;
use crate::helper::formatter_helper::FormatterHelper;
use crate::helper::helper_set::{HelperInterface, HelperSet};
use crate::input::SuggestedValues;
use crate::input::input::Input;
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::{InputDefinition, Item};
use crate::input::input_option::{InputOption, Shortcut};
use crate::output::output::{BufferedOutput, OUTPUT_RAW, OutputInterface};

pub const SUCCESS: i64 = 0;
pub const FAILURE: i64 = 1;
pub const INVALID: i64 = 2;

/// `Command::class`.
pub const COMMAND_CLASS: &str = "Symfony\\Component\\Console\\Command\\Command";
const AS_COMMAND_CLASS: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";

/// A callable taking the input and the output and returning the exit code.
pub type CodeFn = Arc<dyn Fn(&mut Input, &mut dyn OutputInterface) -> Result<i64> + Send + Sync>;

/// A method of an object given as a command's code: `$object` (its
/// `__invoke()`) or `$object->method(...)`.
#[derive(Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "field names mirror upstream's names"
)]
pub struct Method {
    /// The object's class.
    pub class: String,
    /// The method's name; `__invoke` for an invokable object.
    pub method: String,
    /// `#[AsCommand]` on the class.
    pub class_attribute: Option<AsCommand>,
    /// `#[AsCommand]` on the method.
    pub method_attribute: Option<AsCommand>,
    pub call: CodeFn,
}

/// `callable $code`.
#[derive(Clone)]
pub enum Code {
    /// A closure (`function (...) {}`, `fn (...) =>`, static or not).
    Closure(CodeFn),
    /// A method of an object.
    Method(Box<Method>),
    /// A declared callable whose parameters are resolved
    /// (`InvokableCommand`).
    Function(Arc<Function>),
}

impl From<Function> for Code {
    fn from(function: Function) -> Self {
        Self::Function(Arc::new(function))
    }
}

impl From<Method> for Code {
    fn from(method: Method) -> Self {
        Self::Method(Box::new(method))
    }
}

impl Code {
    pub fn closure(
        f: impl Fn(&mut Input, &mut dyn OutputInterface) -> Result<i64> + Send + Sync + 'static,
    ) -> Self {
        Self::Closure(Arc::new(f))
    }

    fn call(&self) -> Option<&CodeFn> {
        match self {
            Self::Closure(f) => Some(f),
            Self::Method(m) => Some(&m.call),
            Self::Function(_) => None,
        }
    }
}

/// What turns a PHP callable value (a container's `\Closure`) into a
/// command's [`Code`], or `None` for a value it does not know.
pub type CodeResolver = fn(&php2rs_compatibility_tools::value::Value) -> Option<Code>;

static CODE_RESOLVERS: std::sync::Mutex<Vec<CodeResolver>> = std::sync::Mutex::new(Vec::new());

/// Registers `resolver`, which `setCode()` called by a container asks for
/// the code of a callable value; a resolver registered again is kept
/// once.
pub fn register_code_resolver(resolver: CodeResolver) {
    let mut resolvers = CODE_RESOLVERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !resolvers.iter().any(|r| std::ptr::fn_addr_eq(*r, resolver)) {
        resolvers.push(resolver);
    }
}

/// The code of a callable value, from the registered resolvers.
pub fn code_of(callable: &php2rs_compatibility_tools::value::Value) -> Option<Code> {
    let resolvers = CODE_RESOLVERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    resolvers.iter().find_map(|resolve| resolve(callable))
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closure(_) => f.write_str("Closure"),
            Self::Method(m) => write!(f, "{}::{}()", m.class, m.method),
            Self::Function(function) => match &function.source.class {
                Some(class) => write!(f, "{class}::{}()", function.source.name),
                None => write!(f, "{}()", function.source.name),
            },
        }
    }
}

/// The methods a subclass of Command overrides.
pub trait CommandHandler: std::any::Any + Send {
    /// `static::class`.
    fn class(&self) -> &str {
        COMMAND_CLASS
    }

    /// `#[AsCommand]` on the class.
    fn attribute(&self) -> Option<AsCommand> {
        None
    }

    /// What the subclass's constructor does before `parent::__construct()`.
    fn before_construct(&mut self, _command: &mut Command) -> Result<()> {
        Ok(())
    }

    /// `configure()`.
    fn configure(&mut self, _command: &mut Command) -> Result<()> {
        Ok(())
    }

    /// Told of `setApplication($application)`, for what the subclass
    /// keeps that reads `$this->getApplication()` later (a suggestion
    /// closure).
    fn set_application(&mut self, _application: Option<&ApplicationHandle>) {}

    /// Whether the command's options win over the application's ones with
    /// the same name or shortcut (`CompleteCommand` overrides
    /// `mergeApplicationDefinition()` for it), instead of an exception.
    fn keeps_own_options(&self) -> bool {
        false
    }

    /// The subclass's `__invoke()`, as a declared method; `None` when it
    /// has none.
    fn invoke(&self) -> Option<Function> {
        None
    }

    /// Whether the subclass overrides `execute()`, which then has priority
    /// over its `__invoke()`.
    fn overrides_execute(&self) -> bool {
        false
    }

    /// `isEnabled()`.
    fn is_enabled(&self, _command: &Command) -> bool {
        true
    }

    /// The subclass's `getSubscribedSignals()` and `handleSignal()`, when
    /// it overrides them; `None` keeps the parent's, which ask the code.
    /// The application keeps this object while the command runs (it
    /// calls it from a signal handler), so it shares the state it changes
    /// with the handler.
    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        None
    }

    /// The object's properties that code holding the command reaches
    /// while it runs (a listener's `$event->getCommand()->signaled =
    /// true`): PHP objects are shared, a running Rust command is
    /// borrowed. [`SharedCommand::properties`] gives them.
    ///
    /// [`SharedCommand::properties`]: crate::application::SharedCommand::properties
    fn properties(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        None
    }

    /// `initialize($input, $output)`.
    fn initialize(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<()> {
        Ok(())
    }

    /// `interact($input, $output)`.
    fn interact(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<()> {
        Ok(())
    }

    /// `run($input, $output)` when the subclass overrides it; `None`
    /// runs the parent's. An override calls the parent's through
    /// [`Command::parent_run`] with itself as the handler.
    fn run(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Option<Result<i64>> {
        None
    }

    /// `execute($input, $output)`.
    fn execute(
        &mut self,
        command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        command.list_sub_commands(output)
    }

    /// `complete($input, $suggestions)`.
    fn complete(
        &mut self,
        command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        command.complete_from_definition(input, suggestions)
    }
}

/// `new Command()` itself: no method overridden.
#[derive(Debug, Default, Clone, Copy)]
pub struct BaseCommand;

impl CommandHandler for BaseCommand {}

/// `Command`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct Command {
    handler: Option<Box<dyn CommandHandler>>,
    application: Option<ApplicationHandle>,
    name: Option<String>,
    process_title: Option<String>,
    aliases: Vec<String>,
    /// Shared with what the application reads while the command runs.
    definition: Arc<InputDefinition>,
    hidden: bool,
    help: String,
    description: String,
    full_definition: Option<InputDefinition>,
    ignore_validation_errors: bool,
    /// [`CommandHandler::keeps_own_options`]: the handler is away while the
    /// command runs.
    keeps_own_options: bool,
    code: Option<Code>,
    synopsis_short: Option<String>,
    synopsis_long: Option<String>,
    usages: Vec<String>,
    helper_set: Option<Arc<HelperSet>>,
    /// What configuring the definition from the code threw.
    code_error: Option<ConsoleError>,
    /// The `SharedCommand` this command is in.
    shared: Option<std::sync::Weak<SharedInner>>,
}

/// What [`Command::detach_application`] took off with the application.
pub(crate) struct Detached {
    helper_set: Option<Arc<HelperSet>>,
    full_definition: Option<InputDefinition>,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command")
            .field("class", &self.class())
            .field("name", &self.name)
            .field("aliases", &self.aliases)
            .finish_non_exhaustive()
    }
}

impl Command {
    /// `new Command($name, $code)`.
    pub fn new(name: Option<&str>, code: Option<Code>) -> Result<Self> {
        Self::construct(Box::new(BaseCommand), name, code)
    }

    /// `new MyCommand($name)` for a subclass: its constructor calls
    /// `parent::__construct($name)`.
    pub fn with_handler(
        handler: impl CommandHandler + 'static,
        name: Option<&str>,
    ) -> Result<Self> {
        Self::construct(Box::new(handler), name, None)
    }

    fn construct(
        handler: Box<dyn CommandHandler>,
        name: Option<&str>,
        code: Option<Code>,
    ) -> Result<Self> {
        let mut command = Self {
            keeps_own_options: handler.keeps_own_options(),
            handler: Some(handler),
            application: None,
            name: None,
            process_title: None,
            aliases: Vec::new(),
            definition: Arc::default(),
            hidden: false,
            help: String::new(),
            description: String::new(),
            full_definition: None,
            ignore_validation_errors: false,
            code: None,
            synopsis_short: None,
            synopsis_long: None,
            usages: Vec::new(),
            helper_set: None,
            code_error: None,
            shared: None,
        };
        command.with_handler_mut(CommandHandler::before_construct)?;

        let attribute = command.get_command_attribute(code.as_ref())?;

        if let Some(code) = code {
            command.set_code(code);
        }

        let mut name = name
            .map(str::to_owned)
            .or_else(|| attribute.as_ref().map(|a| a.name.clone()));
        if let Some(full) = name.clone() {
            let mut aliases: std::collections::VecDeque<String> =
                full.split('|').map(str::to_owned).collect();
            name = aliases.pop_front();
            if name.as_deref() == Some("") {
                command.set_hidden(true);
                name = aliases.pop_front();
            }
            // we must not overwrite existing aliases, combine new ones with existing ones
            let mut combined: Vec<String> = Vec::new();
            for alias in command.aliases.iter().cloned().chain(aliases) {
                if !combined.contains(&alias) {
                    combined.push(alias);
                }
            }
            command.set_aliases(combined)?;
        }

        if let Some(name) = name {
            command.set_name(&name)?;
        }

        if command.description.is_empty() {
            let description = attribute
                .as_ref()
                .and_then(|a| a.description.clone())
                .unwrap_or_default();
            command.set_description(&description);
        }

        if command.help.is_empty() {
            let help = attribute
                .as_ref()
                .and_then(|a| a.help.clone())
                .unwrap_or_default();
            command.set_help(&help);
        }

        let attribute = attribute.unwrap_or_default();
        for usage in &attribute.usages {
            command.add_usage(usage);
        }
        let attribute_options = attribute.options;

        // Upstream sets the code before configure() and configures the
        // definition from it when it is still empty after: set_code()
        // configures at once, so it comes after configure() here (a code
        // that configure() sets wins in both).
        let invoke = command
            .handler
            .as_ref()
            .filter(|handler| !handler.overrides_execute())
            .and_then(|handler| handler.invoke());

        command.with_handler_mut(CommandHandler::configure)?;

        if command.code.is_none()
            && let Some(mut invoke) = invoke
        {
            // the class of `__invoke()` is the handler's
            if invoke.class_attribute.is_none() && invoke.method_attribute.is_none() {
                invoke.class_attribute = command.handler.as_ref().and_then(|h| h.attribute());
            }
            command.set_code(Code::Function(Arc::new(invoke)));
        }

        if command.code.is_none() {
            // the options listed in the attribute come last, after configure(), which a command with code gets from InvokableCommand
            for option in attribute_options {
                Arc::make_mut(&mut command.definition).add_option(option)?;
            }
        }
        Ok(command)
    }

    /// Calls the handler with the command as `$this`. A handler calling
    /// back into its own command's handler methods finds none.
    fn with_handler_mut<R>(
        &mut self,
        f: impl FnOnce(&mut dyn CommandHandler, &mut Self) -> Result<R>,
    ) -> Result<R> {
        let mut handler = self.handler.take().unwrap_or_else(|| Box::new(BaseCommand));
        let result = f(handler.as_mut(), self);
        self.handler = Some(handler);
        result
    }

    /// Tells the command the [`SharedCommand`] that holds it.
    pub(crate) fn set_shared(&mut self, shared: std::sync::Weak<SharedInner>) {
        self.shared = Some(shared);
    }

    /// The [`SharedCommand`] that holds the command, if one does.
    pub(crate) fn shared(&self) -> Option<SharedCommand> {
        self.shared.as_ref().and_then(SharedCommand::upgrade)
    }

    /// `static::class`, as `get_debug_type($command)` names it.
    pub fn class(&self) -> &str {
        self.handler.as_ref().map_or(COMMAND_CLASS, |h| h.class())
    }

    /// Replaces the subclass's methods (a command moved into another
    /// command's place while it runs).
    pub(crate) fn set_handler(&mut self, handler: Box<dyn CommandHandler>) {
        self.handler = Some(handler);
    }

    /// Takes the subclass's methods out.
    pub(crate) fn take_handler(&mut self) -> Option<Box<dyn CommandHandler>> {
        self.handler.take()
    }

    /// The handler as its concrete type, to reach a subclass's own state.
    pub fn handler<T: CommandHandler + 'static>(&self) -> Option<&T> {
        let handler: &dyn CommandHandler = self.handler.as_deref()?;
        (handler as &dyn std::any::Any).downcast_ref()
    }

    /// The handler as its concrete type, to change a subclass's own state.
    pub fn handler_mut<T: CommandHandler + 'static>(&mut self) -> Option<&mut T> {
        let handler: &mut dyn CommandHandler = self.handler.as_deref_mut()?;
        (handler as &mut dyn std::any::Any).downcast_mut()
    }

    /// `ignoreValidationErrors()`.
    pub fn ignore_validation_errors(&mut self) {
        self.ignore_validation_errors = true;
    }

    /// Whether `ignoreValidationErrors()` was called (PHP's
    /// `$ignoreValidationErrors`).
    pub fn ignores_validation_errors(&self) -> bool {
        self.ignore_validation_errors
    }

    /// `setApplication($application)`.
    pub fn set_application(&mut self, application: Option<ApplicationHandle>) {
        match &application {
            Some(app) => self.set_helper_set(app.get_helper_set()),
            None => self.helper_set = None,
        }
        if let Some(handler) = self.handler.as_mut() {
            handler.set_application(application.as_ref());
        }
        self.application = application;
        self.full_definition = None;
    }

    /// Takes the command off `application`, if it is on it, to see who
    /// else holds that: [`Self::attach_application`] puts it back.
    pub(crate) fn detach_application(
        &mut self,
        application: &ApplicationHandle,
    ) -> Option<Detached> {
        self.application.take_if(|a| a.ptr_eq(application))?;
        if let Some(handler) = self.handler.as_mut() {
            handler.set_application(None);
        }
        Some(Detached {
            helper_set: self.helper_set.take(),
            full_definition: self.full_definition.take(),
        })
    }

    /// Undoes [`Self::detach_application`].
    pub(crate) fn attach_application(
        &mut self,
        application: &ApplicationHandle,
        detached: Detached,
    ) {
        if let Some(handler) = self.handler.as_mut() {
            handler.set_application(Some(application));
        }
        self.application = Some(application.clone());
        self.helper_set = detached.helper_set;
        self.full_definition = detached.full_definition;
    }

    /// `setHelperSet($helperSet)`.
    pub fn set_helper_set(&mut self, helper_set: Arc<HelperSet>) {
        self.helper_set = Some(helper_set);
    }

    /// `getHelperSet()`.
    pub fn get_helper_set(&self) -> Option<&Arc<HelperSet>> {
        self.helper_set.as_ref()
    }

    /// `getApplication()`.
    pub fn get_application(&self) -> Option<&ApplicationHandle> {
        self.application.as_ref()
    }

    /// `isEnabled()`.
    pub fn is_enabled(&self) -> bool {
        self.handler.as_ref().is_none_or(|h| h.is_enabled(self))
    }

    /// `run($input, $output)`: the subclass's override, if it has one.
    pub fn run(&mut self, input: &mut Input, output: &mut dyn OutputInterface) -> Result<i64> {
        let mut handler = self.handler.take().unwrap_or_else(|| Box::new(BaseCommand));
        let result = match handler.run(self, input, output) {
            Some(result) => result,
            None => self.parent_run(handler.as_mut(), input, output),
        };
        self.handler = Some(handler);
        result
    }

    /// `Command::run($input, $output)` (`parent::run()` of a subclass),
    /// whose `initialize()`, `interact()` and `execute()` are `handler`'s.
    ///
    /// # Errors
    ///
    /// What binding, validating or running the command gives.
    pub fn parent_run(
        &mut self,
        handler: &mut dyn CommandHandler,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        if let Some(e) = &self.code_error {
            return Err(e.clone());
        }

        // add the application arguments and options
        self.merge_application_definition(true)?;

        // bind the input against the command specific arguments/options
        let input_definition = self.get_definition().clone();
        if let Err(e) = input.bind(input_definition.clone())
            && (!e.is_console_exception() || !self.ignore_validation_errors)
        {
            return Err(e);
        }

        // The command name argument is often omitted when a command is executed directly with its run() method,
        // and it may hold an abbreviation or an alias when the command was resolved from one (e.g. Application::find()).
        // Normalize it to the command's actual name so it can be relied on afterwards, since it's required by the
        // application, and so argument resolution during interact() below can already rely on it.
        if input.has_argument("command")
            && let Some(name) = self.name.clone()
        {
            input.set_argument("command", name.into())?;
        }

        // PHP's helpers share the input object that doRunCommand() gave
        // them, so they see it bound; the Rust helpers hold a copy.
        self.share_input_with_helpers(input);
        handler.initialize(self, input, output)?;

        // cli_set_process_title(): the title is kept, the process is not
        // renamed (module documentation).

        let invokable = match &self.code {
            Some(Code::Function(function)) => Some(InvokableCommand::new(function.clone(), None)),
            _ => None,
        };

        if input.is_interactive() {
            handler.interact(self, input, output)?;

            if let Some(invokable) = &invokable
                && invokable.is_interactive()?
            {
                invokable.interact(self, input, output)?;
            }
        }

        input.validate()?;
        self.share_input_with_helpers(input);

        write_deprecation_messages(&input_definition, input, output)?;

        if let Some(code) = self.code.clone() {
            return match (code.call(), &invokable) {
                (Some(call), _) => call(input, output),
                (None, Some(invokable)) => invokable.invoke(self, input, output),
                (None, None) => Ok(SUCCESS),
            };
        }

        handler.execute(self, input, output)
    }

    /// `Command::execute()`: a command with sub-commands and no code of
    /// its own lists them, like a bare namespace.
    fn list_sub_commands(&mut self, output: &mut dyn OutputInterface) -> Result<i64> {
        if let (Some(name), Some(application)) = (self.name.clone(), &self.application) {
            let mut application: Application = application.application();
            if !application.all(Some(&name))?.is_empty() {
                let mut buffer = BufferedOutput::new(
                    Some(output.get_verbosity()),
                    output.is_decorated(),
                    Some(output.get_formatter().clone()),
                );
                DescriptorHelper::new().describe(
                    &mut buffer,
                    Describable::Application(&mut application),
                    &DescribeOptions {
                        namespace: Some(name),
                        ..DescribeOptions::default()
                    },
                    &mut Some(self),
                )?;
                let listing = buffer.fetch();
                match output.get_error_output() {
                    Some(error) => error.write_messages(&[&listing], false, OUTPUT_RAW)?,
                    None => output.write_messages(&[&listing], false, OUTPUT_RAW)?,
                }

                return Ok(FAILURE);
            }
        }

        Err(ConsoleError::Logic(
            "You must override the execute() method in the concrete command class.".to_owned(),
        ))
    }

    /// Gives the input again to the helpers that implement
    /// `InputAwareInterface`, after `run()` changed it (bound it, or
    /// `interact()` set values), as PHP's helpers share the object. The
    /// application's command chain gets it too.
    fn share_input_with_helpers(&self, input: &Input) {
        if let (Some(application), Some(shared)) = (&self.application, self.shared()) {
            application.share_input_with_chain(&shared, input);
        }
        for (_, helper) in self.helper_set.iter().flat_map(|set| set.iter()) {
            if let Some(aware) = helper.as_input_aware() {
                aware.set_input(input);
            }
        }
    }

    /// `complete($input, $suggestions)`.
    pub fn complete(
        &mut self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        self.with_handler_mut(|h, c| h.complete(c, input, suggestions))
    }

    /// Command's own `complete()`: what the argument or option being
    /// completed suggests.
    pub fn complete_from_definition(
        &self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        let definition = self.get_definition();
        let name = input.get_completion_name().unwrap_or_default();
        if input.get_completion_type() == TYPE_OPTION_VALUE && definition.has_option(name) {
            definition.get_option(name)?.complete(input, suggestions)?;
        } else if input.get_completion_type() == TYPE_ARGUMENT_VALUE
            && definition.has_argument(name)
        {
            definition
                .get_argument(name)?
                .complete(input, suggestions)?;
        }
        Ok(())
    }

    /// What answers `getSubscribedSignals()` and `handleSignal()`: the
    /// subclass's override, else the code's (`$this->code?->...`).
    pub fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        if let Some(signalable) = self.handler.as_ref().and_then(|h| h.signalable()) {
            return Some(signalable);
        }
        match &self.code {
            Some(Code::Function(function)) => function.signalable(),
            _ => None,
        }
    }

    /// `getSubscribedSignals()`.
    ///
    /// # Errors
    ///
    /// What the method throws.
    pub fn get_subscribed_signals(&self) -> Result<Vec<i64>> {
        self.signalable()
            .map_or_else(|| Ok(Vec::new()), |s| s.get_subscribed_signals())
    }

    /// `handleSignal($signal, $previousExitCode)`; `None` is `false`.
    ///
    /// # Errors
    ///
    /// What the method throws.
    pub fn handle_signal(
        &self,
        signal: i64,
        previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>> {
        self.signalable()
            .map_or(Ok(None), |s| s.handle_signal(signal, previous_exit_code))
    }

    /// The handler's [`CommandHandler::properties`].
    pub fn properties(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.handler.as_ref().and_then(|h| h.properties())
    }

    /// `getCode()`.
    pub fn get_code(&self) -> Option<&Code> {
        self.code.as_ref()
    }

    /// `setCode($code)`.
    ///
    /// Upstream configures the definition from a callable's parameters
    /// and the options of its `#[AsCommand]` when `getNativeDefinition()`
    /// first finds it empty. Here a [`Code::Function`] or a
    /// [`Code::Method`] configures it when it is set, if it is empty
    /// then; what that throws is kept and thrown by
    /// [`Command::try_get_definition`] and [`Command::run`].
    pub fn set_code(&mut self, code: Code) -> &mut Self {
        self.code_error = None;
        if !matches!(code, Code::Closure(_))
            && self.definition.get_arguments().is_empty()
            && self.definition.get_options().is_empty()
        {
            let mut definition = InputDefinition::clone(&self.definition);
            let configured = match &code {
                Code::Function(function) => {
                    InvokableCommand::new(function.clone(), None).configure(&mut definition)
                }
                Code::Method(method) => definition.add_options(attribute_options(
                    &method.method,
                    method.class_attribute.as_ref(),
                    method.method_attribute.as_ref(),
                )),
                Code::Closure(_) => Ok(()),
            };
            match configured {
                Ok(()) => {
                    self.set_definition(definition);
                }
                Err(e) => self.code_error = Some(e),
            }
        }
        self.code = Some(code);
        self
    }

    /// `getDefinition()`, which throws what configuring it from the code
    /// threw.
    pub fn try_get_definition(&self) -> Result<&InputDefinition> {
        match &self.code_error {
            Some(e) => Err(e.clone()),
            None => Ok(self.get_definition()),
        }
    }

    /// `mergeApplicationDefinition($mergeArgs)`.
    pub fn merge_application_definition(&mut self, merge_args: bool) -> Result<()> {
        let Some(application) = &self.application else {
            return Ok(());
        };
        let app_definition = application.get_definition()?;

        let mut full = InputDefinition::default();
        full.set_options(self.definition.get_options().to_vec())?;
        if self.keeps_own_options {
            for option in app_definition.get_options() {
                let conflicts = self.definition.has_option(option.get_name())
                    || option.get_shortcut().is_some_and(|shortcuts| {
                        shortcuts
                            .split('|')
                            .any(|s| self.definition.has_shortcut(s))
                    });
                if !conflicts {
                    full.add_option(option.clone())?;
                }
            }
        } else {
            full.add_options(app_definition.get_options().to_vec())?;
        }

        if merge_args {
            full.set_arguments(app_definition.get_arguments().to_vec())?;
            full.add_arguments(self.definition.get_arguments().to_vec())?;
        } else {
            full.set_arguments(self.definition.get_arguments().to_vec())?;
        }
        full.set_ignore_extra_arguments(self.definition.ignores_extra_arguments());
        self.full_definition = Some(full);
        Ok(())
    }

    /// `setDefinition($definition)` with an `InputDefinition`.
    pub fn set_definition(&mut self, definition: InputDefinition) -> &mut Self {
        self.definition = Arc::new(definition);
        self.full_definition = None;
        self
    }

    /// `setDefinition($definition)` with an array of arguments and options.
    pub fn set_definition_items(&mut self, items: Vec<Item>) -> Result<&mut Self> {
        Arc::make_mut(&mut self.definition).set_definition(items)?;
        self.full_definition = None;
        Ok(self)
    }

    /// `getDefinition()`.
    pub fn get_definition(&self) -> &InputDefinition {
        self.full_definition
            .as_ref()
            .unwrap_or_else(|| self.get_native_definition())
    }

    /// `getDefinition()->setIgnoreExtraArguments($ignoreExtraArguments)`.
    pub fn set_ignore_extra_arguments(&mut self, ignore: bool) -> &mut Self {
        Arc::make_mut(&mut self.definition).set_ignore_extra_arguments(ignore);
        if let Some(full) = &mut self.full_definition {
            full.set_ignore_extra_arguments(ignore);
        }
        self
    }

    /// [`Self::get_native_definition`], shared.
    pub(crate) fn native_definition(&self) -> &Arc<InputDefinition> {
        &self.definition
    }

    /// `getNativeDefinition()`.
    pub fn get_native_definition(&self) -> &InputDefinition {
        &self.definition
    }

    /// `addArgument($name, $mode, $description, $default, $suggestedValues)`.
    pub fn add_argument(
        &mut self,
        name: &str,
        mode: Option<i64>,
        description: &str,
        default: php2rs_compatibility_tools::value::Value,
        suggested_values: SuggestedValues,
    ) -> Result<&mut Self> {
        let argument = InputArgument::new(name, mode, description, default, suggested_values)?;
        Arc::make_mut(&mut self.definition).add_argument(argument.clone())?;
        if let Some(full) = &mut self.full_definition {
            full.add_argument(argument)?;
        }
        Ok(self)
    }

    /// `addOption($name, $shortcut, $mode, $description, $default, $suggestedValues)`.
    pub fn add_option(
        &mut self,
        name: &str,
        shortcut: Shortcut<'_>,
        mode: Option<i64>,
        description: &str,
        default: php2rs_compatibility_tools::value::Value,
        suggested_values: SuggestedValues,
    ) -> Result<&mut Self> {
        let option =
            InputOption::new(name, shortcut, mode, description, default, suggested_values)?;
        Arc::make_mut(&mut self.definition).add_option(option.clone())?;
        if let Some(full) = &mut self.full_definition {
            full.add_option(option)?;
        }
        Ok(self)
    }

    /// `setName($name)`.
    pub fn set_name(&mut self, name: &str) -> Result<&mut Self> {
        validate_name(name)?;
        self.name = Some(name.to_owned());
        Ok(self)
    }

    /// `setProcessTitle($title)`.
    pub fn set_process_title(&mut self, title: &str) -> &mut Self {
        self.process_title = Some(title.to_owned());
        self
    }

    /// The title `setProcessTitle()` gave.
    pub fn get_process_title(&self) -> Option<&str> {
        self.process_title.as_deref()
    }

    /// `getName()`.
    pub fn get_name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// `setHidden($hidden)`.
    pub fn set_hidden(&mut self, hidden: bool) -> &mut Self {
        self.hidden = hidden;
        self
    }

    /// `isHidden()`.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// `setDescription($description)`.
    pub fn set_description(&mut self, description: &str) -> &mut Self {
        description.clone_into(&mut self.description);
        self
    }

    /// `getDescription()`.
    pub fn get_description(&self) -> &str {
        &self.description
    }

    /// `setHelp($help)`.
    pub fn set_help(&mut self, help: &str) -> &mut Self {
        help.clone_into(&mut self.help);
        self
    }

    /// `getHelp()`.
    pub fn get_help(&self) -> &str {
        &self.help
    }

    /// `getProcessedHelp()`: `%command.name%`, `%command.full_name%` and
    /// `%command.invocation%` (symfony/console 8.2) replaced. `$_SERVER['PHP_SELF']` comes from the `env` overlay.
    pub fn get_processed_help(&self) -> String {
        let name = self.name.clone().unwrap_or_default();
        let is_single_command = self
            .application
            .as_ref()
            .is_some_and(ApplicationHandle::is_single_command);
        let php_self = server("PHP_SELF").unwrap_or_default();
        let full_name = if is_single_command {
            php_self
        } else {
            format!("{php_self} {name}")
        };
        let text = if self.help.is_empty() {
            &self.description
        } else {
            &self.help
        };
        let invocation = if text.contains("%command.invocation%") {
            command_invocation::format_escaped(Invoked::Command(self), None)
        } else {
            String::new()
        };
        let placeholders = [
            ("%command.name%", &name),
            ("%command.full_name%", &full_name),
            ("%command.invocation%", &invocation),
        ];
        // strtr(): what a placeholder gives is not searched again.
        let mut help = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find("%command.") {
            help.push_str(&rest[..at]);
            rest = &rest[at..];
            let found = placeholders
                .iter()
                .find_map(|(search, replace)| Some((rest.strip_prefix(search)?, replace)));
            if let Some((after, replace)) = found {
                help.push_str(replace);
                rest = after;
            } else {
                help.push('%');
                rest = &rest[1..];
            }
        }
        help + rest
    }

    /// `setAliases($aliases)`.
    pub fn set_aliases<S: AsRef<str>>(
        &mut self,
        aliases: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let mut list = Vec::new();
        for alias in aliases {
            validate_name(alias.as_ref())?;
            list.push(alias.as_ref().to_owned());
        }
        self.aliases = list;
        Ok(self)
    }

    /// `getAliases()`.
    pub fn get_aliases(&self) -> &[String] {
        &self.aliases
    }

    /// `getSynopsis($short)`: computed once for each form, then kept.
    pub fn get_synopsis(&mut self, short: bool) -> String {
        let name = self.name.clone().unwrap_or_default();
        let definition = &self.definition;
        let slot = if short {
            &mut self.synopsis_short
        } else {
            &mut self.synopsis_long
        };
        slot.get_or_insert_with(|| {
            format!("{name} {}", definition.get_synopsis(short))
                .trim_matches(TRIM)
                .to_owned()
        })
        .clone()
    }

    /// `addUsage($usage)`.
    pub fn add_usage(&mut self, usage: &str) -> &mut Self {
        let name = self.name.clone().unwrap_or_default();
        let usage = if usage.starts_with(&name) {
            usage.to_owned()
        } else {
            format!("{name} {usage}")
        };
        self.usages.push(usage);
        self
    }

    /// `getUsages()`.
    pub fn get_usages(&self) -> &[String] {
        &self.usages
    }

    /// `getHelper($name)`.
    pub fn get_helper(&self, name: &str) -> Result<Arc<dyn HelperInterface>> {
        let Some(helper_set) = &self.helper_set else {
            return Err(ConsoleError::Logic(format!(
                "Cannot retrieve helper \"{name}\" because there is no HelperSet defined. Did you forget to add your command to the application or to set the application on the command using the setApplication() method? You can also set the HelperSet directly using the setHelperSet() method."
            )));
        };
        helper_set.get(name)
    }

    /// `getCommandAttribute($code)`.
    fn get_command_attribute(&self, code: Option<&Code>) -> Result<Option<AsCommand>> {
        let Some(code) = code else {
            return Ok(self.handler.as_ref().and_then(|h| h.attribute()));
        };
        let function_method;
        let method = match code {
            Code::Method(method) => method.as_ref(),
            Code::Function(function) if function.source.class.is_some() => {
                function_method = Method {
                    class: function.source.class.clone().unwrap_or_default(),
                    method: function.source.name.clone(),
                    class_attribute: function.class_attribute.clone(),
                    method_attribute: function.method_attribute.clone(),
                    call: Arc::new(|_, _| Ok(SUCCESS)),
                };
                &function_method
            }
            _ => {
                return Err(ConsoleError::InvalidArgument(format!(
                    "The command must be an instance of \"{COMMAND_CLASS}\", an invokable object or a method of an object."
                )));
            }
        };

        let mut attribute = method.method_attribute.clone();

        if method.method == "__invoke" {
            if attribute.is_some() && method.class_attribute.is_some() {
                return Err(ConsoleError::Logic(format!(
                    "The \"{}\" class and its \"__invoke()\" method cannot both have the \"{AS_COMMAND_CLASS}\" attribute.",
                    method.class
                )));
            }
            if attribute.is_none() {
                attribute.clone_from(&method.class_attribute);
            }
        } else if let Some(attr) = &mut attribute
            && let Some(prefix) = method
                .class_attribute
                .as_ref()
                .map(|a| a.name.as_str())
                .filter(|p| truthy(p))
        {
            // the class-level name prefixes the names declared on methods
            let hidden = prefix.starts_with('|');
            let prefix = prefix
                .trim_start_matches('|')
                .split('|')
                .next()
                .unwrap_or_default();
            if truthy(prefix) {
                let mut names: Vec<&str> = attr.name.split('|').collect();
                if hidden && !names[0].is_empty() {
                    // the method commands of a hidden class-level command are hidden too
                    names.insert(0, "");
                }
                let mut prefixed = Vec::with_capacity(names.len());
                for name in names {
                    if name.is_empty() {
                        prefixed.push(String::new());
                        continue;
                    }
                    if let Some(rest) = name.strip_prefix(&format!("{prefix}:")) {
                        return Err(ConsoleError::Logic(format!(
                            "The name \"{name}\" of the command \"{}::{}()\" repeats the class-level name \"{prefix}\": method-level names are relative to it, use \"{rest}\" instead.",
                            method.class, method.method
                        )));
                    }
                    prefixed.push(format!("{prefix}:{name}"));
                }
                attr.name = prefixed.join("|");
            }
        }

        match attribute {
            Some(attribute) => Ok(Some(attribute)),
            None => Err(ConsoleError::Logic(format!(
                "The command must use the \"{AS_COMMAND_CLASS}\" attribute."
            ))),
        }
    }
}

/// The options of the `#[AsCommand]` that `InvokableCommand` reads: the
/// method's, or the class's for `__invoke()`.
pub(crate) fn attribute_options(
    method: &str,
    class_attribute: Option<&AsCommand>,
    method_attribute: Option<&AsCommand>,
) -> Vec<InputOption> {
    method_attribute
        .or_else(|| class_attribute.filter(|_| method == "__invoke"))
        .map_or_default(|attribute| attribute.options.clone())
}

/// `writeDeprecationMessages($definition, $input, $output)`.
fn write_deprecation_messages(
    definition: &InputDefinition,
    input: &Input,
    output: &mut dyn OutputInterface,
) -> Result<()> {
    let mut messages = Vec::new();

    for option in definition.get_options() {
        if !option.is_deprecated() {
            continue;
        }

        let mut names = vec![format!("--{}", option.get_name())];
        if option.is_negatable() {
            names.push(format!("--no-{}", option.get_name()));
        }
        if let Some(shortcuts) = option.get_shortcut() {
            names.extend(shortcuts.split('|').map(|shortcut| format!("-{shortcut}")));
        }

        let searched: Vec<&str> = names.iter().map(String::as_str).collect();
        if input.has_parameter_option(&searched, true) {
            messages.push(format!("The option \"{}\" is deprecated.", names.join("|")));
        }
    }

    if messages.is_empty() {
        return Ok(());
    }

    let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
    let block = FormatterHelper::new().format_block(&messages, "fg=black;bg=yellow", true);
    match output.get_error_output() {
        Some(error) => error.writeln(&block),
        None => output.writeln(&block),
    }
}

/// `trim()`'s default characters.
const TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// A string's truthiness: `""` and `"0"` are false.
fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// `validateName($name)`: `/^[^\:]++(\:[^\:]++)*$/`, non-empty parts
/// separated by single colons. A newline is a part's character, and the
/// possessive runs take it, so `$` matching before a final newline
/// changes nothing.
fn validate_name(name: &str) -> Result<()> {
    if name.split(':').all(|part| !part.is_empty()) {
        Ok(())
    } else {
        Err(ConsoleError::InvalidArgument(format!(
            "Command name \"{name}\" is invalid."
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::validate_name;

    #[test]
    fn name_pattern() {
        for valid in ["a", "a:b", "a:b:c", "a\n", "a:\n", "\n", "a b"] {
            assert!(validate_name(valid).is_ok(), "{valid:?}");
        }
        for invalid in ["", ":", "a:", ":a", "a::b", "a:\n:"] {
            assert!(validate_name(invalid).is_err(), "{invalid:?}");
        }
    }
}

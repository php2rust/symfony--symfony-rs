//! Port of Symfony\Component\Console\Application.php: the command
//! registry (`addCommand()`, `get()`, `has()`, `find()`, `all()`,
//! namespaces and alternatives, a command loader), the default definition
//! and helper set, `setDefaultCommand()`, the name and version,
//! `complete()`, and running a command: `run()`, `doRun()`,
//! `doRunCommand()` with the console events, `configureIO()` and
//! `renderThrowable()`.
//!
//! `run()` cannot catch a Rust panic: "exceptions" are the `Err` of a
//! `Result`, and an `\Error` is a `ConsoleError` whose class extends
//! `\Error` (`ConsoleError::is_error()`). PHP's exception handler
//! (`set_exception_handler()`) has no counterpart. `$_ENV`, `$_SERVER`
//! and `putenv()` are `crate::env`'s. With auto exit on (the default),
//! `run()` ends the process, as PHP's `exit()` does.
//!
//! `doRunCommand()` dispatches the events with the input moved into the
//! event and an `EventOutput` for the output (`crate::event`).
//!
//! Signals and alarms go through this port's pcntl emulation
//! (`crate::pcntl`): a signal the process sends itself, or an alarm,
//! reaches the handlers `doRunCommand()` registers. A signal listener's
//! writes to the event's output reach the output once the command has
//! returned (the command holds it while it runs), and are lost when the
//! handler ends the process.
//!
//! The container (`ApplicationContainer`) gives the PHP values of its
//! services; it says which value is an event dispatcher, an argument
//! resolver or a command loader.
//!
//! Not ported yet: `InputAwareInterface` helpers (none is ported). An anonymous class in
//! an exception message is not rewritten (Rust has none). The trace that
//! `renderThrowable()` prints at verbose level holds only the place the
//! exception was thrown. Of the default commands, `help` and `list` run;
//! running `_complete` or `completion` is refused
//! (`command::default_commands`).
//!
//! A subclass (`FrameworkBundle`'s `Application`) is an
//! `ApplicationSubclass` set on the application: the methods it
//! overrides go through it, also when the application calls them on
//! itself, as PHP's late binding does; `parent_*()` are this class's own.
//!
//! A command keeps a shared handle (`ApplicationHandle`) to the parts of
//! its application it reads: the definition, the helper set and whether
//! the application runs a single command. Commands are shared
//! (`SharedCommand`), as `find()` returns the object it holds. An
//! application that is dropped gives its commands up (see `Owner`).
//!
//! Command names are the keys of a PHP array there; here they stay
//! strings, so a numeric name keeps its string form.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Application.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError, Weak};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

pub use crate::application_container::{ApplicationContainer, ContainerParameters, PsrContainer};
use crate::argument_resolver::argument_resolver::ArgumentResolverInterface;
use crate::command::command::{Code, Command};
use crate::command::default_commands::{self, HelpCommand};
use crate::command::signalable_command_interface::SignalableCommandInterface;
use crate::command_chain::CommandChain;
use crate::command_loader::command_loader_interface::CommandLoaderInterface;
use crate::completion::completion_input::{
    CompletionInput, TYPE_ARGUMENT_VALUE, TYPE_OPTION_NAME, TYPE_OPTION_VALUE,
};
use crate::completion::suggestion::{CompletionSuggestions, Suggestion};
use crate::descriptor::descriptor::{Describable, DescribeOptions};
use crate::event::console_alarm_event::ConsoleAlarmEvent;
use crate::event::console_command_event::{self, ConsoleCommandEvent};
use crate::event::console_error_event::ConsoleErrorEvent;
use crate::event::console_event::ConsoleEvent;
use crate::event::console_signal_event::ConsoleSignalEvent;
use crate::event::console_terminate_event::ConsoleTerminateEvent;
use crate::event::event_output::EventOutput;
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::helper::debug_formatter_helper::DebugFormatterHelper;
use crate::helper::descriptor_helper::DescriptorHelper;
use crate::helper::formatter_helper::FormatterHelper;
use crate::helper::helper::Helper;
use crate::helper::helper_set::HelperSet;
use crate::helper::process_helper::ProcessHelper;
use crate::helper::question_helper::QuestionHelper;
use crate::input::SuggestedValues;
use crate::input::input::Input;
use crate::input::input_argument::{self, InputArgument};
use crate::input::input_definition::{InputDefinition, Item};
use crate::input::input_option::{self, InputOption, Shortcut};
use crate::output::console_output::ConsoleOutput;
use crate::output::output::{
    OutputInterface, VERBOSITY_DEBUG, VERBOSITY_QUIET, VERBOSITY_SILENT, VERBOSITY_VERBOSE,
    VERBOSITY_VERY_VERBOSE,
};
use crate::php::{levenshtein, sort_strings, sprintf_s, strnatcasecmp};
use crate::signal_registry::signal_registry::SignalRegistry;
use crate::style::symfony_style::SymfonyStyle;
use crate::terminal::Terminal;
use crate::{console_events, env, pcntl};

/// What signal listeners wrote, for the output once the command returns.
type SignalOutput = Arc<Mutex<Vec<EventOutput>>>;

/// What `doRunCommand()` registers signal handlers with.
struct SignalHandling<'a> {
    signal_registry: &'a SignalRegistry,
    command: &'a SharedCommand,
    input: &'a Input,
    /// The output's state, for the events.
    output: EventOutput,
    dispatcher: Option<&'a Arc<dyn EventDispatcherInterface>>,
    signals_to_dispatch_event: &'a [i64],
    command_signals: Vec<i64>,
    signalable: Option<Arc<dyn SignalableCommandInterface>>,
    signal_output: &'a SignalOutput,
}

/// PHP's `exit($status)` from a signal handler: ends the process.
fn exit(status: i64) -> ! {
    std::process::exit(i32::try_from(status & 0xff).unwrap_or(255))
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A command as the application holds it: `find()` and `get()` return
/// this same object.
///
/// The name, aliases, hidden flag and description are also kept beside
/// the lock, refreshed each time a [`CommandGuard`] is dropped: the
/// registry reads them while a command runs (and holds its own lock), as
/// `list` and `help` do through the application.
#[derive(Clone)]
pub struct SharedCommand(Arc<SharedInner>);

pub(crate) struct SharedInner {
    class: String,
    /// [`CommandHandler::properties`] of the command, kept outside its
    /// lock.
    ///
    /// [`CommandHandler::properties`]: crate::command::command::CommandHandler::properties
    properties: Option<Arc<dyn std::any::Any + Send + Sync>>,
    command: Mutex<Command>,
    meta: Mutex<Meta>,
    lazy: Option<Lazy>,
}

/// `LazyCommand::getCommand()`'s factory: the real command.
pub type CommandFactory = dyn Fn() -> Result<SharedCommand> + Send + Sync;

/// What a `LazyCommand` keeps: the factory, `$isEnabled`, and the real
/// command once made.
struct Lazy {
    factory: Arc<CommandFactory>,
    is_enabled: Option<bool>,
    real: std::sync::OnceLock<SharedCommand>,
    resolving: Mutex<()>,
}

/// `LazyCommand::class`.
pub const LAZY_COMMAND: &str = "Symfony\\Component\\Console\\Command\\LazyCommand";

/// What the registry reads of a command without locking it.
#[derive(Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the command's flags")]
struct Meta {
    name: Option<String>,
    aliases: Vec<String>,
    hidden: bool,
    description: String,
    /// `getNativeDefinition()`.
    definition: Arc<InputDefinition>,
    /// `$ignoreValidationErrors`.
    ignores_validation_errors: bool,
    application: Option<Weak<State>>,
}

impl Meta {
    fn of(command: &Command) -> Self {
        Self {
            name: command.get_name().map(str::to_owned),
            aliases: command.get_aliases().to_vec(),
            hidden: command.is_hidden(),
            description: command.get_description().to_owned(),
            definition: Arc::clone(command.native_definition()),
            ignores_validation_errors: command.ignores_validation_errors(),
            application: command.get_application().map(|a| Arc::downgrade(&a.0)),
        }
    }
}

/// The locked command; dropping it refreshes what the registry reads.
pub struct CommandGuard<'a> {
    guard: MutexGuard<'a, Command>,
    meta: &'a Mutex<Meta>,
}

impl std::ops::Deref for CommandGuard<'_> {
    type Target = Command;

    fn deref(&self) -> &Command {
        &self.guard
    }
}

impl std::ops::DerefMut for CommandGuard<'_> {
    fn deref_mut(&mut self) -> &mut Command {
        &mut self.guard
    }
}

impl Drop for CommandGuard<'_> {
    fn drop(&mut self) {
        *lock(self.meta) = Meta::of(&self.guard);
    }
}

impl SharedCommand {
    pub fn new(mut command: Command) -> Self {
        let meta = Mutex::new(Meta::of(&command));
        Self(Arc::new_cyclic(|shared| {
            command.set_shared(shared.clone());
            SharedInner {
                class: command.class().to_owned(),
                properties: command.properties(),
                command: Mutex::new(command),
                meta,
                lazy: None,
            }
        }))
    }

    /// What stands for a command that no application holds, in the chain
    /// that its code asks for: its class, name and description.
    pub(crate) fn stand_in(command: &Command) -> Result<Self> {
        Ok(Self(Arc::new(SharedInner {
            class: command.class().to_owned(),
            properties: command.properties(),
            command: Mutex::new(Command::new(command.get_name(), None)?),
            meta: Mutex::new(Meta::of(command)),
            lazy: None,
        })))
    }

    /// The command that shares `inner`, if it still exists.
    pub(crate) fn upgrade(inner: &Weak<SharedInner>) -> Option<Self> {
        inner.upgrade().map(Self)
    }

    /// `new LazyCommand($name, $aliases, $description, $isHidden,
    /// $commandFactory, $isEnabled)`: a command whose name, aliases,
    /// description and hidden flag are known, and whose real command
    /// the factory makes the first time anything else is needed.
    ///
    /// # Errors
    ///
    /// An invalid name.
    pub fn lazy(
        name: &str,
        aliases: &[String],
        description: &str,
        is_hidden: bool,
        command_factory: Arc<CommandFactory>,
        is_enabled: Option<bool>,
    ) -> Result<Self> {
        let mut command = Command::new(None, None)?;
        command
            .set_name(name)?
            .set_aliases(aliases)?
            .set_hidden(is_hidden)
            .set_description(description);
        let meta = Mutex::new(Meta::of(&command));
        Ok(Self(Arc::new(SharedInner {
            class: LAZY_COMMAND.to_owned(),
            properties: None,
            command: Mutex::new(command),
            meta,
            lazy: Some(Lazy {
                factory: command_factory,
                is_enabled,
                real: std::sync::OnceLock::new(),
                resolving: Mutex::new(()),
            }),
        })))
    }

    /// The command's properties as type `T` (see
    /// [`CommandHandler::properties`]), also while it runs; a lazy
    /// command gives its real command's, once made.
    ///
    /// [`CommandHandler::properties`]: crate::command::command::CommandHandler::properties
    pub fn properties<T: std::any::Any + Send + Sync>(&self) -> Option<Arc<T>> {
        if let Some(lazy) = &self.0.lazy {
            return lazy.real.get().and_then(Self::properties);
        }
        self.0
            .properties
            .clone()
            .and_then(|properties| properties.downcast::<T>().ok())
    }

    /// `$command instanceof LazyCommand`.
    pub fn is_lazy(&self) -> bool {
        self.0.lazy.is_some()
    }

    /// `LazyCommand::getCommand()`: the real command, made (and given the
    /// lazy command's application, helper set, name, aliases, hidden flag
    /// and description) on the first call; any other command is itself.
    ///
    /// # Errors
    ///
    /// What the factory throws, or the real command's invalid name or
    /// aliases.
    pub fn get_command(&self) -> Result<Self> {
        let Some(lazy) = &self.0.lazy else {
            return Ok(self.clone());
        };
        if let Some(real) = lazy.real.get() {
            return Ok(real.clone());
        }
        let _resolving = lock(&lazy.resolving);
        if let Some(real) = lazy.real.get() {
            return Ok(real.clone());
        }

        let real = (lazy.factory)()?;
        {
            let placeholder = lock(&self.0.command);
            let mut command = real.lock();
            command.set_application(placeholder.get_application().cloned());
            if let Some(helper_set) = placeholder.get_helper_set() {
                command.set_helper_set(Arc::clone(helper_set));
            }
            if let Some(name) = placeholder.get_name() {
                command.set_name(name)?;
            }
            command
                .set_aliases(placeholder.get_aliases())?
                .set_hidden(placeholder.is_hidden())
                .set_description(placeholder.get_description());

            // Will throw if the command is not correctly initialized.
            command.get_definition();
        }
        Ok(lazy.real.get_or_init(|| real).clone())
    }

    /// The state the accessors read: the real command's once a lazy
    /// command has it.
    fn target(&self) -> &SharedInner {
        match self.0.lazy.as_ref().and_then(|lazy| lazy.real.get()) {
            Some(real) => &real.0,
            None => &self.0,
        }
    }

    /// The command itself. A lazy command makes its real command first
    /// (`LazyCommand` forwards its methods to it); when the factory
    /// throws, this is the lazy command's own (`get_command()` gives the
    /// error).
    pub fn lock(&self) -> CommandGuard<'_> {
        let _ = self.get_command();
        let target = self.target();
        CommandGuard {
            guard: lock(&target.command),
            meta: &target.meta,
        }
    }

    /// The lazy command's own state, without making the real command
    /// (`LazyCommand::setApplication()`).
    fn lock_own(&self) -> CommandGuard<'_> {
        CommandGuard {
            guard: lock(&self.0.command),
            meta: &self.0.meta,
        }
    }

    /// The command, or `None` while it is locked (it runs).
    pub fn try_lock(&self) -> Option<CommandGuard<'_>> {
        if self
            .0
            .lazy
            .as_ref()
            .is_some_and(|lazy| lazy.real.get().is_none())
        {
            let _ = self.get_command();
        }
        let target = self.target();
        let guard = match target.command.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(CommandGuard {
            guard,
            meta: &target.meta,
        })
    }

    /// `getName()`, as the command had it when last unlocked.
    pub fn name(&self) -> Option<String> {
        lock(&self.target().meta).name.clone()
    }

    /// `getAliases()`, as the command had them when last unlocked.
    pub fn aliases(&self) -> Vec<String> {
        lock(&self.target().meta).aliases.clone()
    }

    /// `isHidden()`, as the command had it when last unlocked.
    pub fn is_hidden(&self) -> bool {
        lock(&self.target().meta).hidden
    }

    /// `getDescription()`, as the command had it when last unlocked.
    pub fn description(&self) -> String {
        lock(&self.target().meta).description.clone()
    }

    /// `getNativeDefinition()`, as the command had it when last unlocked:
    /// a lazy command makes its real command.
    pub fn native_definition(&self) -> Arc<InputDefinition> {
        let _ = self.get_command();
        Arc::clone(&lock(&self.target().meta).definition)
    }

    /// `$ignoreValidationErrors`, likewise.
    pub fn ignores_validation_errors(&self) -> bool {
        let _ = self.get_command();
        lock(&self.target().meta).ignores_validation_errors
    }

    /// `isEnabled()`: a lazy command's own flag when it has one, without
    /// making its real command; otherwise the command's.
    ///
    /// # Errors
    ///
    /// What a lazy command's factory throws.
    pub fn is_enabled(&self) -> Result<bool> {
        if let Some(lazy) = &self.0.lazy
            && let Some(is_enabled) = lazy.is_enabled
        {
            return Ok(is_enabled);
        }
        Ok(self.get_command()?.lock().is_enabled())
    }

    /// `===`.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The command as a PHP value, as a container holds it.
    pub fn to_value(&self) -> Value {
        Value::new_object(self.clone())
    }

    /// The command a PHP value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().cloned()
    }
}

/// A command as a PHP object: its class, and an instance of `Command`.
impl php2rs_compatibility_tools::value::PhpObject for SharedCommand {
    fn class(&self) -> &str {
        &self.0.class
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(&self.0.class)
            || class.eq_ignore_ascii_case(crate::command::command::COMMAND_CLASS)
    }

    /// The setters `AddConsoleCommandPass` calls on a command service.
    fn methods(&self) -> Vec<String> {
        COMMAND_SETTERS.iter().map(|&m| m.to_owned()).collect()
    }

    /// `setCode()` (a callable a registered resolver turns into a
    /// [`Code`](crate::command::command::Code)), `setName()`,
    /// `setAliases()`, `setHidden()`, `setHelp()`, `addUsage()`,
    /// `addOption()` and `setDescription()`, as a container calls them;
    /// each returns the command (`$this`).
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let method = COMMAND_SETTERS
            .iter()
            .find(|m| m.eq_ignore_ascii_case(name))?;
        let text = |i: usize| {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        let mut command = self.lock();
        let result = match *method {
            "setCode" => {
                let callable = arguments.first().cloned().unwrap_or_default();
                match crate::command::command::code_of(&callable) {
                    Some(code) => {
                        command.set_code(code);
                        Ok(())
                    }
                    None => Err(ConsoleError::Logic(format!(
                        "A {} callable as a command's code is not ported.",
                        callable.debug_type()
                    ))),
                }
            }
            "setName" => command.set_name(&text(0)).map(|_| ()),
            "setAliases" => {
                let aliases: Vec<String> = match arguments.first() {
                    Some(Value::Array(a)) => a
                        .values()
                        .filter_map(Value::to_php_string)
                        .map(|s| s.to_string_lossy().into_owned())
                        .collect(),
                    _ => Vec::new(),
                };
                command.set_aliases(aliases).map(|_| ())
            }
            "setHidden" => {
                command.set_hidden(arguments.first().is_none_or(Value::is_truthy));
                Ok(())
            }
            "setHelp" => {
                command.set_help(&text(0));
                Ok(())
            }
            "addUsage" => {
                command.add_usage(&text(0));
                Ok(())
            }
            "addOption" => {
                let shortcut = text(1);
                let mode = match arguments.get(2) {
                    Some(Value::Int(mode)) => Some(*mode),
                    _ => None,
                };
                let suggested_values = arguments.get(5).and_then(Value::as_array);
                command
                    .add_option(
                        &text(0),
                        Shortcut::One(&shortcut),
                        mode,
                        &text(3),
                        arguments.get(4).cloned().unwrap_or_default(),
                        SuggestedValues::list(
                            suggested_values
                                .into_iter()
                                .flat_map(|values| values.values().cloned()),
                        ),
                    )
                    .map(|_| ())
            }
            _ => {
                command.set_description(&text(0));
                Ok(())
            }
        };
        drop(command);
        Some(
            result
                .map(|()| self.to_value())
                .map_err(ConsoleError::into_thrown),
        )
    }
}

/// The `Command` setters a container calls on a command service.
const COMMAND_SETTERS: [&str; 8] = [
    "setCode",
    "setName",
    "setAliases",
    "setHidden",
    "setHelp",
    "addUsage",
    "addOption",
    "setDescription",
];

impl From<Command> for SharedCommand {
    fn from(command: Command) -> Self {
        Self::new(command)
    }
}

impl std::fmt::Debug for SharedCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.try_lock() {
            Some(command) => command.fmt(f),
            None => f
                .debug_struct("SharedCommand")
                .field("name", &self.name())
                .finish_non_exhaustive(),
        }
    }
}

/// The application's state. PHP's `Application` is one object that its
/// commands share (`getApplication()`); here the state is shared behind
/// a lock, and an `Application` is a handle to it. The lock is held only
/// for a read or a write, never while a command, a loader or a listener
/// runs.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's flags, as its properties"
)]
struct Core {
    name: String,
    version: String,
    definition: Option<InputDefinition>,
    helper_set: Option<Arc<HelperSet>>,
    default_command: String,
    single_command: bool,
    commands: Vec<(String, SharedCommand)>,
    running_command: Option<SharedCommand>,
    /// `$commandChain`.
    command_chain: Option<CommandChain>,
    command_loader: Option<Arc<dyn CommandLoaderInterface>>,
    catch_exceptions: bool,
    catch_errors: bool,
    auto_exit: bool,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    initialized: bool,
    subclass: Option<Arc<dyn ApplicationSubclass>>,
    default_commands: Option<Vec<SharedCommand>>,
    argument_resolver: Option<Arc<dyn ArgumentResolverInterface>>,
    /// `$signalRegistry`.
    signal_registry: Option<SignalRegistry>,
    /// `$signalsToDispatchEvent`.
    signals_to_dispatch_event: Vec<i64>,
    /// `$alarmInterval`.
    alarm_interval: Option<i64>,
    /// `$container`.
    container: Option<Arc<dyn ApplicationContainer>>,
}

/// The parts of an Application a command reads.
#[derive(Clone)]
pub struct ApplicationHandle(Arc<State>);

/// What the handles of an application share.
struct State {
    core: Mutex<Core>,
    /// The application's creator gave it up (see [`Owner`]).
    given_up: AtomicBool,
    /// [`ApplicationHandle::collect_cycle`] runs.
    collecting: AtomicBool,
}

impl ApplicationHandle {
    /// `getSignalRegistry()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when signals are not supported.
    pub fn get_signal_registry(&self) -> Result<SignalRegistry> {
        lock(&self.0.core).signal_registry.clone().ok_or_else(|| {
            ConsoleError::Runtime("Signals are not supported. Make sure that the \"pcntl\" extension is installed and that \"pcntl_*\" functions are not disabled by your php.ini's \"disable_functions\" directive.".to_owned())
        })
    }

    /// `setAlarmInterval($seconds)`: the interval to schedule a `SIGALRM`
    /// signal in seconds.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when signals are not supported.
    pub fn set_alarm_interval(&self, seconds: Option<i64>) -> Result<()> {
        lock(&self.0.core).alarm_interval = seconds;
        self.schedule_alarm()
    }

    /// `getAlarmInterval()`.
    pub fn get_alarm_interval(&self) -> Option<i64> {
        lock(&self.0.core).alarm_interval
    }

    /// `scheduleAlarm()`.
    fn schedule_alarm(&self) -> Result<()> {
        if let Some(seconds) = self.get_alarm_interval() {
            self.get_signal_registry()?.schedule_alarm(seconds);
        }
        Ok(())
    }

    /// `getArgumentResolver()`.
    pub fn get_argument_resolver(&self) -> Option<Arc<dyn ArgumentResolverInterface>> {
        lock(&self.0.core).argument_resolver.clone()
    }

    /// `getHelperSet()`.
    pub fn get_helper_set(&self) -> Arc<HelperSet> {
        let subclass = {
            let core = lock(&self.0.core);
            if let Some(helper_set) = &core.helper_set {
                return Arc::clone(helper_set);
            }
            core.subclass.clone()
        };
        // The subclass runs without the lock held.
        let helper_set = match subclass {
            Some(subclass) => subclass.get_default_helper_set(),
            None => default_helper_set(),
        };
        Arc::clone(lock(&self.0.core).helper_set.get_or_insert(helper_set))
    }

    /// `getDefinition()`: a copy (see `with_definition()` to change it).
    pub fn get_definition(&self) -> Result<InputDefinition> {
        self.with_definition(|d| Ok(d.clone()))
    }

    /// `getDefinition()` and changes made to it.
    pub fn with_definition<R>(
        &self,
        f: impl FnOnce(&mut InputDefinition) -> Result<R>,
    ) -> Result<R> {
        let (default_command, subclass, initialized) = {
            let core = lock(&self.0.core);
            (
                core.default_command.clone(),
                core.subclass.clone(),
                core.definition.is_some(),
            )
        };
        // The subclass runs without the lock held.
        let default = if initialized {
            None
        } else {
            Some(match subclass {
                Some(subclass) => subclass.get_default_input_definition(&default_command)?,
                None => default_input_definition(&default_command)?,
            })
        };
        let mut core = lock(&self.0.core);
        let single_command = core.single_command;
        let definition = match (&mut core.definition, default) {
            (Some(d), _) => d,
            (slot, Some(default)) => slot.insert(default),
            (slot, None) => slot.insert(default_input_definition(&default_command)?),
        };
        if single_command {
            definition.set_arguments(Vec::new())?;
        }
        f(definition)
    }

    /// `getCommandChain()` (see [`Application::get_command_chain`]).
    pub fn get_command_chain(&self) -> Option<CommandChain> {
        lock(&self.0.core).command_chain.clone()
    }

    /// Gives the running command's input again to the chain that ends on
    /// it, after `run()` changed it, as PHP's chain shares the object.
    pub(crate) fn share_input_with_chain(&self, command: &SharedCommand, input: &Input) {
        if let Some(chain) = &mut lock(&self.0.core).command_chain
            && chain.ends_on(command)
        {
            chain.set_running_input(input);
        }
    }

    /// `isSingleCommand()`.
    pub fn is_single_command(&self) -> bool {
        lock(&self.0.core).single_command
    }

    /// The application itself, as `getApplication()` returns it.
    pub fn application(&self) -> Application {
        Application {
            handle: self.clone(),
            terminal: Terminal,
            _owner: None,
        }
    }

    /// `===`.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for ApplicationHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let core = lock(&self.0.core);
        f.debug_struct("Application")
            .field("name", &core.name)
            .field("version", &core.version)
            .finish_non_exhaustive()
    }
}

impl PartialEq for ApplicationHandle {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

/// A subclass of `Application`: the methods it overrides. Each one
/// defaults to `Application`'s own (`parent_*()`), which an override
/// calls for `parent::`. A subclass's own state lives in the value that
/// implements it (methods take `&self`).
pub trait ApplicationSubclass: Send + Sync {
    /// `doRun($input, $output)`.
    fn do_run(
        &self,
        application: &mut Application,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        application.parent_do_run(input, output)
    }

    /// `doRunCommand($command, $input, $output)`.
    fn do_run_command(
        &self,
        application: &mut Application,
        command: &SharedCommand,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        application.parent_do_run_command(command, input, output)
    }

    /// `find($name)`.
    fn find(&self, application: &mut Application, name: &str) -> Result<SharedCommand> {
        application.parent_find(name)
    }

    /// `get($name)`.
    fn get(&self, application: &mut Application, name: &str) -> Result<SharedCommand> {
        application.parent_get(name)
    }

    /// `all($namespace)`.
    fn all(
        &self,
        application: &mut Application,
        namespace: Option<&str>,
    ) -> Result<Vec<(String, SharedCommand)>> {
        application.parent_all(namespace)
    }

    /// `addCommand($command)`.
    fn add_command(
        &self,
        application: &mut Application,
        command: SharedCommand,
    ) -> Result<Option<SharedCommand>> {
        application.parent_add_command(command)
    }

    /// `getLongVersion()`.
    fn get_long_version(&self, application: &Application) -> String {
        application.parent_get_long_version()
    }

    /// `getHelp()`.
    fn get_help(&self, application: &Application) -> String {
        application.parent_get_help()
    }

    /// `getNamespaces()`.
    fn get_namespaces(&self, application: &mut Application) -> Result<Vec<String>> {
        application.parent_get_namespaces()
    }

    /// `getDefaultInputDefinition()`: `default_command` is the
    /// application's `$defaultCommand`.
    fn get_default_input_definition(&self, default_command: &str) -> Result<InputDefinition> {
        default_input_definition(default_command)
    }

    /// `getDefaultHelperSet()`.
    fn get_default_helper_set(&self) -> Arc<HelperSet> {
        default_helper_set()
    }

    /// The subclass as `Any`, for a caller that knows its type
    /// (`$application instanceof`).
    fn as_any(&self) -> &dyn std::any::Any;

    /// `getKernel()`, for a subclass that has one (`FrameworkBundle`'s
    /// `Application`): the kernel handle as `Any` (an
    /// `Arc<dyn KernelInterface>` of symfony-http-kernel), so a crate that
    /// cannot name the subclass can still reach it. `None` by default.
    fn kernel(&self) -> Option<Box<dyn std::any::Any + Send>> {
        None
    }
}

/// `doRun()` as `run()` calls it: the application's own, or a
/// subclass's.
pub type DoRun<'a> =
    dyn FnOnce(&mut Application, &mut Input, &mut dyn OutputInterface) -> Result<i64> + 'a;

/// `Application`: a handle to the application's state, which its
/// commands share (see `Core`).
pub struct Application {
    handle: ApplicationHandle,
    terminal: Terminal,
    /// `None` for what a command's `getApplication()` gives.
    _owner: Option<Owner>,
}

/// The application as its creator holds it. The application and its
/// commands hold each other: PHP's cycle collector frees them. Here the
/// application gives its commands up with its owner, unless one of them
/// is still held outside (by a `CommandTester` or a container), which
/// then still finds the others; they are given up when the last of those
/// is dropped (see [`SharedCommand`]'s `Drop`).
struct Owner(ApplicationHandle);

impl Drop for Owner {
    fn drop(&mut self) {
        self.0.0.given_up.store(true, Ordering::Release);
        self.0.collect_cycle(None);
    }
}

impl ApplicationHandle {
    /// Gives the commands up when only they and the application hold each
    /// other, as PHP's cycle collector finds: no command is held outside,
    /// and without the commands' handles `self` is the only one.
    /// `dropping` is the command whose `Drop` asks, which still holds it.
    fn collect_cycle(&self, dropping: Option<&Arc<SharedInner>>) {
        if self.0.collecting.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(commands) = self.unreachable_commands(dropping) {
            let detached: Vec<_> = commands
                .iter()
                .map(|command| lock(&command.command).detach_application(self))
                .collect();
            if Arc::strong_count(&self.0) == 1 {
                let given_up = {
                    let mut core = lock(&self.0.core);
                    core.initialized = false;
                    (
                        std::mem::take(&mut core.commands),
                        core.running_command.take(),
                        core.command_chain.take(),
                        core.default_commands.take(),
                    )
                };
                // Without the lock held: a command may hold anything.
                drop(given_up);
            } else {
                for (command, detached) in commands.iter().zip(detached) {
                    if let Some(detached) = detached {
                        lock(&command.command).attach_application(self, detached);
                    }
                }
            }
        }
        self.0.collecting.store(false, Ordering::Release);
    }

    /// The application's commands, a lazy one's real command included,
    /// when none is held outside and none runs.
    fn unreachable_commands(
        &self,
        dropping: Option<&Arc<SharedInner>>,
    ) -> Option<Vec<Arc<SharedInner>>> {
        // A lock held here or by another thread: the application is used.
        let core = match self.0.core.try_lock() {
            Ok(core) => core,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        // Each command once, with how often it is held from here.
        let mut held: HashMap<*const SharedInner, (&Arc<SharedInner>, usize)> = HashMap::new();
        let mut count_holder = |command| {
            let (_, count) = held.entry(Arc::as_ptr(command)).or_insert((command, 0));
            *count += 1;
            *count == 1
        };
        let commands = core
            .commands
            .iter()
            .map(|(_, command)| command)
            .chain(core.running_command.iter())
            .chain(core.default_commands.iter().flatten())
            .map(|command| &command.0)
            .chain(dropping);
        for command in commands {
            let mut next = Some(command);
            // A lazy command holds its real command.
            while let Some(command) = next.take_if(|command| count_holder(*command)) {
                next = command
                    .lazy
                    .as_ref()
                    .and_then(|lazy| lazy.real.get())
                    .map(|real| &real.0);
            }
        }
        held.values()
            .map(|&(command, count)| {
                let unreachable = Arc::strong_count(command) == count
                    && !matches!(command.command.try_lock(), Err(TryLockError::WouldBlock));
                unreachable.then(|| Arc::clone(command))
            })
            .collect()
    }
}

/// The last command a container or a `CommandTester` held of an
/// application given up by its creator frees the application (see
/// [`Owner`]).
impl Drop for SharedCommand {
    fn drop(&mut self) {
        let application = lock(&self.0.meta)
            .application
            .as_ref()
            .and_then(Weak::upgrade);
        if let Some(application) = application
            && application.given_up.load(Ordering::Acquire)
        {
            ApplicationHandle(application).collect_cycle(Some(&self.0));
        }
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::new("UNKNOWN", "UNKNOWN")
    }
}

impl Application {
    /// `new Application($name, $version)`.
    pub fn new(name: &str, version: &str) -> Self {
        let handle = ApplicationHandle(Arc::new(State {
            core: Mutex::new(Core {
                name: name.to_owned(),
                version: version.to_owned(),
                definition: None,
                helper_set: None,
                default_command: "list".to_owned(),
                single_command: false,
                commands: Vec::new(),
                running_command: None,
                command_chain: None,
                command_loader: None,
                catch_exceptions: true,
                catch_errors: false,
                auto_exit: true,
                dispatcher: None,
                initialized: false,
                default_commands: None,
                argument_resolver: None,
                subclass: None,
                signal_registry: SignalRegistry::is_supported().then(SignalRegistry::new),
                signals_to_dispatch_event: if SignalRegistry::is_supported() {
                    vec![
                        pcntl::SIGINT,
                        pcntl::SIGQUIT,
                        pcntl::SIGTERM,
                        pcntl::SIGUSR1,
                        pcntl::SIGUSR2,
                        pcntl::SIGALRM,
                    ]
                } else {
                    Vec::new()
                },
                alarm_interval: None,
                container: None,
            }),
            given_up: AtomicBool::new(false),
            collecting: AtomicBool::new(false),
        }));
        Self {
            handle: handle.clone(),
            terminal: Terminal,
            _owner: Some(Owner(handle)),
        }
    }

    fn core(&self) -> MutexGuard<'_, Core> {
        lock(&self.handle.0.core)
    }

    /// `new Application($name, $version, $container)`.
    pub fn with_container(
        name: &str,
        version: &str,
        container: Arc<dyn ApplicationContainer>,
    ) -> Self {
        let application = Self::new(name, version);
        application.core().container = Some(container);
        application
    }

    /// Makes this application an instance of a subclass: `subclass`'s
    /// methods replace this class's (see [`ApplicationSubclass`]).
    pub fn set_subclass(&mut self, subclass: Arc<dyn ApplicationSubclass>) {
        self.core().subclass = Some(subclass);
    }

    /// The subclass this application is an instance of, if any.
    pub fn subclass(&self) -> Option<Arc<dyn ApplicationSubclass>> {
        self.core().subclass.clone()
    }

    /// `getSignalRegistry()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when signals are not supported.
    pub fn get_signal_registry(&self) -> Result<SignalRegistry> {
        self.handle.get_signal_registry()
    }

    /// `setSignalsToDispatchEvent(...$signalsToDispatchEvent)`.
    pub fn set_signals_to_dispatch_event(&mut self, signals_to_dispatch_event: &[i64]) {
        self.core().signals_to_dispatch_event = signals_to_dispatch_event.to_vec();
    }

    /// `setAlarmInterval($seconds)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when signals are not supported.
    pub fn set_alarm_interval(&mut self, seconds: Option<i64>) -> Result<()> {
        self.handle.set_alarm_interval(seconds)
    }

    /// `getAlarmInterval()`.
    pub fn get_alarm_interval(&self) -> Option<i64> {
        self.handle.get_alarm_interval()
    }

    /// `setDispatcher($dispatcher)`.
    pub fn set_dispatcher(&mut self, dispatcher: Arc<dyn EventDispatcherInterface>) {
        self.core().dispatcher = Some(dispatcher);
    }

    /// `getDispatcher()`.
    pub fn get_dispatcher(&self) -> Option<Arc<dyn EventDispatcherInterface>> {
        self.core().dispatcher.clone()
    }

    /// `setArgumentResolver($argumentResolver)`.
    pub fn set_argument_resolver(&mut self, argument_resolver: Arc<dyn ArgumentResolverInterface>) {
        self.core().argument_resolver = Some(argument_resolver);
    }

    /// `getArgumentResolver()`.
    pub fn get_argument_resolver(&self) -> Option<Arc<dyn ArgumentResolverInterface>> {
        self.core().argument_resolver.clone()
    }

    /// `setCommandLoader($commandLoader)`.
    pub fn set_command_loader(&mut self, command_loader: Arc<dyn CommandLoaderInterface>) {
        self.core().command_loader = Some(command_loader);
    }

    /// `run()` with no input and output: an `ArgvInput` over
    /// `$_SERVER['argv']` and a `ConsoleOutput`.
    pub fn run_default(&mut self) -> Result<i64> {
        let mut input = Input::argv_from_server(None)?;
        let mut output = ConsoleOutput::default();
        self.run(&mut input, &mut output)
    }

    /// `run($input, $output)`: runs the current application.
    ///
    /// Returns 0 if everything went fine, or an error code. An exception
    /// comes back as the `Err` when it is not caught.
    pub fn run(&mut self, input: &mut Input, output: &mut dyn OutputInterface) -> Result<i64> {
        self.run_using(input, output, Box::new(Self::do_run))
    }

    /// `run()`, calling `do_run` for `$this->doRun()`: a subclass's
    /// `doRun()` override.
    pub fn run_using(
        &mut self,
        input: &mut Input,
        output: &mut dyn OutputInterface,
        do_run: Box<DoRun<'_>>,
    ) -> Result<i64> {
        env::putenv("LINES", Some(&self.terminal.get_height().to_string()));
        env::putenv("COLUMNS", Some(&self.terminal.get_width().to_string()));

        let prev_shell_verbosity = (
            env::env("SHELL_VERBOSITY"),
            env::server("SHELL_VERBOSITY"),
            env::getenv("SHELL_VERBOSITY"),
        );

        self.configure_io(input, output);
        let result = do_run(self, input, output);
        let exit_code = match result {
            Ok(exit_code) => Ok(exit_code),
            Err(e) => {
                let (catch_exceptions, catch_errors) = {
                    let core = self.core();
                    (core.catch_exceptions, core.catch_errors)
                };
                if !e.is_error() && !catch_exceptions || e.is_error() && !catch_errors {
                    Err(e)
                } else {
                    let rendered = match output.get_error_output() {
                        Some(error_output) => self.render_throwable(&e, error_output),
                        None => self.render_throwable(&e, output),
                    };
                    rendered.map(|()| match e.code() {
                        code if code <= 0 => 1,
                        code => code,
                    })
                }
            }
        };

        // SHELL_VERBOSITY is set by Application::configureIO so we need to unset/reset it
        // to its previous value to avoid one command verbosity to spread to other commands
        env::set_env("SHELL_VERBOSITY", prev_shell_verbosity.0.as_deref());
        env::set_server("SHELL_VERBOSITY", prev_shell_verbosity.1.as_deref());
        env::putenv("SHELL_VERBOSITY", prev_shell_verbosity.2.as_deref());

        let exit_code = exit_code?;
        if self.is_auto_exit_enabled() {
            let code = i32::try_from(exit_code.min(255)).unwrap_or(255);
            std::process::exit(code);
        }

        Ok(exit_code)
    }

    /// `doRun($input, $output)`: runs the current application (a
    /// subclass's override when there is one).
    pub fn do_run(&mut self, input: &mut Input, output: &mut dyn OutputInterface) -> Result<i64> {
        match self.subclass() {
            Some(subclass) => subclass.do_run(self, input, output),
            None => self.parent_do_run(input, output),
        }
    }

    /// `Application::doRun()` itself, as a subclass's `parent::doRun()`
    /// calls it.
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    pub fn parent_do_run(
        &mut self,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        if input.has_parameter_option(&["--version", "-V"], true) {
            output.writeln(&self.get_long_version())?;

            return Ok(0);
        }

        // Makes ArgvInput::getFirstArgument() able to distinguish an option from an argument.
        match input.bind(self.get_definition()?) {
            // Errors must be ignored, full binding/validation happens later when the command is known.
            Err(e) if !e.is_console_exception() => return Err(e),
            _ => {}
        }

        let mut name = self.get_command_name(input)?;
        let mut want_helps = false;
        let mut help_input;
        let mut input = input;
        if input.has_parameter_option(&["--help", "-h"], true) {
            if is_falsy(name.as_deref()) {
                name = Some("help".to_owned());
                let mut parameters = php2rs_compatibility_tools::value::PhpArray::new();
                parameters.insert("command_name", self.default_command().into());
                help_input = Input::array(parameters, None)?;
                input = &mut help_input;
            } else {
                want_helps = true;
            }
        }

        let name = match name {
            Some(name) if !is_falsy(Some(&name)) => name,
            _ => {
                let name = self.default_command();
                self.with_definition(|definition| {
                    let description = definition
                        .get_argument("command")?
                        .get_description()
                        .to_owned();
                    let command = InputArgument::new(
                        "command",
                        Some(input_argument::OPTIONAL),
                        &description,
                        name.as_str().into(),
                        SuggestedValues::None,
                    )?;
                    let mut arguments = definition.get_arguments().to_vec();
                    match arguments.iter_mut().find(|a| a.get_name() == "command") {
                        Some(slot) => *slot = command,
                        None => arguments.push(command),
                    }
                    definition.set_arguments(arguments)
                })?;
                name
            }
        };

        self.core().running_command = None;
        // the command name MUST be the first element of the input
        let command = match self.find(&name) {
            Ok(command) => command,
            // the name is a namespace: an implicit node roots the walk, and lists when invoked bare
            Err(ConsoleError::CommandNotFound(..))
                if !self.get_tree_descendants(&name)?.is_empty() =>
            {
                self.implicit_command(&name)?
            }
            Err(e) => match e.alternatives() {
                Some([alternative])
                    if matches!(e, ConsoleError::CommandNotFound(..)) && input.is_interactive() =>
                {
                    let alternative = alternative.clone();
                    output.writeln("")?;
                    let formatted_block = FormatterHelper.format_block(
                        &[&format!("Command \"{name}\" is not defined.")],
                        "error",
                        true,
                    );
                    output.writeln(&formatted_block)?;
                    let confirmed = SymfonyStyle::new(input, output)?.confirm(
                        &format!("Do you want to run \"{alternative}\" instead? "),
                        false,
                    )?;
                    if !confirmed {
                        if self.core().dispatcher.is_some() {
                            let (event, _) = self.dispatch_error(e, None, input, output)?;
                            return Ok(event);
                        }

                        return Ok(1);
                    }

                    self.find(&alternative)?
                }
                _ => {
                    let mut e = e;
                    let mut exit_code = None;
                    if self.core().dispatcher.is_some() {
                        let (code, error) = self.dispatch_error(e, None, input, output)?;
                        if code == 0 {
                            return Ok(0);
                        }
                        exit_code = Some(code);
                        e = error;
                    }

                    if matches!(
                        e,
                        ConsoleError::CommandNotFound(..) | ConsoleError::NamespaceNotFound(..)
                    ) {
                        match self.find_namespace(&name) {
                            Ok(namespace) if !namespace.is_empty() && namespace != "0" => {
                                self.describe_namespace(&namespace, output)?;
                                return Ok(exit_code.unwrap_or(1));
                            }
                            Ok(_) | Err(ConsoleError::NamespaceNotFound(..)) => {}
                            Err(other) => return Err(other),
                        }
                    }

                    return Err(e);
                }
            },
        };

        let mut command = command.get_command()?;

        let mut chain = None;
        let mut leaf_input;
        match self.resolve_command_tree(&command, input) {
            Ok(Some((leaf, resolved_input, resolved_chain))) => {
                command = leaf;
                leaf_input = resolved_input;
                input = &mut leaf_input;
                chain = Some(resolved_chain);
            }
            Ok(None) => {}
            Err(e @ (ConsoleError::CommandNotFound(..) | ConsoleError::NamespaceNotFound(..))) => {
                if self.core().dispatcher.is_none() {
                    return Err(e);
                }
                let (code, error) = self.dispatch_error(e, None, input, output)?;
                return if code == 0 { Ok(0) } else { Err(error) };
            }
            Err(e) => return Err(e),
        }

        if want_helps {
            let help_command = self.get("help")?.get_command()?;
            if let Some(help) = help_command.lock().handler_mut::<HelpCommand>() {
                help.set_command(command);
            }
            command = help_command;
        }

        let chain =
            chain.unwrap_or_else(|| CommandChain::new(vec![(command.clone(), input.clone())]));
        let previous_chain = {
            let mut core = self.core();
            core.running_command = Some(command.clone());
            core.command_chain.replace(chain)
        };

        let result = self.do_run_command(&command, input, output);

        // $runningCommand is left as is when the command failed: renderThrowable() reports its synopsis
        let mut core = self.core();
        let ended = std::mem::replace(&mut core.command_chain, previous_chain);
        let ran = if result.is_ok() {
            core.running_command.take()
        } else {
            None
        };
        // Without the lock held: a command may hold anything.
        drop(core);
        drop((ended, ran));

        result
    }

    /// The node of a tree level that no command is registered at: its
    /// default behaviour applies, which lists the commands below it.
    pub(crate) fn implicit_command(&self, path: &str) -> Result<SharedCommand> {
        let mut command = Command::new(Some(path), None)?;
        command.set_application(Some(self.handle.clone()));
        Ok(command.into())
    }

    /// `getCommandChain()`: the commands resolved for the current
    /// invocation and their bound inputs, or `None` when no command is
    /// running.
    pub fn get_command_chain(&self) -> Option<CommandChain> {
        self.handle.get_command_chain()
    }

    /// `resolveCommandTree($command, $input)`: resolves a spaced
    /// sub-command invocation through the tree derived from registered
    /// names.
    ///
    /// The leaf command, the input it must run with and the resolved
    /// chain, or `None` when the resolved command has no registered
    /// descendants and the regular, flat pipeline applies.
    fn resolve_command_tree(
        &mut self,
        command: &SharedCommand,
        input: &Input,
    ) -> Result<Option<(SharedCommand, Input, CommandChain)>> {
        let mut path = command.name().unwrap_or_default();
        if self.is_single_command()
            || is_falsy(Some(&path))
            || self.get_tree_descendants(&path)?.is_empty()
        {
            return Ok(None);
        }

        let mut tokens = input
            .is_argv()
            .then(|| input.get_raw_tokens(false))
            .transpose()?;
        let mut node = self.has(&path)?.then(|| command.clone());
        let mut is_root = true;
        let mut application_options: Vec<String> = Vec::new();
        let mut levels: Vec<(SharedCommand, Input)> = Vec::new();

        loop {
            let application_definition = self.get_definition()?;
            let definition = tree_definition(node.as_ref(), &application_definition, is_root)?;

            let mut level_input = match &tokens {
                None => input.clone(),
                Some(tokens) => argv_of(tokens)?,
            };
            match level_input.bind(definition) {
                // the remaining tokens are the node's own: running it reports the error, unless it ignores validation errors
                Err(e) if e.is_console_exception() => break,
                bound => bound?,
            }
            let mut unparsed = level_input.get_unparsed_tokens();
            let consumed: Vec<String> = tokens.as_ref().map_or_default(|tokens| {
                tokens[..tokens.len().saturating_sub(unparsed.len())].to_vec()
            });

            if unparsed.first().is_none_or(|token| token == "--")
                || consumed.last().is_some_and(|token| token == "--")
            {
                // no sub-command given, or "--" marked the remaining tokens as this node's own arguments
                break;
            }

            let segment = unparsed.remove(0);
            let mut child_path = format!("{path}:{segment}");
            // an alias of the current node is not a sub-command
            let child = if self.has(&child_path)? {
                Some(self.get(&child_path)?).filter(|c| c.name().as_deref() != Some(&path))
            } else {
                None
            };

            if child.is_none() && self.get_tree_descendants(&child_path)?.is_empty() {
                if !has_own_arguments(node.as_ref()) && !ignores_validation_errors(node.as_ref())? {
                    return Err(self.unknown_segment_exception(&segment, &path)?);
                }

                // the segment names no sub-command: it starts the node's own arguments
                break;
            }

            application_options.extend(application_option_tokens(
                &application_definition,
                &level_input,
                &consumed,
            )?);
            if let Some(node) = &node {
                levels.push((node.get_command()?, level_input));
            }

            let is_leaf = if let Some(child) = &child {
                let name = child.name().unwrap_or_default();
                if !self.get_tree_descendants(&name)?.is_empty()
                    || self.get_tree_descendants(&child_path)?.is_empty()
                {
                    // an alias names the command it points to, unless that would orphan the sub-commands registered under it
                    child_path = name;
                }
                self.get_tree_descendants(&child_path)?.is_empty()
            } else {
                false
            };

            node = child;
            path = child_path;
            tokens = Some(unparsed);
            is_root = false;

            if is_leaf {
                break;
            }
        }

        if is_root {
            return Ok(None);
        }

        let command = if self.has(&path)? {
            self.get(&path)?.get_command()?
        } else {
            // implicit node: no command is registered at this level, its default behavior applies
            self.implicit_command(&path)?
        };

        let mut leaf_tokens = vec![path];
        leaf_tokens.append(&mut application_options);
        leaf_tokens.extend(tokens.unwrap_or_default());
        let mut leaf_input = argv_of(&leaf_tokens)?;
        leaf_input.set_interactive(input.is_interactive());
        if let Some(stream) = input.get_stream() {
            leaf_input.set_stream(stream.clone());
        }

        levels.push((command.clone(), leaf_input.clone()));

        Ok(Some((command, leaf_input, CommandChain::new(levels))))
    }

    /// `getTreeDescendants($path)`: the registered command names below the
    /// given path, `$path:` excluded.
    fn get_tree_descendants(&self, path: &str) -> Result<Vec<String>> {
        let (commands, loader) = {
            let core = self.core();
            (core.commands.clone(), core.command_loader.clone())
        };
        let mut names: Vec<String> = commands.iter().map(|(name, _)| name.clone()).collect();
        if let Some(loader) = loader {
            for name in loader.get_names()? {
                // the names below the path are only counted and listed
                // once per segment: a repeated one adds nothing
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }

        let prefix = format!("{path}:");
        names.retain(|name| {
            name.starts_with(&prefix)
                && *name != prefix
                && commands
                    .iter()
                    .find(|(n, _)| n == name)
                    .is_none_or(|(_, command)| command.name().as_deref() != Some(path))
        });
        Ok(names)
    }

    /// `createUnknownSegmentException($segment, $path)`.
    fn unknown_segment_exception(&mut self, segment: &str, path: &str) -> Result<ConsoleError> {
        let mut message = format!(
            "There is no command \"{segment}\" under \"{}\".",
            path.replace(':', " ")
        );

        let mut children: Vec<String> = Vec::new();
        for name in self.get_tree_descendants(path)? {
            if self.get(&name)?.is_hidden() {
                continue;
            }

            let child = name[path.len() + 1..]
                .split(':')
                .next()
                .unwrap_or_default()
                .to_owned();
            if !children.contains(&child) {
                children.push(child);
            }
        }

        let found = find_alternatives(segment, &children);
        let alternatives: Vec<String> = children
            .into_iter()
            .filter(|child| found.contains(child))
            .map(|child| format!("{path}:{child}"))
            .collect();
        if !alternatives.is_empty() {
            let _ = write!(
                message,
                "\n\nDid you mean one of these?\n    {}",
                alternatives.join("\n    ")
            );
        }

        Ok(ConsoleError::CommandNotFound(message, alternatives))
    }

    /// The list of a namespace's commands that `doRun()` writes, to the
    /// error output when there is one, when the name given is a namespace.
    fn describe_namespace(
        &mut self,
        namespace: &str,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let helper = DescriptorHelper::new();
        let options = DescribeOptions {
            format: Some("txt".to_owned()),
            raw_text: false,
            namespace: Some(namespace.to_owned()),
            short: false,
            ..DescribeOptions::default()
        };
        let output = match output.get_error_output() {
            Some(error_output) => error_output,
            None => output,
        };
        helper.describe(output, Describable::Application(self), &options, &mut None)
    }

    /// Dispatches `ConsoleEvents::ERROR`: the exit code and the error
    /// the listeners left.
    fn dispatch_error(
        &self,
        error: ConsoleError,
        command: Option<SharedCommand>,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<(i64, ConsoleError)> {
        let dispatcher = self.core().dispatcher.clone();
        let Some(dispatcher) = dispatcher else {
            return Ok((1, error));
        };
        let base = ConsoleEvent::new(command, input.take(), EventOutput::of(output));
        let mut event = ConsoleErrorEvent::new(base, error);
        let listeners = dispatcher.dispatch(&mut event, Some(console_events::ERROR));
        let exit_code = event.get_exit_code();
        let (base, error) = event.into_parts();
        let (event_input, event_output) = base.into_parts();
        *input = event_input;
        event_output.replay(output)?;
        listeners.map_err(ConsoleError::from_throwable)?;
        Ok((exit_code, error))
    }

    /// `reset()`: resets the container's `services_resetter`.
    ///
    /// # Errors
    ///
    /// The container's exception, or the resetter's.
    pub fn reset(&mut self) -> Result<()> {
        let Some(container) = self.core().container.clone() else {
            return Ok(());
        };
        if !container.has("services_resetter") {
            return Ok(());
        }
        let resetter = container.get("services_resetter")?;
        match resetter
            .as_object()
            .and_then(|object| object.call_method("reset", &[]))
        {
            Some(result) => result.map(drop).map_err(ConsoleError::Thrown),
            None => Err(ConsoleError::thrown_at(
                "Error",
                &format!(
                    "Call to undefined method {}::reset()",
                    resetter.debug_type()
                ),
                0,
                None,
                None,
            )),
        }
    }

    /// `areExceptionsCaught()`.
    pub fn are_exceptions_caught(&self) -> bool {
        self.core().catch_exceptions
    }

    /// `setCatchExceptions($boolean)`.
    pub fn set_catch_exceptions(&mut self, boolean: bool) {
        self.core().catch_exceptions = boolean;
    }

    /// `setCatchErrors($catchErrors)`.
    pub fn set_catch_errors(&mut self, catch_errors: bool) {
        self.core().catch_errors = catch_errors;
    }

    /// `isAutoExitEnabled()`.
    pub fn is_auto_exit_enabled(&self) -> bool {
        self.core().auto_exit
    }

    /// `setAutoExit($boolean)`.
    pub fn set_auto_exit(&mut self, boolean: bool) {
        self.core().auto_exit = boolean;
    }

    /// `renderThrowable($e, $output)`.
    pub fn render_throwable(
        &self,
        e: &ConsoleError,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        output.write_messages(&[""], true, VERBOSITY_QUIET)?;

        self.do_render_throwable(e, output)?;

        let running_command = self.core().running_command.clone();
        if let Some(command) = &running_command {
            let synopsis = command.lock().get_synopsis(false);
            let synopsis = sprintf_s(&synopsis, &[&self.get_name()])?;
            output.write_messages(
                &[&format!(
                    "<info>{}</info>",
                    OutputFormatter::escape(&synopsis)
                )],
                true,
                VERBOSITY_QUIET,
            )?;
            output.write_messages(&[""], true, VERBOSITY_QUIET)?;
        }
        Ok(())
    }

    /// `doRenderThrowable($e, $output)`.
    pub fn do_render_throwable(
        &self,
        e: &ConsoleError,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let mut current = Some(e.clone());
        while let Some(e) = current {
            let mut message = e
                .message()
                .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .to_owned();
            if let Some(binary) = env::server("SYMFONY_CLI_BINARY_NAME").filter(|b| !b.is_empty()) {
                message = message.replace(
                    "\"composer require ",
                    &format!("\"{binary} composer require "),
                );
            }
            let verbose = VERBOSITY_VERBOSE <= output.get_verbosity();
            let title = if message.is_empty() || verbose {
                let code = e.code();
                let code = if code == 0 {
                    String::new()
                } else {
                    format!(" ({code})")
                };
                format!("  [{}{code}]  ", e.class())
            } else {
                String::new()
            };
            let mut len = Helper::width(&title);

            let width = match self.terminal.get_width() {
                0 => i64::MAX,
                width => width - 1,
            };
            let mut lines: Vec<(String, usize)> = Vec::new();
            if !message.is_empty() {
                for line in split_lines(&message) {
                    for line in split_string_by_width(line, width - 4) {
                        // pre-format lines to get the right string length
                        let line_length = Helper::width(&line) + 4;
                        len = len.max(line_length);
                        lines.push((line, line_length));
                    }
                }
            }

            let mut messages: Vec<String> = Vec::new();
            let file = e.file();
            let line = e.line();
            if !e.is_console_exception() || verbose {
                let file = file
                    .as_deref()
                    .map(php2rs_compatibility_tools::value::path::basename_str)
                    .filter(|f| !f.is_empty())
                    .unwrap_or("n/a");
                let line = line
                    .filter(|l| *l != 0)
                    .map_or_else(|| "n/a".to_owned(), |l| l.to_string());
                messages.push(format!(
                    "<comment>{}</comment>",
                    OutputFormatter::escape(&format!("In {file} line {line}:"))
                ));
            }
            let empty_line = format!("<error>{}</error>", " ".repeat(len));
            messages.push(empty_line.clone());
            if message.is_empty() || verbose {
                messages.push(format!(
                    "<error>{title}{}</error>",
                    " ".repeat(len.saturating_sub(Helper::width(&title)))
                ));
            }
            for (text, line_length) in &lines {
                messages.push(format!(
                    "<error>  {}  {}</error>",
                    OutputFormatter::escape(text),
                    " ".repeat(len - line_length)
                ));
            }
            messages.push(empty_line);
            messages.push(String::new());

            let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
            output.write_messages(&messages, true, VERBOSITY_QUIET)?;

            if VERBOSITY_VERBOSE <= output.get_verbosity() {
                output.write_messages(
                    &["<comment>Exception trace:</comment>"],
                    true,
                    VERBOSITY_QUIET,
                )?;

                // the place the exception was thrown; Rust keeps no trace
                let file = file.unwrap_or_else(|| "n/a".to_owned());
                let line = line
                    .filter(|l| *l != 0)
                    .map_or_else(|| "n/a".to_owned(), |l| l.to_string());
                output.write_messages(
                    &[&format!("  at <info>{file}:{line}</info>")],
                    true,
                    VERBOSITY_QUIET,
                )?;

                output.write_messages(&[""], true, VERBOSITY_QUIET)?;
            }
            current = e.previous();
        }
        Ok(())
    }

    /// `configureIO($input, $output)`: configures the input and output
    /// instances based on the user arguments and options.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn configure_io(&self, input: &mut Input, output: &mut dyn OutputInterface) {
        if input.has_parameter_option(&["--ansi"], true) {
            output.set_decorated(true);
        } else if input.has_parameter_option(&["--no-ansi"], true) {
            output.set_decorated(false);
        }

        let verbose_value = input.get_parameter_option(&["--verbose"], Value::Bool(false), true);
        let verbose_is = |level: i64| matches!(verbose_value, Value::Int(v) if v == level);
        let mut shell_verbosity = if input.has_parameter_option(&["--silent"], true) {
            -2
        } else if input.has_parameter_option(&["--quiet", "-q"], true) {
            -1
        } else if input.has_parameter_option(&["-vvv"], true)
            || input.has_parameter_option(&["--verbose=3"], true)
            || verbose_is(3)
        {
            3
        } else if input.has_parameter_option(&["-vv"], true)
            || input.has_parameter_option(&["--verbose=2"], true)
            || verbose_is(2)
        {
            2
        } else if input.has_parameter_option(&["-v"], true)
            || input.has_parameter_option(&["--verbose=1"], true)
            || input.has_parameter_option(&["--verbose"], true)
            || verbose_value.is_truthy()
        {
            1
        } else {
            let value = env::env("SHELL_VERBOSITY")
                .or_else(|| env::server("SHELL_VERBOSITY"))
                .or_else(|| env::getenv("SHELL_VERBOSITY"))
                .unwrap_or_default();
            php2rs_compatibility_tools::value::ops::to_int(&Value::from(value.as_str()))
        };

        let verbosity = match shell_verbosity {
            -2 => VERBOSITY_SILENT,
            -1 => VERBOSITY_QUIET,
            1 => VERBOSITY_VERBOSE,
            2 => VERBOSITY_VERY_VERBOSE,
            3 => VERBOSITY_DEBUG,
            _ => {
                shell_verbosity = 0;
                output.get_verbosity()
            }
        };
        output.set_verbosity(verbosity);

        if 0 > shell_verbosity || input.has_parameter_option(&["--no-interaction", "-n"], true) {
            input.set_interactive(false);
        }

        let shell_verbosity = shell_verbosity.to_string();
        env::putenv("SHELL_VERBOSITY", Some(&shell_verbosity));
        env::set_env("SHELL_VERBOSITY", Some(&shell_verbosity));
        env::set_server("SHELL_VERBOSITY", Some(&shell_verbosity));
    }

    /// `doRunCommand($command, $input, $output)`: runs the current
    /// command, with the events when a dispatcher is set.
    pub fn do_run_command(
        &mut self,
        command: &SharedCommand,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        match self.subclass() {
            Some(subclass) => subclass.do_run_command(self, command, input, output),
            None => self.parent_do_run_command(command, input, output),
        }
    }

    /// `Application::doRunCommand()` itself, as a subclass's
    /// `parent::doRunCommand()` calls it.
    pub fn parent_do_run_command(
        &mut self,
        command: &SharedCommand,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let helper_set = command.lock().get_helper_set().cloned();
        for (_, helper) in helper_set.iter().flat_map(|set| set.iter()) {
            if let Some(aware) = helper.as_input_aware() {
                aware.set_input(input);
            }
        }
        let (command_signals, signalable) = {
            let command = command.lock();
            (command.get_subscribed_signals()?, command.signalable())
        };
        let dispatcher = self.core().dispatcher.clone();
        let signals_to_dispatch_event = self.core().signals_to_dispatch_event.clone();
        let signal_output: SignalOutput = Arc::default();
        let mut registered_signals = None;
        if !command_signals.is_empty()
            || dispatcher.is_some() && !signals_to_dispatch_event.is_empty()
        {
            let signal_registry = self.get_signal_registry()?;
            signal_registry.push_current_handlers()?;
            registered_signals = Some(signal_registry.clone());
            let registered = self.register_signal_handlers(&SignalHandling {
                signal_registry: &signal_registry,
                command,
                input,
                output: EventOutput::of(output),
                dispatcher: dispatcher.as_ref(),
                signals_to_dispatch_event: &signals_to_dispatch_event,
                command_signals,
                signalable,
                signal_output: &signal_output,
            });
            if let Err(e) = registered {
                signal_registry.pop_previous_handlers()?;
                return Err(e);
            }
        }
        let pop_signals = |output: &mut dyn OutputInterface| -> Result<()> {
            if let Some(signal_registry) = &registered_signals {
                signal_registry.pop_previous_handlers()?;
            }
            let written = std::mem::take(&mut *lock(&signal_output));
            for event_output in written {
                event_output.replay(output)?;
            }
            Ok(())
        };

        let Some(dispatcher) = dispatcher else {
            let result = command.lock().run(input, output);
            pop_signals(output)?;
            return result;
        };

        // bind before the console.command event, so the listeners have access to input options/arguments
        let bound = {
            let mut command = command.lock();
            command
                .merge_application_definition(true)
                .and_then(|()| input.bind(command.get_definition().clone()))
        };
        match bound {
            // ignore invalid options/arguments for now, to allow the event listeners to customize the InputDefinition
            Err(e) if !e.is_console_exception() => return Err(e),
            _ => {}
        }

        let base = ConsoleEvent::new(Some(command.clone()), input.take(), EventOutput::of(output));
        let mut event = ConsoleCommandEvent::new(base);
        let listeners = dispatcher.dispatch(&mut event, Some(console_events::COMMAND));
        let should_run = event.command_should_run();
        let (event_input, event_output) = event.into_inner().into_parts();
        *input = event_input;
        let written = event_output.replay(output);

        let result = listeners
            .map_err(ConsoleError::from_throwable)
            .and(written)
            .and_then(|()| {
                if should_run {
                    command.lock().run(input, output)
                } else {
                    Ok(console_command_event::RETURN_CODE_DISABLED)
                }
            });
        let outcome = match result {
            Ok(exit_code) => Ok((exit_code, None)),
            Err(e) => self
                .dispatch_error(e, Some(command.clone()), input, output)
                .map(|(exit_code, e)| (exit_code, (exit_code != 0).then_some(e))),
        };
        pop_signals(output)?;
        let (exit_code, error) = outcome?;

        // `$this->dispatcher`: the command may have set another one
        // (`cache:clear` does).
        let dispatcher = self.core().dispatcher.clone().unwrap_or(dispatcher);
        let base = ConsoleEvent::new(Some(command.clone()), input.take(), EventOutput::of(output));
        let mut event = ConsoleTerminateEvent::new(base, exit_code, None);
        let terminate_listeners = dispatcher.dispatch(&mut event, Some(console_events::TERMINATE));
        let exit_code = event.get_exit_code();
        let (event_input, event_output) = event.into_inner().into_parts();
        *input = event_input;
        event_output.replay(output)?;
        terminate_listeners.map_err(ConsoleError::from_throwable)?;

        if let Some(e) = error {
            return Err(e);
        }

        Ok(exit_code)
    }

    /// The handlers `doRunCommand()` registers: the application's
    /// signals, which dispatch the events, then the command's own.
    fn register_signal_handlers(&self, h: &SignalHandling<'_>) -> Result<()> {
        let mut command_signals = h.command_signals.clone();
        if let Some(dispatcher) = h.dispatcher {
            let output = &h.output;
            // We register application signals, so that we can dispatch the event
            for &signal in h.signals_to_dispatch_event {
                let event_base =
                    || ConsoleEvent::new(Some(h.command.clone()), h.input.clone(), output.clone());
                // When this application runs inside another application that handles the signal, the outer application decides if the process exits
                // Otherwise, exit with 128 + the signal number, the exit code a shell reports for a process killed by the signal
                let previous_handler = pcntl::pcntl_signal_get_handler(signal)?;
                let exit_code =
                    (!SignalRegistry::is_handler(&previous_handler)).then_some(128 + signal);
                let signal_event =
                    Mutex::new(ConsoleSignalEvent::new(event_base(), signal, exit_code));
                let alarm_event = (pcntl::SIGALRM == signal)
                    .then(|| Mutex::new(ConsoleAlarmEvent::new(event_base(), Some(0))));
                // The input and output state the terminate event gets.
                let terminate_parts = Mutex::new((h.input.clone(), output.clone()));
                let terminate_command = h.command.clone();
                let dispatcher = Arc::clone(dispatcher);
                let application = self.handle.clone();
                let command_signals = h.command_signals.clone();
                let signalable = h.signalable.clone();
                let signal_output = Arc::clone(h.signal_output);
                h.signal_registry.register(
                    signal,
                    Arc::new(move |signal, _has_next| {
                        let handle = || -> Result<Option<i64>> {
                            let mut exit_code = {
                                let mut signal_event = lock(&signal_event);
                                let listeners = dispatcher
                                    .dispatch(&mut *signal_event, Some(console_events::SIGNAL));
                                lock(&signal_output).push(signal_event.take_output());
                                listeners.map_err(ConsoleError::from_throwable)?;
                                signal_event.get_exit_code()
                            };

                            if let Some(alarm_event) = &alarm_event {
                                let mut alarm_event = lock(alarm_event);
                                match exit_code {
                                    Some(exit_code) => alarm_event.set_exit_code(exit_code)?,
                                    None => alarm_event.abort_exit(),
                                }
                                let listeners = dispatcher.dispatch(&mut *alarm_event, None);
                                lock(&signal_output).push(alarm_event.take_output());
                                listeners.map_err(ConsoleError::from_throwable)?;
                                exit_code = alarm_event.get_exit_code();
                            }

                            // If the command is signalable, we call the handleSignal() method
                            if command_signals.contains(&signal)
                                && let Some(signalable) = &signalable
                            {
                                exit_code = signalable.handle_signal(signal, exit_code)?;
                            }
                            Ok(exit_code)
                        };
                        let exit_code = handle();

                        // The next alarm is scheduled even when a listener or the command throws, or no alarm would follow
                        if pcntl::SIGALRM == signal {
                            application.schedule_alarm()?;
                        }

                        if let Some(exit_code) = exit_code? {
                            let (input, output) = lock(&terminate_parts).clone();
                            let mut event = ConsoleTerminateEvent::new(
                                ConsoleEvent::new(Some(terminate_command.clone()), input, output),
                                exit_code,
                                Some(signal),
                            );
                            dispatcher
                                .dispatch(&mut event, Some(console_events::TERMINATE))
                                .map_err(ConsoleError::from_throwable)?;

                            exit(event.get_exit_code());
                        }
                        Ok(())
                    }),
                )?;
            }

            // then we register command signals, but not if already handled after the dispatcher
            command_signals.retain(|signal| !h.signals_to_dispatch_event.contains(signal));
        }

        for signal in command_signals {
            let application = self.handle.clone();
            let signalable = h.signalable.clone();
            h.signal_registry.register(
                signal,
                Arc::new(move |signal, _has_next| {
                    if pcntl::SIGALRM == signal {
                        application.schedule_alarm()?;
                    }

                    if let Some(signalable) = &signalable
                        && let Some(exit_code) =
                            signalable.handle_signal(signal, Some(128 + signal))?
                    {
                        exit(exit_code);
                    }
                    Ok(())
                }),
            )?;
        }
        Ok(())
    }

    /// `getCommandName($input)`: the name of the command based on input.
    pub fn get_command_name(&self, input: &Input) -> Result<Option<String>> {
        if self.is_single_command() {
            return Ok(Some(self.default_command()));
        }
        input
            .get_first_argument()?
            .map(|v| {
                php2rs_compatibility_tools::value::ops::to_string(&v)
                    .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
            })
            .transpose()
            .map_err(ConsoleError::Thrown)
    }

    /// What a command's `getApplication()` returns.
    pub fn handle(&self) -> &ApplicationHandle {
        &self.handle
    }

    /// `setHelperSet($helperSet)`.
    pub fn set_helper_set(&mut self, helper_set: Arc<HelperSet>) {
        lock(&self.handle.0.core).helper_set = Some(helper_set);
    }

    /// `getHelperSet()`.
    pub fn get_helper_set(&self) -> Arc<HelperSet> {
        self.handle.get_helper_set()
    }

    /// `setDefinition($definition)`.
    pub fn set_definition(&mut self, definition: InputDefinition) {
        lock(&self.handle.0.core).definition = Some(definition);
    }

    /// `getDefinition()`: a copy.
    pub fn get_definition(&self) -> Result<InputDefinition> {
        self.handle.get_definition()
    }

    /// `getDefinition()` and changes made to it.
    pub fn with_definition<R>(
        &self,
        f: impl FnOnce(&mut InputDefinition) -> Result<R>,
    ) -> Result<R> {
        self.handle.with_definition(f)
    }

    /// `complete($input, $suggestions)`.
    pub fn complete(
        &mut self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.get_completion_type() == TYPE_ARGUMENT_VALUE
            && input.get_completion_name() == Some("command")
        {
            for (name, command) in self.all(None)? {
                let Some(command) = command.try_lock() else {
                    continue;
                };
                // skip hidden commands and aliased commands as they already get added below
                if command.is_hidden() || command.get_name() != Some(name.as_str()) {
                    continue;
                }
                let description = command.get_description();
                suggestions.suggest_value(&Value::Object(Arc::new(Suggestion::new(
                    command.get_name().unwrap_or_default(),
                    description,
                ))));
                for alias in command.get_aliases() {
                    suggestions.suggest_value(&Value::Object(Arc::new(Suggestion::new(
                        alias.as_str(),
                        description,
                    ))));
                }
            }
            return Ok(());
        }

        if input.get_completion_type() == TYPE_OPTION_NAME {
            suggestions.suggest_options(self.get_definition()?.get_options().to_vec());
        }

        let definition = self.get_definition()?;
        let name = input.get_completion_name().unwrap_or_default();
        if input.get_completion_type() == TYPE_OPTION_VALUE && definition.has_option(name) {
            definition.get_option(name)?.complete(input, suggestions)?;
        }
        Ok(())
    }

    /// `getHelp()` (a subclass's override when there is one).
    pub fn get_help(&self) -> String {
        match self.subclass() {
            Some(subclass) => subclass.get_help(self),
            None => self.parent_get_help(),
        }
    }

    /// `Application::getHelp()` itself, as a subclass's `parent::getHelp()`
    /// calls it.
    pub fn parent_get_help(&self) -> String {
        self.get_long_version()
    }

    /// `getName()`.
    pub fn get_name(&self) -> String {
        lock(&self.handle.0.core).name.clone()
    }

    /// `setName($name)`.
    pub fn set_name(&mut self, name: &str) {
        name.clone_into(&mut lock(&self.handle.0.core).name);
    }

    /// `getVersion()`.
    pub fn get_version(&self) -> String {
        lock(&self.handle.0.core).version.clone()
    }

    /// `setVersion($version)`.
    pub fn set_version(&mut self, version: &str) {
        version.clone_into(&mut lock(&self.handle.0.core).version);
    }

    /// `getLongVersion()` (a subclass's override when there is one).
    pub fn get_long_version(&self) -> String {
        match self.subclass() {
            Some(subclass) => subclass.get_long_version(self),
            None => self.parent_get_long_version(),
        }
    }

    /// `Application::getLongVersion()` itself, as a subclass's
    /// `parent::getLongVersion()` calls it.
    pub fn parent_get_long_version(&self) -> String {
        let (name, version) = (self.get_name(), self.get_version());
        let mut long_version = if name == "UNKNOWN" {
            "Console Tool".to_owned()
        } else if version == "UNKNOWN" {
            name
        } else {
            format!("{name} <info>{version}</info>")
        };

        let container = self.core().container.clone();
        if let Some(parameters) = container.as_deref().and_then(|c| c.parameters())
            && parameters.has_parameter("kernel.environment")
        {
            let text = |value: Result<Value>| {
                value
                    .ok()
                    .and_then(|v| v.to_php_string())
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            };
            let debug = parameters
                .get_parameter("kernel.debug")
                .is_ok_and(|v| v.is_truthy());
            let _ = write!(
                long_version,
                " (env: <comment>{}</>, debug: <comment>{}</>)",
                text(parameters.get_parameter("kernel.environment")),
                if debug { "true" } else { "false" }
            );
        }

        long_version
    }

    /// `register($name)`.
    pub fn register(&mut self, name: &str) -> Result<Option<SharedCommand>> {
        self.add_command(Command::new(Some(name), None)?)
    }

    /// `addCommands($commands)`.
    pub fn add_commands(&mut self, commands: Vec<SharedCommand>) -> Result<()> {
        for command in commands {
            self.add_command(command)?;
        }
        Ok(())
    }

    /// `addCommand($command)` with a callable: `new Command(null, $code)`.
    pub fn add_code(&mut self, code: Code) -> Result<Option<SharedCommand>> {
        self.add_command(Command::new(None, Some(code))?)
    }

    /// `addCommand($command)`.
    pub fn add_command(
        &mut self,
        command: impl Into<SharedCommand>,
    ) -> Result<Option<SharedCommand>> {
        let command = command.into();
        match self.subclass() {
            Some(subclass) => subclass.add_command(self, command),
            None => self.parent_add_command(command),
        }
    }

    /// `Application::addCommand()` itself, as a subclass's
    /// `parent::addCommand()` calls it.
    pub fn parent_add_command(
        &mut self,
        command: impl Into<SharedCommand>,
    ) -> Result<Option<SharedCommand>> {
        self.init()?;
        self.add_command_initialized(command.into())
    }

    fn add_command_initialized(&mut self, shared: SharedCommand) -> Result<Option<SharedCommand>> {
        if let Some(lazy) = &shared.0.lazy
            && lazy.real.get().is_none()
        {
            shared.lock_own().set_application(Some(self.handle.clone()));
            let is_enabled = match lazy.is_enabled {
                Some(is_enabled) => is_enabled,
                None => shared.get_command()?.lock().is_enabled(),
            };
            if !is_enabled {
                shared.lock_own().set_application(None);
                return Ok(None);
            }
            let name = match shared.name() {
                Some(name) if !name.is_empty() && name != "0" => name,
                _ => {
                    return Err(ConsoleError::Logic(format!(
                        "The command defined in \"{LAZY_COMMAND}\" cannot have an empty name."
                    )));
                }
            };
            let aliases = shared.aliases();
            self.set(name, shared.clone());
            for alias in aliases {
                self.set(alias, shared.clone());
            }
            return Ok(Some(shared));
        }

        let (name, aliases) = {
            let mut command = shared.lock();
            command.set_application(Some(self.handle.clone()));

            if !command.is_enabled() {
                command.set_application(None);
                return Ok(None);
            }

            // Will throw if the command is not correctly initialized.
            command.get_definition();

            let name = match command.get_name() {
                Some(name) if !name.is_empty() && name != "0" => name.to_owned(),
                _ => {
                    return Err(ConsoleError::Logic(format!(
                        "The command defined in \"{}\" cannot have an empty name.",
                        command.class()
                    )));
                }
            };
            (name, command.get_aliases().to_vec())
        };

        self.set(name, shared.clone());
        for alias in aliases {
            self.set(alias, shared.clone());
        }
        Ok(Some(shared))
    }

    /// `$this->commands[$name] = $command`: an existing key keeps its place.
    fn set(&mut self, name: String, command: SharedCommand) {
        let mut core = self.core();
        match core.commands.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = command,
            None => core.commands.push((name, command)),
        }
    }

    fn lookup(&self, name: &str) -> Option<SharedCommand> {
        self.core()
            .commands
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c.clone())
    }

    /// `get($name)` (a subclass's override when there is one).
    pub fn get(&mut self, name: &str) -> Result<SharedCommand> {
        match self.subclass() {
            Some(subclass) => subclass.get(self, name),
            None => self.parent_get(name),
        }
    }

    /// `Application::get()` itself, as a subclass's `parent::get()`
    /// calls it.
    pub fn parent_get(&mut self, name: &str) -> Result<SharedCommand> {
        self.init()?;

        if !self.has(name)? {
            return Err(ConsoleError::CommandNotFound(
                format!("The command \"{name}\" does not exist."),
                Vec::new(),
            ));
        }

        // When the command has a different name than the one used at the command loader level
        self.lookup(name).ok_or_else(|| {
            ConsoleError::CommandNotFound(
                format!(
                    "The \"{name}\" command cannot be found because it is registered under multiple names. Make sure you don't set a different name via constructor or \"setName()\"."
                ),
                Vec::new(),
            )
        })
    }

    /// `has($name)`.
    pub fn has(&mut self, name: &str) -> Result<bool> {
        self.init()?;
        if self.lookup(name).is_some() {
            return Ok(true);
        }
        let loader = self.core().command_loader.clone();
        let Some(loader) = loader else {
            return Ok(false);
        };
        Ok(loader.has(name)? && self.add_command(loader.get(name)?)?.is_some())
    }

    /// `getNamespaces()` (a subclass's override when there is one).
    pub fn get_namespaces(&mut self) -> Result<Vec<String>> {
        match self.subclass() {
            Some(subclass) => subclass.get_namespaces(self),
            None => self.parent_get_namespaces(),
        }
    }

    /// `Application::getNamespaces()` itself, as a subclass's
    /// `parent::getNamespaces()` calls it.
    pub fn parent_get_namespaces(&mut self) -> Result<Vec<String>> {
        let mut namespaces: Vec<String> = Vec::new();
        for (_, command) in self.all(None)? {
            if command.is_hidden() {
                continue;
            }
            let names =
                std::iter::once(command.name().unwrap_or_default()).chain(command.aliases());
            for name in names {
                for namespace in extract_all_namespaces(&name) {
                    // array_unique(array_filter(...)): "" and "0" dropped
                    if !namespace.is_empty() && namespace != "0" && !namespaces.contains(&namespace)
                    {
                        namespaces.push(namespace);
                    }
                }
            }
        }
        Ok(namespaces)
    }

    /// `findNamespace($namespace)`.
    pub fn find_namespace(&mut self, namespace: &str) -> Result<String> {
        let all_namespaces = self.get_namespaces()?;
        let mut namespaces: Vec<String> = all_namespaces
            .iter()
            .filter(|n| abbreviation_matches(namespace, n, false, false))
            .cloned()
            .collect();

        if namespaces.is_empty() {
            let mut message =
                format!("There are no commands defined in the \"{namespace}\" namespace.");
            let alternatives = find_alternatives(namespace, &all_namespaces);
            if !alternatives.is_empty() {
                if alternatives.len() == 1 {
                    message.push_str("\n\nDid you mean this?\n    ");
                } else {
                    message.push_str("\n\nDid you mean one of these?\n    ");
                }
                message.push_str(&alternatives.join("\n    "));
            }
            return Err(ConsoleError::NamespaceNotFound(message, alternatives));
        }

        let exact = namespaces.iter().any(|n| n == namespace);
        if namespaces.len() > 1 && !exact {
            sort_strings(&mut namespaces);
            return Err(ConsoleError::NamespaceNotFound(
                format!(
                    "The namespace \"{namespace}\" is ambiguous.\nDid you mean one of these?\n{}.",
                    abbreviation_suggestions(&namespaces)
                ),
                namespaces,
            ));
        }

        Ok(if exact {
            namespace.to_owned()
        } else {
            namespaces.swap_remove(0)
        })
    }

    /// `find($name)` (a subclass's override when there is one).
    pub fn find(&mut self, name: &str) -> Result<SharedCommand> {
        match self.subclass() {
            Some(subclass) => subclass.find(self, name),
            None => self.parent_find(name),
        }
    }

    /// `Application::find()` itself, as a subclass's `parent::find()`
    /// calls it.
    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    pub fn parent_find(&mut self, name: &str) -> Result<SharedCommand> {
        self.init()?;

        let registered: Vec<SharedCommand> = self
            .core()
            .commands
            .iter()
            .map(|(_, c)| c.clone())
            .collect();
        for command in registered {
            let aliases = command.aliases();
            for alias in aliases {
                if !self.has(&alias)? {
                    self.set(alias, command.clone());
                }
            }
        }

        if self.has(name)? {
            return self.get(name);
        }

        let loader = self.core().command_loader.clone();
        let mut all_commands: Vec<String> = match &loader {
            Some(loader) => loader.get_names()?,
            None => Vec::new(),
        };
        all_commands.extend(self.core().commands.iter().map(|(n, _)| n.clone()));
        let mut commands: Vec<String> = all_commands
            .iter()
            .filter(|c| abbreviation_matches(name, c, false, false))
            .cloned()
            .collect();
        if commands.is_empty() {
            commands = all_commands
                .iter()
                .filter(|c| abbreviation_matches(name, c, true, false))
                .cloned()
                .collect();
        }

        sort_strings(&mut commands);

        // if no commands matched or we just matched namespaces
        if commands.is_empty()
            || !commands
                .iter()
                .any(|c| abbreviation_matches(name, c, true, true))
        {
            if let Some(pos) = name.rfind(':') {
                // check if a namespace exists and contains commands
                self.find_namespace(&name[..pos])?;
            }

            let mut message = format!("Command \"{name}\" is not defined.");

            let mut alternatives = find_alternatives(name, &all_commands);
            if !alternatives.is_empty() {
                // remove hidden commands
                let mut visible = Vec::with_capacity(alternatives.len());
                for alternative in alternatives {
                    if !self.get(&alternative)?.is_hidden() {
                        visible.push(alternative);
                    }
                }
                alternatives = visible;
                if !alternatives.is_empty() {
                    let _ = write!(
                        message,
                        "\n\nDid you mean {}?\n    {}",
                        if alternatives.len() == 1 {
                            "this"
                        } else {
                            "one of these"
                        },
                        alternatives.join("\n    ")
                    );
                }
            }

            return Err(ConsoleError::CommandNotFound(message, alternatives));
        }

        // $commandList: the registered commands, and those the loader
        // gives when they are first needed
        let mut command_list: Vec<(String, SharedCommand)> = self.core().commands.clone();
        let mut entry = |name_or_alias: &str| -> Result<SharedCommand> {
            if let Some((_, command)) = command_list.iter().find(|(n, _)| n == name_or_alias) {
                return Ok(command.clone());
            }
            let command = match &loader {
                Some(loader) => loader.get(name_or_alias)?,
                None => {
                    return Err(ConsoleError::CommandNotFound(
                        format!("The command \"{name_or_alias}\" does not exist."),
                        Vec::new(),
                    ));
                }
            };
            command_list.push((name_or_alias.to_owned(), command.clone()));
            Ok(command)
        };
        let mut command_name = |name_or_alias: &str| -> Result<String> {
            Ok(entry(name_or_alias)?.name().unwrap_or_default())
        };

        // filter out aliases for commands which are already on the list
        if commands.len() > 1 {
            let snapshot = commands.clone();
            let mut kept: Vec<String> = Vec::new();
            for name_or_alias in &snapshot {
                let name = command_name(name_or_alias)?;
                let keep = name == *name_or_alias || !snapshot.contains(&name);
                if keep && !kept.contains(name_or_alias) {
                    kept.push(name_or_alias.clone());
                }
            }
            commands = kept;
        }

        // check whether all commands left are aliases to the same one
        if commands.len() > 1 {
            let mut unique: Vec<String> = Vec::new();
            for name_or_alias in &commands {
                let name = command_name(name_or_alias)?;
                if !unique.contains(&name) {
                    unique.push(name);
                }
            }
            if unique.len() == 1 {
                commands = unique;
            }
        }

        if commands.len() > 1 {
            sort_strings(&mut commands);
            let usable_width = self.terminal.get_width() - 10;
            let max_len = commands.iter().map(|c| Helper::width(c)).max().unwrap_or(0);
            let mut abbrevs: Vec<String> = Vec::new();
            let mut visible: Vec<String> = Vec::new();
            for cmd in &commands {
                let command = entry(cmd)?;
                if command.is_hidden() {
                    continue;
                }
                visible.push(cmd.clone());
                let pad = max_len - Helper::width(cmd);
                let abbrev = format!("{cmd}{} {}", " ".repeat(pad), command.description());
                abbrevs.push(if Helper::width(&abbrev) as i64 > usable_width {
                    format!("{}...", Helper::substr_to_width(&abbrev, usable_width - 3))
                } else {
                    abbrev
                });
            }
            commands = visible;

            if commands.len() > 1 {
                return Err(ConsoleError::CommandNotFound(
                    format!(
                        "Command \"{name}\" is ambiguous.\nDid you mean one of these?\n{}",
                        abbreviation_suggestions(&abbrevs)
                    ),
                    commands,
                ));
            }
        }

        let command = match commands.first() {
            Some(first) => Some(self.get(first)?),
            None => None,
        };
        match command {
            Some(command) if !command.is_hidden() => Ok(command),
            _ => Err(ConsoleError::CommandNotFound(
                format!("The command \"{name}\" does not exist."),
                Vec::new(),
            )),
        }
    }

    /// `all($namespace)`: names (and aliases) with their commands (a
    /// subclass's override when there is one).
    pub fn all(&mut self, namespace: Option<&str>) -> Result<Vec<(String, SharedCommand)>> {
        match self.subclass() {
            Some(subclass) => subclass.all(self, namespace),
            None => self.parent_all(namespace),
        }
    }

    /// `Application::all()` itself, as a subclass's `parent::all()`
    /// calls it.
    pub fn parent_all(&mut self, namespace: Option<&str>) -> Result<Vec<(String, SharedCommand)>> {
        self.init()?;
        let loader = self.core().command_loader.clone();
        let loader_names = match &loader {
            Some(loader) => Some(loader.get_names()?),
            None => None,
        };

        let Some(namespace) = namespace else {
            let Some(loader_names) = loader_names else {
                return Ok(self.core().commands.clone());
            };

            let mut commands = self.core().commands.clone();
            for name in loader_names {
                if !commands.iter().any(|(n, _)| *n == name) && self.has(&name)? {
                    let command = self.get(&name)?;
                    commands.push((name, command));
                }
            }

            return Ok(commands);
        };

        let limit = namespace.matches(':').count() + 1;
        let mut commands: Vec<(String, SharedCommand)> = self
            .core()
            .commands
            .iter()
            .filter(|(name, _)| extract_namespace(name, Some(limit)) == namespace)
            .cloned()
            .collect();

        for name in loader_names.unwrap_or_default() {
            if !commands.iter().any(|(n, _)| *n == name)
                && extract_namespace(&name, Some(limit)) == namespace
                && self.has(&name)?
            {
                let command = self.get(&name)?;
                commands.push((name, command));
            }
        }

        Ok(commands)
    }

    /// `getAbbreviations($names)`.
    pub fn get_abbreviations(names: &[&str]) -> Vec<(String, Vec<String>)> {
        let mut abbrevs: Vec<(String, Vec<String>)> = Vec::new();
        for name in names {
            for len in (1..=name.len()).rev() {
                // substr() cuts bytes
                let abbrev = String::from_utf8_lossy(&name.as_bytes()[..len]).into_owned();
                match abbrevs.iter_mut().find(|(a, _)| *a == abbrev) {
                    Some((_, list)) => list.push((*name).to_owned()),
                    None => abbrevs.push((abbrev, vec![(*name).to_owned()])),
                }
            }
        }
        abbrevs
    }

    /// `extractNamespace($name, $limit)`.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn extract_namespace(&self, name: &str, limit: Option<usize>) -> String {
        extract_namespace(name, limit)
    }

    /// A subclass's `getDefaultCommands()`: the commands registered in
    /// place of `help`, `list`, `_complete` and `completion`, before the
    /// first lookup.
    pub fn set_default_commands(&mut self, commands: Vec<SharedCommand>) {
        self.core().default_commands = Some(commands);
    }

    /// `setDefaultCommand($commandName, $isSingleCommand)`.
    pub fn set_default_command(
        &mut self,
        command_name: &str,
        is_single_command: bool,
    ) -> Result<&mut Self> {
        let default = command_name
            .trim_start_matches('|')
            .split('|')
            .next()
            .unwrap_or_default()
            .to_owned();
        lock(&self.handle.0.core).default_command = default;

        if is_single_command {
            // Ensure the command exist
            self.find(command_name)?;
            lock(&self.handle.0.core).single_command = true;
        }
        Ok(self)
    }

    /// The default command's name (PHP's private `$defaultCommand`).
    pub fn default_command(&self) -> String {
        lock(&self.handle.0.core).default_command.clone()
    }

    /// `isSingleCommand()`.
    pub fn is_single_command(&self) -> bool {
        self.handle.is_single_command()
    }

    fn init(&mut self) -> Result<()> {
        if std::mem::replace(&mut self.core().initialized, true) {
            return Ok(());
        }
        let default_commands = self.core().default_commands.take();
        let commands = match default_commands {
            Some(commands) => commands,
            None => default_commands::all()?
                .into_iter()
                .map(SharedCommand::from)
                .collect(),
        };
        for command in commands {
            self.add_command(command)?;
        }

        self.register_container_services()
    }

    /// `registerContainerServices()`.
    fn register_container_services(&mut self) -> Result<()> {
        let Some(container) = self.core().container.clone() else {
            return Ok(());
        };

        if container.has("event_dispatcher") {
            let service = container.get("event_dispatcher")?;
            let dispatcher = container
                .dispatcher_of(&service)
                .ok_or_else(|| type_error(SET_DISPATCHER, &service))?;
            self.set_dispatcher(dispatcher);
        }
        if container.has("console.argument_resolver") {
            let service = container.get("console.argument_resolver")?;
            let resolver = container
                .argument_resolver_of(&service)
                .ok_or_else(|| type_error(SET_ARGUMENT_RESOLVER, &service))?;
            self.set_argument_resolver(resolver);
        }
        if container.has("console.command_loader") {
            let service = container.get("console.command_loader")?;
            let loader = container
                .command_loader_of(&service)
                .ok_or_else(|| type_error(SET_COMMAND_LOADER, &service))?;
            self.set_command_loader(loader);
        }

        let ids = |name: &str| -> Result<Value> {
            match container.parameters() {
                None if container.has(name) => container.get(name),
                Some(parameters) if parameters.has_parameter(name) => {
                    parameters.get_parameter(name)
                }
                _ => Ok(Value::Array(PhpArray::new())),
            }
        };
        let command_ids = ids("console.command.ids")?;
        if !command_ids.is_truthy() {
            return Ok(());
        }
        let lazy_command_ids = ids("console.lazy_command.ids")?;

        let command_ids: Vec<Value> = command_ids
            .as_array()
            .map_or_else(Vec::new, |ids| ids.values().cloned().collect());
        for id in command_ids {
            let id = id
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            // isset($lazyCommandIds[$id])
            let is_lazy = lazy_command_ids.as_array().is_some_and(|lazy| {
                lazy.get(&Key::from(id.as_str()))
                    .is_some_and(|v| !matches!(v, Value::Null))
            });
            if !is_lazy {
                let service = container.get(&id)?;
                let command = SharedCommand::from_value(&service)
                    .ok_or_else(|| type_error(ADD_COMMAND, &service))?;
                self.add_command(command)?;
            }
        }
        Ok(())
    }
}

const SET_DISPATCHER: &str = "Symfony\\Component\\Console\\Application::setDispatcher(): Argument #1 ($dispatcher) must be of type ?Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";
const SET_ARGUMENT_RESOLVER: &str = "Symfony\\Component\\Console\\Application::setArgumentResolver(): Argument #1 ($argumentResolver) must be of type Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolverInterface";
const SET_COMMAND_LOADER: &str = "Symfony\\Component\\Console\\Application::setCommandLoader(): Argument #1 ($commandLoader) must be of type Symfony\\Component\\Console\\CommandLoader\\CommandLoaderInterface";
const ADD_COMMAND: &str = "Symfony\\Component\\Console\\Application::addCommand(): Argument #1 ($command) must be of type Symfony\\Component\\Console\\Command\\Command|callable";

/// PHP's `TypeError` for a parameter given `value`.
fn type_error(message: &str, value: &Value) -> ConsoleError {
    ConsoleError::thrown_at(
        "TypeError",
        &format!("{message}, {} given", value.value_name()),
        0,
        None,
        None,
    )
}

/// `Application::getDefaultInputDefinition()` itself, as a subclass's
/// `parent::getDefaultInputDefinition()` calls it.
///
/// # Errors
///
/// None in practice: the default options are valid.
pub fn default_input_definition(default_command: &str) -> Result<InputDefinition> {
    let flag = |name: &str, shortcut: Shortcut<'_>, description: &str| -> Result<Item> {
        Ok(InputOption::new(
            name,
            shortcut,
            Some(input_option::VALUE_NONE),
            description,
            Value::Null,
            SuggestedValues::None,
        )?
        .into())
    };
    InputDefinition::new(vec![
        InputArgument::new(
            "command",
            Some(input_argument::REQUIRED),
            "The command to execute",
            Value::Null,
            SuggestedValues::None,
        )?
        .into(),
        flag(
            "--help",
            Shortcut::One("-h"),
            &format!(
                "Display help for the given command. When no command is given display help for the <info>{default_command}</info> command"
            ),
        )?,
        flag("--silent", Shortcut::None, "Do not output any message")?,
        flag(
            "--quiet",
            Shortcut::One("-q"),
            "Only errors are displayed. All other output is suppressed",
        )?,
        flag(
            "--verbose",
            Shortcut::One("-v|vv|vvv"),
            "Increase the verbosity of messages: 1 for normal output, 2 for more verbose output and 3 for debug",
        )?,
        flag(
            "--version",
            Shortcut::One("-V"),
            "Display this application version",
        )?,
        InputOption::new(
            "--ansi",
            Shortcut::One(""),
            Some(input_option::VALUE_NEGATABLE),
            "Force (or disable --no-ansi) ANSI output",
            Value::Null,
            SuggestedValues::None,
        )?
        .into(),
        flag(
            "--no-interaction",
            Shortcut::One("-n"),
            "Do not ask any interactive question",
        )?,
    ])
}

/// `getDefaultHelperSet()`: the formatter, debug formatter, process and
/// question helpers.
pub fn default_helper_set() -> Arc<HelperSet> {
    Arc::new(HelperSet::new(vec![
        (None, Arc::new(FormatterHelper)),
        (None, Arc::new(DebugFormatterHelper::new())),
        (None, Arc::new(ProcessHelper::new())),
        (None, Arc::new(QuestionHelper::new())),
    ]))
}

/// `!$name`: null, "" and "0" are false.
fn is_falsy(name: Option<&str>) -> bool {
    matches!(name, None | Some("" | "0"))
}

/// `preg_split('/\r?\n/', $message)`.
fn split_lines(message: &str) -> Vec<&str> {
    message
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

/// `new ArgvInput(['', ...$tokens])`.
pub(crate) fn argv_of(tokens: &[String]) -> Result<Input> {
    let argv: Vec<&str> = std::iter::once("")
        .chain(tokens.iter().map(String::as_str))
        .collect();
    Input::argv(&argv, None)
}

/// The definition a tree level is bound with: the node's own options and
/// the application's, and the application's arguments for the first level.
pub(crate) fn tree_definition(
    node: Option<&SharedCommand>,
    application: &InputDefinition,
    is_root: bool,
) -> Result<InputDefinition> {
    let mut definition = InputDefinition::default();
    if let Some(node) = node {
        definition.set_options(node.native_definition().get_options().to_vec())?;
        definition.add_options(application.get_options().to_vec())?;
    } else {
        definition.set_options(application.get_options().to_vec())?;
    }
    if is_root {
        definition.set_arguments(application.get_arguments().to_vec())?;
    }
    definition.set_ignore_extra_arguments(true);
    Ok(definition)
}

/// `$node?->getNativeDefinition()->getArguments()`, tested for truth.
pub(crate) fn has_own_arguments(node: Option<&SharedCommand>) -> bool {
    node.is_some_and(|node| !node.native_definition().get_arguments().is_empty())
}

/// `ignoresValidationErrors($command)`.
fn ignores_validation_errors(command: Option<&SharedCommand>) -> Result<bool> {
    Ok(match command {
        Some(command) => command.get_command()?.ignores_validation_errors(),
        None => false,
    })
}

/// `getApplicationOptionTokens($input, $consumed)`: the application options
/// bound at a tree level as tokens, so that the leaf input carries them
/// too.
fn application_option_tokens(
    definition: &InputDefinition,
    input: &Input,
    consumed: &[String],
) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    for option in definition.get_options() {
        let name = option.get_name();
        let value = input.get_option(name)?;
        if value == *option.get_default() {
            continue;
        }

        if !option.accept_value() {
            // the token is replayed as it was given, so that a repeated shortcut such as "-vv" keeps its meaning
            let long = format!("--{name}");
            let given: Vec<String> = option
                .get_shortcut()
                .unwrap_or_default()
                .split('|')
                .filter(|shortcut| !is_falsy(Some(shortcut)))
                .map(|shortcut| format!("-{shortcut}"))
                .collect();
            tokens.push(if value.is_truthy() {
                consumed
                    .iter()
                    .find(|token| **token == long || given.contains(token))
                    .cloned()
                    .unwrap_or(long)
            } else {
                format!("--no-{name}")
            });
        } else if value.is_null() {
            tokens.push(format!("--{name}"));
        } else {
            let text = |v: &Value| {
                v.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned())
            };
            match &value {
                Value::Array(values) => {
                    tokens.extend(values.values().map(|v| format!("--{name}={}", text(v))));
                }
                value => tokens.push(format!("--{name}={}", text(value))),
            }
        }
    }
    Ok(tokens)
}

/// `splitStringByWidth($string, $width)`: the lines of at most `$width`
/// columns, broken after a word where there is one, each but a single one
/// padded to `$width` bytes (`str_pad()`). A Rust string is always valid
/// UTF-8, so the `wordwrap()` branch for other encodings is never taken.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn split_string_by_width(string: &str, width: i64) -> Vec<String> {
    let width = width.max(0) as usize;
    // str_split is not suitable for multi-byte characters, we should use preg_split to get char array properly.
    // additionally, array_slice() is not enough as some character has doubled width.
    // we need a function to split string not by character count but by string width
    let pad = |line: &str| format!("{line}{}", " ".repeat(width.saturating_sub(line.len())));
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    // `.` matches no newline: preg_match() takes the runs between them.
    for char in string.split('\n').next().unwrap_or_default().chars() {
        // spaces that follow a word never start a new line: they are dropped when the line breaks on them
        let after_word = char == ' ' && line.bytes().any(|b| b != b' ');
        line.push(char);
        if after_word || Helper::width(&line) <= width {
            continue;
        }
        line.pop();

        let head = line
            .rfind(' ')
            .map(|i| (line[..i].trim_end_matches(' '), i))
            .filter(|(head, _)| !head.is_empty());
        if let Some((head, i)) = head {
            // break the line after its last word
            lines.push(pad(head));
            line = format!("{}{char}", &line[i + 1..]);
        } else {
            // cut a word that is wider than the line
            lines.push(pad(&line));
            line = char.to_string();
        }
    }

    if Helper::width(&line) > width {
        line.truncate(line.trim_end_matches(' ').len());
    }

    let last = if lines.is_empty() { line } else { pad(&line) };
    lines.push(last);
    lines
}

/// `getAbbreviationSuggestions($abbrevs)`.
fn abbreviation_suggestions(abbrevs: &[String]) -> String {
    format!("    {}", abbrevs.join("\n    "))
}

/// `explode(':', $name, -1)`: the parts before the last colon.
fn namespace_parts(name: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = name.split(':').collect();
    parts.pop();
    parts
}

/// `extractNamespace($name, $limit)`.
fn extract_namespace(name: &str, limit: Option<usize>) -> String {
    let parts = namespace_parts(name);
    let parts = match limit {
        Some(limit) => &parts[..limit.min(parts.len())],
        None => &parts[..],
    };
    parts.join(":")
}

/// `extractAllNamespaces($name)`.
fn extract_all_namespaces(name: &str) -> Vec<String> {
    let mut namespaces: Vec<String> = Vec::new();
    for part in namespace_parts(name) {
        let namespace = match namespaces.last() {
            Some(last) => format!("{last}:{part}"),
            None => part.to_owned(),
        };
        namespaces.push(namespace);
    }
    namespaces
}

/// `preg_match('{^'.$expr.'}', $candidate)` where `$expr` is
/// `implode('[^:]*:', array_map('preg_quote', explode(':', $name))).'[^:]*'`:
/// each colon-separated part of the name starts the candidate's part at
/// the same place. With `full` (`$` added), the candidate has no more
/// parts than the name. `caseless` is `/i` (ASCII, no `/u`).
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the upstream PHP signature's bool parameters"
)]
fn abbreviation_matches(name: &str, candidate: &str, caseless: bool, full: bool) -> bool {
    let wanted: Vec<&str> = name.split(':').collect();
    let parts: Vec<&str> = candidate.split(':').collect();
    if parts.len() < wanted.len() || (full && parts.len() != wanted.len()) {
        return false;
    }
    wanted.iter().zip(&parts).all(|(w, p)| {
        let (w, p) = (w.as_bytes(), p.as_bytes());
        p.len() >= w.len()
            && if caseless {
                p[..w.len()].eq_ignore_ascii_case(w)
            } else {
                &p[..w.len()] == w
            }
    })
}

/// `findAlternatives($name, $collection)`.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn find_alternatives(name: &str, collection: &[String]) -> Vec<String> {
    const THRESHOLD: f64 = 1e3;
    fn entry<'a>(alternatives: &'a mut [(String, f64)], name: &str) -> Option<&'a mut f64> {
        alternatives
            .iter_mut()
            .find(|(n, _)| n == name)
            .map(|(_, lev)| lev)
    }

    let mut alternatives: Vec<(String, f64)> = Vec::new();

    let collection_parts: Vec<(&String, Vec<&str>)> = collection
        .iter()
        .map(|item| (item, item.split(':').collect()))
        .collect();

    for (i, subname) in name.split(':').enumerate() {
        for (collection_name, parts) in &collection_parts {
            let exists = entry(&mut alternatives, collection_name).is_some();
            let Some(part) = parts.get(i) else {
                if let Some(lev) = entry(&mut alternatives, collection_name) {
                    *lev += THRESHOLD;
                }
                continue;
            };

            let lev = levenshtein(subname.as_bytes(), part.as_bytes()) as f64;
            if lev <= subname.len() as f64 / 3.0 || (!subname.is_empty() && part.contains(subname))
            {
                match entry(&mut alternatives, collection_name) {
                    Some(existing) => *existing += lev,
                    None => alternatives.push(((*collection_name).clone(), lev)),
                }
            } else if exists && let Some(existing) = entry(&mut alternatives, collection_name) {
                *existing += THRESHOLD;
            }
        }
    }

    for item in collection {
        let lev = levenshtein(name.as_bytes(), item.as_bytes()) as f64;
        if lev <= name.len() as f64 / 3.0 || item.contains(name) {
            match entry(&mut alternatives, item) {
                Some(existing) => *existing -= lev,
                None => alternatives.push((item.clone(), lev)),
            }
        }
    }

    alternatives.retain(|(_, lev)| *lev < 2.0 * THRESHOLD);
    alternatives.sort_by(|(a, _), (b, _)| strnatcasecmp(a.as_bytes(), b.as_bytes()));
    alternatives.into_iter().map(|(n, _)| n).collect()
}

#[cfg(test)]
mod tests {
    use super::abbreviation_matches;

    #[test]
    fn abbreviations() {
        assert!(abbreviation_matches("f", "foo:bar", false, false));
        assert!(abbreviation_matches("f:b", "foo:bar", false, false));
        assert!(abbreviation_matches("f:b", "foo:bar:baz", false, false));
        assert!(!abbreviation_matches("f:b", "foo:bar:baz", false, true));
        assert!(!abbreviation_matches("foo:bar", "foo", false, false));
        assert!(abbreviation_matches("FOO", "foo", true, true));
        assert!(!abbreviation_matches("FOO", "foo", false, false));
        assert!(abbreviation_matches("", "foo", false, false));
    }
}

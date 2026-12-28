//! Port of Symfony\Component\Console\Command\InvokableCommand.php: a
//! command's callable whose parameters are the input's arguments and
//! options (`#[Argument]`, `#[Option]`), the console's utilities (the
//! input, the output, a `SymfonyStyle`, ...) or values from the argument
//! resolver.
//!
//! PHP reflects the callable. Here it is a [`Function`]: what reflection
//! would report of it (its name, class, bound object and parameters with
//! their attributes) and the Rust code it runs. The code gets an
//! [`Invocation`]: the input, the output, the command and one [`Arg`]
//! per parameter, a value or the utility the parameter asks for. A value
//! goes through the parameter's declared type as PHP passes an argument
//! without `strict_types` (`"007"` to an `int` gives `7`).
//!
//! The interactive attributes (`#[Ask]`, `#[AskChoice]` on an argument,
//! `#[Interact]` on a method the callable's class declares in
//! [`Function::methods`]) run before the command when the input is
//! interactive. The callable's object (`getClosureThis()`) answers the
//! command's signals when it implements `SignalableCommandInterface` and
//! is not a command ([`Function::signalable`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/InvokableCommand.php

use std::cell::RefCell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::types::{Scope, coerce};

use crate::application::{ApplicationHandle, SharedCommand};
use crate::argument_resolver::argument_resolver::{ArgumentResolver, ArgumentResolverInterface};
use crate::attribute::argument::Argument;
use crate::attribute::interact::{ClassMethod, Interact, InteractiveAttribute};
use crate::attribute::map_input::MapInput;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use crate::command::command::{COMMAND_CLASS, Command, attribute_options};
use crate::command::signalable_command_interface::{
    SIGNALABLE_COMMAND_INTERFACE, SignalableCommandInterface,
};
use crate::command_chain::CommandChain;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;
use crate::input::input_definition::InputDefinition;
use crate::interaction::interaction::{Interaction, Owner};
use crate::output::output::OutputInterface;

/// `InputInterface::class`.
pub const INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\InputInterface";
/// `RawInputInterface::class`.
pub const RAW_INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\RawInputInterface";
/// `OutputInterface::class`.
pub const OUTPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Output\\OutputInterface";
/// `SymfonyStyle::class`.
pub const SYMFONY_STYLE: &str = "Symfony\\Component\\Console\\Style\\SymfonyStyle";
/// `Cursor::class`.
pub const CURSOR: &str = "Symfony\\Component\\Console\\Cursor";
/// `Application::class`.
pub const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
/// `Command::class`.
pub const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
/// `InvokableCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Console\\Command\\InvokableCommand";

/// `ArgumentResolver::CORE_UTILITY_TYPES`.
pub const CORE_UTILITY_TYPES: [&str; 8] = [
    INPUT_INTERFACE,
    RAW_INPUT_INTERFACE,
    OUTPUT_INTERFACE,
    SYMFONY_STYLE,
    CURSOR,
    APPLICATION,
    CommandChain::CLASS,
    COMMAND,
];

/// What a parameter of the callable receives.
#[derive(Debug, Clone)]
pub enum Arg {
    /// A value: from the argument resolver, or `null` for a missing one.
    Value(Value),
    /// `InputInterface` or `RawInputInterface`: [`Invocation::input`].
    Input,
    /// `OutputInterface`: [`Invocation::output`].
    Output,
    /// `SymfonyStyle`: a new one of the input and the output (and the
    /// application's dispatcher).
    Style,
    /// `Cursor`: a new one of the output.
    Cursor,
    /// `Application`: [`Invocation::application`], which may be none.
    Application,
    /// `Command` or `InvokableCommand`: [`Invocation::command`].
    Command,
    /// `CommandChain`: the commands resolved for the invocation, from the
    /// root to this one, with their inputs.
    CommandChain(Arc<CommandChain>),
}

impl Arg {
    /// The value, `null` for a utility.
    pub fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            _ => Value::Null,
        }
    }
}

/// A call of the callable.
pub struct Invocation<'a> {
    pub input: &'a mut Input,
    pub output: &'a mut dyn OutputInterface,
    /// The command (`$this->command`).
    pub command: &'a Command,
    /// `$this->command->getApplication()`.
    pub application: Option<ApplicationHandle>,
    /// `$this` of the callable, if it is a PHP value (for an
    /// `#[Interact]` method of a `#[MapInput]` class: the input object).
    pub this: Option<Value>,
    /// One per parameter (a variadic one gets all that remain).
    pub arguments: Vec<Arg>,
}

impl Invocation<'_> {
    /// The value of the argument at `index`, `null` when there is none.
    pub fn value(&self, index: usize) -> Value {
        self.arguments.get(index).map_or(Value::Null, Arg::value)
    }
}

/// The Rust code of a declared callable: it gets the call and returns
/// what the callable returns.
pub type FunctionCode = Arc<dyn Fn(&mut Invocation<'_>) -> Result<Value> + Send + Sync>;

/// A declared callable: what reflection reports of it, and its code.
#[derive(Clone)]
pub struct Function {
    /// Its name, class and bound object.
    pub source: FunctionSource,
    /// Its parameters.
    pub parameters: Vec<Parameter>,
    /// The callable as given, for `getCode()` (an invokable object), if it
    /// is a PHP value.
    pub callable: Option<Value>,
    /// `#[AsCommand]` on the method's class.
    pub class_attribute: Option<crate::attribute::as_command::AsCommand>,
    /// `#[AsCommand]` on the method.
    pub method_attribute: Option<crate::attribute::as_command::AsCommand>,
    /// The methods of the class it is called in
    /// (`getClosureCalledClass()->getMethods()`), as far as declared.
    pub methods: Vec<ClassMethod>,
    code: FunctionCode,
}

impl std::fmt::Debug for Function {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Function")
            .field("source", &self.source)
            .field("parameters", &self.parameters)
            .finish_non_exhaustive()
    }
}

impl Function {
    /// A closure (`function (...) {}`) with these parameters.
    pub fn closure(
        parameters: Vec<Parameter>,
        code: impl Fn(&mut Invocation<'_>) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self {
            source: FunctionSource {
                name: "{closure}".to_owned(),
                ..FunctionSource::default()
            },
            parameters,
            callable: None,
            class_attribute: None,
            method_attribute: None,
            methods: Vec::new(),
            code: Arc::new(code),
        }
    }

    /// The method `$method` of an object of class `$class` (`__invoke`
    /// for an invokable object).
    pub fn method(
        class: &str,
        method: &str,
        parameters: Vec<Parameter>,
        code: impl Fn(&mut Invocation<'_>) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        Self {
            source: FunctionSource {
                name: method.to_owned(),
                class: Some(class.to_owned()),
                this: None,
                this_class: Some(class.to_owned()),
            },
            parameters,
            callable: None,
            class_attribute: None,
            method_attribute: None,
            methods: Vec::new(),
            code: Arc::new(code),
        }
    }

    /// The callable without an object: a static method, or a static
    /// closure.
    #[must_use]
    pub fn without_object(mut self) -> Self {
        self.source.this = None;
        self.source.this_class = None;
        self
    }

    /// The callable bound to `$this` (`getClosureThis()`).
    #[must_use]
    pub fn bound_to(mut self, this: Value) -> Self {
        if let Value::Object(object) = &this {
            self.source.this_class = Some(object.class().to_owned());
        }
        self.source.this = Some(this);
        self
    }

    /// The methods of the callable's class (`#[Interact]` ones among
    /// them).
    #[must_use]
    pub fn with_methods(mut self, methods: Vec<ClassMethod>) -> Self {
        self.methods = methods;
        self
    }

    /// The callable as the PHP value given (`getCode()`).
    #[must_use]
    pub fn with_callable(mut self, callable: Value) -> Self {
        self.callable = Some(callable);
        self
    }

    /// Runs the code.
    pub fn call(&self, invocation: &mut Invocation<'_>) -> Result<Value> {
        (self.code)(invocation)
    }

    /// `$signalableCommand`: the callable's object when it implements
    /// `SignalableCommandInterface`; the container wraps the service in a
    /// closure; a closure bound to the command itself must not handle its
    /// signals.
    pub fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        match &self.source.this {
            Some(Value::Object(object))
                if object.instance_of(SIGNALABLE_COMMAND_INTERFACE)
                    && !object.instance_of(COMMAND_CLASS) =>
            {
                Some(Arc::new(SignalableObject(Value::Object(object.clone()))))
            }
            _ => None,
        }
    }
}

/// A PHP object that implements `SignalableCommandInterface`, called
/// through its methods.
struct SignalableObject(Value);

impl SignalableObject {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value> {
        let Value::Object(object) = &self.0 else {
            return Ok(Value::Null);
        };
        match object.call_method(method, arguments) {
            Some(Ok(value)) => Ok(value),
            Some(Err(thrown)) => Err(ConsoleError::Thrown(thrown)),
            None => Err(ConsoleError::Other {
                class: "Error".to_owned(),
                message: format!("Call to undefined method {}::{method}()", object.class()),
            }),
        }
    }
}

impl SignalableCommandInterface for SignalableObject {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>> {
        Ok(match self.call("getSubscribedSignals", &[])? {
            Value::Array(signals) => signals
                .values()
                .filter_map(|v| match v {
                    Value::Int(signal) => Some(*signal),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
    }

    fn handle_signal(&self, signal: i64, previous_exit_code: Option<i64>) -> Result<Option<i64>> {
        let previous = previous_exit_code.map_or(Value::Bool(false), Value::Int);
        Ok(
            match self.call("handleSignal", &[Value::Int(signal), previous])? {
                Value::Int(code) => Some(code),
                _ => None,
            },
        )
    }
}

/// `InvokableCommand`: the command's callable.
#[derive(Debug, Clone)]
pub struct InvokableCommand {
    invokable: Arc<Function>,
    argument_resolver: Option<Arc<dyn ArgumentResolverInterface>>,
}

impl std::fmt::Debug for dyn ArgumentResolverInterface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ArgumentResolverInterface")
    }
}

impl InvokableCommand {
    /// `new InvokableCommand($command, $code, $argumentResolver)`.
    pub fn new(
        code: Arc<Function>,
        argument_resolver: Option<Arc<dyn ArgumentResolverInterface>>,
    ) -> Self {
        Self {
            invokable: code,
            argument_resolver,
        }
    }

    /// The declared callable.
    pub fn function(&self) -> &Arc<Function> {
        &self.invokable
    }

    /// `__invoke($input, $output)`: calls the callable with its
    /// parameters; it must return an int.
    pub fn invoke(
        &self,
        command: &Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let _running = Running::start(self.invokable.source.this.clone(), command);

        let arguments = self.get_parameters(&self.invokable, command, input)?;
        let mut invocation = Invocation {
            input,
            output,
            command,
            application: command.get_application().cloned(),
            this: self.invokable.source.this.clone(),
            arguments,
        };
        let status_code = self.invokable.call(&mut invocation)?;

        let Value::Int(status_code) = status_code else {
            return Err(ConsoleError::Thrown(
                php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "The command \"{}\" must return an integer value in the \"{}\" method, but \"{}\" was returned.",
                        command.get_name().unwrap_or_default(),
                        self.invokable.source.name,
                        status_code.debug_type()
                    ),
                    0,
                ),
            ));
        };

        Ok(status_code)
    }

    /// `configure($definition)`: the arguments and options of the
    /// callable's `#[Argument]`, `#[Option]` and `#[MapInput]` parameters.
    pub fn configure(&self, definition: &mut InputDefinition) -> Result<()> {
        let function = &self.invokable;
        for parameter in &function.parameters {
            let member = ReflectionMember::new(parameter, &function.source);
            if let Some(argument) = Argument::try_from(&member)? {
                definition.add_argument(argument.to_input_argument()?)?;
                continue;
            }

            if let Some(option) = OptionAttribute::try_from(&member)? {
                definition.add_option(option.to_input_option()?)?;
                continue;
            }

            if let Some(input) = MapInput::try_from(&member)? {
                let mut input_arguments = input
                    .get_arguments()
                    .iter()
                    .map(Argument::to_input_argument)
                    .collect::<Result<Vec<_>>>()?;

                // make sure optional arguments are defined after required ones
                input_arguments.sort_by_key(|a| !a.is_required());

                for input_argument in input_arguments {
                    definition.add_argument(input_argument)?;
                }

                for option in input.get_options() {
                    definition.add_option(option.to_input_option()?)?;
                }
            }
        }

        // the options listed in the attribute come after the ones the parameters declare
        definition.add_options(attribute_options(
            &function.source.name,
            function.class_attribute.as_ref(),
            function.method_attribute.as_ref(),
        ))
    }

    /// `getCode()`: the callable as given.
    pub fn get_code(&self) -> Option<&Value> {
        self.invokable.callable.as_ref()
    }

    /// `InvokableCommand::getRunningCommand($code)?->getName()`: the name of
    /// the command that is currently running the object `code`; `None` when
    /// no command runs it, and an empty name for a command without one.
    pub fn get_running_command_name(code: &Value) -> Option<String> {
        RUNNING.with_borrow(|running| {
            running
                .iter()
                .rev()
                .find(|(this, _)| this.as_ref().is_some_and(|this| this.identical(code)))
                .map(|(_, name)| name.clone().unwrap_or_default())
        })
    }

    /// `isInteractive()`: whether an argument or a method has an
    /// interactive attribute.
    ///
    /// # Errors
    ///
    /// What reading the attributes throws.
    pub fn is_interactive(&self) -> Result<bool> {
        Ok(!self.collect_interactions()?.is_empty())
    }

    /// `interact($input, $output)`: runs the interactions in order.
    ///
    /// # Errors
    ///
    /// What reading the attributes or an interaction throws.
    pub fn interact(
        &self,
        command: &Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        for interaction in self.collect_interactions()? {
            interaction.interact(self, command, input, output)?;
        }
        Ok(())
    }

    /// `collectInteractions()`.
    fn collect_interactions(&self) -> Result<Vec<Interaction>> {
        let function = &self.invokable;
        let invokable_this = function.source.this.clone();

        let mut interactions = Vec::new();
        for parameter in &function.parameters {
            let member = ReflectionMember::new(parameter, &function.source);
            if let Some(spec) = Argument::try_from(&member)? {
                if let Some(attribute) = spec.get_interactive_attribute() {
                    interactions.push(Interaction::new(
                        Owner::Invokable(invokable_this.clone()),
                        attribute.clone(),
                    ));
                }

                continue;
            }

            if let Some(spec) = MapInput::try_from(&member)? {
                interactions.extend(spec.get_property_interactions());
                interactions.extend(spec.get_method_interactions());
            }
        }

        // no object to run the methods on
        if function.source.this.is_none() && function.source.this_class.is_none() {
            return Ok(interactions);
        }

        for method in &function.methods {
            if let Some(attribute) = Interact::try_from(method)? {
                interactions.push(Interaction::new(
                    Owner::Invokable(invokable_this.clone()),
                    InteractiveAttribute::Interact(attribute),
                ));
            }
        }

        Ok(interactions)
    }

    /// `getParameters($function, $input, $output)`.
    pub(crate) fn get_parameters(
        &self,
        function: &Function,
        command: &Command,
        input: &Input,
    ) -> Result<Vec<Arg>> {
        let mut core_utilities: Vec<Option<Arg>> = Vec::with_capacity(function.parameters.len());
        let mut needs_argument_resolver = false;

        for parameter in &function.parameters {
            let member = ReflectionMember::new(parameter, &function.source);
            let type_name = member.get_type_name();
            let utility = if type_name == Some(CommandChain::CLASS) {
                Some(Arg::CommandChain(Arc::new(get_command_chain(
                    command, input,
                )?)))
            } else {
                type_name.and_then(|type_name| match type_name {
                    INPUT_INTERFACE | RAW_INPUT_INTERFACE => Some(Arg::Input),
                    OUTPUT_INTERFACE => Some(Arg::Output),
                    SYMFONY_STYLE => Some(Arg::Style),
                    CURSOR => Some(Arg::Cursor),
                    APPLICATION => Some(Arg::Application),
                    COMMAND | CLASS => Some(Arg::Command),
                    _ => None,
                })
            };
            if utility.is_none() {
                needs_argument_resolver = true;
            }
            core_utilities.push(utility);
        }

        if !needs_argument_resolver {
            return Ok(core_utilities.into_iter().flatten().collect());
        }

        let resolver = match &self.argument_resolver {
            Some(resolver) => resolver.clone(),
            None => command
                .get_application()
                .and_then(ApplicationHandle::get_argument_resolver)
                .unwrap_or_else(|| {
                    Arc::new(ArgumentResolver::with_resolvers(
                        ArgumentResolver::get_default_argument_value_resolvers(),
                    ))
                }),
        };

        let resolved_args = resolver.get_arguments(input, function)?;

        let mut parameters = Vec::new();
        let mut remaining = resolved_args.into_iter();

        for (index, parameter) in function.parameters.iter().enumerate() {
            if let Some(Some(utility)) = core_utilities.get(index) {
                parameters.push(utility.clone());
            } else if parameter.info.kind
                == php2rs_compatibility_tools::value::reflection::ParameterKind::Variadic
            {
                // Variadic parameters consume all remaining resolved arguments
                for value in remaining.by_ref() {
                    parameters.push(Arg::Value(pass(function, index, parameter, value)?));
                }
                break;
            } else {
                let value = remaining.next().unwrap_or(Value::Null);
                parameters.push(Arg::Value(pass(function, index, parameter, value)?));
            }
        }

        Ok(parameters)
    }
}

/// `getCommandChain($input)`: the application's chain is stale when the
/// command runs from another one, itself included.
fn get_command_chain(command: &Command, input: &Input) -> Result<CommandChain> {
    let shared = command.shared();
    if let (Some(application), Some(shared)) = (command.get_application(), &shared)
        && let Some(chain) = application.get_command_chain()
        && chain.ends_on(shared)
        && chain.get_inputs().last() == Some(&input)
    {
        return Ok(chain);
    }

    let shared = match shared {
        Some(shared) => shared,
        None => SharedCommand::stand_in(command)?,
    };
    Ok(CommandChain::of_running(shared, command, input.clone()))
}

/// The object a running callable is bound to, and its command's name.
type RunningCommand = (Option<Value>, Option<String>);

thread_local! {
    /// `InvokableCommand::$running`.
    static RUNNING: RefCell<Vec<RunningCommand>> = const { RefCell::new(Vec::new()) };
}

/// An entry of [`RUNNING`], taken off when the callable is done.
struct Running;

impl Running {
    fn start(this: Option<Value>, command: &Command) -> Self {
        let name = command.get_name().map(str::to_owned);
        RUNNING.with_borrow_mut(|running| running.push((this, name)));
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.with_borrow_mut(Vec::pop);
    }
}

/// `$value` as PHP passes it to the parameter (coercive mode): converted
/// to its declared type, or PHP's `\TypeError`.
fn pass(function: &Function, index: usize, parameter: &Parameter, value: Value) -> Result<Value> {
    let Some(ty) = &parameter.info.ty else {
        return Ok(value);
    };
    let class = function
        .source
        .class
        .as_deref()
        .or(function.source.this_class.as_deref())
        .unwrap_or_default();
    let scope = Scope {
        declaring_class: class,
        parent_class: None,
        called_class: class,
    };
    match coerce(ty, &value, scope) {
        Ok(value) => Ok(value),
        Err(Ok(thrown)) => Err(ConsoleError::Thrown(thrown)),
        Err(Err(_)) => {
            let function_name = match &function.source.class {
                Some(class) => format!("{class}::{}", function.source.name),
                None => function.source.name.clone(),
            };
            Err(ConsoleError::Thrown(
                php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "{function_name}(): Argument #{} (${}) must be of type {}, {} given",
                        index + 1,
                        parameter.info.name,
                        ty.for_messages(scope),
                        value.value_name()
                    ),
                    0,
                ),
            ))
        }
    }
}

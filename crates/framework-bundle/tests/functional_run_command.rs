//! `FrameworkBundle`'s functional `RunCommand` services:
//! `Tests/Fixtures/Console/TestService` (its container constructor) and
//! `AdvancedCommand` (its constructor, and the code of its `__invoke()`
//! as the console command a container's `setCode(Closure::fromCallable(
//! $command))` gives: the method's declared parameters and its body).
//!
//! The container gives the command's services through its argument
//! locator (`#[Autowire]`, `#[Target]` and the type), which
//! `RegisterCommandArgumentLocatorsPass` makes from the recorded class.
//!
//! Upstream: symfony/framework-bundle Tests/Fixtures/Console/TestService.php Tests/Fixtures/Console/AdvancedCommand.php

use php_value::{Thrown, Value};
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{Code, register_code_resolver};
use symfony_console::command::invokable_command::{Function, Invocation};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_object::ServiceObject;

/// `TestService::class`.
pub const TEST_SERVICE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\TestService";

/// `AdvancedCommand::class`.
pub const ADVANCED_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\AdvancedCommand";

/// `OutputInterface::class`.
const OUTPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Output\\OutputInterface";

/// Declares the container constructors of `TestService` and
/// `AdvancedCommand`, and the code of `AdvancedCommand::__invoke()`.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(ClassMetadata::class(TEST_SERVICE).with_constructor(|_| {
        Ok(ServiceObject::new(TEST_SERVICE)
            // `getMessage()`
            .method("getMessage", |_, _| Ok(Value::from("Service injected!")))
            .into_value())
    }));
    registry.add_implementation(
        ClassMetadata::class(ADVANCED_COMMAND)
            .with_constructor(|_| Ok(ServiceObject::new(ADVANCED_COMMAND).into_value())),
    );
    register_code_resolver(advanced_command);
}

/// `$service->getMessage()`.
fn get_message(service: &Value) -> Result<String> {
    let thrown = |message: String| ConsoleError::Thrown(Thrown::new("Error", message, 0));
    let object = service.as_object().ok_or_else(|| {
        thrown(format!(
            "Call to a member function getMessage() on {}",
            service.debug_type()
        ))
    })?;
    let message = object
        .call_method("getMessage", &[])
        .ok_or_else(|| {
            thrown(format!(
                "Call to undefined method {}::getMessage()",
                object.class()
            ))
        })?
        .map_err(ConsoleError::Thrown)?;
    Ok(message
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned()))
}

/// A string value as PHP interpolates it.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `AdvancedCommand::__invoke(OutputInterface $output, TestService
/// $autowiredService, string $environment, TestService $targetedService,
/// TestService $regularService, #[Argument] string $name = 'default')`.
fn invoke(invocation: &mut Invocation<'_>) -> Result<Value> {
    let autowired = get_message(&invocation.value(1))?;
    let environment = text(&invocation.value(2));
    let targeted = get_message(&invocation.value(3))?;
    let regular = get_message(&invocation.value(4))?;
    let name = text(&invocation.value(5));
    let output = &mut *invocation.output;
    output.writeln(&format!("Autowired: {autowired}"))?;
    output.writeln(&format!("Environment: {environment}"))?;
    output.writeln(&format!("Targeted: {targeted}"))?;
    output.writeln(&format!("Regular: {regular}"))?;
    output.writeln(&format!("Name: {name}"))?;

    // Command::SUCCESS
    Ok(Value::Int(0))
}

/// The code of `Closure::fromCallable($advancedCommand)`.
fn advanced_command(callable: &Value) -> Option<Code> {
    let this = Closure::from_value(callable)?.callable()?.clone();
    if this.as_object()?.class() != ADVANCED_COMMAND {
        return None;
    }
    let parameters = vec![
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("autowiredService").typed(TEST_SERVICE),
        Parameter::new("environment").typed("string"),
        Parameter::new("targetedService").typed(TEST_SERVICE),
        Parameter::new("regularService").typed(TEST_SERVICE),
        Parameter::new("name")
            .typed("string")
            .optional("default")
            .with(Argument::default()),
    ];
    Some(
        Function::method(ADVANCED_COMMAND, "__invoke", parameters, invoke)
            .bound_to(this.clone())
            .with_callable(this)
            .into(),
    )
}

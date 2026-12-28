//! `FrameworkBundle`'s console fixtures (`Tests/Fixtures/Console`), which
//! the functional `RunCommand` and `ConsoleArgumentResolver` test cases
//! register: the container constructors of `TestService`, the commands
//! and the value resolvers, and the code of the commands' `__invoke()` as
//! the console command a container's `setCode(Closure::fromCallable(
//! $command))` gives (the method's declared parameters and its body).
//! `CustomType` is an object with a `value` property, `TestEnum` a
//! declared backed enum.
//!
//! The container gives a command's services through its argument
//! locator (`#[Autowire]`, `#[Target]` and the type), which
//! `RegisterCommandArgumentLocatorsPass` makes from the recorded class.
//! `ValidatedInput` is declared to console's `#[MapInput]`, to the class
//! table of symfony/type-info and to the validator's attributes.
//!
//! Upstream: symfony/framework-bundle Tests/Fixtures/Console/TestService.php Tests/Fixtures/Console/AdvancedCommand.php Tests/Fixtures/Console/CustomType.php Tests/Fixtures/Console/TestEnum.php Tests/Fixtures/Console/CustomTypeCommand.php Tests/Fixtures/Console/ResolverTestCommand.php Tests/Fixtures/Console/CustomTypeValueResolver.php Tests/Fixtures/Console/CustomOptionValueResolver.php Tests/Fixtures/Console/AutoTaggedValueResolver.php Tests/Fixtures/Console/TargetedCustomValueResolver.php Tests/Fixtures/Console/ValidatedInput.php Tests/Fixtures/Console/ValidatedInputCommand.php

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Key, Thrown, Value};
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::map_input::{MapInput, register_input_class};
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{Parameter, ReflectionMember};
use symfony_console::attribute::value_resolver::ValueResolver;
use symfony_console::command::command::{Code, register_code_resolver};
use symfony_console::command::invokable_command::{Function, Invocation};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;
use symfony_console_dependency_injection::services::ValueResolverObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_validator::php::attribute::{Attribute, ClassAttributes};

/// `TestService::class`.
pub const TEST_SERVICE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\TestService";

/// `AdvancedCommand::class`.
pub const ADVANCED_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\AdvancedCommand";

/// `CustomType::class`.
pub const CUSTOM_TYPE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\CustomType";

/// `TestEnum::class`.
pub const TEST_ENUM: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\TestEnum";

/// `CustomTypeCommand::class`.
pub const CUSTOM_TYPE_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\CustomTypeCommand";

/// `ResolverTestCommand::class`.
pub const RESOLVER_TEST_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\ResolverTestCommand";

/// `CustomTypeValueResolver::class`.
pub const CUSTOM_TYPE_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\CustomTypeValueResolver";

/// `CustomOptionValueResolver::class`.
pub const CUSTOM_OPTION_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\CustomOptionValueResolver";

/// `AutoTaggedValueResolver::class`.
pub const AUTO_TAGGED_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\AutoTaggedValueResolver";

/// `TargetedCustomValueResolver::class`.
pub const TARGETED_CUSTOM_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\TargetedCustomValueResolver";

/// `ValidatedInput::class`.
pub const VALIDATED_INPUT: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\ValidatedInput";

/// `ValidatedInputCommand::class`.
pub const VALIDATED_INPUT_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Console\\ValidatedInputCommand";

/// `OutputInterface::class`.
const OUTPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Output\\OutputInterface";

/// Declares the container constructors of the fixtures, the code of the
/// commands' `__invoke()` and `TestEnum`.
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
    for class in [
        CUSTOM_TYPE_COMMAND,
        RESOLVER_TEST_COMMAND,
        VALIDATED_INPUT_COMMAND,
    ] {
        registry.add_implementation(
            ClassMetadata::class(class)
                .with_constructor(move |_| Ok(ServiceObject::new(class).into_value())),
        );
    }
    registry.add_implementation(
        ClassMetadata::class(CUSTOM_TYPE_VALUE_RESOLVER)
            .with_constructor(|_| Ok(ValueResolverObject::value(CustomTypeValueResolver))),
    );
    registry.add_implementation(
        ClassMetadata::class(CUSTOM_OPTION_VALUE_RESOLVER)
            .with_constructor(|_| Ok(ValueResolverObject::value(CustomOptionValueResolver))),
    );
    registry.add_implementation(
        ClassMetadata::class(AUTO_TAGGED_VALUE_RESOLVER)
            .with_constructor(|_| Ok(ValueResolverObject::value(AutoTaggedValueResolver))),
    );
    registry.add_implementation(
        ClassMetadata::class(TARGETED_CUSTOM_VALUE_RESOLVER)
            .with_constructor(|_| Ok(ValueResolverObject::value(TargetedCustomValueResolver))),
    );
    symfony_console::php::register_enum(
        TEST_ENUM,
        &[
            ("Active", Some(Value::from("active"))),
            ("Inactive", Some(Value::from("inactive"))),
        ],
    );
    register_code_resolver(advanced_command);
    register_code_resolver(custom_type_command);
    register_code_resolver(resolver_test_command);
    register_code_resolver(validated_input_command);
    declare_validated_input();
}

/// `class ValidatedInput { #[Argument] #[Assert\NotBlank] public string
/// $name; #[Option] #[Assert\Email] public ?string $email = null; }`.
fn declare_validated_input() {
    const ASSERT: &str = "Symfony\\Component\\Validator\\Constraints\\";
    let property = |ty: &str, name: &str| {
        let mut property = PropertyInfo::new(name).typed(ty);
        VALIDATED_INPUT.clone_into(&mut property.class);
        property
    };
    let info = ClassInfo::new(VALIDATED_INPUT)
        .property(property("string", "name"))
        .property(property("?string", "email").default_value(Value::Null));
    if symfony_type_info::class_table::get(VALIDATED_INPUT).is_none() {
        symfony_type_info::class_table::declare_class(info.clone());
    }
    symfony_validator::php::attribute::declare(
        VALIDATED_INPUT,
        ClassAttributes {
            properties: vec![
                (
                    "name".to_owned(),
                    vec![Attribute::new(&format!("{ASSERT}NotBlank"))],
                ),
                (
                    "email".to_owned(),
                    vec![Attribute::new(&format!("{ASSERT}Email"))],
                ),
            ],
            ..ClassAttributes::default()
        },
    );
    register_input_class(
        info,
        &[
            ("name".to_owned(), vec![Argument::default().into()]),
            ("email".to_owned(), vec![OptionAttribute::default().into()]),
        ],
    );
}

/// `new CustomType($value)`.
fn custom_type(value: &str) -> Value {
    ServiceObject::new(CUSTOM_TYPE)
        .with_property("value", Value::from(value))
        .into_value()
}

/// `$object->value`.
fn value_of(object: &Value) -> String {
    value_of_key(object, "value")
}

/// `$type instanceof \ReflectionNamedType && CustomType::class ===
/// $type->getName()`.
fn is_custom_type(member: &ReflectionMember<'_>) -> bool {
    member.get_type_name() == Some(CUSTOM_TYPE)
}

/// `CustomTypeValueResolver`: a `CustomType` parameter gets
/// `resolved:<name argument>`.
struct CustomTypeValueResolver;

impl ValueResolverInterface for CustomTypeValueResolver {
    fn class(&self) -> &str {
        CUSTOM_TYPE_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if !is_custom_type(member) {
            return Ok(Vec::new());
        }
        let name = if input.has_argument("name") {
            text(&input.get_argument("name")?)
        } else {
            "default".to_owned()
        };
        Ok(vec![custom_type(&format!("resolved:{name}"))])
    }
}

/// `CustomOptionValueResolver`: the `CustomType $customOption` parameter
/// gets `option:<format option>`.
struct CustomOptionValueResolver;

impl ValueResolverInterface for CustomOptionValueResolver {
    fn class(&self) -> &str {
        CUSTOM_OPTION_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if argument_name != "customOption" || !is_custom_type(member) {
            return Ok(Vec::new());
        }
        let value = if input.has_option("format") {
            text(&input.get_option("format")?)
        } else {
            "default".to_owned()
        };
        Ok(vec![custom_type(&format!("option:{value}"))])
    }
}

/// `AutoTaggedValueResolver`: the `string $autoTagged` parameter gets
/// `auto-tagged-value`.
struct AutoTaggedValueResolver;

impl ValueResolverInterface for AutoTaggedValueResolver {
    fn class(&self) -> &str {
        AUTO_TAGGED_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        argument_name: &str,
        _input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if argument_name == "autoTagged" && member.get_type_name() == Some("string") {
            return Ok(vec![Value::from("auto-tagged-value")]);
        }
        Ok(Vec::new())
    }
}

/// `#[AsTargetedValueResolver('targeted')] TargetedCustomValueResolver`:
/// the `CustomType $targeted` parameter gets `targeted-value`.
struct TargetedCustomValueResolver;

impl ValueResolverInterface for TargetedCustomValueResolver {
    fn class(&self) -> &str {
        TARGETED_CUSTOM_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        argument_name: &str,
        _input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if argument_name == "targeted" && is_custom_type(member) {
            return Ok(vec![custom_type("targeted-value")]);
        }
        Ok(Vec::new())
    }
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
fn advanced_command(callable: &Value) -> std::option::Option<Code> {
    let this = command_object(callable, ADVANCED_COMMAND)?;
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

/// The service of `Closure::fromCallable($command)` when it is an object
/// of `class`.
fn command_object(callable: &Value, class: &str) -> std::option::Option<Value> {
    let this = Closure::from_value(callable)?.callable()?.clone();
    (this.as_object()?.class() == class).then_some(this)
}

/// `$date ?? new \DateTime()`, formatted with `'Y-m-d'`.
fn date(value: &Value) -> Result<String> {
    if let Some(object) = value.as_object() {
        let formatted = object
            .call_method("format", &[Value::from("Y-m-d")])
            .unwrap_or(Ok(Value::Null))
            .map_err(ConsoleError::Thrown)?;
        return Ok(text(&formatted));
    }
    Ok(symfony_clock::php::DateTimeImmutable::now().format("Y-m-d"))
}

/// The `value` of a backed enum case.
fn case_value(case: &Value) -> String {
    value_of_key(case, "value")
}

/// `$object->$key`.
fn value_of_key(object: &Value, key: &str) -> String {
    object
        .as_object()
        .and_then(|o| o.properties().get(&Key::from(key)).cloned())
        .map_or_else(String::new, |v| text(&v))
}

/// `CustomTypeCommand::__invoke(OutputInterface $output,
/// #[ValueResolver(CustomTypeValueResolver::class)] CustomType $custom,
/// #[Argument] string $name, TestService $service,
/// #[ValueResolver(CustomOptionValueResolver::class)] CustomType
/// $customOption, #[Argument] int $count = 5, #[Argument] TestEnum $status
/// = TestEnum::Active, #[Option] string $format = 'json', #[Option]
/// ?\DateTime $date = null)`.
fn invoke_custom_type(invocation: &mut Invocation<'_>) -> Result<Value> {
    let custom = value_of(&invocation.value(1));
    let name = text(&invocation.value(2));
    let service = get_message(&invocation.value(3))?;
    let custom_option = value_of(&invocation.value(4));
    let count = text(&invocation.value(5));
    let status = case_value(&invocation.value(6));
    let format = text(&invocation.value(7));
    let date = date(&invocation.value(8))?;
    let output = &mut *invocation.output;
    output.writeln(&format!("CustomType value: {custom}"))?;
    output.writeln(&format!("Name: {name}"))?;
    output.writeln(&format!("Count: {count}"))?;
    output.writeln(&format!("Status: {status}"))?;
    output.writeln(&format!("Date: {date}"))?;
    output.writeln(&format!("Service: {service}"))?;
    output.writeln(&format!("Format: {format}"))?;
    output.writeln(&format!("CustomOption: {custom_option}"))?;

    Ok(Value::Int(0))
}

/// The code of `Closure::fromCallable($customTypeCommand)`.
fn custom_type_command(callable: &Value) -> std::option::Option<Code> {
    let this = command_object(callable, CUSTOM_TYPE_COMMAND)?;
    let active = symfony_console::php::enum_cases(TEST_ENUM)?
        .into_iter()
        .find(|case| case.name() == "Active")
        .map(|case| Value::Object(case.object()))?;
    let parameters = vec![
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("custom")
            .typed(CUSTOM_TYPE)
            .with(ValueResolver::new(CUSTOM_TYPE_VALUE_RESOLVER, false)),
        Parameter::new("name")
            .typed("string")
            .with(Argument::default()),
        Parameter::new("service").typed(TEST_SERVICE),
        Parameter::new("customOption")
            .typed(CUSTOM_TYPE)
            .with(ValueResolver::new(CUSTOM_OPTION_VALUE_RESOLVER, false)),
        Parameter::new("count")
            .typed("int")
            .optional(5)
            .with(Argument::default()),
        Parameter::new("status")
            .typed(TEST_ENUM)
            .optional(active)
            .with(Argument::default()),
        Parameter::new("format")
            .typed("string")
            .optional("json")
            .with(OptionAttribute::default()),
        Parameter::new("date")
            .typed("?DateTime")
            .optional(Value::Null)
            .with(OptionAttribute::default()),
    ];
    Some(
        Function::method(
            CUSTOM_TYPE_COMMAND,
            "__invoke",
            parameters,
            invoke_custom_type,
        )
        .bound_to(this.clone())
        .with_callable(this)
        .into(),
    )
}

/// `ResolverTestCommand::__invoke(OutputInterface $output, #[Argument]
/// string $scenario, string $autoTagged = '', #[ValueResolver('targeted')]
/// ?CustomType $targeted = null)`.
fn invoke_resolver_test(invocation: &mut Invocation<'_>) -> Result<Value> {
    let scenario = text(&invocation.value(1));
    let auto_tagged = text(&invocation.value(2));
    let targeted = invocation.value(3);
    let output = &mut *invocation.output;
    if scenario == "auto-tagged" {
        output.writeln(&format!("Auto-tagged: {auto_tagged}"))?;
    } else if scenario == "targeted" && targeted.is_truthy() {
        output.writeln(&format!("Targeted: {}", value_of(&targeted)))?;
    }

    Ok(Value::Int(0))
}

/// The code of `Closure::fromCallable($resolverTestCommand)`.
fn resolver_test_command(callable: &Value) -> std::option::Option<Code> {
    let this = command_object(callable, RESOLVER_TEST_COMMAND)?;
    let parameters = vec![
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("scenario")
            .typed("string")
            .with(Argument::default()),
        Parameter::new("autoTagged").typed("string").optional(""),
        Parameter::new("targeted")
            .typed(&format!("?{CUSTOM_TYPE}"))
            .optional(Value::Null)
            .with(ValueResolver::new("targeted", false)),
    ];
    Some(
        Function::method(
            RESOLVER_TEST_COMMAND,
            "__invoke",
            parameters,
            invoke_resolver_test,
        )
        .bound_to(this.clone())
        .with_callable(this)
        .into(),
    )
}

/// `ValidatedInputCommand::__invoke(OutputInterface $output, #[MapInput]
/// ValidatedInput $input)`.
fn invoke_validated_input(invocation: &mut Invocation<'_>) -> Result<Value> {
    let input = invocation.value(1);
    let name = value_of_key(&input, "name");
    let email = value_of_key(&input, "email");
    let output = &mut *invocation.output;
    output.writeln(&format!("Name: {name}"))?;
    output.writeln(&format!("Email: {email}"))?;

    Ok(Value::Int(0))
}

/// The code of `Closure::fromCallable($validatedInputCommand)`.
fn validated_input_command(callable: &Value) -> std::option::Option<Code> {
    let this = command_object(callable, VALIDATED_INPUT_COMMAND)?;
    let parameters = vec![
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("input")
            .typed(VALIDATED_INPUT)
            .with(MapInput::default()),
    ];
    Some(
        Function::method(
            VALIDATED_INPUT_COMMAND,
            "__invoke",
            parameters,
            invoke_validated_input,
        )
        .bound_to(this.clone())
        .with_callable(this)
        .into(),
    )
}

//! Port of Symfony\Component\KeyManagement\Command\*.php (feature
//! `console`): encrypt, decrypt and make data keys from the shell, and
//! move the data keys of a store.
//!
//! Each command is an invokable class of PHP: `command()` gives the
//! console command of one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Command/CommandTrait.php Command/DecryptCommand.php Command/EncryptCommand.php Command/GenerateDataKeyCommand.php Command/RewrapDataKeysCommand.php

mod crypt;
mod generate_data_key;
mod rewrap_data_keys;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{Code, Command, FAILURE, INVALID};
use symfony_console::command::invokable_command::{
    Function, INPUT_INTERFACE, Invocation, OUTPUT_INTERFACE, SYMFONY_STYLE,
};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_stream::InputStream;
use symfony_console::style::symfony_style::SymfonyStyle;

pub use self::crypt::{DecryptCommand, EncryptCommand};
pub use self::generate_data_key::GenerateDataKeyCommand;
pub use self::rewrap_data_keys::RewrapDataKeysCommand;
use crate::container::KmsProviderInterface;
use crate::kms::{DataKeyKms, KmsInterface};

/// The clients that a command can use; none without the component.
type Clients = Option<Arc<dyn KmsProviderInterface>>;

/// What stops a command: an exit code after a message, or an exception.
enum Stop {
    Exit(i64),
    Error(ConsoleError),
}

impl From<ConsoleError> for Stop {
    fn from(error: ConsoleError) -> Self {
        Self::Error(error)
    }
}

impl From<Thrown> for Stop {
    fn from(thrown: Thrown) -> Self {
        Self::Error(ConsoleError::Thrown(thrown))
    }
}

type Step<T> = std::result::Result<T, Stop>;

/// `return $code;` after `$errorIo->error($message)`.
fn refuse<T>(error_io: &mut SymfonyStyle<'_>, message: &str, code: i64) -> Step<T> {
    error_io.error(&[message])?;
    Err(Stop::Exit(code))
}

/// The command of an invokable class.
fn command(
    class: &str,
    attribute: AsCommand,
    parameters: Vec<Parameter>,
    run: impl Fn(&mut Invocation<'_>) -> Step<i64> + Send + Sync + 'static,
) -> Result<Command> {
    let mut function =
        Function::method(class, "__invoke", parameters, move |invocation| {
            match run(invocation) {
                Ok(code) | Err(Stop::Exit(code)) => Ok(Value::Int(code)),
                Err(Stop::Error(error)) => Err(error),
            }
        });
    function.class_attribute = Some(attribute);
    Command::new(None, Some(Code::from(function)))
}

fn text(value: &PhpString) -> String {
    value.to_string_lossy().into_owned()
}

/// `implode(', ', $names)`.
fn names_of(clients: &dyn KmsProviderInterface) -> String {
    let names: Vec<String> = clients.get_provided_services().iter().map(text).collect();
    names.join(", ")
}

/// `suggestedValues: [self::class, 'suggestClients']`.
fn suggest_clients(clients: &Clients) -> SuggestedValues {
    let clients = clients.clone();
    SuggestedValues::Closure(Arc::new(move |_, _| {
        let names = clients
            .as_ref()
            .map_or_else(Vec::new, |clients| clients.get_provided_services());
        Value::Array(PhpArray::list(names.into_iter().map(Value::String)))
    }))
}

fn io_parameters() -> Vec<Parameter> {
    vec![
        Parameter::new("input").typed(INPUT_INTERFACE),
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("io").typed(SYMFONY_STYLE),
    ]
}

/// `#[Argument(name: 'key-id', description: …)] string $keyId`.
fn key_id_argument(description: &str) -> Parameter {
    Parameter::new("keyId").typed("string").with(Argument::new(
        description,
        "key-id",
        SuggestedValues::None,
    ))
}

/// `#[Option(…)] ?string $name = null`.
fn string_option(parameter: &str, option: OptionAttribute) -> Parameter {
    Parameter::new(parameter)
        .typed("?string")
        .optional(Value::Null)
        .with(option)
}

fn client_option(clients: &Clients) -> Parameter {
    string_option(
        "client",
        OptionAttribute::new(
            "Name of the KMS client to use (omit when only one is registered)",
            "",
            &[],
            suggest_clients(clients),
        ),
    )
}

/// The `?string` argument at `index`.
fn string_at(invocation: &Invocation<'_>, index: usize) -> Option<PhpString> {
    match invocation.value(index) {
        Value::String(value) => Some(value),
        _ => None,
    }
}

/// `$value ?? ''`.
fn bytes(value: Option<&PhpString>) -> &[u8] {
    value.map_or(b"", PhpString::as_bytes)
}

/// `resolvePayloadStream($input)`: the stream of the input when it has
/// one, or the standard input; `None` for a terminal, which would block.
fn resolve_payload_stream(input: &Input) -> Option<InputStream> {
    match input.get_stream() {
        Some(stream @ InputStream::Resource(_)) => Some(stream.clone()),
        _ => (!InputStream::Stdin.is_tty()).then_some(InputStream::Stdin),
    }
}

/// The payload that a command reads when it is not an argument.
fn read_payload(
    input: &Input,
    error_io: &mut SymfonyStyle<'_>,
    missing: &str,
    failed: &str,
) -> Step<PhpString> {
    let Some(stream) = resolve_payload_stream(input) else {
        return refuse(error_io, missing, INVALID);
    };
    // `stream_get_contents($stream)`
    let mut contents = Vec::new();
    while !stream.feof()? {
        match stream.fread(8192)? {
            Some(chunk) => contents.extend_from_slice(&chunk),
            None => return refuse(error_io, failed, FAILURE),
        }
    }
    Ok(PhpString::from(contents))
}

/// `resolveKms($clients, $requested, $errorIo)`: the diagnostics go to the
/// error output, so that a command that reads the standard output never
/// encrypts them.
fn resolve_kms(
    clients: &Clients,
    requested: Option<&PhpString>,
    error_io: &mut SymfonyStyle<'_>,
) -> Step<Arc<dyn KmsInterface>> {
    let Some(clients) = clients else {
        return refuse(
            error_io,
            "The KeyManagement component is not installed. Try running \"composer require symfony/key-management\".",
            FAILURE,
        );
    };

    let names = clients.get_provided_services();
    if names.is_empty() {
        return refuse(
            error_io,
            "No KMS service is registered. Define a service implementing \"Symfony\\Component\\KeyManagement\\EncrypterInterface\" or \"Symfony\\Component\\KeyManagement\\DecrypterInterface\".",
            FAILURE,
        );
    }

    let Some(requested) = requested else {
        if let [name] = &names[..] {
            return Ok(clients.get(name.as_bytes())?);
        }
        if names.iter().any(|name| name.as_bytes() == b"default") {
            return Ok(clients.get(b"default")?);
        }
        let message = format!(
            "Several KMS clients are registered ({}), pick one with --client.",
            names_of(&**clients)
        );
        return refuse(error_io, &message, INVALID);
    };

    if !clients.has(requested.as_bytes()) {
        let message = format!(
            "Unknown KMS client \"{}\". Available: {}.",
            text(requested),
            names_of(&**clients)
        );
        return refuse(error_io, &message, INVALID);
    }
    Ok(clients.get(requested.as_bytes())?)
}

/// `resolveDataKeyGenerator($clients, $requested, $errorIo)`.
fn resolve_data_key_generator(
    clients: &Clients,
    requested: Option<&PhpString>,
    error_io: &mut SymfonyStyle<'_>,
) -> Step<Arc<dyn DataKeyKms>> {
    let kms = resolve_kms(clients, requested, error_io)?;
    let class = kms.class().to_owned();
    match kms.data_key_kms() {
        Some(kms) => Ok(kms),
        None => refuse(
            error_io,
            &format!("The selected KMS client ({class}) does not support data-key generation."),
            FAILURE,
        ),
    }
}

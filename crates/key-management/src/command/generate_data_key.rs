//! Port of GenerateDataKeyCommand.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::json::{self, JSON_UNESCAPED_SLASHES};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, base64};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{Command, INVALID, SUCCESS};
use symfony_console::command::invokable_command::Invocation;
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::output::output::OUTPUT_RAW;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{
    Clients, Step, bytes, client_option, command, io_parameters, key_id_argument, refuse,
    resolve_data_key_generator, string_at, string_option,
};

const HELP: &str = concat!(
    "The <info>%command.name%</info> command asks the configured KMS for a fresh data key\n",
    "and prints both forms as base64-encoded JSON:\n",
    "\n",
    "  - <comment>plaintext</comment>: the raw data key (use it locally to encrypt a payload).\n",
    "  - <comment>wrapped</comment>  : the KMS-encrypted form (persist alongside the\n",
    "    payload; pass it back to <info>key-management:decrypt</info> or to the API to recover the\n",
    "    plaintext data key).\n",
    "\n",
    "  <info>%command.invocation% app-key</info>\n",
    "  <info>%command.invocation% app-key --length=64 --client=aws</info>\n",
    "\n",
    "This is an advanced primitive. <comment>The plaintext data key reaches STDOUT,</comment>\n",
    "which means it can be captured in shell history, log redirection or\n",
    "process listings: handle accordingly. For the common case of \"encrypt\n",
    "this payload, give me a self-contained blob\", use <info>key-management:encrypt</info> instead.",
);

/// `final class GenerateDataKeyCommand`:
/// `key-management:generate-data-key`.
#[derive(Debug, Clone, Copy)]
pub struct GenerateDataKeyCommand;

impl GenerateDataKeyCommand {
    /// `GenerateDataKeyCommand::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Command\\GenerateDataKeyCommand";

    /// `new Command(null, new GenerateDataKeyCommand($clients))`.
    ///
    /// # Errors
    ///
    /// A definition that the console refuses.
    pub fn command(clients: Clients) -> Result<Command> {
        // `$output` and `$io`: this command reads no payload.
        let mut parameters = io_parameters().split_off(1);
        parameters.extend([
            key_id_argument(
                "KMS master key identifier (backend-specific: alias, ARN, key URL, ...)",
            ),
            Parameter::new("length")
                .typed("int")
                .optional(32)
                .with(OptionAttribute::described("Length of the data key in bytes")),
            client_option(&clients),
            string_option(
                "aad",
                OptionAttribute::new(
                    "Additional Authenticated Data, treated as opaque bytes; must be supplied verbatim when unwrapping",
                    "",
                    &[],
                    SuggestedValues::None,
                ),
            ),
        ]);
        command(
            Self::CLASS,
            AsCommand::with(
                "key-management:generate-data-key",
                Some("Generate a data key for envelope encryption (advanced)"),
                &[],
                false,
                Some(HELP),
                &[],
            ),
            parameters,
            move |invocation| generate(&clients, invocation),
        )
    }
}

fn generate(clients: &Clients, invocation: &mut Invocation<'_>) -> Step<i64> {
    let key_id = string_at(invocation, 2);
    let length = php2rs_compatibility_tools::value::ops::to_int(&invocation.value(3));
    let client = string_at(invocation, 4);
    let aad = string_at(invocation, 5);

    let kms = {
        let mut style = SymfonyStyle::with_error_style(invocation.input, invocation.output)?;
        let error_io = style.error_io();
        let kms = resolve_data_key_generator(clients, client.as_ref(), error_io)?;
        if length < 16 {
            let message = format!("Data key length must be at least 16 bytes, {length} given.");
            return refuse(error_io, &message, INVALID);
        }
        kms
    };

    let data_key = kms.generate_data_key(bytes(key_id.as_ref()), length, bytes(aad.as_ref()))?;
    let plaintext = data_key.use_key(|plaintext| Ok(base64::encode(plaintext)))?;
    let payload = PhpArray::from_iter([
        (
            Key::from("key_id"),
            Value::String(data_key.wrapped.key_id.clone()),
        ),
        (Key::from("length"), Value::Int(length)),
        (Key::from("plaintext"), Value::string(plaintext)),
        (
            Key::from("wrapped"),
            Value::string(base64::encode(data_key.wrapped.blob.as_bytes())),
        ),
    ]);

    invocation
        .output
        .write_messages(&[&json_of(payload)?], true, OUTPUT_RAW)?;
    Ok(SUCCESS)
}

/// `json_encode($payload, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)`:
/// a key id that is not UTF-8 is a `JsonException`.
fn json_of(payload: PhpArray) -> std::result::Result<String, Thrown> {
    json::encode(&Value::Array(payload), JSON_UNESCAPED_SLASHES, 512)
        .ok()
        .filter(|encoded| encoded.error.is_none())
        .and_then(|encoded| encoded.json)
        .ok_or_else(|| {
            Thrown::new(
                "JsonException",
                PhpString::from("Malformed UTF-8 characters, possibly incorrectly encoded"),
                5,
            )
        })
}
